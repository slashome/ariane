//! Orders the work and places it in sequence, in focused hours from now
//! (ADR-0028 §2 and §3).
//!
//! The work of the declared releases is sorted once: by release, then, within
//! a release, the work the owner is on now (in progress or in testing) first,
//! then epic, then story, then the work itself, each level in its manual
//! order, the work without epic or story after the groups. Grouping is a
//! preference, dependencies are constraints: the scheduler always takes the
//! first piece of work in that order whose dependencies are delivered,
//! passing over the ones that are not, so a group can show a gap. When
//! nothing is ready because the dependencies left loop on each other, the
//! loop and every piece of work waiting on it stay unscheduled.
//!
//! A release waits for the releases placed before it in its own list, and
//! for the releases it depends on (ADR-0030, ADR-0043): none of its work
//! starts before they are delivered, closed or with all their work
//! delivered, and the releases they wait for in turn, up to a closed one. So
//! a gap in a release is filled only with work of the same release, or of a
//! release of another list that does not wait for it. Work stuck behind a
//! release that cannot be delivered is stuck like work behind a task.
//!
//! Work handed to someone takes none of the owner's hours and ignores its
//! dependencies: work in a `waiting` status, and work in testing that others
//! test, are validated from now for their testing hours.
//!
//! Work held by another (ADR-0044) runs beside the owner's sequence: its
//! holder's part starts now and lasts its hours, whatever its
//! dependencies and its release's waits; then its testing is the owner's,
//! first in its release from the end of the holder's part, or a validation
//! by others, or nothing. Concurrent work never overlaps: a piece of work
//! starts after the delivery of every concurrent piece placed before it, and
//! the owner's work concurrent with held work whose testing is not placed yet
//! waits for it. Work held by another or handed to someone is placed first
//! and never moved.

use std::collections::{HashMap, HashSet};

use crate::estimate::Tester;

use super::input::{Input, Planned, State, Unit};

/// When a piece of work happens, in focused hours from now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    /// Its place in the owner's sequence; `None` for work handed to someone
    /// or held by another without the owner's testing, which takes no hours
    /// of the owner.
    pub sequence: Option<usize>,
    /// When its work starts: the owner's, or now for work held by another.
    pub start: f64,
    /// When its hours of work end.
    pub work_end: f64,
    /// When the owner starts testing it: the end of the work, or later for
    /// work held by another, whose testing waits for its turn.
    pub test_start: f64,
    /// When the owner is done with it: after the testing when the owner tests.
    pub owner_end: f64,
    /// When someone else validates it, from the end of the work, without the
    /// owner's hours.
    pub validation: Option<(f64, f64)>,
    /// When it is delivered: tested and validated.
    pub delivered: f64,
}

/// What the scheduler decided.
#[derive(Debug, Default)]
pub struct Schedule {
    /// The placed work, by index in [`Input::units`].
    pub placed: HashMap<usize, Placed>,
    /// Work caught in a dependency cycle.
    pub cycles: Vec<usize>,
    /// Work waiting, directly or not, on a cycle.
    pub blocked: Vec<usize>,
    /// Dependencies that point to open work the scheduler never places, such
    /// as work of a parking release: (dependent, dependency), ignored.
    pub dangling: Vec<(usize, String)>,
    /// Work that names an open question in its own, its story's or its
    /// epic's `depends_on`, directly or through a chain of dependencies: it
    /// is never scheduled while the question stays open (SPEC.md §3.2,
    /// §3.3, ADR-0031).
    pub open_question: Vec<usize>,
    /// Work that names a dropped task, story or epic in its own, its story's
    /// or its epic's `depends_on`, directly or through a chain of
    /// dependencies, and is not already held back by an open question: it is
    /// never scheduled while the dependency stays (SPEC.md §3.3, ADR-0042
    /// §4 bis).
    pub dropped_dependency: Vec<usize>,
    /// Work waiting for work of a release that itself waits for the
    /// dependent's release: (dependent, dependency). The dependency is not
    /// held back by its release, so that the plan stays whole (ADR-0043).
    pub later_release: Vec<(usize, usize)>,
}

/// Whether a unit is scheduled: open and planned in a declared release.
pub fn schedulable(unit: &Unit) -> bool {
    unit.state.is_open() && matches!(unit.release, Planned::Release(_))
}

