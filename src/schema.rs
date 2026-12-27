//! The core header schema, declared once as data (SPEC.md §1.3, ADR-0008).
//!
//! [`CORE_KEYS`](crate::schema::CORE_KEYS) describes each core key a single time: its value
//! type, whether it is required depending on the item kind, and its place in the
//! canonical key order. Everything else reads this table instead of keeping its
//! own list:
//!
//! - `ariane doctor` validates every item by iterating it;
//! - `ariane migrate` takes from it the order in which keys are written;
//! - `ariane schema --json` exports it, so that the interface never redeclares a
//!   vocabulary in TypeScript.
//!
//! [`RELEASE_KEYS`](crate::schema::RELEASE_KEYS) does the same for the `[[release]]` entries of a
//! `node.toml` (ADR-0023), which `ariane schema --json` publishes with how they
//! are inherited and how an item's effective release is resolved.
//! [`WORKFLOW_KEYS`](crate::schema::WORKFLOW_KEYS) describes the `[[workflow]]` entries,
//! published with their categories, their stages and how a workflow is inherited.
//! [`ESTIMATE_KEYS`](crate::schema::ESTIMATE_KEYS) describes the keys of the
//! `[estimates]` table (ADR-0025), published with their defaults and their
//! key-by-key inheritance. The keys of the personal `calendar.toml`
//! (ADR-0026) are declared in [`crate::calendar::CALENDAR_KEYS`] and published
//! here too.
//!
//! The fixed vocabularies (sizes, levels, reflexion statuses), the id prefixes by
//! kind and the small format checks shared by those commands live here too.

use serde::Serialize;
use serde_json::{Map, Value as Json, json};

use crate::calendar::{
    CALENDAR_KEYS, DEFAULT_FOCUS, FILE as CALENDAR_FILE, VERSION as CALENDAR_VERSION, WEEKDAYS,
};
use crate::estimate::{Pricing, TESTERS};
use crate::item::{Kind, SCHEMA_VERSION};
use crate::node::features::Feature;
use crate::node::{Audience, Category, Language, Stage};

/// Allowed values of `size`, smallest first: points of the Fibonacci
/// sequence, each priced in hours by the node's `[estimates]` (ADR-0033).
pub const SIZES: &[u64] = &[1, 2, 3, 5, 8, 13];
/// The sizes of schema version 2, `XS` to `XL`, each standing for the size at
/// the same place in [`SIZES`]: `XS` is `1`, `XL` is `8`.
pub const LEGACY_SIZES: &[&str] = &["XS", "S", "M", "L", "XL"];
/// Allowed values of `impact` and `priority`.
pub const LEVELS: &[&str] = &["low", "medium", "high"];
/// Why an item waits: for a `review` of its work, for the `validation` of its
/// result (by a product manager, a client), for an `answer` (a reply, a
/// decision, an information), or for some `other` reason.
pub const WAITING_REASONS: &[&str] = &["review", "validation", "answer", "other"];
/// Statuses of a reflexion: open, being tried (`trial`), or settled.
pub const REFLEXION_STATUSES: &[&str] = &["open", "trial", "settled"];
/// The only reflexion status that counts as closed, for archived reflexions.
pub const REFLEXION_CLOSED: &str = "settled";
/// Statuses of a question: `open`, `answered` or `dropped` (SPEC.md §1.3,
/// ADR-0031), a fixed vocabulary like a reflexion's, never the node's workflow.
pub const QUESTION_STATUSES: &[&str] = &["open", "answered", "dropped"];

/// How strongly an item must carry a key, in RFC 2119 terms (SPEC.md §1.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Requirement {
    /// The key is required.
    Must,
    /// The key is recommended; its absence is not an error.
    Should,
    /// The key is optional.
    May,
    /// The key is discouraged, such as `personas` on a task: doctor warns.
    ShouldNot,
    /// The key is forbidden, such as `status` on a ressource.
    MustNot,
}

/// The shape a core key's value must have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    /// A non-negative integer: the schema version.
    Version,
    /// An integer, negative ones included: the manual `rank`.
    Integer,
    /// A non-empty string.
    Text,
    /// The logical path of a node: a string, empty for the home node.
    Node,
    /// A string that YAML could read as a number, such as `"1.0"`; it must be quoted.
    Name,
    /// An item identifier such as `T038`.
    Id,
    /// A status id, checked against the node's workflow elsewhere.
    Status,
    /// A `YYYY-MM-DD` date.
    Date,
    /// One item reference: `T022` or `node/path#T022`.
    Reference,
    /// A list of item references.
    References,
    /// A list of strings.
    Texts,
    /// A list of `<connector>:<id>` links to external trackers.
    External,
    /// A list of `<owner>/<repo>:<branch>` git branches.
    Branches,
    /// A list of `https://` pull request URLs.
    PullRequests,
    /// A list of handles of the node's people (`[people.<handle>]`).
    People,
    /// A list of ids of the node's roles (`[roles."<id>"]`).
    Roles,
    /// Who holds a task: a handle of the node's people, or an agent's
    /// `agent:<session>` or `agent:<session>/<agent>` (ADR-0042). Only the
    /// shape (a string) is checked here; its format is `doctor`'s
    /// `invalid_claimant` rule.
    Claimant,
    /// A list of zones of the host repositories, each `<path>` or
    /// `<owner>/<repo>:<path>` (ADR-0042). Only the shape (a list of strings)
    /// is checked here; each entry is `doctor`'s `invalid_touch` rule.
    Touches,
    /// The dated changes of an item's status or holder, oldest first, each
    /// `<date> <status>[ <holder>][ ~]` (ADR-0045). Only the shape is checked
    /// with the other keys; each line is `doctor`'s `invalid_history` rule.
    History,
    /// A list of ids of the node's personas (`[personas."<id>"]`).
    Personas,
    /// One string out of a fixed vocabulary. `&'static` means the vocabulary is
    /// compiled into the binary and lives for the whole run.
    Enum(&'static [&'static str]),
    /// A size: an unquoted integer out of [`SIZES`].
    Size,
    /// A question's `options`: a list of mappings, each `{id, label, summary}`
    /// (SPEC.md §1.3, ADR-0031). Only the shape (a list) is checked here; each
    /// entry, the uniqueness of its `id` and `recommended`/`answer` naming one
    /// of them are checked by `doctor`'s dedicated question rules.
    Options,
}

