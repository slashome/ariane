//! The forecast: when each release should be delivered (ADR-0028, SPEC.md §3).
//!
//! This is the only place the forecast is computed; `ariane roadmap` and the
//! interface read what it returns, and nothing it computes is ever written to
//! a file. It is split in four steps:
//!
//! - [`gather`] reads the tree, the node's releases, the estimates and the
//!   calendar into an [`Input`] of plain data;
//! - the scheduler orders the work and places it in sequence, in focused hours
//!   from now, the same with or without a calendar;
//! - a timeline turns those hours into moments of the carrier's blocks, times
//!   `focus`, days off and busy slots skipped, in the calendar's time zone;
//! - the report groups the result by release, epic and story, and counts its
//!   warnings.
//!
//! [`compute`] runs the last three on any [`Input`], with `now` given, so the
//! engine is tested on fixtures without a clock or a file system; [`build`]
//! and [`load`] add the first.
//!
//! The sequence runs on the carrier, over all its descendants; the result is
//! then narrowed to the node asked and its descendants, by the report. Tasks
//! in progress held by anyone but the owner run beside that sequence, and
//! concurrent work never overlaps (ADR-0044).

mod gather;
pub mod input;
mod report;
mod schedule;
mod timeline;

#[cfg(test)]
mod tests;

use std::path::Path;

use anyhow::Result;
use jiff::Timestamp;
use serde::Serialize;

use crate::calendar::{self, Calendar};
use crate::estimate::{Basis, Tester};
use crate::history::History;
use crate::item::Kind;
use crate::tree::{Item, NodePath, Tree};

pub use gather::gather;
pub use input::Input;

/// The `worker` of the owner's work (ADR-0044 §6).
pub const OWNER: &str = "owner";

/// The forecast of one node.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Forecast {
    /// The node asked. Everything below is narrowed to its work and its
    /// descendants', scheduled in the sequence of the whole scope.
    pub node: NodePath,
    /// The node whose blocks give the dates, and whose descendants share the
    /// sequence: the node asked or an ancestor; `None` without a calendar,
    /// when the sequence runs on the node asked alone.
    pub carrier: Option<NodePath>,
    /// The calendar's time zone, when the forecast is dated.
    pub timezone: Option<String>,
    /// The moment the forecast starts from, RFC 3339.
    pub now: String,
    /// Whether moments carry dates; without a calendar they only carry hours.
    pub dated: bool,
    /// Hours of work left in the scheduled releases.
    pub hours: f64,
    /// Hours of testing left in them.
    pub test_hours: f64,
    /// The declared releases, in delivery order, parking ones left out; a
    /// release always after the releases it depends on.
    pub releases: Vec<ReleasePlan>,
    /// Open work shown but not scheduled, with the reason.
    pub unscheduled: Vec<Unscheduled>,
    /// What makes the forecast uncertain or the plan contradictory, by kind.
    pub warnings: Vec<Warning>,
}

/// What a group of work adds up to.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Summary {
    /// Hours of work left.
    pub hours: f64,
    /// Hours of testing left.
    pub test_hours: f64,
    /// From the start of its first scheduled work to the delivery of its last;
    /// `None` when nothing of it is left to do.
    pub span: Option<Span>,
    /// The closing dates of its finished work, first and last.
    pub closed: Option<DateRange>,
    /// How many pieces of its work are finished.
    pub done: usize,
    /// How many are left.
    pub open: usize,
}

/// One release of the forecast.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReleasePlan {
    /// Its name.
    pub name: String,
    /// The node whose list declares it.
    pub declared_by: NodePath,
    /// Its desired date, `YYYY-MM-DD`.
    pub target: Option<String>,
    /// The day it was closed, `YYYY-MM-DD`: it is delivered, and nothing is
    /// scheduled in it (ADR-0029). Named apart from the summary's `closed`,
    /// the closing dates of its work.
    pub closed_on: Option<String>,
    /// The releases it waits for, as `<node>@<release>` (ADR-0030): none of
    /// its work starts before they are delivered.
    pub depends_on: Vec<String>,
    /// What it adds up to.
    #[serde(flatten)]
    pub summary: Summary,
    /// Its work by epic, in order; the work without epic last.
    pub epics: Vec<EpicPlan>,
}

/// The fragment of an epic that falls in one release.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EpicPlan {
    /// `<node>#<id>`; `None` for the work without epic.
    pub reference: Option<String>,
    /// Its title.
    pub title: Option<String>,
    /// Its desired date.
    pub target: Option<String>,
    /// What the fragment adds up to.
    #[serde(flatten)]
    pub summary: Summary,
    /// Its work by story, in order; the work without story last.
    pub stories: Vec<StoryPlan>,
}