/// The order the scheduler takes a unit in: the order of [`order_key`],
/// except that within a release the started work comes first (ADR-0043).
fn sequence_key(input: &Input, index: usize) -> (usize, bool, (usize, usize, usize, usize, usize)) {
    let key = order_key(input, index);
    (key.0, !input.units[index].state.is_started(), key)
}

/// The order of a unit as the report shows it: release, epic, story, its own
/// place, then its index.
pub fn order_key(input: &Input, index: usize) -> (usize, usize, usize, usize, usize) {
    let unit = &input.units[index];
    let release = match unit.release {
        Planned::Release(position) => position,
        _ => usize::MAX,
    };
    let group = |reference: &Option<String>| {
        reference
            .as_deref()
            .and_then(|reference| {
                input
                    .groups
                    .iter()
                    .find(|group| group.reference == reference)
            })
            .map_or(usize::MAX, |group| group.order)
    };
    (
        release,
        group(&unit.epic),
        group(&unit.story),
        unit.order,
        index,
    )
}

/// Places every schedulable unit of `input`.
pub fn run(input: &Input) -> Schedule {
    let mut schedule = Schedule::default();
    let targets = members(input);
    let question = held_back(input, &targets, |unit| unit.open_question.is_some());
    let dropped = held_back(input, &targets, |unit| unit.dropped_dependency.is_some());
    schedule.open_question = question.iter().copied().collect();
    schedule.open_question.sort_unstable();
    schedule.dropped_dependency = dropped.difference(&question).copied().collect();
    schedule.dropped_dependency.sort_unstable();
    let blocked: HashSet<usize> = question.union(&dropped).copied().collect();
    let mut pending: Vec<usize> = (0..input.units.len())
        .filter(|index| schedulable(&input.units[*index]) && !blocked.contains(index))
        .collect();
    pending.sort_by_key(|index| sequence_key(input, *index));
    let mut dependencies = resolve(input, &pending, &targets, &mut schedule.dangling);
    for index in &pending {
        let unit = &input.units[*index];
        if let Some(placed) = beside_the_owner(unit) {
            schedule.placed.insert(*index, placed);
        }
        if unit.holder.is_some() {
            dependencies.insert(*index, Vec::new());
        }
    }
    pending.retain(|index| !schedule.placed.contains_key(index));
    let concurrent = concurrency(input);
    let mut gates = Gates::new(input, &pending, &schedule.placed);
    let pulled = pulled_forward(input, &pending, &dependencies, &gates);
    schedule.later_release = pulled.contradictions;
    let pulled = pulled.units;
    let mut clock = 0.0_f64;
    let mut sequence = 0;
    while !pending.is_empty() {
        let ready: Vec<(usize, f64)> = pending
            .iter()
            .enumerate()
            .filter_map(|(slot, index)| {
                let unit = &input.units[*index];
                if unit.holder.is_some() {
                    return Some((slot, unit.hours));
                }
                let delivered = dependencies[index]
                    .iter()
                    .map(|dependency| {
                        schedule
                            .placed
                            .get(dependency)
                            .map(|placed| placed.delivered)
                    })
                    .try_fold(0.0_f64, |latest, delivered| Some(latest.max(delivered?)))?;
                let opened = if pulled.contains(index) {
                    0.0
                } else {
                    gates.opened(unit)?
                };
                let free = free_of(input, &pending, &schedule.placed, &concurrent, *index)?;
                Some((slot, delivered.max(opened).max(free)))
            })
            .collect();
        let Some(&(slot, ready_at)) = ready
            .iter()
            .find(|(_, ready_at)| *ready_at <= clock)
            .or_else(|| {
                ready
                    .iter()
                    .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
            })
        else {
            break;
        };
        let index = pending.remove(slot);
        let unit = &input.units[index];
        let start = clock.max(ready_at);
        let placed = owners_turn(unit, start, sequence);
        clock = placed.owner_end;
        sequence += 1;
        gates.place(unit, placed.delivered);
        schedule.placed.insert(index, placed);
    }
    let stuck: HashSet<usize> = pending.iter().copied().collect();
    let waits = waits_with_releases(input, &dependencies, &gates, &stuck, &pulled);
    for index in pending {
        if reaches(index, index, &waits, &stuck) {
            schedule.cycles.push(index);
        } else {
            schedule.blocked.push(index);
        }
    }
    schedule
}

