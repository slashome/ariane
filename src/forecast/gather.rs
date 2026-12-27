//! Builds the [`Input`] of a forecast from a loaded tree.
//!
//! The forecast of a node runs on the calendar's carrier of that node, over
//! every item below the carrier (ADR-0026 §4); without a carrier, on the node
//! itself and its descendants. The node asked is kept as the input's focus,
//! which the report narrows its result to. Hours come from [`crate::estimate`], effective
//! releases from [`crate::release`], the manual order from [`crate::rank`]:
//! nothing is recomputed here.

use std::cmp::Ordering;
use std::collections::HashMap;

use jiff::Timestamp;
use jiff::civil::Date;

use crate::availability::Claims;
use crate::calendar::{Calendar, NodeCalendar};
use crate::closed;
use crate::estimate::{self, Basis};
use crate::history::History;
use crate::item::Kind;
use crate::node::{Category, Effective, Stage};
use crate::rank::{self, Placement};
use crate::ready::{Reason, Resolver, Status};
use crate::release;
use crate::release::depends::{self, Key, Target};
use crate::tree::{Item, NodePath, Tree};

use super::input::{Capacity, GroupSpec, Ignored, Input, Planned, ReleaseSpec, State, Unit};

/// The index of each declared release by `(list, name)`, with whether it is
/// closed.
type ReleaseIndex = HashMap<(NodePath, String), (usize, bool)>;

/// The effective configuration of each node, read once.
struct Configs<'a> {
    /// The tree whose files are combined.
    tree: &'a Tree,
    /// The configurations read so far.
    cache: HashMap<NodePath, Effective>,
}

impl Configs<'_> {
    /// The effective configuration of `node`.
    fn of(&mut self, node: &NodePath) -> &Effective {
        self.cache
            .entry(node.clone())
            .or_insert_with(|| self.tree.configs.effective(node))
    }
}

