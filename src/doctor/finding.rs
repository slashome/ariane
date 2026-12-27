//! What `ariane doctor` reports: findings, their severity and their remedy.
//!
//! ADR-0004 sets the contract: every finding names how to repair it, either a
//! command (`ariane migrate`) or, when the decision belongs to a human, the list
//! of possible resolutions. A finding whose remedy is only "your call" is not
//! allowed.

use serde::Serialize;

use crate::tree::NodePath;

/// How serious a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Makes doctor fail.
    Error,
    /// Reported; fails only with `--strict`.
    Warning,
}

impl Severity {
    /// The word printed in front of the finding.
    pub fn label(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

/// How to repair a finding. `#[serde(tag = "kind")]` serializes it as an object
/// with a `kind` field (`command` or `human`) next to its data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Remedy {
    /// A command repairs it on its own.
    Command { command: String },
    /// A human must choose among these resolutions.
    Human { resolutions: Vec<String> },
}

impl Remedy {
    /// The remedy `ariane migrate`, scoped to `node` unless it is the home node.
    pub fn migrate(node: &NodePath) -> Remedy {
        let command = if node.is_home() {
            "ariane migrate".to_owned()
        } else {
            format!("ariane migrate --node {}", node.as_str())
        };
        Remedy::Command { command }
    }

    /// The remedy `ariane fix`, scoped to `node` unless it is the home node.
    pub fn fix(node: &NodePath) -> Remedy {
        let command = if node.is_home() {
            "ariane fix".to_owned()
        } else {
            format!("ariane fix --node {}", node.as_str())
        };
        Remedy::Command { command }
    }

    /// A human remedy built from any list of strings.
    ///
    /// The generic parameters accept an array of `&str`, a `Vec<String>`, or any
    /// other iterable of things convertible into `String`.
    pub fn human<I, S>(resolutions: I) -> Remedy
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Remedy::Human {
            resolutions: resolutions.into_iter().map(Into::into).collect(),
        }
    }

    /// Tells whether a command repairs the finding without a human.
    pub fn is_command(&self) -> bool {
        matches!(self, Remedy::Command { .. })
    }
}