/// When each release is delivered, as the scheduler places its work.
struct Gates {
    /// The releases each release waits for, directly or through the releases
    /// it depends on, up to a closed one.
    waits: Vec<Vec<usize>>,
    /// The work of each release the owner still has to place.
    remaining: Vec<usize>,
    /// When the work placed in each release is delivered, at the latest.
    delivered: Vec<f64>,
}

impl Gates {
    /// The gates of the releases of `input`, `pending` being the work left to
    /// the owner and `placed` the work handed to someone.
    fn new(input: &Input, pending: &[usize], placed: &HashMap<usize, Placed>) -> Gates {
        let count = input.releases.len();
        let mut gates = Gates {
            waits: release_waits(input),
            remaining: vec![0; count],
            delivered: vec![0.0; count],
        };
        for index in pending {
            if let Planned::Release(release) = input.units[*index].release {
                gates.remaining[release] += 1;
            }
        }
        for (index, placed) in placed {
            if let Planned::Release(release) = input.units[*index].release {
                gates.delivered[release] = gates.delivered[release].max(placed.delivered);
            }
        }
        gates
    }

    /// When the releases `unit`'s release waits for are all delivered; `None`
    /// while one of them still has work to place.
    fn opened(&self, unit: &Unit) -> Option<f64> {
        let Planned::Release(release) = unit.release else {
            return Some(0.0);
        };
        self.waits[release]
            .iter()
            .try_fold(0.0_f64, |latest, wait| {
                (self.remaining[*wait] == 0).then(|| latest.max(self.delivered[*wait]))
            })
    }

    /// Records that `unit` is placed, delivered at `delivered`.
    fn place(&mut self, unit: &Unit, delivered: f64) {
        if let Planned::Release(release) = unit.release {
            self.remaining[release] -= 1;
            self.delivered[release] = self.delivered[release].max(delivered);
        }
    }
}

/// The releases each release of `input` waits for, by index: those of its
/// [`ReleaseSpec::depends_on`](super::input::ReleaseSpec::depends_on), and
/// the ones they wait for in turn, up to a closed one.
pub fn release_waits(input: &Input) -> Vec<Vec<usize>> {
    let mut waits: Vec<Vec<usize>> = Vec::with_capacity(input.releases.len());
    for release in &input.releases {
        let mut all = Vec::new();
        for dependency in &release.depends_on {
            all.push(*dependency);
            if input.releases[*dependency].closed.is_none() {
                all.extend(waits[*dependency].iter().copied());
            }
        }
        all.sort_unstable();
        all.dedup();
        waits.push(all);
    }
    waits
}

/// What each stuck unit waits for among the stuck units: its own
/// dependencies, and, unless it is `pulled` forward, the stuck work of the
/// releases its release waits for.
fn waits_with_releases(
    input: &Input,
    dependencies: &HashMap<usize, Vec<usize>>,
    gates: &Gates,
    stuck: &HashSet<usize>,
    pulled: &HashSet<usize>,
) -> HashMap<usize, Vec<usize>> {
    let mut by_release: HashMap<usize, Vec<usize>> = HashMap::new();
    for index in stuck {
        if let Planned::Release(release) = input.units[*index].release {
            by_release.entry(release).or_default().push(*index);
        }
    }
    stuck
        .iter()
        .map(|index| {
            let mut waits = dependencies[index].clone();
            if let Planned::Release(release) = input.units[*index].release
                && !pulled.contains(index)
            {
                for wait in &gates.waits[release] {
                    waits.extend(by_release.get(wait).into_iter().flatten().copied());
                }
            }
            (*index, waits)
        })
        .collect()
}

/// The work a release's gate does not hold back, because work it waits for
/// needs it first.
struct Pulled {
    /// The units exempt from their release's gate.
    units: HashSet<usize>,
    /// (dependent, dependency) where the dependency's release waits for the
    /// dependent's: the contradictions that pull work forward.
    contradictions: Vec<(usize, usize)>,
}