/// The input of the forecast of `node`: its carrier's sequence when
/// `calendar` gives it one, else its own, starting at `now`. `history` gives
/// the approximate closing date of finished work without `closed`. `owner`
/// is the `owner` of `config.toml`: a task in progress claimed by anyone
/// else is held by another, and every claim is when it is `None` (ADR-0044).
pub fn gather(
    tree: &Tree,
    calendar: Option<&Calendar>,
    history: Option<&History>,
    owner: Option<&str>,
    node: &NodePath,
    now: Timestamp,
) -> Input {
    let carried = calendar.and_then(|calendar| {
        calendar
            .carrier(node)
            .map(|(path, entry)| (calendar, path.clone(), entry))
    });
    let scope = carried
        .as_ref()
        .map_or_else(|| node.clone(), |(_, path, _)| path.clone());
    let capacity = carried.as_ref().map(|(calendar, _, entry)| Capacity {
        timezone: calendar.timezone.clone(),
        focus: entry.focus,
        blocks: entry.blocks.clone(),
        days_off: calendar
            .days_off
            .iter()
            .chain(&entry.days_off)
            .copied()
            .collect(),
        busy: calendar.busy.clone(),
    });
    let held_hours = carried
        .as_ref()
        .and_then(|(calendar, _, entry)| half_working_day(calendar, entry))
        .unwrap_or(UNCARRIED_HALF_DAY);
    let mut paths: Vec<&NodePath> = tree.nodes.iter().map(|node| &node.path).collect();
    paths.sort();
    let nodes: HashMap<&NodePath, usize> = paths
        .into_iter()
        .enumerate()
        .map(|(index, path)| (path, index))
        .collect();
    let node_rank = |path: &NodePath| nodes.get(path).copied().unwrap_or(usize::MAX);
    let mut configs = Configs {
        tree,
        cache: HashMap::new(),
    };
    let (releases, release_index) = releases(tree, &scope, &mut configs, &node_rank);
    let ready = Resolver::new(tree);
    let claims = uses_concurrency(tree, &scope).then(|| Claims::new(tree, &ready));
    let work: Vec<&Item> = tree
        .items_within(Some(&scope))
        .filter(|item| matches!(item.kind, Kind::Task | Kind::Story | Kind::Epic))
        .filter(|item| item.id().is_some())
        .collect();
    let units_items: Vec<(&Item, estimate::Estimate)> = work
        .iter()
        .filter_map(|item| Some((*item, estimate::effective(tree, item)?)))
        .filter(|(item, estimate)| item.kind == Kind::Task || estimate.basis != Basis::Tasks)
        .collect();
    let mut group_items: Vec<&Item> = work
        .iter()
        .copied()
        .filter(|item| item.kind != Kind::Task)
        .collect();
    for (item, _) in &units_items {
        let (story, epic) = ready.containers(item);
        group_items.extend(story);
        group_items.extend(epic);
    }
    group_items.sort_by(|a, b| by_place(a, b, &node_rank));
    group_items.dedup_by(|a, b| std::ptr::eq(*a, *b));
    let groups: Vec<GroupSpec> = group_items
        .iter()
        .enumerate()
        .filter_map(|(order, item)| {
            let (_, epic) = ready.containers(item);
            Some(GroupSpec {
                reference: item.reference()?,
                kind: item.kind,
                title: title(item),
                order,
                target: date(item, "target"),
                epic: epic
                    .filter(|epic| !std::ptr::eq(*epic, *item))
                    .and_then(Item::reference),
            })
        })
        .collect();
    let mut ordered: Vec<&(&Item, estimate::Estimate)> = units_items.iter().collect();
    ordered.sort_by(|a, b| by_place(a.0, b.0, &node_rank));
    let held = Held {
        owner,
        hours: held_hours,
    };
    let units: Vec<Unit> = ordered
        .into_iter()
        .enumerate()
        .filter_map(|(order, (item, estimate))| {
            let mut unit = unit(
                tree,
                &ready,
                &mut configs,
                &release_index,
                history,
                item,
                estimate,
                order,
            )?;
            held.apply(item, &mut unit);
            if let Some(claims) = &claims {
                unit.concurrent = concurrent(claims, item);
            }
            Some(unit)
        })
        .collect();
    Input {
        focus: node.clone(),
        carrier: carried.map(|(_, path, _)| path),
        releases,
        groups,
        units,
        capacity,
        now,
    }
}

/// The holder's part of work held by another without a carrier, in hours:
/// half of an eight-hour day (ADR-0044 §2).
const UNCARRIED_HALF_DAY: f64 = 4.0;

/// Half a working day of the carrier `entry`, in focused hours: half its
/// focused hours per week, busy slots taken out on average, divided by its
/// working days, the weekdays on which it has at least one block (ADR-0044
/// §2). `None` when it has no focused hours.
fn half_working_day(calendar: &Calendar, entry: &NodeCalendar) -> Option<f64> {
    let working_days = (0..7)
        .filter(|day| {
            entry
                .blocks
                .iter()
                .any(|block| block.to > block.from && block.weekdays.holds(*day))
        })
        .count();
    let focused = entry.focused_hours(&calendar.busy);
    (working_days > 0 && focused > 0.0).then_some(focused / working_days as f64 / 2.0)
}

/// Who the forecast counts as the owner, and how long the holder's part of
/// work held by another lasts.
struct Held<'a> {
    /// The `owner` of `config.toml`.
    owner: Option<&'a str>,
    /// The holder's part, in focused hours.
    hours: f64,
}

impl Held<'_> {
    /// Marks `unit`, built from `item`, as held by another when it is a task
    /// in progress outside the `testing` stage whose `claimed_by` names
    /// anyone but the owner: its hours become the holder's part, its testing
    /// stays priced on its size (ADR-0044 §1, §2, §4).
    fn apply(&self, item: &Item, unit: &mut Unit) {
        if unit.kind != Kind::Task || unit.state != State::InProgress {
            return;
        }
        let Some(holder) = item.document.text("claimed_by") else {
            return;
        };
        if self.owner == Some(holder) {
            return;
        }
        unit.holder = Some(holder.to_owned());
        unit.hours = self.hours;
    }
}

