//! What the forecast engine reads: plain data, free of the tree and of the
//! file system, so that [`super::compute`] can run on hand-built fixtures.
//!
//! [`super::gather`] builds it from a loaded tree. Hours and capacity are
//! inputs, not computed here: velocity (ADR-0025) will feed other numbers
//! through the same fields without changing the engine.

use jiff::Timestamp;
use jiff::civil::Date;

use crate::calendar::{Block, Busy, DaysOff};
use crate::estimate::{Basis, Tester};
use crate::item::Kind;
use crate::tree::NodePath;

/// Everything the forecast of one node depends on.
#[derive(Debug, Clone)]
pub struct Input {
    /// The node asked. The units cover the calendar's carrier of it, else
    /// the node itself, all in one sequence; the report keeps only the work
    /// of the node asked and of its descendants.
    pub focus: NodePath,
    /// The node whose blocks give the capacity, when the calendar has one.
    pub carrier: Option<NodePath>,
    /// The releases that can be scheduled, in delivery order, parking ones
    /// left out: a release always after the releases it depends on.
    pub releases: Vec<ReleaseSpec>,
    /// The stories and epics the work belongs to, and the unsplit ones that
    /// are work themselves.
    pub groups: Vec<GroupSpec>,
    /// The pieces of work: tasks, and stories or epics not split yet.
    pub units: Vec<Unit>,
    /// The owner's hours on the carrier; `None` gives relative hours only.
    pub capacity: Option<Capacity>,
    /// The moment the forecast starts from.
    pub now: Timestamp,
}

/// One release of a declared list.
#[derive(Debug, Clone, PartialEq)]
pub struct ReleaseSpec {
    /// The name items write in `release`.
    pub name: String,
    /// The node whose `node.toml` declares the list.
    pub declared_by: NodePath,
    /// The desired date of the `[[release]]` entry.
    pub target: Option<Date>,
    /// The day it was closed: its work is delivered and nothing is scheduled
    /// in it any more (ADR-0029).
    pub closed: Option<Date>,
    /// Every release it waits for, as `<node>@<release>` (ADR-0030).
    pub after: Vec<String>,
    /// The releases of [`Input::releases`] it waits for, by index, all
    /// earlier in the list: the ones it names in `depends_on`, and every
    /// release of its own list placed before it (ADR-0043). None of its work
    /// starts before they are delivered.
    pub depends_on: Vec<usize>,
    /// The releases it names in `depends_on` that the forecast cannot wait
    /// for, and why.
    pub ignored: Vec<(String, Ignored)>,
}

/// Why the forecast does not wait for a release named in `depends_on`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ignored {
    /// It is no release the forecast orders: outside its scope, a parking
    /// release, or none at all.
    Outside,
    /// Waiting for it would close a cycle of releases.
    Cycle,
}

/// A story or an epic, as a group of work.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupSpec {
    /// `<node>#<id>`.
    pub reference: String,
    /// `Kind::Story` or `Kind::Epic`.
    pub kind: Kind,
    /// The item's title.
    pub title: String,
    /// Its place among the groups: the order of node paths, then the
    /// manual order of ADR-0022.
    pub order: usize,
    /// Its desired date.
    pub target: Option<Date>,
    /// The epic of a story, as `<node>#<id>`.
    pub epic: Option<String>,
}

/// Where a piece of work is planned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Planned {
    /// A release of [`Input::releases`], by index.
    Release(usize),
    /// A parking release, never scheduled.
    Parking(String),
    /// A closed release, for open work: never scheduled.
    Closed(String),
    /// A release no applicable list declares, which cannot be ordered.
    Undeclared(String),
    /// No release on the item, its story or its epic.
    Unplanned,
}

/// Where a piece of work stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Not started: `backlog`, `todo`, `blocked`, or an unknown status.
    Open,
    /// Being worked on: its whole remaining hours still count.
    InProgress,
    /// Its work done, in a status of the `testing` stage: only its testing
    /// is left.
    Testing,
    /// Handed to someone: no hours of the owner, a delay of its testing.
    Waiting,
    /// Finished, drawn at its closing date when one is known.
    Done {
        /// The day it closed, `None` when neither the header nor git says.
        closed: Option<Date>,
        /// Whether that day is approximated from git (ADR-0027).
        approximate: bool,
    },
    /// Abandoned: left out of everything.
    Dropped,
}

impl State {
    /// Tells whether the work still has to be done or delivered.
    pub fn is_open(self) -> bool {
        matches!(
            self,
            State::Open | State::InProgress | State::Testing | State::Waiting
        )
    }

    /// Tells whether the owner is on it now: in progress or in testing, which
    /// comes before the rest of the work of its release.
    pub fn is_started(self) -> bool {
        matches!(self, State::InProgress | State::Testing)
    }
}

/// One piece of work the scheduler places: a task, or a story or an epic
/// without tasks, weighed as one block.
#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    /// `<node>#<id>`.
    pub reference: String,
    /// The node holding the item.
    pub node: NodePath,
    /// `Kind::Task`, or `Kind::Story` and `Kind::Epic` for a block.
    pub kind: Kind,
    /// The item's title.
    pub title: String,
    /// Where it stands.
    pub state: State,
    /// Its effective release.
    pub release: Planned,
    /// Its story, as `<node>#<id>`: its own reference for a story block.
    pub story: Option<String>,
    /// Its epic, as `<node>#<id>`: its own reference for an epic block.
    pub epic: Option<String>,
    /// Its place among the work of its node, manual order of ADR-0022.
    pub order: usize,
    /// Hours of focused work left; for finished work, the hours it weighed;
    /// for work held by another, the holder's part: half a working day of
    /// the carrier, 4 without a carrier (ADR-0044 §2).
    pub hours: f64,
    /// Hours of testing after it.
    pub test_hours: f64,
    /// Who tests it.
    pub tester: Tester,
    /// Where its hours come from.
    pub basis: Basis,
    /// The open work it waits for, as `<node>#<id>` of tasks, stories or
    /// epics: its own `depends_on`, its story's and its epic's.
    pub depends_on: Vec<String>,
    /// The open question this item, its story or its epic names in
    /// `depends_on`, as `<node>#<id>`: it is never scheduled while this
    /// stays open (SPEC.md §3.2, §3.3, ADR-0031).
    pub open_question: Option<String>,
    /// The dropped task, story or epic this item, its story or its epic
    /// names in `depends_on`, as `<node>#<id>`: it is never scheduled while
    /// the dependency stays (SPEC.md §3.3, ADR-0042 §4 bis).
    pub dropped_dependency: Option<String>,
    /// Its desired date.
    pub target: Option<Date>,
    /// Who holds it when it is held by another (ADR-0044 §1): its
    /// `claimed_by`, naming anyone but the owner, on a task in progress
    /// outside the `testing` stage. `None` for the owner's work.
    pub holder: Option<String>,
    /// The work it must not be in progress with, as `<node>#<id>`: the open
    /// tasks concurrent with it by zone or by pair (ADR-0042 §2).
    pub concurrent: Vec<String>,
}

/// The owner's hours on the carrier node (ADR-0026).
#[derive(Debug, Clone, PartialEq)]
pub struct Capacity {
    /// The IANA time zone the blocks are written in.
    pub timezone: String,
    /// The share of the blocks that is focused work.
    pub focus: f64,
    /// The weekly blocks.
    pub blocks: Vec<Block>,
    /// Every day off that applies: the calendar's and the carrier's.
    pub days_off: Vec<DaysOff>,
    /// The busy slots of every node, taken out of the blocks.
    pub busy: Vec<Busy>,
}