/// Which rule a finding comes from, one per row of SPEC.md §1.6 plus the structural checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    /// A file or a name that could not be read.
    Unreadable,
    /// A `node.toml` that does not parse.
    InvalidNodeToml,
    /// An `[estimates]` table still keyed by the sizes of schema version 2,
    /// `XS` to `XL` (ADR-0033).
    LegacyEstimates,
    /// An `INDEX.md` left in the tree, whose judgment belongs in the items (ADR-0017).
    LeftoverIndex,
    /// No front-matter, or no `ariane` key: the file predates the schema.
    NoHeader,
    /// A front-matter that is not valid YAML.
    MalformedHeader,
    /// A schema version older than the binary's.
    OutdatedSchema,
    /// A schema version newer than the binary's: the CLI is outdated.
    FutureSchema,
    /// A required key is absent.
    MissingKey,
    /// A key whose value has the wrong shape.
    WrongType,
    /// `node` disagrees with where the file sits.
    NodeMismatch,
    /// An `id` that does not match the id pattern.
    InvalidId,
    /// Two items of the same node share an `id`.
    DuplicateId,
    /// A `status` absent from the node's workflow.
    UnknownStatus,
    /// A `release` absent from the node's declared releases (ADR-0023).
    UnknownRelease,
    /// A key forbidden for this kind, such as `status` on a ressource.
    ForbiddenKey,
    /// An archived item whose status is not closed.
    OpenInArchives,
    /// Open work whose effective release is closed (ADR-0029).
    OpenInClosedRelease,
    /// A release `depends_on` names an unknown node, an unknown release or a
    /// parking one (ADR-0030).
    UnknownReleaseDependency,
    /// Releases whose `depends_on` loop back on themselves (ADR-0030).
    ReleaseDependencyCycle,
    /// `parent` or `depends_on` points to no existing item.
    DanglingReference,
    /// `parent` points to an epic from an item that is not a story.
    ParentKind,
    /// A value outside its fixed vocabulary or format.
    OutOfVocabulary,
    /// A custom key declared in no applicable `node.toml`.
    UndeclaredKey,
    /// A file name that does not begin with the item's `id`, a `-` and a slug.
    FileName,
    /// An item in the former `backlog/` directory instead of `tasks/`.
    LegacyDirectory,
    /// A `waiting_for` handle declared under no `[people]` of the node.
    UnknownPerson,
    /// A `personas` id declared under no `[personas]` of the node.
    UnknownPersona,
    /// A `roles` id of a story, or the `role` of a persona, declared under no
    /// `[roles]` of the node (ADR-0038).
    UnknownRole,
    /// A right of a role declared under no `[rights]` of the node (ADR-0038).
    UnknownRight,
    /// A persona without a `role` (ADR-0038).
    PersonaWithoutRole,
    /// A story naming a persona whose role is missing from its `roles`
    /// (ADR-0038).
    PersonaRoleNotNamed,
    /// An item, outside `archives/`, of a kind whose feature is off in its
    /// node (ADR-0035).
    FeatureOff,
    /// `personas` on an item of a node where `stories.personas` is off.
    PersonasOff,
    /// `roles` on an item of a node where `stories.roles` is off.
    RolesOff,
    /// A `[roles]` or `[rights]` table in a node where `stories.roles` is
    /// off: it is never read.
    UnreadRoles,
    /// A `[personas]` table in a node where `stories.personas` is off: it is
    /// never read.
    UnreadPersonas,
    /// A core key meant for other kinds, such as `personas` on a task.
    DiscouragedKey,
    /// `waiting_*` keys left on an item that no longer waits.
    StaleWaiting,
    /// `closed` on an item whose status is not in the `done` category.
    StaleClosed,
    /// A `[proxy]` table whose host is not a host name, whose port is 0, or
    /// whose host another node already declares.
    InvalidProxy,
    /// A `calendar.toml` that does not parse, or a value of it out of its
    /// format or range (ADR-0026).
    InvalidCalendar,
    /// Two blocks of the calendar that share time.
    CalendarOverlap,
    /// A `[node."<path>"]` table of the calendar that names no node.
    UnknownCalendarNode,
    /// A `[node."<path>"]` table of the calendar without blocks.
    UnusedCalendarNode,
    /// A `calendar.toml` in a content repository that is not the personal one.
    ForeignCalendar,
    /// A question's `answer`, `answered` or `outcome` out of step with
    /// whether it is `answered` (ADR-0031).
    QuestionAnswerState,
    /// A question's `options` entry malformed or repeated, or `recommended`
    /// or `answer` naming no option (ADR-0031).
    InvalidOption,
    /// A `repositories` entry of `node.toml` that is not `<owner>/<repo>`, or
    /// named twice (ADR-0041).
    InvalidRepository,
    /// A pointer found in none of its node's repositories, all cloned here
    /// (ADR-0041).
    BrokenPointer,
    /// A pointer found in several of its node's repositories (ADR-0041).
    AmbiguousPointer,
    /// A `[read_branches]` entry of `node.toml` whose key is not
    /// `<owner>/<repo>`, whose branch is not a branch name, or that names a
    /// repository the node does not have (ADR-0041, amended).
    InvalidReadBranch,
    /// A branch `[read_branches]` configures that the clone here has not
    /// fetched: the default branch is read instead (ADR-0041, amended).
    MissingReadBranch,
    /// `claimed_by` neither an agent nor a handle declared under an
    /// applicable `[people]` (ADR-0042 §1).
    InvalidClaimant,
    /// `claimed_by` on a task of the `backlog`, `todo`, `done` or `dropped`
    /// category (ADR-0042 §4).
    StaleClaim,
    /// `claimed_by` or `touches` on an item that is not a task, `excludes`
    /// on an item that is not a task, a story or an epic.
    MisplacedClaimKey,
    /// A `touches` entry that is not a zone of the node (ADR-0042 §1, §2).
    InvalidTouch,
    /// An `excludes` reference to what an item cannot exclude (ADR-0042 §2).
    InvalidExclude,
    /// Two held tasks concurrent by zone or by pair (ADR-0042 §2, §3).
    ConcurrentClaims,
    /// A claim whose commit is much older than the content repository's last
    /// commit (ADR-0042 §7).
    OldClaim,
    /// A `depends_on` naming dropped work that open work waits on
    /// (ADR-0042 §4 bis).
    DroppedDependency,
    /// Work whose `depends_on` loop back on itself (ADR-0042 §3).
    DependencyCycle,
    /// A `history` that is not a list of strings, a line that does not read
    /// as `<date> <status>[ <holder>][ ~]`, or a holder on an item that is
    /// not a task (ADR-0045 §2).
    InvalidHistory,
    /// `history` lines out of chronological order (ADR-0045 §6).
    HistoryOutOfOrder,
    /// The last `history` line naming another status than `status`, or
    /// another holder than `claimed_by` (ADR-0045 §6).
    HistoryMismatch,
    /// An item with a status and no `history`, which `ariane fix` recovers
    /// (ADR-0045 §8).
    MissingHistory,
}

/// One problem found by doctor, serialized as is by `--json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// The rule that produced it.
    pub check: Check,
    /// Error or warning.
    pub severity: Severity,
    /// Node concerned, when there is one.
    pub node: Option<NodePath>,
    /// File concerned, relative to the repository root, when there is one.
    pub path: Option<String>,
    /// What is wrong, in one sentence.
    pub message: String,
    /// How to repair it.
    pub remedy: Remedy,
}

impl Finding {
    /// Tells whether the finding only says the file must go through `ariane migrate`.
    pub fn needs_migrate(&self) -> bool {
        matches!(self.check, Check::NoHeader | Check::OutdatedSchema)
    }
}