/// Tells whether a task, story or epic below `scope` writes `touches` or
/// `excludes`: without them no two pieces of work are concurrent.
fn uses_concurrency(tree: &Tree, scope: &NodePath) -> bool {
    tree.items_within(Some(scope)).any(|item| {
        matches!(item.kind, Kind::Task | Kind::Story | Kind::Epic)
            && (!item.document.texts("touches").is_empty()
                || !item.document.texts("excludes").is_empty())
    })
}

/// The open tasks `item` is concurrent with, by zone or by pair, as
/// `<node>#<id>`.
fn concurrent<'t>(claims: &Claims<'t, '_>, item: &'t Item) -> Vec<String> {
    claims
        .concurrences(item)
        .into_iter()
        .filter_map(|(other, _)| other.reference())
        .collect()
}

/// Sorts `items` by the order of their node paths, a parent before its
/// children, then by the manual order of ADR-0022, as the forecast orders the
/// work it schedules.
pub fn sort_by_place(tree: &Tree, items: &mut [&Item]) {
    let mut paths: Vec<&NodePath> = tree.nodes.iter().map(|node| &node.path).collect();
    paths.sort();
    let node_rank = |path: &NodePath| {
        paths
            .iter()
            .position(|known| *known == path)
            .unwrap_or(usize::MAX)
    };
    items.sort_by(|a, b| by_place(a, b, &node_rank));
}

/// Compares two items by the order of their node paths, a parent before its
/// children, then by the manual order of ADR-0022.
fn by_place(a: &Item, b: &Item, node_rank: &impl Fn(&NodePath) -> usize) -> Ordering {
    node_rank(&a.node)
        .cmp(&node_rank(&b.node))
        .then_with(|| (a.kind as u8).cmp(&(b.kind as u8)))
        .then_with(|| rank::compare(&Placement::of_item(a), &Placement::of_item(b)))
}

/// The releases of every list that applies below `scope`, parking ones left
/// out, in delivery order: by place in their list, lists of different nodes
/// interleaved in the order of their node paths, then each release moved
/// after the releases it depends on (ADR-0030). Also gives the index of each
/// `(list, name)`, and whether that release is closed.
fn releases(
    tree: &Tree,
    scope: &NodePath,
    configs: &mut Configs,
    node_rank: &impl Fn(&NodePath) -> usize,
) -> (Vec<ReleaseSpec>, ReleaseIndex) {
    let mut entries: Vec<(usize, usize, ReleaseSpec, Vec<String>)> = Vec::new();
    let mut seen: Vec<NodePath> = Vec::new();
    for node in tree.nodes.iter().filter(|node| node.path.is_within(scope)) {
        let effective = configs.of(&node.path);
        let (Some(list), Some(owner)) = (&effective.releases, &effective.releases_from) else {
            continue;
        };
        if seen.contains(owner) {
            continue;
        }
        seen.push(owner.clone());
        for (position, release) in list.iter().enumerate() {
            if release.parking {
                continue;
            }
            entries.push((
                position,
                node_rank(owner),
                ReleaseSpec {
                    name: release.name.clone(),
                    declared_by: owner.clone(),
                    target: release.target.as_deref().and_then(|text| text.parse().ok()),
                    closed: release.closed.as_deref().and_then(|text| text.parse().ok()),
                    after: Vec::new(),
                    depends_on: Vec::new(),
                    ignored: Vec::new(),
                },
                release.depends_on.clone(),
            ));
        }
    }
    entries.sort_by_key(|(position, owner, _, _)| (*position, *owner));
    let ordered = after_dependencies(
        tree,
        entries
            .into_iter()
            .map(|(_, _, spec, written)| (spec, written))
            .collect(),
    );
    let index = ordered
        .iter()
        .enumerate()
        .map(|(index, spec)| {
            (
                (spec.declared_by.clone(), spec.name.clone()),
                (index, spec.closed.is_some()),
            )
        })
        .collect();
    (ordered, index)
}