impl ValueType {
    /// Name of the type in `ariane schema` output.
    pub fn id(self) -> &'static str {
        match self {
            ValueType::Version | ValueType::Integer => "integer",
            ValueType::Text => "text",
            ValueType::Node => "node",
            ValueType::Name => "name",
            ValueType::Id => "id",
            ValueType::Status => "status",
            ValueType::Date => "date",
            ValueType::Reference => "reference",
            ValueType::References => "list<reference>",
            ValueType::Texts => "list<string>",
            ValueType::External => "list<external>",
            ValueType::Branches => "list<branch>",
            ValueType::PullRequests => "list<url>",
            ValueType::People => "list<person>",
            ValueType::Roles => "list<role>",
            ValueType::Claimant => "claimant",
            ValueType::Touches => "list<touch>",
            ValueType::History => "list<transition>",
            ValueType::Personas => "list<persona>",
            ValueType::Enum(_) => "enum",
            ValueType::Size => "size",
            ValueType::Options => "list<option>",
        }
    }

    /// What a valid value looks like, for doctor's messages.
    pub fn expected(self) -> &'static str {
        match self {
            ValueType::Version => "a non-negative integer",
            ValueType::Integer => "an integer",
            ValueType::Node => "a string, empty for the home node",
            ValueType::Text | ValueType::Id | ValueType::Status => "a non-empty string",
            ValueType::Name => "a string (quote numbers such as \"1.0\")",
            ValueType::Date => "a YYYY-MM-DD date",
            ValueType::Reference => "a reference string",
            ValueType::References => "a list of reference strings",
            ValueType::Texts => "a list of strings",
            ValueType::External => "a list of `<connector>:<id>` strings",
            ValueType::Branches => "a list of `<owner>/<repo>:<branch>` strings",
            ValueType::PullRequests => "a list of `https://` URLs",
            ValueType::People => "a list of handles declared under `[people]`",
            ValueType::Roles => "a list of role ids declared under `[roles]`",
            ValueType::Claimant => {
                "a handle declared under `[people]`, or `agent:<session>` or `agent:<session>/<agent>`"
            }
            ValueType::Touches => "a list of `<path>` or `<owner>/<repo>:<path>` strings",
            ValueType::History => "a list of `<date> <status>[ <holder>][ ~]` strings",
            ValueType::Personas => "a list of persona ids declared under `[personas]`",
            ValueType::Enum(_) => "one of its vocabulary",
            ValueType::Size => "an unquoted integer out of 1, 2, 3, 5, 8, 13",
            ValueType::Options => "a list of `{id, label, summary}`",
        }
    }
}

/// One core key of the header.
#[derive(Debug, Clone, Copy)]
pub struct CoreKey {
    /// The key as written in the front-matter.
    pub name: &'static str,
    /// The shape its value must have.
    pub value: ValueType,
    /// Its requirement for any kind not listed in `by_kind`.
    pub requirement: Requirement,
    /// Requirements that differ for some kinds.
    pub by_kind: &'static [(Kind, Requirement)],
}

impl CoreKey {
    /// The requirement of this key for an item of `kind`: the `by_kind` override if there is one, the default otherwise.
    pub fn requirement_for(&self, kind: Kind) -> Requirement {
        self.by_kind
            .iter()
            .find(|(candidate, _)| *candidate == kind)
            .map_or(self.requirement, |(_, requirement)| *requirement)
    }
}

/// Builds a core key with the same requirement for every kind. `const fn` lets
/// it run at compile time, inside the [`CORE_KEYS`] constant.
const fn key(name: &'static str, value: ValueType, requirement: Requirement) -> CoreKey {
    CoreKey {
        name,
        value,
        requirement,
        by_kind: &[],
    }
}