/// The pending units that work of an earlier release needs (ADR-0043): a
/// dependency whose release waits for its dependent's release would never
/// start, so it, and what it needs in turn, is scheduled without waiting for
/// its release, in its place in the order.
fn pulled_forward(
    input: &Input,
    pending: &[usize],
    dependencies: &HashMap<usize, Vec<usize>>,
    gates: &Gates,
) -> Pulled {
    let release = |index: usize| match input.units[index].release {
        Planned::Release(release) => Some(release),
        _ => None,
    };
    let mut contradictions = Vec::new();
    let mut stack = Vec::new();
    for dependent in pending {
        let Some(own) = release(*dependent) else {
            continue;
        };
        for dependency in &dependencies[dependent] {
            let gated = release(*dependency).is_some_and(|other| gates.waits[other].contains(&own));
            if gated {
                contradictions.push((*dependent, *dependency));
                stack.push(*dependency);
            }
        }
    }
    let mut units = HashSet::new();
    while let Some(index) = stack.pop() {
        if units.insert(index) {
            stack.extend(dependencies.get(&index).into_iter().flatten().copied());
        }
    }
    Pulled {
        units,
        contradictions,
    }
}

/// Where a unit that takes none of the owner's hours is placed, from now:
/// work handed to someone — waiting, or in testing that others do — is
/// validated for its testing hours; work held by another lasts its holder's
/// part, then is validated by others, or delivered when it has no testing.
/// `None` for the owner's work, and for work held by another that the owner
/// tests, whose testing enters the owner's sequence.
fn beside_the_owner(unit: &Unit) -> Option<Placed> {
    if unit.holder.is_some() {
        let work_end = unit.hours;
        let delivered = work_end + unit.test_hours;
        let validation = match unit.tester {
            _ if unit.test_hours <= 0.0 => None,
            Tester::Owner => return None,
            Tester::Others => Some((work_end, delivered)),
        };
        return Some(Placed {
            sequence: None,
            start: 0.0,
            work_end,
            test_start: work_end,
            owner_end: work_end,
            validation,
            delivered,
        });
    }
    let handed_over = match unit.state {
        State::Waiting => true,
        State::Testing => unit.tester == Tester::Others,
        _ => false,
    };
    handed_over.then_some(Placed {
        sequence: None,
        start: 0.0,
        work_end: 0.0,
        test_start: 0.0,
        owner_end: 0.0,
        validation: Some((0.0, unit.test_hours)),
        delivered: unit.test_hours,
    })
}

/// Where the owner's turn on `unit`, starting at `start`, places it, at
/// `sequence` in the owner's sequence: its work then its testing, or a
/// validation by others after the work; for work held by another, only its
/// testing, the holder's part running from now.
fn owners_turn(unit: &Unit, start: f64, sequence: usize) -> Placed {
    if unit.holder.is_some() {
        return Placed {
            sequence: Some(sequence),
            start: 0.0,
            work_end: unit.hours,
            test_start: start,
            owner_end: start + unit.test_hours,
            validation: None,
            delivered: start + unit.test_hours,
        };
    }
    let work_end = start + unit.hours;
    match unit.tester {
        Tester::Owner => Placed {
            sequence: Some(sequence),
            start,
            work_end,
            test_start: work_end,
            owner_end: work_end + unit.test_hours,
            validation: None,
            delivered: work_end + unit.test_hours,
        },
        Tester::Others => Placed {
            sequence: Some(sequence),
            start,
            work_end,
            test_start: work_end,
            owner_end: work_end,
            validation: (unit.test_hours > 0.0).then_some((work_end, work_end + unit.test_hours)),
            delivered: work_end + unit.test_hours,
        },
    }
}

/// The units each unit must not be in progress with, by index: the
/// concurrent tasks its [`Unit::concurrent`] names, either way round.
fn concurrency(input: &Input) -> HashMap<usize, Vec<usize>> {
    let by_reference: HashMap<&str, usize> = input
        .units
        .iter()
        .enumerate()
        .map(|(index, unit)| (unit.reference.as_str(), index))
        .collect();
    let mut concurrent: HashMap<usize, Vec<usize>> = HashMap::new();
    for (index, unit) in input.units.iter().enumerate() {
        for reference in &unit.concurrent {
            let Some(&other) = by_reference.get(reference.as_str()) else {
                continue;
            };
            if other != index {
                concurrent.entry(index).or_default().push(other);
                concurrent.entry(other).or_default().push(index);
            }
        }
    }
    for others in concurrent.values_mut() {
        others.sort_unstable();
        others.dedup();
    }
    concurrent
}