/// The fragment of a story that falls in one release.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StoryPlan {
    /// `<node>#<id>`; `None` for the work without story.
    pub reference: Option<String>,
    /// Its title.
    pub title: Option<String>,
    /// Its desired date.
    pub target: Option<String>,
    /// What the fragment adds up to.
    #[serde(flatten)]
    pub summary: Summary,
    /// Its work, in order.
    pub work: Vec<WorkPlan>,
}

/// Where a piece of work stands, for the reader.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// Not started.
    Open,
    /// Being worked on.
    InProgress,
    /// Its work done, its testing left: a status of the `testing` stage.
    Testing,
    /// Handed to someone.
    Waiting,
    /// Finished.
    Done,
}

/// One piece of work: a task, or a story or an epic not split yet.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WorkPlan {
    /// `<node>#<id>`.
    pub reference: String,
    /// The node holding it.
    pub node: NodePath,
    /// `task`, or `story` and `epic` for a block weighed by its own size.
    pub kind: Kind,
    /// Its title.
    pub title: String,
    /// Where it stands.
    pub stage: Stage,
    /// Who works on it: `owner`, or the `claimed_by` of work held by another
    /// (ADR-0044 §6).
    pub worker: String,
    /// Hours of work left, 0 in testing; for finished work, the hours it
    /// weighed; for work held by another, the holder's part.
    pub hours: f64,
    /// Hours of testing after it.
    pub test_hours: f64,
    /// Who tests it.
    pub tester: Tester,
    /// Where its hours come from.
    pub basis: Basis,
    /// Its desired date.
    pub target: Option<String>,
    /// Its place in the owner's sequence, from 0, that of its testing for
    /// work held by another; `None` when it takes none of the owner's hours:
    /// finished, handed to someone, or held by another without the owner's
    /// testing.
    pub sequence: Option<usize>,
    /// When its work starts: now for work held by another.
    pub start: Option<Moment>,
    /// When the owner is done with it, testing included when the owner tests;
    /// the end of the holder's part when the owner has no part in it.
    pub end: Option<Moment>,
    /// When it is delivered, someone else's validation included.
    pub delivered: Option<Moment>,
    /// The stretches worked on it, block by block when dated: the work, the
    /// holder's for work held by another, then the owner's testing.
    pub segments: Vec<Segment>,
    /// The validation by someone else, which takes none of the owner's hours.
    pub validation: Option<Span>,
    /// When it closed, for finished work.
    pub closed: Option<ClosedDate>,
}

/// A moment of the forecast.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Moment {
    /// Hours of focused work from now.
    pub hours: f64,
    /// The moment in the calendar, RFC 3339 in its time zone; `None` without
    /// a calendar, or beyond the ten years laid out.
    pub at: Option<String>,
}

/// From one moment to another.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Span {
    /// The first moment.
    pub start: Moment,
    /// The last moment.
    pub end: Moment,
}

/// What a stretch of work goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// The work itself.
    Work,
    /// The testing, when the owner tests.
    Test,
}

/// One stretch of work on a piece of work.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Segment {
    /// Work or testing.
    pub phase: Phase,
    /// When it starts.
    pub start: Moment,
    /// When it ends.
    pub end: Moment,
}

/// The closing date of finished work.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClosedDate {
    /// `YYYY-MM-DD`.
    pub date: String,
    /// Whether it is approximated from git (ADR-0027).
    pub approximate: bool,
}

/// The first and last closing dates of finished work.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DateRange {
    /// The first, `YYYY-MM-DD`.
    pub from: String,
    /// The last, `YYYY-MM-DD`.
    pub to: String,
}

/// Why open work is not scheduled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// Its release is a parking one.
    Parking,
    /// Its release is closed.
    ClosedRelease,
    /// No release on it, its story or its epic.
    NoRelease,
    /// Its release is declared in no applicable list.
    UndeclaredRelease,
    /// It is part of a dependency cycle.
    Cycle,
    /// It waits, directly or not, on a dependency cycle.
    BlockedByCycle,
    /// It, its story or its epic names an open question in `depends_on`,
    /// directly or through a chain of dependencies (ADR-0031).
    OpenQuestion,
    /// It, its story or its epic names a dropped task, story or epic in
    /// `depends_on`, directly or through a chain of dependencies (ADR-0042
    /// §4 bis).
    DroppedDependency,
}

/// Open work the forecast shows but does not schedule.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Unscheduled {
    /// `<node>#<id>`.
    pub reference: String,
    /// The node holding it.
    pub node: NodePath,
    /// Its kind.
    pub kind: Kind,
    /// Its title.
    pub title: String,
    /// Why it is not scheduled.
    pub reason: Reason,
    /// Its effective release, if any.
    pub release: Option<String>,
}