/// `releases`, each with the `depends_on` written in its entry, reordered so
/// that a release comes after the releases it depends on (ADR-0030), the
/// order given kept otherwise: each step takes the first release whose
/// dependencies are all placed. When none is, the dependencies left loop: the
/// first release left is placed anyway, and its dependencies not placed yet
/// are ignored as closing a cycle. A dependency on a release outside
/// `releases`, such as a parking one, is ignored too. Each release then also
/// waits for every release of its own list placed before it, so that the
/// order of a list is strict (ADR-0043): these waits always point backwards
/// in the order, and close no cycle.
fn after_dependencies(tree: &Tree, releases: Vec<(ReleaseSpec, Vec<String>)>) -> Vec<ReleaseSpec> {
    let keys: HashMap<Key, usize> = releases
        .iter()
        .enumerate()
        .map(|(index, (spec, _))| (Key::new(&spec.declared_by, &spec.name), index))
        .collect();
    let mut wanted: Vec<Vec<(usize, String)>> = Vec::with_capacity(releases.len());
    let mut specs: Vec<ReleaseSpec> = Vec::with_capacity(releases.len());
    for (mut spec, written) in releases {
        let mut waits = Vec::new();
        for reference in &written {
            let (label, found) = match depends::resolve(tree, &spec.declared_by, reference) {
                Some(Target::Found {
                    key,
                    parking: false,
                }) => {
                    let found = keys.get(&key).copied();
                    (key.to_string(), found)
                }
                Some(Target::Found { key, .. }) => (key.to_string(), None),
                _ => (reference.clone(), None),
            };
            if spec.after.contains(&label) {
                continue;
            }
            match found {
                Some(index) => waits.push((index, label.clone())),
                None => spec.ignored.push((label.clone(), Ignored::Outside)),
            }
            spec.after.push(label);
        }
        wanted.push(waits);
        specs.push(spec);
    }
    let mut placed: Vec<Option<usize>> = vec![None; specs.len()];
    let mut order: Vec<usize> = Vec::with_capacity(specs.len());
    while let Some(next) = (0..specs.len())
        .filter(|index| placed[*index].is_none())
        .find(|index| {
            wanted[*index]
                .iter()
                .all(|(wait, _)| placed[*wait].is_some())
        })
        .or_else(|| (0..specs.len()).find(|index| placed[*index].is_none()))
    {
        placed[next] = Some(order.len());
        order.push(next);
    }
    let mut specs: Vec<Option<ReleaseSpec>> = specs.into_iter().map(Some).collect();
    let mut ordered: Vec<ReleaseSpec> = Vec::with_capacity(order.len());
    for (own, index) in order.iter().enumerate() {
        let Some(mut spec) = specs[*index].take() else {
            continue;
        };
        for (wait, label) in &wanted[*index] {
            match placed[*wait] {
                Some(position) if position < own => spec.depends_on.push(position),
                _ => spec.ignored.push((label.clone(), Ignored::Cycle)),
            }
        }
        spec.depends_on.extend(
            ordered
                .iter()
                .enumerate()
                .filter(|(_, earlier)| earlier.declared_by == spec.declared_by)
                .map(|(position, _)| position),
        );
        spec.depends_on.sort_unstable();
        spec.depends_on.dedup();
        ordered.push(spec);
    }
    ordered
}