/// Every core key, in the canonical order in which `migrate` writes them.
pub const CORE_KEYS: &[CoreKey] = &[
    key("ariane", ValueType::Version, Requirement::Must),
    key("node", ValueType::Node, Requirement::Must),
    key("id", ValueType::Id, Requirement::Must),
    key("title", ValueType::Text, Requirement::Must),
    CoreKey {
        name: "status",
        value: ValueType::Status,
        requirement: Requirement::May,
        by_kind: &[
            (Kind::Task, Requirement::Must),
            (Kind::Epic, Requirement::Must),
            (Kind::Story, Requirement::Must),
            (Kind::Question, Requirement::Must),
            (Kind::Reflexion, Requirement::Must),
            (Kind::Ressource, Requirement::MustNot),
        ],
    },
    key("type", ValueType::Text, Requirement::May),
    CoreKey {
        name: "roles",
        value: ValueType::Roles,
        requirement: Requirement::ShouldNot,
        by_kind: &[(Kind::Story, Requirement::May)],
    },
    CoreKey {
        name: "personas",
        value: ValueType::Personas,
        requirement: Requirement::ShouldNot,
        by_kind: &[(Kind::Story, Requirement::May)],
    },
    CoreKey {
        name: "parent",
        value: ValueType::Reference,
        requirement: Requirement::May,
        by_kind: &[(Kind::Epic, Requirement::MustNot)],
    },
    key("depends_on", ValueType::References, Requirement::May),
    CoreKey {
        name: "size",
        value: ValueType::Size,
        requirement: Requirement::May,
        by_kind: &[(Kind::Question, Requirement::ShouldNot)],
    },
    key("impact", ValueType::Enum(LEVELS), Requirement::May),
    key("priority", ValueType::Enum(LEVELS), Requirement::May),
    CoreKey {
        name: "rank",
        value: ValueType::Integer,
        requirement: Requirement::May,
        by_kind: &[(Kind::Ressource, Requirement::ShouldNot)],
    },
    key("created", ValueType::Date, Requirement::Should),
    CoreKey {
        name: "closed",
        value: ValueType::Date,
        requirement: Requirement::May,
        by_kind: &[
            (Kind::Question, Requirement::ShouldNot),
            (Kind::Reflexion, Requirement::ShouldNot),
            (Kind::Ressource, Requirement::MustNot),
        ],
    },
    CoreKey {
        name: "history",
        value: ValueType::History,
        requirement: Requirement::May,
        by_kind: &[(Kind::Ressource, Requirement::MustNot)],
    },
    CoreKey {
        name: "release",
        value: ValueType::Name,
        requirement: Requirement::May,
        by_kind: &[(Kind::Question, Requirement::ShouldNot)],
    },
    CoreKey {
        name: "target",
        value: ValueType::Date,
        requirement: Requirement::May,
        by_kind: &[(Kind::Question, Requirement::ShouldNot)],
    },
    key("refs", ValueType::Texts, Requirement::May),
    key("external", ValueType::External, Requirement::May),
    CoreKey {
        name: "branches",
        value: ValueType::Branches,
        requirement: Requirement::May,
        by_kind: &[(Kind::Question, Requirement::ShouldNot)],
    },
    CoreKey {
        name: "pull_requests",
        value: ValueType::PullRequests,
        requirement: Requirement::May,
        by_kind: &[(Kind::Question, Requirement::ShouldNot)],
    },
    CoreKey {
        name: "waiting_for",
        value: ValueType::People,
        requirement: Requirement::May,
        by_kind: &[(Kind::Question, Requirement::ShouldNot)],
    },
    CoreKey {
        name: "waiting_on",
        value: ValueType::Enum(WAITING_REASONS),
        requirement: Requirement::May,
        by_kind: &[(Kind::Question, Requirement::ShouldNot)],
    },
    CoreKey {
        name: "waiting_since",
        value: ValueType::Date,
        requirement: Requirement::May,
        by_kind: &[(Kind::Question, Requirement::ShouldNot)],
    },
    CoreKey {
        name: "claimed_by",
        value: ValueType::Claimant,
        requirement: Requirement::ShouldNot,
        by_kind: &[(Kind::Task, Requirement::May)],
    },
    CoreKey {
        name: "touches",
        value: ValueType::Touches,
        requirement: Requirement::ShouldNot,
        by_kind: &[(Kind::Task, Requirement::May)],
    },
    CoreKey {
        name: "excludes",
        value: ValueType::References,
        requirement: Requirement::ShouldNot,
        by_kind: &[
            (Kind::Task, Requirement::May),
            (Kind::Story, Requirement::May),
            (Kind::Epic, Requirement::May),
        ],
    },
    CoreKey {
        name: "asked_to",
        value: ValueType::People,
        requirement: Requirement::ShouldNot,
        by_kind: &[(Kind::Question, Requirement::Must)],
    },
    CoreKey {
        name: "asked_by",
        value: ValueType::Text,
        requirement: Requirement::ShouldNot,
        by_kind: &[(Kind::Question, Requirement::May)],
    },
    CoreKey {
        name: "options",
        value: ValueType::Options,
        requirement: Requirement::ShouldNot,
        by_kind: &[(Kind::Question, Requirement::May)],
    },
    CoreKey {
        name: "recommended",
        value: ValueType::Text,
        requirement: Requirement::ShouldNot,
        by_kind: &[(Kind::Question, Requirement::May)],
    },
    CoreKey {
        name: "answer",
        value: ValueType::Text,
        requirement: Requirement::ShouldNot,
        by_kind: &[(Kind::Question, Requirement::May)],
    },
    CoreKey {
        name: "answered",
        value: ValueType::Date,
        requirement: Requirement::ShouldNot,
        by_kind: &[(Kind::Question, Requirement::May)],
    },
    CoreKey {
        name: "outcome",
        value: ValueType::References,
        requirement: Requirement::ShouldNot,
        by_kind: &[(Kind::Question, Requirement::May)],
    },
];

/// One key of a `[[workflow]]` entry of `node.toml`.
#[derive(Debug, Clone, Copy)]
pub struct WorkflowKey {
    /// The key as written in the entry.
    pub name: &'static str,
    /// Its type in `ariane schema` output.
    pub value: &'static str,
    /// Whether an entry must carry it.
    pub requirement: Requirement,
    /// What it means.
    pub doc: &'static str,
}

/// Every key of a `[[workflow]]` entry, in the order they are written.
pub const WORKFLOW_KEYS: &[WorkflowKey] = &[
    WorkflowKey {
        name: "id",
        value: "string",
        requirement: Requirement::Must,
        doc: "The value items write in `status`, unique in the workflow, matching `^[a-z][a-z0-9-]*$`; stable.",
    },
    WorkflowKey {
        name: "label",
        value: "string",
        requirement: Requirement::Must,
        doc: "Free text shown to humans; changing it changes no item.",
    },
    WorkflowKey {
        name: "category",
        value: "enum",
        requirement: Requirement::Must,
        doc: "One of the seven fixed categories.",
    },
    WorkflowKey {
        name: "stage",
        value: "enum",
        requirement: Requirement::May,
        doc: "Where the work stands within its category, for the forecast: `testing`, on an `in_progress` status only, counts only the testing hours of its work.",
    },
];

/// The `[[workflow]]` declaration as JSON: its keys with their vocabulary, the
/// category each stage requires, that the order of the entries is the display
/// order and that the nearest workflow replaces the inherited one.
fn workflow_declaration() -> Json {
    let categories: Vec<&str> = Category::ALL.iter().map(|category| category.id()).collect();
    let stages: Vec<Json> = Stage::ALL
        .iter()
        .map(|stage| json!({"id": stage.id(), "category": stage.category().id()}))
        .collect();
    let keys: Vec<Json> = WORKFLOW_KEYS
        .iter()
        .map(|key| {
            let mut entry = json!({
                "name": key.name,
                "type": key.value,
                "requirement": key.requirement,
                "doc": key.doc,
            });
            match key.name {
                "category" => entry["values"] = json!(categories),
                "stage" => {
                    entry["values"] = json!(Stage::ALL.map(Stage::id));
                }
                _ => {}
            }
            entry
        })
        .collect();
    json!({
        "table": "[[workflow]]",
        "keys": keys,
        "stages": stages,
        "order": "declaration",
        "inheritance": "replace",
    })
}

/// One key of a `[[release]]` entry of `node.toml`.
#[derive(Debug, Clone, Copy)]
pub struct ReleaseKey {
    /// The key as written in the entry.
    pub name: &'static str,
    /// Its type in `ariane schema` output.
    pub value: &'static str,
    /// Whether an entry must carry it.
    pub requirement: Requirement,
    /// What it means.
    pub doc: &'static str,
}

/// Every key of a `[[release]]` entry, in the order they are written.
pub const RELEASE_KEYS: &[ReleaseKey] = &[
    ReleaseKey {
        name: "name",
        value: "string",
        requirement: Requirement::Must,
        doc: "The name items write in `release`, free and unique in the list: `1.8.0`, `0.3`, `mango`.",
    },
    ReleaseKey {
        name: "parking",
        value: "boolean",
        requirement: Requirement::May,
        doc: "`true` marks a release that is never scheduled and never closed, such as `plus-tard`; defaults to `false`.",
    },
    ReleaseKey {
        name: "target",
        value: "date",
        requirement: Requirement::May,
        doc: "The desired date, `YYYY-MM-DD`: it checks a forecast and never changes the order.",
    },
    ReleaseKey {
        name: "closed",
        value: "date",
        requirement: Requirement::May,
        doc: "The day `ariane release close` closed it, `YYYY-MM-DD`: its work is delivered and archived, and no item is planned in it any more. Never on a parking release.",
    },
    ReleaseKey {
        name: "depends_on",
        value: "list<string>",
        requirement: Requirement::May,
        doc: "The releases delivered before any of its work starts, each `<node>@<release>`, or `@<release>` for one of the same list: `hermes/courier@2.0.0`. The forecast places it after them.",
    },
];