/// When the unit `index` is free of the work it is concurrent with: the
/// delivery of every concurrent unit already placed; `None` while one of them
/// is work held by another whose testing is still `pending` in the owner's
/// sequence, since its delivery is not known.
fn free_of(
    input: &Input,
    pending: &[usize],
    placed: &HashMap<usize, Placed>,
    concurrent: &HashMap<usize, Vec<usize>>,
    index: usize,
) -> Option<f64> {
    concurrent
        .get(&index)
        .into_iter()
        .flatten()
        .try_fold(0.0_f64, |latest, other| match placed.get(other) {
            Some(placed) => Some(latest.max(placed.delivered)),
            None if input.units[*other].holder.is_some() && pending.contains(other) => None,
            None => Some(latest),
        })
}

/// Every unit a reference can name: a task's own reference, or, for a story
/// or an epic, every unit inside it too — so that a dependency on a story or
/// an epic is a dependency on all its work (SPEC.md §3.3).
fn members(input: &Input) -> HashMap<&str, Vec<usize>> {
    let mut members: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, unit) in input.units.iter().enumerate() {
        let mut names = vec![unit.reference.as_str()];
        names.extend(unit.story.as_deref());
        names.extend(unit.epic.as_deref());
        names.dedup();
        for name in names {
            members.entry(name).or_default().push(index);
        }
    }
    members
}

/// Every open unit that cannot be scheduled because `seed` holds it back — it,
/// its story or its epic names an open question, or dropped work, in
/// `depends_on` (SPEC.md §3.2, §3.3, ADR-0031, ADR-0042) — or because it
/// waits on such a unit through a chain of ordinary dependencies: the set
/// grows by the same rule `resolve` uses for a dependency on a story or an
/// epic, until nothing more is added.
fn held_back(
    input: &Input,
    members: &HashMap<&str, Vec<usize>>,
    seed: impl Fn(&Unit) -> bool,
) -> HashSet<usize> {
    let mut blocked: HashSet<usize> = (0..input.units.len())
        .filter(|index| input.units[*index].state.is_open() && seed(&input.units[*index]))
        .collect();
    loop {
        let mut grew = false;
        for (index, unit) in input.units.iter().enumerate() {
            if blocked.contains(&index) || !unit.state.is_open() {
                continue;
            }
            let waits_on_blocked = unit.depends_on.iter().any(|reference| {
                members
                    .get(reference.as_str())
                    .into_iter()
                    .flatten()
                    .any(|target| *target != index && blocked.contains(target))
            });
            if waits_on_blocked && blocked.insert(index) {
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    blocked
}

/// The scheduled units each scheduled unit waits for. A reference to a task
/// names it; to a story or an epic, every unit inside it. A reference to work
/// that is finished, or to a story or epic with no open work, is met; one to
/// open work that is never scheduled is recorded in `dangling` and ignored.
fn resolve(
    input: &Input,
    pending: &[usize],
    members: &HashMap<&str, Vec<usize>>,
    dangling: &mut Vec<(usize, String)>,
) -> HashMap<usize, Vec<usize>> {
    let known_group = |reference: &str| {
        input
            .groups
            .iter()
            .any(|group| group.reference == reference)
    };
    let mut dependencies = HashMap::new();
    for index in pending {
        let unit = &input.units[*index];
        let mut waits = Vec::new();
        for reference in &unit.depends_on {
            let Some(targets) = members.get(reference.as_str()) else {
                if !known_group(reference) {
                    dangling.push((*index, reference.clone()));
                }
                continue;
            };
            let open: Vec<usize> = targets
                .iter()
                .copied()
                .filter(|target| *target != *index && input.units[*target].state.is_open())
                .collect();
            if open
                .iter()
                .any(|target| !schedulable(&input.units[*target]))
            {
                dangling.push((*index, reference.clone()));
            }
            waits.extend(
                open.into_iter()
                    .filter(|target| schedulable(&input.units[*target])),
            );
        }
        waits.sort_unstable();
        waits.dedup();
        dependencies.insert(*index, waits);
    }
    dependencies
}

/// Tells whether `target` can be reached from `from` through dependencies
/// among the `stuck` units, in one step or more.
fn reaches(
    from: usize,
    target: usize,
    dependencies: &HashMap<usize, Vec<usize>>,
    stuck: &HashSet<usize>,
) -> bool {
    let mut seen = HashSet::new();
    let mut stack: Vec<usize> = dependencies.get(&from).cloned().unwrap_or_default();
    while let Some(current) = stack.pop() {
        if current == target {
            return true;
        }
        if !stuck.contains(&current) || !seen.insert(current) {
            continue;
        }
        stack.extend(dependencies.get(&current).into_iter().flatten().copied());
    }
    false
}