/// What a warning is about (ADR-0028 §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WarningKind {
    /// A scheduled task without `size`, counted at the default size.
    Unsized,
    /// A scheduled story or epic not split yet, weighed by its provisional
    /// size or the default size.
    Provisional,
    /// An open task without story.
    WithoutStory,
    /// A story with open work and without epic.
    WithoutEpic,
    /// Open work without effective release.
    WithoutRelease,
    /// Open work whose release no applicable list declares.
    UndeclaredRelease,
    /// Work forecast, or closed, after its target, or the target of a story,
    /// an epic or a release missed.
    MissedTarget,
    /// A target later than the target of what contains it.
    ContradictoryTarget,
    /// Work caught in a dependency cycle, left unscheduled; or a release
    /// whose dependency would close a cycle of releases, ignored.
    DependencyCycle,
    /// A dependency on open work that is never scheduled, or on a release
    /// the forecast does not schedule, ignored.
    UnscheduledDependency,
    /// Open work in progress or in testing whose release waits for a release
    /// not delivered yet: an earlier release of its list, or one it depends
    /// on (ADR-0043). The forecast schedules it in its release's place.
    StartedOutOfOrder,
    /// Work depending on work of a release that waits for its own release:
    /// that work is scheduled ahead of its release (ADR-0043).
    DependsOnLaterRelease,
}

/// One item a warning is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Flagged {
    /// `<node>#<id>`, or the release name for a release.
    pub reference: String,
    /// What is wrong with it, when the kind alone does not say.
    pub detail: Option<String>,
}

/// The items of one kind of warning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Warning {
    /// What the warning is about.
    pub kind: WarningKind,
    /// How many items it concerns.
    pub count: usize,
    /// The items.
    pub items: Vec<Flagged>,
}

/// Computes the forecast of `input`.
pub fn compute(input: &Input) -> Forecast {
    let schedule = schedule::run(input);
    report::assemble(input, &schedule)
}

/// The forecast of `node` in `tree`, from `now`, without an owner: every
/// claim on work in progress is another's (ADR-0044 §1).
#[cfg(test)]
pub fn build(
    tree: &Tree,
    calendar: Option<&Calendar>,
    history: Option<&History>,
    node: &NodePath,
    now: Timestamp,
) -> Forecast {
    build_for(tree, calendar, history, None, node, now)
}

/// The forecast of `node` in `tree`, from `now`, for `owner`: on its
/// carrier's blocks when `calendar` gives it one, else in relative hours.
/// `history` dates finished work without `closed`; a task in progress claimed
/// by anyone but `owner` is held by another (ADR-0044).
pub fn build_for(
    tree: &Tree,
    calendar: Option<&Calendar>,
    history: Option<&History>,
    owner: Option<&str>,
    node: &NodePath,
    now: Timestamp,
) -> Forecast {
    compute(&gather(tree, calendar, history, owner, node, now))
}

/// The forecast of `node` in `tree`, from `now`, for `owner`, on the calendar
/// of the personal content repository at `personal` (SPEC.md §2.1);
/// `history` approximates the closing dates the headers lack.
///
/// # Errors
///
/// Fails when the calendar exists but cannot be read.
pub fn load(
    personal: &Path,
    tree: &Tree,
    history: Option<&History>,
    owner: Option<&str>,
    node: &NodePath,
    now: Timestamp,
) -> Result<Forecast> {
    let overview = calendar::overview(personal, tree)?;
    Ok(build_for(
        tree,
        overview.calendar.as_ref(),
        history,
        owner,
        node,
        now,
    ))
}

/// The tasks of `scope` and its descendants in the forecast's order (SPEC.md
/// §3.3): releases in delivery order, then epic, story and the order of
/// items, nodes by path; the tasks the forecast does not schedule follow, in
/// the order of items. `ariane next` hands out work in this order.
pub fn task_order<'a>(tree: &'a Tree, scope: &NodePath) -> Vec<&'a Item> {
    let input = gather(tree, None, None, None, scope, now());
    let mut indices: Vec<usize> = (0..input.units.len()).collect();
    indices.sort_by_key(|&index| schedule::order_key(&input, index));
    let mut ordered: Vec<&'a Item> = indices
        .into_iter()
        .filter(|&index| input.units[index].kind == Kind::Task)
        .filter_map(|index| {
            let reference = &input.units[index].reference;
            tree.items
                .iter()
                .find(|item| item.reference().as_ref() == Some(reference))
        })
        .collect();
    let mut rest: Vec<&'a Item> = tree
        .items
        .iter()
        .filter(|item| item.node.is_within(scope))
        .filter(|item| item.kind == Kind::Task && item.id().is_some())
        .filter(|item| !ordered.iter().any(|known| std::ptr::eq(*known, *item)))
        .collect();
    gather::sort_by_place(tree, &mut rest);
    ordered.extend(rest);
    ordered
}

/// Now, to the second: a forecast states the moment it starts from, and one
/// computed again from that moment is the same.
pub fn now() -> Timestamp {
    let now = Timestamp::now();
    Timestamp::from_second(now.as_second()).unwrap_or(now)
}