/// The `[[release]]` declaration as JSON: its keys, that the order of the
/// entries is the delivery order, that the nearest list replaces the inherited
/// one, and the kinds whose `release` an item takes, nearest first.
fn release_declaration() -> Json {
    let keys: Vec<Json> = RELEASE_KEYS
        .iter()
        .map(|key| {
            json!({
                "name": key.name,
                "type": key.value,
                "requirement": key.requirement,
                "doc": key.doc,
            })
        })
        .collect();
    json!({
        "table": "[[release]]",
        "keys": keys,
        "order": "declaration",
        "inheritance": "replace",
        "precedence": [kind_id(Kind::Task), kind_id(Kind::Story), kind_id(Kind::Epic)],
    })
}

/// One key of the `[estimates]` table of `node.toml`.
#[derive(Debug, Clone, Copy)]
pub struct EstimateKey {
    /// The key as written in the table.
    pub name: &'static str,
    /// Its type in `ariane schema` output.
    pub value: &'static str,
    /// What it means.
    pub doc: &'static str,
}

/// Every key of the `[estimates]` table, in the order they are written; every
/// one is optional.
pub const ESTIMATE_KEYS: &[EstimateKey] = &[
    EstimateKey {
        name: "1",
        value: "number",
        doc: "Hours of focused work of a size `1`, above zero.",
    },
    EstimateKey {
        name: "2",
        value: "number",
        doc: "Hours of focused work of a size `2`, above zero.",
    },
    EstimateKey {
        name: "3",
        value: "number",
        doc: "Hours of focused work of a size `3`, above zero.",
    },
    EstimateKey {
        name: "5",
        value: "number",
        doc: "Hours of focused work of a size `5`, above zero.",
    },
    EstimateKey {
        name: "8",
        value: "number",
        doc: "Hours of focused work of a size `8`, above zero.",
    },
    EstimateKey {
        name: "13",
        value: "number",
        doc: "Hours of focused work of a size `13`, above zero.",
    },
    EstimateKey {
        name: "default",
        value: "enum",
        doc: "The size an item without `size` counts as, one of the six sizes written as text (`\"3\"`); its hours are an assumption.",
    },
    EstimateKey {
        name: "test_ratio",
        value: "number",
        doc: "Hours of testing added after each hour of work, zero or above; `0` removes testing.",
    },
    EstimateKey {
        name: "tester",
        value: "enum",
        doc: "Who tests: `owner` spends the owner's hours, `others` only delays the release.",
    },
];

/// The `[estimates]` declaration as JSON: its keys with their vocabulary and
/// the value that applies when no node declares them, inherited key by key.
fn estimates_declaration() -> Json {
    let defaults = serde_json::to_value(Pricing::default()).unwrap_or(Json::Null);
    let testers: Vec<&str> = TESTERS.iter().map(|tester| tester.id()).collect();
    let keys: Vec<Json> = ESTIMATE_KEYS
        .iter()
        .map(|key| {
            let mut entry = json!({
                "name": key.name,
                "type": key.value,
                "requirement": Requirement::May,
                "default": defaults[key.name],
                "doc": key.doc,
            });
            match key.name {
                "default" => entry["values"] = json!(SIZES),
                "tester" => entry["values"] = json!(testers),
                _ => {}
            }
            entry
        })
        .collect();
    json!({
        "table": "[estimates]",
        "keys": keys,
        "inheritance": "key",
        "unit": "hours",
    })
}

/// The `[changelog]` declaration as JSON: its two optional keys with their
/// vocabulary and default, inherited key by key.
fn changelog_declaration() -> Json {
    let languages: Vec<&str> = Language::ALL.iter().map(|language| language.id()).collect();
    let audiences: Vec<&str> = Audience::ALL.iter().map(|audience| audience.id()).collect();
    json!({
        "table": "[changelog]",
        "keys": [
            {
                "name": "language",
                "type": "enum",
                "requirement": Requirement::May,
                "values": languages,
                "default": Language::default().id(),
                "doc": "The language of the headings of a changelog entry: `en` writes Added, Fixed and Removed, `fr` Nouveautés, Corrections and Retraits.",
            },
            {
                "name": "audience",
                "type": "enum",
                "requirement": Requirement::May,
                "values": audiences,
                "default": null,
                "doc": "Who the written changelog is for; only the skill that writes it reads this key, the raw entry is the same for every reader.",
            },
        ],
        "inheritance": "key",
    })
}

/// Every item kind, in the order `ariane schema --json` lists them.
pub const KINDS: [Kind; 7] = [
    Kind::Task,
    Kind::Epic,
    Kind::Story,
    Kind::Question,
    Kind::Reflexion,
    Kind::Ressource,
    Kind::Unknown,
];

/// The core key named `name`, if it is one.
pub fn core_key(name: &str) -> Option<&'static CoreKey> {
    CORE_KEYS.iter().find(|key| key.name == name)
}

/// Tells whether `name` is a core key; any other key is a custom key.
pub fn is_core(name: &str) -> bool {
    core_key(name).is_some()
}

/// Letter that starts a new id for an item of `kind`: T task, E epic, S
/// story, Q question, R reflexion, D ressource (SPEC.md §1.4).
pub fn id_prefix(kind: Kind) -> char {
    match kind {
        Kind::Epic => 'E',
        Kind::Story => 'S',
        Kind::Question => 'Q',
        Kind::Reflexion => 'R',
        Kind::Ressource => 'D',
        Kind::Task | Kind::Unknown => 'T',
    }
}