/// One piece of work, `order` being its place among all of them.
#[allow(
    clippy::too_many_arguments,
    reason = "each argument is a distinct input the unit is built from"
)]
fn unit<'a>(
    tree: &'a Tree,
    ready: &Resolver<'a>,
    configs: &mut Configs,
    release_index: &ReleaseIndex,
    history: Option<&History>,
    item: &'a Item,
    estimate: &estimate::Estimate,
    order: usize,
) -> Option<Unit> {
    let reference = item.reference()?;
    let (story, epic) = ready.containers(item);
    let effective = configs.of(&item.node).clone();
    let status = item.document.text("status");
    let category = status.and_then(|status| tree.configs.category(&item.node, status));
    let stage = status.and_then(|status| tree.configs.stage(&item.node, status));
    let state = match category {
        Some(Category::Done) => {
            let written = date(item, closed::KEY);
            let approximated = written
                .is_none()
                .then(|| approximate(history?, item, &effective))
                .flatten();
            State::Done {
                closed: written.or(approximated),
                approximate: written.is_none() && approximated.is_some(),
            }
        }
        Some(Category::Dropped) => State::Dropped,
        Some(Category::Waiting) => State::Waiting,
        Some(Category::InProgress) if stage == Some(Stage::Testing) => State::Testing,
        Some(Category::InProgress) => State::InProgress,
        _ => State::Open,
    };
    let release = match release::effective(tree, item, &effective) {
        None => Planned::Unplanned,
        Some(found) if found.parking => Planned::Parking(found.name.to_owned()),
        Some(found) => effective
            .releases_from
            .as_ref()
            .filter(|_| found.position.is_some())
            .and_then(|owner| release_index.get(&(owner.clone(), found.name.to_owned())))
            .map_or_else(
                || Planned::Undeclared(found.name.to_owned()),
                |(position, closed)| match closed {
                    true if state.is_open() => Planned::Closed(found.name.to_owned()),
                    _ => Planned::Release(*position),
                },
            ),
    };
    let finished = matches!(state, State::Done { .. });
    let mut depends_on: Vec<String> = Vec::new();
    let mut open_question: Option<String> = None;
    let mut dropped_dependency: Option<String> = None;
    for dependency in ready.dependencies(item) {
        match dependency.status {
            Status::Unmet(Reason::NotDone | Reason::Cycle) => depends_on.push(dependency.reference),
            Status::Unmet(Reason::OpenQuestion) => {
                open_question.get_or_insert(dependency.reference);
            }
            Status::Unmet(Reason::Dropped) => {
                dropped_dependency.get_or_insert(dependency.reference);
            }
            Status::Met | Status::Unmet(Reason::Missing | Reason::ReleaseNotDelivered) => {}
        }
    }
    Some(Unit {
        reference,
        node: item.node.clone(),
        kind: item.kind,
        title: title(item),
        state,
        release,
        story: story.and_then(Item::reference),
        epic: epic.and_then(Item::reference),
        order,
        hours: if finished {
            estimate.hours
        } else {
            estimate.remaining_hours
        },
        test_hours: if finished {
            estimate.test_hours
        } else {
            estimate.remaining_test_hours
        },
        tester: estimate.tester,
        basis: estimate.basis,
        depends_on,
        open_question,
        dropped_dependency,
        target: date(item, "target"),
        holder: None,
        concurrent: Vec::new(),
    })
}

/// The approximate closing date of a finished `item` without `closed`, from
/// the statuses git saw it go through (ADR-0027).
fn approximate(history: &History, item: &Item, effective: &Effective) -> Option<Date> {
    let is_done = |status: &str| {
        effective
            .status(status)
            .is_some_and(|status| status.category == Category::Done)
    };
    closed::approximate(history.transitions(&item.relative), is_done)?
        .parse()
        .ok()
}

/// The date the header writes under `key`, when it is a valid `YYYY-MM-DD`.
fn date(item: &Item, key: &str) -> Option<Date> {
    item.document.text(key)?.parse().ok()
}

/// The item's title, else its id.
fn title(item: &Item) -> String {
    item.document
        .text("title")
        .or_else(|| item.id())
        .unwrap_or_default()
        .to_owned()
}