/// Tells whether `id` matches `^[a-z][a-z0-9-]*$`, the pattern of a
/// question's `options` entry id (SPEC.md §1.3, ADR-0031).
pub fn is_option_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Tells whether `id` matches `^[A-Za-z][A-Za-z0-9-]*$` (SPEC.md §1.3).
pub fn is_valid_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// The size `value` stands for, read tolerantly: an integer out of [`SIZES`],
/// the same written as text, or a size of schema version 2 (`M` is `3`);
/// `None` for anything else.
pub fn read_size(value: &yaml_serde::Value) -> Option<u64> {
    match value {
        yaml_serde::Value::Number(number) => number.as_u64().filter(|size| SIZES.contains(size)),
        yaml_serde::Value::String(text) => size_of_text(text),
        _ => None,
    }
}

/// The size `text` stands for: a number out of [`SIZES`] such as `5`, or a
/// size of schema version 2 such as `M`.
pub fn size_of_text(text: &str) -> Option<u64> {
    let text = text.trim();
    text.parse::<u64>()
        .ok()
        .filter(|size| SIZES.contains(size))
        .or_else(|| legacy_size(text))
}

/// The size a size of schema version 2 stands for: `XS` is `1`, `XL` is `8`.
pub fn legacy_size(text: &str) -> Option<u64> {
    LEGACY_SIZES
        .iter()
        .position(|legacy| *legacy == text)
        .map(|index| SIZES[index])
}

/// Tells whether `text` is a `YYYY-MM-DD` date with a month from 1 to 12 and a
/// day from 1 to 31. It does not check that the day exists in that month.
pub fn is_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let digits = |range: std::ops::Range<usize>| text[range].parse::<u32>().ok();
    let (Some(_), Some(month), Some(day)) = (digits(0..4), digits(5..7), digits(8..10)) else {
        return false;
    };
    text[..4].bytes().all(|b| b.is_ascii_digit())
        && (1..=12).contains(&month)
        && (1..=31).contains(&day)
}

/// Tells whether `entry` names a branch as `<owner>/<repo>:<branch>`: a
/// repository with exactly one `/`, then a branch name without spaces.
pub fn is_branch(entry: &str) -> bool {
    entry.split_once(':').is_some_and(|(repository, branch)| {
        repository.split_once('/').is_some_and(|(owner, name)| {
            !owner.is_empty() && !name.is_empty() && !name.contains('/')
        }) && !branch.is_empty()
            && !entry.contains(char::is_whitespace)
    })
}

/// Tells whether `entry` is a pull request URL: `https://` and a host.
pub fn is_pull_request(entry: &str) -> bool {
    entry.strip_prefix("https://").is_some_and(|rest| {
        rest.contains('/') && !rest.starts_with('/') && !entry.contains(char::is_whitespace)
    })
}

/// Tells whether `entry` is a `<connector>:<id>` link, the connector written in lower case.
pub fn is_external(entry: &str) -> bool {
    entry.split_once(':').is_some_and(|(connector, id)| {
        !connector.is_empty()
            && !id.is_empty()
            && connector
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}

/// The schema as JSON, as printed by `ariane schema --json`: version, keys with
/// their type, requirement per kind and vocabulary, status categories,
/// reflexion statuses, id prefixes and the `node.toml` release declaration.
pub fn export() -> Json {
    let keys: Vec<Json> = CORE_KEYS
        .iter()
        .map(|key| {
            let by_kind: Map<String, Json> = KINDS
                .iter()
                .map(|kind| (kind_id(*kind), json!(key.requirement_for(*kind))))
                .collect();
            let mut entry = json!({
                "name": key.name,
                "type": key.value.id(),
                "requirement": by_kind,
            });
            match key.value {
                ValueType::Enum(values) => entry["values"] = json!(values),
                ValueType::Size => entry["values"] = json!(SIZES),
                _ => {}
            }
            entry
        })
        .collect();
    let categories: Vec<Json> = Category::ALL
        .iter()
        .map(|category| json!({"id": category.id(), "label": category.label()}))
        .collect();
    let prefixes: Map<String, Json> = KINDS
        .iter()
        .map(|kind| (kind_id(*kind), json!(id_prefix(*kind).to_string())))
        .collect();
    json!({
        "version": SCHEMA_VERSION,
        "keys": keys,
        "categories": categories,
        "reflexion_statuses": REFLEXION_STATUSES,
        "question_statuses": QUESTION_STATUSES,
        "id_prefixes": prefixes,
        "node_toml": {
            "workflow": workflow_declaration(),
            "release": release_declaration(),
            "estimates": estimates_declaration(),
            "changelog": changelog_declaration(),
            "features": features_declaration(),
            "rights": vocabulary_declaration(
                "[rights.\"<id>\"]",
                Feature::StoriesRoles,
                &[],
                "What a role may do; only roles name rights, never a story.",
            ),
            "roles": vocabulary_declaration(
                "[roles.\"<id>\"]",
                Feature::StoriesRoles,
                &[json!({
                    "name": "rights",
                    "type": "list<right>",
                    "requirement": Requirement::May,
                    "doc": "The ids of the rights the role holds, each declared under `[rights]`.",
                })],
                "An actor a story is written for, holding a set of rights; a story names its roles in `roles`.",
            ),
            "personas": vocabulary_declaration(
                "[personas.\"<id>\"]",
                Feature::StoriesPersonas,
                &[json!({
                    "name": "role",
                    "type": "role",
                    "requirement": Requirement::Must,
                    "doc": "The id of the role the persona holds, declared under `[roles]`.",
                })],
                "A typical user a story is written for, holding a role; a story names its personas in `personas`, and the role of each in `roles`.",
            ),
        },
        "calendar_toml": calendar_declaration(),
    })
}

/// The `[features]` declaration as JSON (ADR-0035): each feature, its
/// default, the kind of items it switches and the feature it belongs to.
fn features_declaration() -> Json {
    let keys: Vec<Json> = Feature::ALL
        .iter()
        .map(|feature| {
            let kind = KINDS
                .iter()
                .find(|kind| Feature::of_kind(**kind) == Some(*feature))
                .map(|kind| kind_id(*kind));
            json!({
                "name": feature.id(),
                "type": "boolean",
                "requirement": Requirement::May,
                "default": feature.default_value(),
                "kind": kind,
                "parent": feature.parent().map(Feature::id),
                "doc": feature.doc(),
            })
        })
        .collect();
    json!({
        "table": "[features]",
        "keys": keys,
        "always_on": [kind_id(Kind::Task)],
        "inheritance": "key",
    })
}

/// The declaration of a `[rights]`, `[roles]` or `[personas]` table as JSON
/// (ADR-0018, ADR-0038): the form of its ids, its keys (`name`,
/// `description`, then `extra`), the feature that has it read, and its
/// key-by-key inheritance.
fn vocabulary_declaration(table: &str, feature: Feature, extra: &[Json], doc: &str) -> Json {
    let mut keys = vec![
        json!({
            "name": "name",
            "type": "text",
            "requirement": Requirement::Must,
            "doc": "The readable label.",
        }),
        json!({
            "name": "description",
            "type": "markdown",
            "requirement": Requirement::May,
            "doc": "What it is, in Markdown, between `\"\"\"` when it spans several lines.",
        }),
    ];
    keys.extend(extra.iter().cloned());
    json!({
        "table": table,
        "id": "^[a-z][a-z0-9-]*(:[a-z][a-z0-9-]*)?$",
        "keys": keys,
        "feature": feature.id(),
        "inheritance": "key",
        "doc": doc,
    })
}

/// The `calendar.toml` declaration as JSON (ADR-0026): where the file lives,
/// its version, its keys, the days a block names, and how a node finds the
/// blocks it works on.
fn calendar_declaration() -> Json {
    let keys: Vec<Json> = CALENDAR_KEYS
        .iter()
        .map(|key| {
            let mut entry = json!({
                "name": key.name,
                "type": key.value,
                "requirement": key.requirement,
                "doc": key.doc,
            });
            if key.name.ends_with(".focus") {
                entry["default"] = json!(DEFAULT_FOCUS);
            }
            if key.name == "busy.every" {
                entry["default"] = json!(1);
            }
            entry
        })
        .collect();
    json!({
        "file": CALENDAR_FILE,
        "location": "personal_repository_root",
        "version": CALENDAR_VERSION,
        "keys": keys,
        "weekdays": WEEKDAYS,
        "resolution": "nearest_ancestor_with_blocks",
    })
}

/// The name of a kind as serialized in JSON, such as `ressource`.
fn kind_id(kind: Kind) -> String {
    match serde_json::to_value(kind) {
        Ok(Json::String(id)) => id,
        _ => format!("{kind:?}").to_lowercase(),
    }
}

/// Unit tests of the schema table and its export.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_core_key_is_declared_once_in_specification_order() {
        let names: Vec<_> = CORE_KEYS.iter().map(|key| key.name).collect();
        assert_eq!(
            names,
            [
                "ariane",
                "node",
                "id",
                "title",
                "status",
                "type",
                "roles",
                "personas",
                "parent",
                "depends_on",
                "size",
                "impact",
                "priority",
                "rank",
                "created",
                "closed",
                "history",
                "release",
                "target",
                "refs",
                "external",
                "branches",
                "pull_requests",
                "waiting_for",
                "waiting_on",
                "waiting_since",
                "claimed_by",
                "touches",
                "excludes",
                "asked_to",
                "asked_by",
                "options",
                "recommended",
                "answer",
                "answered",
                "outcome",
            ]
        );
    }

    #[test]
    fn status_is_required_for_work_items_and_forbidden_on_ressources() {
        let status = core_key("status").unwrap();
        assert_eq!(status.requirement_for(Kind::Task), Requirement::Must);
        assert_eq!(status.requirement_for(Kind::Reflexion), Requirement::Must);
        assert_eq!(status.requirement_for(Kind::Question), Requirement::Must);
        assert_eq!(
            status.requirement_for(Kind::Ressource),
            Requirement::MustNot
        );
        assert_eq!(status.requirement_for(Kind::Unknown), Requirement::May);
    }

    #[test]
    fn a_question_carries_its_own_keys_and_none_of_works() {
        let asked_to = core_key("asked_to").unwrap();
        assert_eq!(asked_to.requirement_for(Kind::Question), Requirement::Must);
        assert_eq!(asked_to.requirement_for(Kind::Task), Requirement::ShouldNot);
        for name in [
            "asked_by",
            "options",
            "recommended",
            "answer",
            "answered",
            "outcome",
        ] {
            let key = core_key(name).unwrap();
            assert_eq!(key.requirement_for(Kind::Question), Requirement::May);
            assert_eq!(key.requirement_for(Kind::Story), Requirement::ShouldNot);
        }
        for name in [
            "size",
            "release",
            "target",
            "closed",
            "roles",
            "personas",
            "waiting_for",
            "waiting_on",
            "waiting_since",
            "branches",
            "pull_requests",
            "claimed_by",
            "touches",
            "excludes",
        ] {
            let key = core_key(name).unwrap();
            assert_eq!(
                key.requirement_for(Kind::Question),
                Requirement::ShouldNot,
                "{name}"
            );
        }
        assert_eq!(id_prefix(Kind::Question), 'Q');
        assert_eq!(QUESTION_STATUSES, ["open", "answered", "dropped"]);
    }

    #[test]
    fn an_option_id_follows_its_own_lower_case_pattern() {
        assert!(is_option_id("uuid"));
        assert!(is_option_id("content-hash"));
        assert!(!is_option_id("UUID"));
        assert!(!is_option_id("1uuid"));
        assert!(!is_option_id(""));
    }

    #[test]
    fn roles_and_personas_are_meant_for_stories_only() {
        let roles = core_key("roles").unwrap();
        assert_eq!(roles.requirement_for(Kind::Story), Requirement::May);
        assert_eq!(roles.requirement_for(Kind::Epic), Requirement::ShouldNot);
        assert_eq!(roles.value.id(), "list<role>");
        let personas = core_key("personas").unwrap();
        assert_eq!(personas.requirement_for(Kind::Story), Requirement::May);
        assert_eq!(personas.requirement_for(Kind::Task), Requirement::ShouldNot);
        assert_eq!(personas.value.id(), "list<persona>");
    }

    #[test]
    fn claims_and_zones_are_meant_for_tasks_and_exclusions_for_work() {
        let claimed_by = core_key("claimed_by").unwrap();
        let touches = core_key("touches").unwrap();
        let excludes = core_key("excludes").unwrap();
        assert_eq!(claimed_by.value, ValueType::Claimant);
        assert_eq!(touches.value, ValueType::Touches);
        assert_eq!(excludes.value, ValueType::References);
        for key in [claimed_by, touches] {
            assert_eq!(key.requirement_for(Kind::Task), Requirement::May);
            for kind in [
                Kind::Story,
                Kind::Epic,
                Kind::Question,
                Kind::Reflexion,
                Kind::Ressource,
            ] {
                assert_eq!(
                    key.requirement_for(kind),
                    Requirement::ShouldNot,
                    "{}",
                    key.name
                );
            }
        }
        for kind in [Kind::Task, Kind::Story, Kind::Epic] {
            assert_eq!(excludes.requirement_for(kind), Requirement::May);
        }
        for kind in [Kind::Question, Kind::Reflexion, Kind::Ressource] {
            assert_eq!(excludes.requirement_for(kind), Requirement::ShouldNot);
        }
    }

    #[test]
    fn the_export_gives_the_claim_keys_their_types() {
        let exported = export();
        let key = |name: &str| {
            exported["keys"]
                .as_array()
                .unwrap()
                .iter()
                .find(|key| key["name"] == name)
                .unwrap()
                .clone()
        };
        assert_eq!(key("claimed_by")["type"], json!("claimant"));
        assert_eq!(key("touches")["type"], json!("list<touch>"));
        assert_eq!(key("excludes")["type"], json!("list<reference>"));
        assert_eq!(key("claimed_by")["requirement"]["task"], json!("may"));
        assert_eq!(key("touches")["requirement"]["story"], json!("should_not"));
        assert_eq!(key("excludes")["requirement"]["epic"], json!("may"));
        assert_eq!(
            key("excludes")["requirement"]["question"],
            json!("should_not")
        );
    }

    #[test]
    fn the_history_is_kept_by_every_kind_with_a_status_and_exported() {
        let history = core_key("history").unwrap();
        assert_eq!(history.value, ValueType::History);
        for kind in [
            Kind::Task,
            Kind::Story,
            Kind::Epic,
            Kind::Question,
            Kind::Reflexion,
        ] {
            assert_eq!(history.requirement_for(kind), Requirement::May);
        }
        assert_eq!(
            history.requirement_for(Kind::Ressource),
            Requirement::MustNot
        );
        let exported = export();
        let key = exported["keys"]
            .as_array()
            .unwrap()
            .iter()
            .find(|key| key["name"] == "history")
            .unwrap()
            .clone();
        assert_eq!(key["type"], json!("list<transition>"));
        assert_eq!(key["requirement"]["reflexion"], json!("may"));
        assert_eq!(key["requirement"]["ressource"], json!("must_not"));
    }

    #[test]
    fn size_and_impact_are_optional_on_every_work_kind() {
        for name in ["size", "impact"] {
            let key = core_key(name).unwrap();
            for kind in [Kind::Task, Kind::Story, Kind::Epic] {
                assert_eq!(key.requirement_for(kind), Requirement::May);
            }
        }
        assert_eq!(core_key("size").unwrap().value, ValueType::Size);
        assert!(matches!(
            core_key("impact").unwrap().value,
            ValueType::Enum(_)
        ));
    }

    #[test]
    fn a_size_is_read_as_an_integer_its_text_or_a_size_of_version_2() {
        use yaml_serde::Value;
        assert_eq!(SIZES, [1, 2, 3, 5, 8, 13]);
        assert_eq!(read_size(&Value::from(5_u64)), Some(5));
        assert_eq!(read_size(&Value::from(4_u64)), None);
        assert_eq!(read_size(&Value::from("13")), Some(13));
        let legacy: Vec<Option<u64>> = ["XS", "S", "M", "L", "XL", "XXL", "m"]
            .iter()
            .map(|text| read_size(&Value::from(*text)))
            .collect();
        assert_eq!(
            legacy,
            [Some(1), Some(2), Some(3), Some(5), Some(8), None, None]
        );
        assert_eq!(read_size(&Value::Null), None);
    }

    #[test]
    fn rank_is_an_optional_integer_discouraged_on_ressources() {
        let rank = core_key("rank").unwrap();
        assert_eq!(rank.requirement_for(Kind::Task), Requirement::May);
        assert_eq!(rank.requirement_for(Kind::Reflexion), Requirement::May);
        assert_eq!(
            rank.requirement_for(Kind::Ressource),
            Requirement::ShouldNot
        );
        assert_eq!(rank.value.id(), "integer");
    }

    #[test]
    fn ids_take_a_prefix_by_kind() {
        assert_eq!(id_prefix(Kind::Task), 'T');
        assert_eq!(id_prefix(Kind::Epic), 'E');
        assert_eq!(id_prefix(Kind::Story), 'S');
        assert_eq!(id_prefix(Kind::Question), 'Q');
        assert_eq!(id_prefix(Kind::Reflexion), 'R');
        assert_eq!(id_prefix(Kind::Ressource), 'D');
        assert_eq!(id_prefix(Kind::Unknown), 'T');
    }

    #[test]
    fn the_export_carries_keys_vocabularies_categories_and_prefixes() {
        let exported = export();
        assert_eq!(exported["version"], json!(SCHEMA_VERSION));
        assert_eq!(exported["keys"].as_array().unwrap().len(), CORE_KEYS.len());
        let size = exported["keys"]
            .as_array()
            .unwrap()
            .iter()
            .find(|key| key["name"] == "size")
            .unwrap();
        assert_eq!(size["values"], json!(SIZES));
        assert_eq!(size["requirement"]["task"], json!("may"));
        let status = exported["keys"]
            .as_array()
            .unwrap()
            .iter()
            .find(|key| key["name"] == "status")
            .unwrap();
        assert_eq!(status["requirement"]["ressource"], json!("must_not"));
        let personas = exported["keys"]
            .as_array()
            .unwrap()
            .iter()
            .find(|key| key["name"] == "personas")
            .unwrap();
        assert_eq!(personas["type"], json!("list<persona>"));
        assert_eq!(personas["requirement"]["story"], json!("may"));
        assert_eq!(personas["requirement"]["task"], json!("should_not"));
        assert_eq!(exported["categories"].as_array().unwrap().len(), 7);
        assert_eq!(
            exported["reflexion_statuses"],
            json!(["open", "trial", "settled"])
        );
        assert_eq!(exported["id_prefixes"]["ressource"], json!("D"));
        assert_eq!(exported["id_prefixes"]["question"], json!("Q"));
        assert_eq!(
            exported["question_statuses"],
            json!(["open", "answered", "dropped"])
        );
        let asked_to = exported["keys"]
            .as_array()
            .unwrap()
            .iter()
            .find(|key| key["name"] == "asked_to")
            .unwrap();
        assert_eq!(asked_to["requirement"]["question"], json!("must"));
        assert_eq!(asked_to["requirement"]["task"], json!("should_not"));
    }

    #[test]
    fn the_export_describes_the_workflow_declaration_and_its_stages() {
        let workflow = &export()["node_toml"]["workflow"];
        assert_eq!(workflow["table"], json!("[[workflow]]"));
        assert_eq!(workflow["inheritance"], json!("replace"));
        let keys = workflow["keys"].as_array().unwrap();
        let names: Vec<&str> = keys
            .iter()
            .map(|key| key["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["id", "label", "category", "stage"]);
        assert_eq!(keys[2]["values"].as_array().unwrap().len(), 7);
        assert_eq!(keys[3]["requirement"], json!("may"));
        assert_eq!(keys[3]["values"], json!(["testing"]));
        assert_eq!(
            workflow["stages"],
            json!([{"id": "testing", "category": "in_progress"}])
        );
    }

    #[test]
    fn the_export_describes_the_changelog_table_and_its_vocabularies() {
        let features = &export()["node_toml"]["features"];
        assert_eq!(features["table"], "[features]");
        assert_eq!(features["inheritance"], "key");
        assert_eq!(features["always_on"], json!(["task"]));
        let names: Vec<&str> = features["keys"]
            .as_array()
            .unwrap()
            .iter()
            .map(|key| key["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "epics",
                "stories",
                "stories.roles",
                "stories.personas",
                "questions",
                "reflexions",
                "ressources"
            ]
        );
        let roles = &features["keys"][2];
        assert_eq!(roles["default"], false);
        assert_eq!(roles["parent"], "stories");
        let personas = &features["keys"][3];
        assert_eq!(personas["default"], false);
        assert_eq!(personas["parent"], "stories.roles");
        assert_eq!(personas["kind"], Json::Null);
        let node_toml = &export()["node_toml"];
        assert_eq!(node_toml["roles"]["feature"], "stories.roles");
        assert_eq!(node_toml["roles"]["keys"][2]["name"], "rights");
        assert_eq!(node_toml["rights"]["table"], "[rights.\"<id>\"]");
        assert_eq!(node_toml["personas"]["keys"][2]["name"], "role");
        assert_eq!(node_toml["personas"]["keys"][2]["requirement"], "must");
        assert_eq!(features["keys"][0]["kind"], "epic");
        assert_eq!(features["keys"][0]["default"], true);
        let changelog = &export()["node_toml"]["changelog"];
        assert_eq!(changelog["table"], json!("[changelog]"));
        assert_eq!(changelog["inheritance"], json!("key"));
        assert_eq!(changelog["keys"][0]["name"], json!("language"));
        assert_eq!(changelog["keys"][0]["values"], json!(["en", "fr"]));
        assert_eq!(changelog["keys"][0]["default"], json!("en"));
        assert_eq!(changelog["keys"][1]["name"], json!("audience"));
        assert_eq!(
            changelog["keys"][1]["values"],
            json!(["po", "designer", "user"])
        );
    }

    #[test]
    fn the_export_describes_the_release_declaration_its_inheritance_and_parking() {
        let release = &export()["node_toml"]["release"];
        assert_eq!(release["table"], json!("[[release]]"));
        assert_eq!(release["inheritance"], json!("replace"));
        assert_eq!(release["order"], json!("declaration"));
        assert_eq!(release["precedence"], json!(["task", "story", "epic"]));
        let names: Vec<&str> = release["keys"]
            .as_array()
            .unwrap()
            .iter()
            .map(|key| key["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["name", "parking", "target", "closed", "depends_on"]);
        assert_eq!(release["keys"][0]["requirement"], json!("must"));
        assert_eq!(release["keys"][1]["type"], json!("boolean"));
        assert_eq!(release["keys"][3]["type"], json!("date"));
    }

    #[test]
    fn the_export_describes_the_estimates_table_its_defaults_and_inheritance() {
        let estimates = &export()["node_toml"]["estimates"];
        assert_eq!(estimates["table"], json!("[estimates]"));
        assert_eq!(estimates["inheritance"], json!("key"));
        let keys = estimates["keys"].as_array().unwrap();
        let names: Vec<&str> = keys
            .iter()
            .map(|key| key["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "1",
                "2",
                "3",
                "5",
                "8",
                "13",
                "default",
                "test_ratio",
                "tester"
            ]
        );
        let defaults: Vec<&Json> = keys.iter().map(|key| &key["default"]).collect();
        assert_eq!(
            defaults,
            [
                &json!(2.0),
                &json!(4.0),
                &json!(12.0),
                &json!(24.0),
                &json!(48.0),
                &json!(80.0),
                &json!(3),
                &json!(0.25),
                &json!("owner"),
            ]
        );
        assert_eq!(keys[6]["values"], json!(SIZES));
        assert_eq!(keys[8]["values"], json!(["owner", "others"]));
        assert!(keys.iter().all(|key| key["requirement"] == json!("may")));
    }

    #[test]
    fn the_export_describes_the_personal_calendar() {
        let calendar = &export()["calendar_toml"];
        assert_eq!(calendar["file"], json!("calendar.toml"));
        assert_eq!(calendar["version"], json!(1));
        assert_eq!(calendar["weekdays"][0], json!("mon"));
        let keys = calendar["keys"].as_array().unwrap();
        let names: Vec<&str> = keys
            .iter()
            .map(|key| key["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "version",
                "timezone",
                "days_off",
                "busy",
                "busy.days",
                "busy.from",
                "busy.to",
                "busy.label",
                "busy.every",
                "busy.since",
                "node.<path>.focus",
                "node.<path>.blocks",
                "node.<path>.blocks.days",
                "node.<path>.blocks.from",
                "node.<path>.blocks.to",
                "node.<path>.days_off",
            ]
        );
        assert_eq!(keys[1]["requirement"], json!("must"));
        assert_eq!(keys[8]["default"], json!(1));
        assert_eq!(keys[10]["default"], json!(1.0));
    }

    #[test]
    fn dates_and_external_links_follow_their_formats() {
        assert!(is_date("2030-01-31"));
        assert!(!is_date("2030-13-01"));
        assert!(!is_date("30-01-2030"));
        assert!(is_external("monday:1000000001"));
        assert!(!is_external("Monday:1"));
        assert!(!is_external("monday:"));
    }

    #[test]
    fn branches_name_their_repository_and_pull_requests_are_urls() {
        assert!(is_branch("slashome/ariane:feat/web-navigation-by-kind"));
        assert!(!is_branch("ariane:main"));
        assert!(!is_branch("a/b/c:main"));
        assert!(!is_branch("slashome/ariane:"));
        assert!(!is_branch("slashome/ariane:two words"));
        assert!(is_pull_request(
            "https://github.com/slashome/ariane/pull/19"
        ));
        assert!(!is_pull_request("http://github.com/x/pull/1"));
        assert!(!is_pull_request("#19"));
    }
}
