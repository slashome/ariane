//! The checks of `ariane doctor` (SPEC.md §1.6), all read-only.
//!
//! Four passes, each appending to one list of findings:
//!
//! 1. **structural**: unreadable files, invalid `node.toml`, leftover
//!    `INDEX.md` files (ADR-0017), `[proxy]` tables that cannot become a route,
//!    `[rights]`, `[roles]` or `[personas]` declared where their feature is
//!    off (ADR-0035), and the rights of roles and the role of personas
//!    checked against what the node declares (ADR-0038);
//! 2. **per item**: the directory first (an item still in the former
//!    `backlog/` is reported, and checked on), then the schema version (a file that needs `migrate` gets
//!    that single finding and nothing else), then every core key by iterating
//!    the declarative table [`CORE_KEYS`](crate::schema::CORE_KEYS), then the checks that depend on
//!    context: `node` against the file's location, `status` against the node's
//!    workflow, custom keys against the node's `node.toml`, the file name
//!    against `id`, the kind against the node's features;
//! 3. **across items**: ids duplicated within a node, and a `parent` that
//!    points to an epic from an item that is not a story; then, across
//!    releases, open work in a closed release and the `depends_on` of
//!    releases: unknown targets and cycles (ADR-0030);
//! 4. **the work calendar**: the personal `calendar.toml` (ADR-0026), or one
//!    found where it is never read;
//! 5. **pointers**, when the clones of this machine are given: each pointer of
//!    an item's body looked up on the default branch of its node's
//!    repositories (ADR-0041).

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use yaml_serde::{Mapping, Value};

use super::finding::{Check, Finding, Remedy, Severity};
use crate::estimate::sizes_list;
use crate::fix;
use crate::item::{Header, Kind, SCHEMA_VERSION};
use crate::node::features::{Feature, origin};
use crate::node::{Effective, FILE as NODE_FILE, FieldDecl, FieldType};
use crate::relations::Index;
use crate::schema::{
    self, CORE_KEYS, CoreKey, QUESTION_STATUSES, REFLEXION_CLOSED, REFLEXION_STATUSES, Requirement,
    SIZES, ValueType, is_branch, is_date, is_external, is_pull_request, is_valid_id, read_size,
};
use crate::tree::{Item, LEFTOVER_INDEX, NodePath, Tree, parse_reference};

/// The keys of claims, reported as `misplaced_claim_key` rather than
/// `discouraged_key` on an item that cannot carry them (ADR-0042 §7).
const CLAIM_KEYS: [&str; 3] = ["claimed_by", "touches", "excludes"];

/// Runs every check on the items of `scope` (the whole tree when `None`) and
/// returns the findings in report order.
///
/// References are resolved against every item of the tree, not only those in
/// scope: a task may depend on an item of another node.
pub fn findings(tree: &Tree, scope: Option<&NodePath>) -> Vec<Finding> {
    let mut found = Vec::new();
    structural(tree, scope, &mut found);
    let known = known_ids(tree);
    for item in tree.items_within(scope) {
        check_item(tree, item, &known, &mut found);
    }
    duplicates(tree, scope, &mut found);
    epic_parents(tree, scope, &mut found);
    closed_releases(tree, scope, &mut found);
    release_dependencies(tree, scope, &mut found);
    let ready = crate::ready::Resolver::new(tree);
    super::claims::claims(tree, scope, &ready, &mut found);
    super::dependencies::dependencies(tree, scope, &ready, &mut found);
    super::history::history(tree, scope, &mut found);
    calendar(
        tree,
        scope,
        &crate::calendar::personal_root(&tree.root),
        &mut found,
    );
    found
}

/// Reports the problems of the personal work calendar (SPEC.md §2.3), when
/// `tree` is the personal repository `personal`; in any other repository, a
/// `calendar.toml` is reported as never read. A missing calendar is fine.
///
/// A problem of a node's table is in the scope of that node, and an overlap
/// in the scope of both its nodes; the others only when the whole tree is
/// checked. Each problem is reported once.
pub(super) fn calendar(
    tree: &Tree,
    scope: Option<&NodePath>,
    personal: &Path,
    found: &mut Vec<Finding>,
) {
    let file = crate::calendar::path(&tree.root);
    let path = Some(crate::calendar::FILE.to_owned());
    if !crate::calendar::is_personal(&tree.root, personal) {
        if scope.is_none() && file.exists() {
            found.push(Finding {
                check: Check::ForeignCalendar,
                severity: Severity::Warning,
                node: None,
                path,
                message: format!(
                    "a calendar is personal: this one is never read, only the personal content repository's is ({})",
                    crate::calendar::path(personal).display()
                ),
                remedy: Remedy::human([
                    "move its blocks into the personal content repository's calendar.toml, with `ariane calendar edit`",
                    "delete it from this repository",
                ]),
            });
        }
        return;
    }
    let overview = match crate::calendar::overview(&tree.root, tree) {
        Ok(overview) => overview,
        Err(error) => {
            found.push(Finding {
                check: Check::Unreadable,
                severity: Severity::Error,
                node: None,
                path,
                message: format!("cannot be read: {error:#}"),
                remedy: Remedy::human(["fix the file's permissions or encoding"]),
            });
            return;
        }
    };
    for problem in overview.problems {
        if scope.is_some_and(|scope| !problem.concerns(scope)) {
            continue;
        }
        let (check, severity, remedy) = calendar_rule(problem.kind);
        found.push(Finding {
            check,
            severity,
            node: problem.node,
            path: path.clone(),
            message: problem.message,
            remedy,
        });
    }
}

/// The check, severity and remedy of a kind of calendar problem.
fn calendar_rule(kind: crate::calendar::ProblemKind) -> (Check, Severity, Remedy) {
    use crate::calendar::ProblemKind;
    match kind {
        ProblemKind::Invalid => (
            Check::InvalidCalendar,
            Severity::Error,
            Remedy::human([
                "fix the value with `ariane calendar edit`, as SPEC.md §2 describes it",
            ]),
        ),
        ProblemKind::Overlap => (
            Check::CalendarOverlap,
            Severity::Error,
            Remedy::human([
                "move or shorten one of the two blocks with `ariane calendar edit`",
                "remove one of them",
            ]),
        ),
        ProblemKind::UnknownNode => (
            Check::UnknownCalendarNode,
            Severity::Warning,
            Remedy::human([
                "write the node's new path in the `[node.\"<path>\"]` table, if it was renamed or moved",
                "remove the table, if the node is gone",
            ]),
        ),
        ProblemKind::Unused => (
            Check::UnusedCalendarNode,
            Severity::Warning,
            Remedy::human([
                "give the table its own blocks",
                "remove the table: the node works on its ancestor's blocks",
            ]),
        ),
    }
}

/// Reports what prevents reading the tree properly: unreadable paths, invalid `node.toml` files, `[estimates]` still keyed by the sizes of schema version 2, leftover `INDEX.md` files, invalid `[proxy]` tables.
fn structural(tree: &Tree, scope: Option<&NodePath>, found: &mut Vec<Finding>) {
    proxies(tree, scope, found);
    repositories(tree, scope, found);
    let scope_dir = scope.map(|scope| tree.node_dir(scope));
    let in_scope = |path: &Path| scope_dir.as_ref().is_none_or(|dir| path.starts_with(dir));
    for (path, reason) in &tree.unreadable {
        if in_scope(path) {
            found.push(Finding {
                check: Check::Unreadable,
                severity: Severity::Error,
                node: None,
                path: Some(relative(tree, path)),
                message: format!("cannot be read: {reason}"),
                remedy: Remedy::human([
                    "rename the path so that it is valid UTF-8",
                    "fix the file's permissions or encoding",
                ]),
            });
        }
    }
    for (path, reason) in &tree.configs.errors {
        if in_scope(path) {
            found.push(Finding {
                check: Check::InvalidNodeToml,
                severity: Severity::Error,
                node: None,
                path: Some(relative(tree, path)),
                message: format!("invalid {NODE_FILE}: {}", reason.trim()),
                remedy: Remedy::human([
                    format!("fix the {NODE_FILE} so that it matches SPEC.md §1.5"),
                    format!("delete the {NODE_FILE} to fall back on the inherited configuration"),
                ]),
            });
        }
    }
    for (node, file) in &tree.configs.files {
        let legacy = file.estimates.legacy_keys();
        if legacy.is_empty() || scope.is_some_and(|scope| !node.is_within(scope)) {
            continue;
        }
        found.push(Finding {
            check: Check::LegacyEstimates,
            severity: Severity::Error,
            node: Some(node.clone()),
            path: Some(relative(tree, &tree.node_dir(node).join(NODE_FILE))),
            message: format!(
                "[estimates] still uses the sizes of schema version 2: {}; they read as the sizes 1, 2, 3, 5, 8 until renamed",
                legacy.join(", ")
            ),
            remedy: Remedy::migrate(node),
        });
    }
    vocabularies(tree, scope, found);
    for (node, path) in &tree.leftover_indexes {
        if scope.is_some_and(|scope| !node.is_within(scope)) {
            continue;
        }
        found.push(Finding {
            check: Check::LeftoverIndex,
            severity: Severity::Warning,
            node: Some(node.clone()),
            path: Some(relative(tree, path)),
            message: format!(
                "a node no longer has an {LEFTOVER_INDEX}: its judgment belongs in the items (ADR-0017)"
            ),
            remedy: Remedy::human([
                format!(
                    "move the node's description (role, host repository, stack, sources of truth) into the `description` of its {NODE_FILE}, then delete {LEFTOVER_INDEX}"
                ),
                format!(
                    "move each piece of judgment (role, reasons for priorities, rules) into the item it concerns, then delete {LEFTOVER_INDEX}"
                ),
                format!(
                    "move the node's durable rules and conventions into a ressource (`D` id) of the node, then delete {LEFTOVER_INDEX}"
                ),
                format!("delete {LEFTOVER_INDEX} when the items already say all it says"),
            ]),
        });
    }
}

/// Reports, for each `node.toml` in scope, the `[rights]`, `[roles]` and
/// `[personas]` tables where their feature is off: they are never read
/// (ADR-0035); and, where they are read, a role holding a right the node does
/// not declare, and a persona without a role or holding one the node does
/// not declare (ADR-0038).
fn vocabularies(tree: &Tree, scope: Option<&NodePath>, found: &mut Vec<Finding>) {
    for (node, file) in &tree.configs.files {
        if scope.is_some_and(|scope| !node.is_within(scope)) {
            continue;
        }
        let path = Some(relative(tree, &tree.node_dir(node).join(NODE_FILE)));
        let effective = tree.configs.effective(node);
        let features = &effective.features;
        let mut finding = |check: Check, severity: Severity, message: String, remedy: Remedy| {
            found.push(Finding {
                check,
                severity,
                node: Some(node.clone()),
                path: path.clone(),
                message,
                remedy,
            });
        };
        let roles_on = features.is_on(Feature::StoriesRoles);
        if (!file.roles.is_empty() || !file.rights.is_empty()) && !roles_on {
            finding(
                Check::UnreadRoles,
                Severity::Warning,
                format!(
                    "[roles] or [rights] is declared, but {}: they are never read",
                    off_origin(node, features, Feature::StoriesRoles)
                ),
                Remedy::human([
                    format!(
                        "turn the roles on: {}",
                        switch_on(node, features, Feature::StoriesRoles)
                    ),
                    format!("remove the `[roles]` and `[rights]` tables of this {NODE_FILE}"),
                ]),
            );
        }
        if !file.personas.is_empty() && !features.is_on(Feature::StoriesPersonas) {
            finding(
                Check::UnreadPersonas,
                Severity::Warning,
                format!(
                    "[personas] is declared, but {}: it is never read",
                    off_origin(node, features, Feature::StoriesPersonas)
                ),
                Remedy::human([
                    format!(
                        "turn the personas on: {}",
                        switch_on(node, features, Feature::StoriesPersonas)
                    ),
                    format!("remove the `[personas]` tables of this {NODE_FILE}"),
                ]),
            );
        }
        if roles_on {
            for (id, role) in &file.roles {
                for right in role
                    .rights
                    .iter()
                    .filter(|right| !effective.rights.contains_key(*right))
                {
                    finding(
                        Check::UnknownRight,
                        Severity::Error,
                        format!("role `{id}` holds `{right}`, no right declared under `[rights]`"),
                        Remedy::human(declare_or_pick(
                            "rights",
                            right,
                            effective.rights.keys(),
                            format!("remove `{right}` from the `rights` of `[roles.\"{id}\"]`"),
                        )),
                    );
                }
            }
        }
        if !features.is_on(Feature::StoriesPersonas) {
            continue;
        }
        for (id, persona) in &file.personas {
            match persona.role.as_deref() {
                None => finding(
                    Check::PersonaWithoutRole,
                    Severity::Error,
                    format!("persona `{id}` holds no role: a persona holds the role it acts in"),
                    Remedy::human(persona_role_resolutions(id, effective.roles.keys())),
                ),
                Some(role) if !effective.roles.contains_key(role) => finding(
                    Check::UnknownRole,
                    Severity::Error,
                    format!("persona `{id}` holds `{role}`, no role declared under `[roles]`"),
                    Remedy::human(declare_or_pick(
                        "roles",
                        role,
                        effective.roles.keys(),
                        format!("set another `role` on `[personas.\"{id}\"]`"),
                    )),
                ),
                Some(_) => {}
            }
        }
    }
}

/// The resolutions of a persona without a role: declare a role and hold
/// it, or hold one the node already declares.
fn persona_role_resolutions<'a>(id: &str, known: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut resolutions = vec![format!(
        "declare the role the persona acts in, `[roles.\"<role>\"]` with its `name` (and its `rights`), in this {NODE_FILE} or an ancestor's, then set `role = \"<role>\"` on `[personas.\"{id}\"]`"
    )];
    let known: Vec<&str> = known.map(String::as_str).collect();
    if !known.is_empty() {
        resolutions.push(format!(
            "set `role` on `[personas.\"{id}\"]` to one of: {}",
            known.join(", ")
        ));
    }
    resolutions
}

/// The resolutions of an id named but not declared in the table `table`:
/// declare it, use one of the `known` ids, or `remove`.
fn declare_or_pick<'a>(
    table: &str,
    id: &str,
    known: impl Iterator<Item = &'a String>,
    remove: String,
) -> Vec<String> {
    let mut resolutions = vec![format!(
        "declare `[{table}.\"{id}\"]` with its `name` in the node's {NODE_FILE}"
    )];
    let known: Vec<&str> = known.map(String::as_str).collect();
    if !known.is_empty() {
        resolutions.push(format!("use one of: {}", known.join(", ")));
    }
    resolutions.push(remove);
    resolutions
}

/// The command that turns `feature` on at `node`, with the features it
/// belongs to that are off too: `ariane node set <node> --feature
/// stories.roles=on --feature stories.personas=on`.
fn switch_on(
    node: &NodePath,
    features: &crate::node::features::Features,
    feature: Feature,
) -> String {
    let shown = if node.is_home() { "." } else { node.as_str() };
    let mut chain = Vec::new();
    let mut current = Some(feature);
    while let Some(candidate) = current {
        if !features.value(candidate) {
            chain.push(candidate);
        }
        current = candidate.parent();
    }
    let switches: Vec<String> = chain
        .iter()
        .rev()
        .map(|feature| format!("--feature {}=on", feature.id()))
        .collect();
    format!("`ariane node set {shown} {}`", switches.join(" "))
}

/// Why `feature` is off on `node`: where its value, or that of the feature
/// it belongs to, comes from.
fn off_origin(
    node: &NodePath,
    features: &crate::node::features::Features,
    feature: Feature,
) -> String {
    let deciding = features.deciding_off(feature);
    format!(
        "`{}` is off ({})",
        deciding.id(),
        origin(node, features.source(deciding))
    )
}

/// Checks one item. A missing or unreadable header, a missing or non-integer
/// `ariane` key, or a schema version other than the binary's stops the checks
/// there: the rest of the header is not meant for this version of the rules.
fn check_item(
    tree: &Tree,
    item: &Item,
    known: &HashSet<(NodePath, String)>,
    found: &mut Vec<Finding>,
) {
    let mut report = Reporter { tree, item, found };
    if item.legacy {
        report.error(
            Check::LegacyDirectory,
            "the item sits in `backlog/`, which is no longer an item directory: a backlog item is a task whose status is in the `backlog` category",
            Remedy::fix(&item.node),
        );
    }
    let mapping = match &item.document.header {
        Header::Missing => {
            report.error(
                Check::NoHeader,
                "no front-matter",
                Remedy::migrate(&item.node),
            );
            return;
        }
        Header::Malformed(reason) => {
            report.error(
                Check::MalformedHeader,
                format!("the front-matter cannot be read: {reason}"),
                Remedy::human([
                    "fix the YAML of the front-matter by hand",
                    "remove the front-matter and run `ariane migrate`",
                ]),
            );
            return;
        }
        Header::Present(mapping) => mapping,
    };
    match mapping.get("ariane") {
        None => {
            report.error(
                Check::NoHeader,
                "the `ariane` key is absent",
                Remedy::migrate(&item.node),
            );
            return;
        }
        Some(value) => match value.as_u64() {
            None => {
                report.error(
                    Check::WrongType,
                    "`ariane` is not a non-negative integer",
                    Remedy::human([format!("set `ariane: {SCHEMA_VERSION}` if the header already follows the specification"), "remove the key and run `ariane migrate`".to_owned()]),
                );
                return;
            }
            Some(version) if version < SCHEMA_VERSION => {
                report.error(
                    Check::OutdatedSchema,
                    format!("schema version {version}, the CLI implements {SCHEMA_VERSION}"),
                    Remedy::migrate(&item.node),
                );
                return;
            }
            Some(version) if version > SCHEMA_VERSION => {
                report.error(
                    Check::FutureSchema,
                    format!("schema version {version} is newer than the {SCHEMA_VERSION} this CLI implements"),
                    Remedy::human(["upgrade the ariane CLI"]),
                );
                return;
            }
            Some(_) => {}
        },
    }
    let effective = tree.configs.effective(&item.node);
    report.feature(&effective);
    for key in CORE_KEYS
        .iter()
        .filter(|key| key.value != ValueType::Version)
    {
        report.core_key(key, mapping, known);
    }
    report.node(mapping);
    report.status(mapping, &effective);
    report.release(mapping, &effective);
    report.waiting(mapping, &effective);
    report.closed(mapping, &effective);
    report.roles(mapping, &effective);
    report.personas(mapping, &effective);
    report.question(mapping, &effective);
    report.custom(mapping, &effective);
    report.file_name(mapping);
}

/// Context shared by the checks of one item: the tree, the item, and the list
/// findings are appended to.
///
/// The fields are references with the lifetime `'a`, so a `Reporter` is a
/// short-lived view that borrows them; `&'a mut` gives it the exclusive right to
/// push to the list while it exists.
struct Reporter<'a> {
    tree: &'a Tree,
    item: &'a Item,
    found: &'a mut Vec<Finding>,
}

/// The per-item checks. `'_` lets the compiler infer the lifetime.
impl Reporter<'_> {
    /// Appends a finding about the current item, with its node and relative path.
    fn push(
        &mut self,
        check: Check,
        severity: Severity,
        message: impl Into<String>,
        remedy: Remedy,
    ) {
        self.found.push(Finding {
            check,
            severity,
            node: Some(self.item.node.clone()),
            path: Some(relative(self.tree, &self.item.file)),
            message: message.into(),
            remedy,
        });
    }

    /// Appends an error about the current item.
    fn error(&mut self, check: Check, message: impl Into<String>, remedy: Remedy) {
        self.push(check, Severity::Error, message, remedy);
    }

    /// Checks one core key: present when required, absent when forbidden for this kind, and of the right shape when present.
    fn core_key(&mut self, key: &CoreKey, mapping: &Mapping, known: &HashSet<(NodePath, String)>) {
        let requirement = key.requirement_for(self.item.kind);
        let Some(value) = mapping.get(key.name) else {
            if requirement == Requirement::Must {
                self.error(
                    Check::MissingKey,
                    format!("the required key `{}` is missing", key.name),
                    Remedy::human([format!("add `{}` to the front-matter", key.name)]),
                );
            }
            return;
        };
        if requirement == Requirement::MustNot {
            self.forbidden(key.name);
            return;
        }
        if requirement == Requirement::ShouldNot && CLAIM_KEYS.contains(&key.name) {
            self.misplaced_claim_key(key);
            return;
        }
        if requirement == Requirement::ShouldNot {
            self.discouraged(key);
        }
        self.value(key, value, known);
    }

    /// Warns about a key of claims on an item that cannot carry it: a claim
    /// and its zones belong to a task, a pair to a task, a story or an epic
    /// (ADR-0042 §1). Its value is not checked further.
    fn misplaced_claim_key(&mut self, key: &CoreKey) {
        let kind = kind_label(self.item);
        let name = key.name;
        let meant = if name == "excludes" {
            "a task, a story or an epic"
        } else {
            "a task"
        };
        self.push(
            Check::MisplacedClaimKey,
            Severity::Warning,
            format!("a {kind} carries `{name}`, which only {meant} carries"),
            Remedy::human([
                format!("remove `{name}` from the front-matter"),
                format!("move `{name}` to {meant} this {kind} stands for"),
            ]),
        );
    }

    /// Warns about a key meant for other kinds than this item's, such as
    /// `personas` on a task.
    fn discouraged(&mut self, key: &CoreKey) {
        let kind = kind_label(self.item);
        let meant: Vec<String> = schema::KINDS
            .iter()
            .filter(|candidate| {
                matches!(
                    key.requirement_for(**candidate),
                    Requirement::Must | Requirement::Should | Requirement::May
                )
            })
            .map(|candidate| kind_word(*candidate))
            .collect();
        let name = key.name;
        self.push(
            Check::DiscouragedKey,
            Severity::Warning,
            format!(
                "a {kind} carries `{name}`, which is meant for: {}",
                meant.join(", ")
            ),
            Remedy::human([
                format!("remove `{name}` from the front-matter"),
                format!(
                    "move the item to the directory of a kind meant for `{name}`: {}",
                    meant.join(", ")
                ),
            ]),
        );
    }

    /// Reports a key that this item's kind must not carry.
    fn forbidden(&mut self, name: &str) {
        let kind = kind_label(self.item);
        self.error(
            Check::ForbiddenKey,
            format!("a {kind} carries `{name}`, which its kind does not allow"),
            Remedy::human([
                format!("remove `{name}` from the front-matter"),
                format!("move the file to the directory of a kind that allows `{name}`"),
            ]),
        );
    }

    /// Checks the shape of a core key's value according to its [`ValueType`]:
    /// non-empty text, valid id, quoted name, list of strings, date, vocabulary,
    /// references that resolve, external links.
    fn value(&mut self, key: &CoreKey, value: &Value, known: &HashSet<(NodePath, String)>) {
        let name = key.name;
        match key.value {
            ValueType::Version => {}
            ValueType::Integer => {
                if value.as_i64().is_none() {
                    self.wrong_type(name, key.value.expected());
                }
            }
            ValueType::Node => {
                if !value.is_string() {
                    self.wrong_type(name, key.value.expected());
                }
            }
            ValueType::Text | ValueType::Status => {
                if non_empty(value).is_none() {
                    self.non_empty(name);
                }
            }
            ValueType::Id => match non_empty(value) {
                None => self.non_empty(name),
                Some(id) if !is_valid_id(id) => self.error(
                    Check::InvalidId,
                    format!("`id: {id}` does not match ^[A-Za-z][A-Za-z0-9-]*$"),
                    Remedy::human(["choose an id that starts with a letter and contains only letters, digits and `-`"]),
                ),
                Some(_) => {}
            },
            ValueType::Name | ValueType::Texts => {
                let ok = match key.value {
                    ValueType::Name => value.is_string(),
                    _ => string_list(value).is_some(),
                };
                if !ok {
                    self.wrong_type(name, key.value.expected());
                }
            }
            ValueType::Date => {
                if value.as_str().is_none_or(|text| !is_date(text)) {
                    self.out_of_vocabulary(
                        format!("`{name}: {}` is not a YYYY-MM-DD date", display(value)),
                        [format!("write `{name}` as YYYY-MM-DD"), format!("remove `{name}`")],
                    );
                }
            }
            ValueType::Size => {
                let exact = value.as_u64().is_some_and(|size| SIZES.contains(&size));
                match read_size(value) {
                    _ if exact => {}
                    Some(size) => self.out_of_vocabulary(
                        format!("`{name}: {}` is not written as a size: write the integer it stands for", display(value)),
                        [format!("write `{name}: {size}`")],
                    ),
                    None => self.out_of_vocabulary(
                        format!("`{name}: {}` is outside {}", display(value), sizes_list()),
                        [
                            format!("set `{name}` to one of: {}", sizes_list()),
                            format!("remove `{name}`"),
                        ],
                    ),
                }
            }
            ValueType::Enum(allowed) => {
                if value.as_str().is_none_or(|text| !allowed.contains(&text)) {
                    self.out_of_vocabulary(
                        format!("`{name}: {}` is outside {}", display(value), allowed.join(", ")),
                        [
                            format!("set `{name}` to one of: {}", allowed.join(", ")),
                            format!("remove `{name}`"),
                        ],
                    );
                }
            }
            ValueType::Reference => match value.as_str() {
                Some(raw) => self.reference(name, raw, known),
                None => self.wrong_type(name, key.value.expected()),
            },
            ValueType::References => match string_list(value) {
                Some(list) => {
                    for raw in list {
                        self.reference(name, raw, known);
                    }
                }
                None => self.wrong_type(name, key.value.expected()),
            },
            ValueType::History => {}
            ValueType::Claimant => {
                if non_empty(value).is_none() {
                    self.non_empty(name);
                }
            }
            ValueType::People | ValueType::Roles | ValueType::Personas | ValueType::Touches => {
                if string_list(value).is_none() {
                    self.wrong_type(name, key.value.expected());
                }
            }
            ValueType::Branches | ValueType::PullRequests => match string_list(value) {
                None => self.wrong_type(name, key.value.expected()),
                Some(list) => {
                    let (valid, form): (fn(&str) -> bool, &str) = match key.value {
                        ValueType::Branches => (is_branch, "`<owner>/<repo>:<branch>`, e.g. `slashome/ariane:develop`"),
                        _ => (is_pull_request, "an `https://` URL, e.g. `https://github.com/slashome/ariane/pull/19`"),
                    };
                    for entry in list.into_iter().filter(|entry| !valid(entry)) {
                        self.error(
                            Check::WrongType,
                            format!("`{name}` entry `{entry}` is not {form}"),
                            Remedy::human([format!("write it as {form}"), format!("remove it from `{name}`")]),
                        );
                    }
                }
            },
            ValueType::External => match string_list(value) {
                None => self.wrong_type(name, key.value.expected()),
                Some(list) => {
                    for entry in list.into_iter().filter(|entry| !is_external(entry)) {
                        self.error(
                            Check::WrongType,
                            format!("`{name}` entry `{entry}` is not of the form `<connector>:<id>`"),
                            Remedy::human(["write it as `<connector>:<id>`, e.g. `monday:7300001101`"]),
                        );
                    }
                }
            },
            ValueType::Options => {
                if value.as_sequence().is_none() {
                    self.wrong_type(name, key.value.expected());
                }
            }
        }
    }

    /// Reports a key that must be a non-empty string.
    fn non_empty(&mut self, name: &str) {
        self.error(
            Check::WrongType,
            format!("`{name}` must be a non-empty string"),
            Remedy::human([format!("write `{name}` as a non-empty string")]),
        );
    }

    /// Reports a value outside its vocabulary or format. `const N: usize` is a
    /// compile-time array length: callers pass exactly as many resolutions as they
    /// wrote, without allocating a `Vec`.
    fn out_of_vocabulary<const N: usize>(&mut self, message: String, resolutions: [String; N]) {
        self.error(Check::OutOfVocabulary, message, Remedy::human(resolutions));
    }

    /// Reports a file whose name does not begin with the item's `id`, a `-` and
    /// a slug (SPEC.md §1.4). Only a valid `id` is compared: a missing or
    /// malformed one is already reported. `ariane fix` repairs it, links
    /// included, unless no slug is left to keep: then a human chooses one.
    fn file_name(&mut self, mapping: &Mapping) {
        let Some(id) = mapping.get("id").and_then(Value::as_str) else {
            return;
        };
        if !is_valid_id(id) {
            return;
        }
        let Some(stem) = self
            .item
            .file
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
        else {
            return;
        };
        if fix::conforms(id, &stem) {
            return;
        }
        let message = format!("the file name does not begin with `{id}-` followed by a slug");
        let remedy = match fix::target_stem(id, &stem) {
            Some(_) => Remedy::fix(&self.item.node),
            None => Remedy::human([format!(
                "rename the file `{id}-<slug>.md`, the slug summing up its title, with `git mv`, and update the links to it"
            )]),
        };
        self.error(Check::FileName, message, remedy);
    }

    /// Reports a `node` key that disagrees with where the file sits.
    fn node(&mut self, mapping: &Mapping) {
        let Some(declared) = mapping.get("node").and_then(Value::as_str) else {
            return;
        };
        let actual = self.item.node.as_str();
        if declared != actual {
            self.error(
                Check::NodeMismatch,
                format!(
                    "`node: {declared}` but the file lives in `{}`",
                    self.item.node
                ),
                Remedy::human([
                    format!("set `node: {actual}`"),
                    format!("move the file under tree/{declared}"),
                ]),
            );
        }
    }

    /// Checks `status`: a reflexion takes one of the reflexion statuses, any other
    /// kind a status of the node's effective workflow; in both cases an archived
    /// item must be closed. Ressources are skipped, their status being forbidden.
    fn status(&mut self, mapping: &Mapping, effective: &Effective) {
        let status_key = schema::core_key("status");
        if status_key.is_some_and(|key| key.requirement_for(self.item.kind) == Requirement::MustNot)
        {
            return;
        }
        let Some(status) = mapping.get("status").and_then(Value::as_str) else {
            return;
        };
        if self.item.kind == crate::item::Kind::Reflexion {
            if !REFLEXION_STATUSES.contains(&status) {
                self.error(
                    Check::UnknownStatus,
                    format!("`status: {status}` is not a reflexion status"),
                    Remedy::human(
                        REFLEXION_STATUSES
                            .iter()
                            .map(|allowed| format!("set `status: {allowed}`")),
                    ),
                );
            } else if self.item.archived && status != REFLEXION_CLOSED {
                self.open_in_archives(status);
            }
            return;
        }
        if self.item.kind == Kind::Question {
            if !QUESTION_STATUSES.contains(&status) {
                self.error(
                    Check::UnknownStatus,
                    format!("`status: {status}` is not a question status"),
                    Remedy::human(
                        QUESTION_STATUSES
                            .iter()
                            .map(|allowed| format!("set `status: {allowed}`")),
                    ),
                );
            } else if self.item.archived && status == "open" {
                self.open_in_archives(status);
            }
            return;
        }
        match effective.status(status) {
            None => {
                let ids: Vec<&str> = effective
                    .workflow
                    .iter()
                    .map(|status| status.id.as_str())
                    .collect();
                let origin = effective.workflow_from.as_ref().map_or_else(
                    || "the node's node.toml".to_owned(),
                    |node| format!("tree/{}/{NODE_FILE}", node.as_str()),
                );
                self.error(
                    Check::UnknownStatus,
                    format!(
                        "`status: {status}` is not in the workflow ({})",
                        ids.join(", ")
                    ),
                    Remedy::human([
                        format!("set `status` to one of: {}", ids.join(", ")),
                        format!("add `{status}` to the workflow in {origin}"),
                    ]),
                );
            }
            Some(found) if self.item.archived && !found.category.is_closed() => {
                self.open_in_archives(status);
            }
            Some(_) => {}
        }
    }

    /// Checks `release` against the node's declared releases, on every kind
    /// (ADR-0023). A node with no `[[release]]` list above it keeps free values;
    /// a value that is not a string is reported by its type.
    fn release(&mut self, mapping: &Mapping, effective: &Effective) {
        let (Some(releases), Some(from)) = (&effective.releases, &effective.releases_from) else {
            return;
        };
        let Some(name) = mapping.get("release").and_then(Value::as_str) else {
            return;
        };
        if effective.release(name).is_some() {
            return;
        }
        let names: Vec<&str> = releases
            .iter()
            .map(|release| release.name.as_str())
            .collect();
        let origin = format!("tree/{}/{NODE_FILE}", from.as_str());
        let mut resolutions = Vec::new();
        if !names.is_empty() {
            resolutions.push(format!("set `release` to one of: {}", names.join(", ")));
        }
        resolutions.push(format!(
            "declare `[[release]]` with `name = \"{name}\"` in {origin}, at its place in the delivery order"
        ));
        resolutions.push(match self.item.kind {
            Kind::Task | Kind::Story => {
                "remove `release`, so that the item takes its story's or its epic's".to_owned()
            }
            _ => "remove `release`".to_owned(),
        });
        let declared = if names.is_empty() {
            "none".to_owned()
        } else {
            names.join(", ")
        };
        self.error(
            Check::UnknownRelease,
            format!("`release: {name}` is not a release declared in {origin} ({declared})"),
            Remedy::human(resolutions),
        );
    }

    /// Checks the keys of waiting (SPEC.md §1.3): an item whose status is in
    /// the `waiting` category names who it waits for, each a handle of the
    /// node's `[people]`; an item that no longer waits carries none of them.
    fn waiting(&mut self, mapping: &Mapping, effective: &Effective) {
        const KEYS: [&str; 3] = ["waiting_for", "waiting_on", "waiting_since"];
        if matches!(self.item.kind, Kind::Reflexion | Kind::Question) {
            return;
        }
        let category = mapping
            .get("status")
            .and_then(Value::as_str)
            .and_then(|status| effective.status(status))
            .map(|status| status.category);
        let handles = mapping
            .get("waiting_for")
            .and_then(string_list)
            .unwrap_or_default();
        if category == Some(crate::node::Category::Waiting) {
            if handles.is_empty() {
                self.error(
                    Check::MissingKey,
                    "the item waits but `waiting_for` does not say for whom",
                    Remedy::human([
                        "list the handles of the people it waits for in `waiting_for`",
                        "give it a status outside the waiting category",
                    ]),
                );
            }
            for handle in handles
                .iter()
                .filter(|handle| !effective.people.contains_key(**handle))
            {
                let known: Vec<&str> = effective.people.keys().map(String::as_str).collect();
                let mut resolutions = vec![format!(
                    "declare `[people.{handle}]` with its `name` in the node's {NODE_FILE}"
                )];
                if !known.is_empty() {
                    resolutions.push(format!("use one of: {}", known.join(", ")));
                }
                self.error(
                    Check::UnknownPerson,
                    format!("`waiting_for: {handle}` is no one declared under `[people]`"),
                    Remedy::human(resolutions),
                );
            }
            return;
        }
        let left: Vec<&str> = KEYS
            .into_iter()
            .filter(|key| mapping.contains_key(*key))
            .collect();
        if !left.is_empty() && category.is_some() {
            self.push(
                Check::StaleWaiting,
                Severity::Warning,
                format!(
                    "the item no longer waits but still carries {}",
                    left.join(", ")
                ),
                Remedy::human([
                    format!("remove {}", left.join(", ")),
                    "give it back a status of the waiting category".to_owned(),
                ]),
            );
        }
    }

    /// Checks `closed` (ADR-0027): only an item whose status is in the `done`
    /// category carries a closing date. An unknown status is reported by
    /// [`Self::status`], and `closed` on a reflexion or a ressource by its
    /// requirement.
    fn closed(&mut self, mapping: &Mapping, effective: &Effective) {
        if !crate::closed::applies_to(self.item.kind) || !mapping.contains_key(crate::closed::KEY) {
            return;
        }
        let Some(status) = mapping.get("status").and_then(Value::as_str) else {
            return;
        };
        let Some(found) = effective.status(status) else {
            return;
        };
        if found.category == crate::node::Category::Done {
            return;
        }
        let done: Vec<&str> = effective
            .workflow
            .iter()
            .filter(|status| status.category == crate::node::Category::Done)
            .map(|status| status.id.as_str())
            .collect();
        let mut resolutions = vec![format!(
            "remove `{}`: the item was reopened and is no longer done",
            crate::closed::KEY
        )];
        if !done.is_empty() {
            resolutions.push(format!(
                "set `status` to a status of the done category: {}",
                done.join(", ")
            ));
        }
        self.push(
            Check::StaleClosed,
            Severity::Warning,
            format!(
                "`{}` on an item whose status `{status}` is not in the done category",
                crate::closed::KEY
            ),
            Remedy::human(resolutions),
        );
    }

    /// Warns about an item, outside `archives/`, of a kind whose feature is
    /// off in its node (ADR-0035).
    fn feature(&mut self, effective: &Effective) {
        let Some(feature) = Feature::of_kind(self.item.kind) else {
            return;
        };
        if self.item.archived || effective.features.is_on(feature) {
            return;
        }
        let node = self.item.node.clone();
        let shown = if node.is_home() { "." } else { node.as_str() };
        let kind = kind_label(self.item);
        self.push(
            Check::FeatureOff,
            Severity::Warning,
            format!(
                "a {kind} in a node where {}: the interface does not show it",
                off_origin(&node, &effective.features, feature)
            ),
            Remedy::human([
                format!(
                    "turn the feature on: `ariane node set {shown} --feature {}=on`",
                    feature.id()
                ),
                "move the item to a node where the feature is on".to_owned(),
                "archive the item once it is closed".to_owned(),
            ]),
        );
    }

    /// Warns that `key`, a list naming ids of `feature`'s table, is not read
    /// on an item of a node where `feature` is off.
    fn feature_off(&mut self, check: Check, key: &str, effective: &Effective, feature: Feature) {
        let node = self.item.node.clone();
        self.push(
            check,
            Severity::Warning,
            format!(
                "`{key}` is not read in a node where {}",
                off_origin(&node, &effective.features, feature)
            ),
            Remedy::human([
                format!(
                    "turn the {key} on: {}",
                    switch_on(&node, &effective.features, feature)
                ),
                format!("remove `{key}` from the header"),
            ]),
        );
    }

    /// Checks that every id of `roles` is declared under `[roles]` of an
    /// applicable `node.toml` (SPEC.md §1.5, ADR-0038); where `stories.roles`
    /// is off, warns instead that the key is not read.
    fn roles(&mut self, mapping: &Mapping, effective: &Effective) {
        let ids = mapping
            .get("roles")
            .and_then(string_list)
            .unwrap_or_default();
        if ids.is_empty() {
            return;
        }
        if !effective.features.is_on(Feature::StoriesRoles) {
            self.feature_off(Check::RolesOff, "roles", effective, Feature::StoriesRoles);
            return;
        }
        for id in ids
            .into_iter()
            .filter(|id| !effective.roles.contains_key(*id))
        {
            self.error(
                Check::UnknownRole,
                format!("`roles: {id}` is no role declared under `[roles]`"),
                Remedy::human(declare_or_pick(
                    "roles",
                    id,
                    effective.roles.keys(),
                    format!("remove `{id}` from `roles`"),
                )),
            );
        }
    }

    /// Checks that every id of `personas` is declared under `[personas]` of an
    /// applicable `node.toml` (SPEC.md §1.5), and, on a story, that the role
    /// of each is among its `roles` (ADR-0038); where `stories.personas` is off,
    /// warns instead that the key is not read.
    fn personas(&mut self, mapping: &Mapping, effective: &Effective) {
        let ids = mapping
            .get("personas")
            .and_then(string_list)
            .unwrap_or_default();
        if ids.is_empty() {
            return;
        }
        if !effective.features.is_on(Feature::StoriesPersonas) {
            self.feature_off(
                Check::PersonasOff,
                "personas",
                effective,
                Feature::StoriesPersonas,
            );
            return;
        }
        let roles = mapping
            .get("roles")
            .and_then(string_list)
            .unwrap_or_default();
        for id in ids {
            let Some(persona) = effective.personas.get(id) else {
                self.error(
                    Check::UnknownPersona,
                    format!("`personas: {id}` is no persona declared under `[personas]`"),
                    Remedy::human(declare_or_pick(
                        "personas",
                        id,
                        effective.personas.keys(),
                        format!("remove `{id}` from `personas`"),
                    )),
                );
                continue;
            };
            let Some(role) = persona
                .role
                .as_deref()
                .filter(|_| self.item.kind == Kind::Story)
            else {
                continue;
            };
            if roles.contains(&role) {
                continue;
            }
            self.error(
                Check::PersonaRoleNotNamed,
                format!(
                    "persona `{id}` holds the role `{role}`, missing from `roles`: a story names the role of each of its personas"
                ),
                Remedy::human([
                    format!("add `{role}` to `roles`"),
                    format!("remove `{id}` from `personas`"),
                ]),
            );
        }
    }

    /// Checks the keys unique to a question (SPEC.md §1.3 "Questions",
    /// ADR-0031): its answer matches its status, its `options` are well
    /// formed and `recommended`/`answer` name one of them, and `asked_to`/
    /// `asked_by` name people declared under `[people]` (`agent` excepted for
    /// `asked_by`). A no-op for every other kind.
    fn question(&mut self, mapping: &Mapping, effective: &Effective) {
        if self.item.kind != Kind::Question {
            return;
        }
        let answered = mapping.get("status").and_then(Value::as_str) == Some("answered");
        let missing: Vec<&str> = ["answer", "answered"]
            .into_iter()
            .filter(|key| !mapping.contains_key(*key))
            .collect();
        if answered && !missing.is_empty() {
            self.error(
                Check::QuestionAnswerState,
                format!("an answered question is missing {}", missing.join(" and ")),
                Remedy::human([
                    format!("add {}", missing.join(" and ")),
                    "set `status` back to `open` if it was not actually answered".to_owned(),
                ]),
            );
        } else if !answered {
            let present: Vec<&str> = ["answer", "answered", "outcome"]
                .into_iter()
                .filter(|key| mapping.contains_key(*key))
                .collect();
            if !present.is_empty() {
                self.error(
                    Check::QuestionAnswerState,
                    format!(
                        "a question that is not answered carries {}",
                        present.join(", ")
                    ),
                    Remedy::human([
                        format!("remove {}", present.join(", ")),
                        "set `status: answered` if it was".to_owned(),
                    ]),
                );
            }
        }
        let ids = self.options(mapping.get("options").and_then(Value::as_sequence));
        if let Some(recommended) = mapping.get("recommended").and_then(Value::as_str) {
            self.names_an_option("recommended", recommended, &ids);
        }
        if let Some(answer) = mapping.get("answer").and_then(Value::as_str)
            && !ids.is_empty()
        {
            self.names_an_option("answer", answer, &ids);
        }
        let handles = mapping
            .get("asked_to")
            .and_then(string_list)
            .unwrap_or_default();
        for handle in handles {
            self.known_handle("asked_to", handle, effective);
        }
        if let Some(by) = mapping.get("asked_by").and_then(Value::as_str)
            && by != "agent"
        {
            self.known_handle("asked_by", by, effective);
        }
    }

    /// Checks the entries of a question's `options`: each a mapping with
    /// `id` (matching `^[a-z][a-z0-9-]*$`, unique in the list) and a
    /// non-empty `label`, no other key; returns the valid ids found, so that
    /// `recommended` and `answer` can be checked against them even when some
    /// entries are malformed.
    fn options(&mut self, options: Option<&yaml_serde::Sequence>) -> Vec<String> {
        let Some(options) = options else {
            return Vec::new();
        };
        let mut seen = HashSet::new();
        let mut ids = Vec::new();
        for entry in options {
            let Some(entry) = entry.as_mapping() else {
                self.error(
                    Check::InvalidOption,
                    "an `options` entry must be a mapping with `id` and `label`",
                    Remedy::human(["write it as `{id: …, label: …}`"]),
                );
                continue;
            };
            let extra: Vec<&str> = entry
                .iter()
                .filter_map(|(key, _)| key.as_str())
                .filter(|key| !["id", "label", "summary"].contains(key))
                .collect();
            for key in extra {
                self.error(
                    Check::InvalidOption,
                    format!("an `options` entry carries `{key}`, which is not `id`, `label` or `summary`"),
                    Remedy::human([format!("remove `{key}` from the entry")]),
                );
            }
            match entry.get("id").and_then(Value::as_str) {
                None => self.error(
                    Check::InvalidOption,
                    "an `options` entry is missing `id`",
                    Remedy::human(["add `id` to the entry"]),
                ),
                Some(id) if !schema::is_option_id(id) => self.error(
                    Check::InvalidOption,
                    format!("`options` id `{id}` does not match ^[a-z][a-z0-9-]*$"),
                    Remedy::human(["choose an id of lower case letters, digits and `-`, starting with a letter"]),
                ),
                Some(id) if !seen.insert(id.to_owned()) => self.error(
                    Check::InvalidOption,
                    format!("`options` id `{id}` is repeated"),
                    Remedy::human(["give each option a distinct id"]),
                ),
                Some(id) => ids.push(id.to_owned()),
            }
            if non_empty(entry.get("label").unwrap_or(&Value::Null)).is_none() {
                self.error(
                    Check::InvalidOption,
                    "an `options` entry is missing `label`",
                    Remedy::human(["add a non-empty `label` to the entry"]),
                );
            }
        }
        ids
    }

    /// Reports `key: value` when it names none of `ids`, or there are none
    /// to name at all.
    fn names_an_option(&mut self, key: &str, value: &str, ids: &[String]) {
        if ids.is_empty() {
            self.error(
                Check::InvalidOption,
                format!("`{key}: {value}` is set but the question has no `options`"),
                Remedy::human([
                    format!("add an `options` entry whose id is `{value}`"),
                    format!("remove `{key}`"),
                ]),
            );
        } else if !ids.iter().any(|id| id == value) {
            self.error(
                Check::InvalidOption,
                format!("`{key}: {value}` names no option of `options`"),
                Remedy::human([
                    format!("set `{key}` to one of: {}", ids.join(", ")),
                    format!("add an `options` entry whose id is `{value}`"),
                ]),
            );
        }
    }

    /// Reports `key: handle` when it is declared under no applicable `[people]`.
    fn known_handle(&mut self, key: &str, handle: &str, effective: &Effective) {
        if effective.people.contains_key(handle) {
            return;
        }
        let known: Vec<&str> = effective.people.keys().map(String::as_str).collect();
        let mut resolutions = vec![format!(
            "declare `[people.{handle}]` with its `name` in the node's {NODE_FILE}"
        )];
        if !known.is_empty() {
            resolutions.push(format!("use one of: {}", known.join(", ")));
        }
        self.error(
            Check::UnknownPerson,
            format!("`{key}: {handle}` is no one declared under `[people]`"),
            Remedy::human(resolutions),
        );
    }

    /// Reports an archived item whose status is not closed.
    fn open_in_archives(&mut self, status: &str) {
        self.error(
            Check::OpenInArchives,
            format!("archived with `status: {status}`, which is not closed"),
            Remedy::human([
                "set a status whose category is done or dropped",
                "move the file out of archives/",
            ]),
        );
    }

    /// Reports a reference that does not parse or points to no known item.
    fn reference(&mut self, key: &str, raw: &str, known: &HashSet<(NodePath, String)>) {
        let Some(target) = parse_reference(raw, &self.item.node) else {
            self.error(
                Check::DanglingReference,
                format!("`{key}: {raw}` is not a valid reference"),
                Remedy::human(["write it as `<id>` or `<node>#<id>`"]),
            );
            return;
        };
        if !known.contains(&target) {
            self.error(
                Check::DanglingReference,
                format!("`{key}: {raw}` points to no existing item"),
                Remedy::human([
                    format!("fix the reference in `{key}`"),
                    format!("remove it from `{key}`"),
                ]),
            );
        }
    }

    /// Checks the keys that are not core keys: each one against its declaration in
    /// the applicable `node.toml` files (a warning when undeclared), and every
    /// required custom key for presence.
    fn custom(&mut self, mapping: &Mapping, effective: &Effective) {
        let declarations: BTreeMap<&str, &FieldDecl> = effective
            .fields
            .iter()
            .map(|(key, decl)| (key.as_str(), decl))
            .collect();
        for (key, value) in mapping {
            let Some(key) = key.as_str() else {
                self.wrong_type(&display(key), "a string key");
                continue;
            };
            match declarations.get(key) {
                Some(decl) => {
                    if let Some(expected) = mismatch(decl, value, &self.item.node) {
                        self.error(
                            Check::WrongType,
                            format!("`{key}: {}` should be {expected}", display(value)),
                            Remedy::human([
                                format!("write `{key}` as {expected}"),
                                format!("change the declaration of `{key}` in {NODE_FILE}"),
                            ]),
                        );
                    }
                }
                None if !schema::is_core(key) => self.push(
                    Check::UndeclaredKey,
                    Severity::Warning,
                    format!("`{key}` is not declared in any applicable {NODE_FILE}"),
                    Remedy::human([
                        format!("declare `[fields.{key}]` in the node's {NODE_FILE}"),
                        format!("remove `{key}` from the front-matter"),
                    ]),
                ),
                None => {}
            }
        }
        for (key, decl) in &declarations {
            if decl.required && mapping.get(*key).is_none() {
                self.error(
                    Check::MissingKey,
                    format!("the required custom key `{key}` is missing"),
                    Remedy::human([
                        format!("add `{key}` to the front-matter"),
                        format!("make `{key}` optional in {NODE_FILE}"),
                    ]),
                );
            }
        }
    }

    /// Reports a key whose value is not of the expected shape.
    fn wrong_type(&mut self, key: &str, expected: &str) {
        self.error(
            Check::WrongType,
            format!("`{key}` should be {expected}"),
            Remedy::human([
                format!("write `{key}` as {expected}"),
                format!("remove `{key}`"),
            ]),
        );
    }
}

/// Reports the `[proxy]` tables and `[[proxy]]` entries of `scope` that
/// `ariane proxy` leaves out: a host that is not a host name, port 0, or a
/// host another entry declares first (ADR-0016). The interface's own name lives in the machine's
/// configuration, which doctor does not read.
fn proxies(tree: &Tree, scope: Option<&NodePath>, found: &mut Vec<Finding>) {
    let mut first: BTreeMap<&str, &NodePath> = BTreeMap::new();
    let declared = tree
        .configs
        .files
        .iter()
        .flat_map(|(node, file)| file.proxy.iter().map(move |proxy| (node, proxy)));
    for (node, proxy) in declared {
        let problem = if !crate::config::is_host(&proxy.host) {
            Some(format!(
                "`[proxy] host = \"{}\"` is not a host name: lowercase letters, digits, hyphens and dots",
                proxy.host
            ))
        } else if proxy.port == 0 {
            Some("`[proxy] port = 0` cannot be forwarded to".to_owned())
        } else if let Some(owner) = first.get(proxy.host.as_str()) {
            Some(format!(
                "`[proxy] host = \"{}\"` is already declared by {owner}",
                proxy.host
            ))
        } else {
            first.insert(&proxy.host, node);
            None
        };
        let Some(message) = problem else {
            continue;
        };
        if scope.is_some_and(|scope| !node.is_within(scope)) {
            continue;
        }
        let path = tree.node_dir(node).join(NODE_FILE);
        found.push(Finding {
            check: Check::InvalidProxy,
            severity: Severity::Error,
            node: Some(node.clone()),
            path: Some(relative(tree, &path)),
            message,
            remedy: Remedy::human([
                format!(
                    "give the [proxy] table of {NODE_FILE} a host of its own, such as `name.local`"
                ),
                format!("remove the [proxy] table from {NODE_FILE}"),
            ]),
        });
    }
}

/// Reports each `repositories` entry of a `node.toml` in scope that is not
/// `<owner>/<repo>`, or that the list already names (ADR-0041).
fn repositories(tree: &Tree, scope: Option<&NodePath>, found: &mut Vec<Finding>) {
    read_branches(tree, scope, found);
    for (node, file) in &tree.configs.files {
        let Some(declared) = &file.repositories else {
            continue;
        };
        if scope.is_some_and(|scope| !node.is_within(scope)) {
            continue;
        }
        let path = relative(tree, &tree.node_dir(node).join(NODE_FILE));
        for (index, repository) in declared.iter().enumerate() {
            let message = if !crate::host::is_repository(repository) {
                format!("`repositories` names `{repository}`, which is not `<owner>/<repo>`")
            } else if declared[..index].contains(repository) {
                format!("`repositories` names `{repository}` twice")
            } else {
                continue;
            };
            found.push(Finding {
                check: Check::InvalidRepository,
                severity: Severity::Error,
                node: Some(node.clone()),
                path: Some(path.clone()),
                message,
                remedy: Remedy::human([
                    format!("write the repository as `<owner>/<repo>`, as its git remote names it, in the `repositories` of {NODE_FILE}"),
                    format!("remove the entry from the `repositories` of {NODE_FILE}"),
                ]),
            });
        }
    }
}

/// Reports each `[read_branches]` entry of a `node.toml` in scope whose key is
/// not `<owner>/<repo>` or whose branch is not a branch name (errors), and
/// one naming a repository that is not among the node's `repositories`, its
/// own or inherited (a warning: it is never read).
fn read_branches(tree: &Tree, scope: Option<&NodePath>, found: &mut Vec<Finding>) {
    for (node, file) in &tree.configs.files {
        let Some(declared) = &file.read_branches else {
            continue;
        };
        if scope.is_some_and(|scope| !node.is_within(scope)) {
            continue;
        }
        let path = relative(tree, &tree.node_dir(node).join(NODE_FILE));
        let repositories =
            crate::host::repositories_of(tree, node).map_or(&[][..], |(list, _)| list);
        for (repository, branch) in declared {
            let (severity, message) = if !crate::host::is_repository(repository) {
                (
                    Severity::Error,
                    format!("[read_branches] names `{repository}`, which is not `<owner>/<repo>`"),
                )
            } else if !crate::host::is_branch_name(branch) {
                (
                    Severity::Error,
                    format!(
                        "[read_branches] gives `{repository}` the branch `{branch}`, which is not a branch name"
                    ),
                )
            } else if !repositories.contains(repository) {
                (
                    Severity::Warning,
                    format!(
                        "[read_branches] names `{repository}`, which is not among the node's repositories: it is never read"
                    ),
                )
            } else {
                continue;
            };
            found.push(Finding {
                check: Check::InvalidReadBranch,
                severity,
                node: Some(node.clone()),
                path: Some(path.clone()),
                message,
                remedy: Remedy::human([
                    format!("give `\"<owner>/<repo>\" = \"<branch>\"` for a repository of the node's `repositories`, under [read_branches] of {NODE_FILE}"),
                    format!("remove the entry from [read_branches] of {NODE_FILE}"),
                ]),
            });
        }
    }
}

/// Reports each branch a `[read_branches]` of a `node.toml` in scope
/// configures that its clone here does not have as `origin/<branch>`: the
/// default branch is read instead (ADR-0041, amended). A repository without a
/// clone here is not reported.
pub fn unfetched_branches(
    tree: &Tree,
    scope: Option<&NodePath>,
    clones: &crate::host::Clones,
    found: &mut Vec<Finding>,
) {
    for (node, file) in &tree.configs.files {
        let Some(declared) = &file.read_branches else {
            continue;
        };
        if scope.is_some_and(|scope| !node.is_within(scope)) {
            continue;
        }
        for (repository, branch) in declared {
            if !crate::host::is_repository(repository) || !crate::host::is_branch_name(branch) {
                continue;
            }
            let Some(checkout) = crate::host::Checkout::of(repository, clones, Some(branch)) else {
                continue;
            };
            if checkout.missing_branch.is_none() {
                continue;
            }
            found.push(Finding {
                check: Check::MissingReadBranch,
                severity: Severity::Warning,
                node: Some(node.clone()),
                path: Some(relative(tree, &tree.node_dir(node).join(NODE_FILE))),
                message: format!(
                    "the clone of `{repository}` has no `origin/{branch}`: {} is read instead",
                    checkout.branch
                ),
                remedy: Remedy::human([
                    format!(
                        "fetch the clone of `{repository}`, if `{branch}` exists on its remote"
                    ),
                    format!(
                        "fix the branch of `{repository}` under [read_branches] of {NODE_FILE}"
                    ),
                    "remove the entry, to read the default branch".to_owned(),
                ]),
            });
        }
    }
}

/// Reports the pointers of the items of `scope` that `clones` shows broken or
/// ambiguous (ADR-0041): a pointer found in none of its node's repositories,
/// every one of them cloned here, or found in several. A pointer whose
/// repositories are not all cloned here, or whose node declares none, is not
/// reported: nothing can be said of it on this machine.
pub fn pointers(
    tree: &Tree,
    scope: Option<&NodePath>,
    clones: &crate::host::Clones,
    found: &mut Vec<Finding>,
) {
    use crate::host::Resolution;
    for item in tree.items_within(scope) {
        for resolved in crate::host::pointers_of(tree, item, clones) {
            let target = &resolved.pointer.target;
            let (check, message, resolutions) = match &resolved.resolution {
                Resolution::Missing {
                    repositories,
                    branches,
                } => (
                    Check::BrokenPointer,
                    format!(
                        "`{target}` is in none of the node's repositories: {}",
                        repositories
                            .iter()
                            .zip(branches)
                            .map(|(repository, branch)| format!("{repository} on {branch}"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    vec![
                        "fix the path in the body, from the root of the repository".to_owned(),
                        "merge the branch that adds it into the branch read, then fetch".to_owned(),
                        format!("read another branch: name it under [read_branches] of the node's {NODE_FILE}"),
                        "fetch the clone, if the branch moved since it was last fetched".to_owned(),
                        "link the document by its URL, or remove the link".to_owned(),
                    ],
                ),
                Resolution::Ambiguous { repositories } => (
                    Check::AmbiguousPointer,
                    format!(
                        "`{target}` is in several of the node's repositories: {}",
                        repositories.join(", ")
                    ),
                    vec![
                        "move the item into the node of the repository it means, which declares only that one".to_owned(),
                        "point to a longer path that only one repository has".to_owned(),
                        "link the document by its URL".to_owned(),
                    ],
                ),
                Resolution::Found { .. }
                | Resolution::Unknown { .. }
                | Resolution::NoRepository => continue,
            };
            found.push(Finding {
                check,
                severity: Severity::Warning,
                node: Some(item.node.clone()),
                path: Some(relative(tree, &item.file)),
                message,
                remedy: Remedy::human(resolutions),
            });
        }
    }
}

/// Reports ids used by more than one item of the same node, once per file.
/// Only versioned items are considered: unversioned files have no reliable id
/// yet and are already reported as needing migration.
fn duplicates(tree: &Tree, scope: Option<&NodePath>, found: &mut Vec<Finding>) {
    let mut by_id: BTreeMap<(&NodePath, &str), Vec<&Item>> = BTreeMap::new();
    for item in tree.items_within(scope) {
        if item.document.version().is_none() {
            continue;
        }
        if let Some(id) = item.document.text("id") {
            by_id.entry((&item.node, id)).or_default().push(item);
        }
    }
    for ((node, id), items) in by_id {
        if items.len() < 2 {
            continue;
        }
        let paths: Vec<String> = items
            .iter()
            .map(|item| relative(tree, &item.file))
            .collect();
        for item in &items {
            found.push(Finding {
                check: Check::DuplicateId,
                severity: Severity::Error,
                node: Some(node.clone()),
                path: Some(relative(tree, &item.file)),
                message: format!("`id: {id}` is used by {} items in this node", items.len()),
                remedy: Remedy::human(paths.iter().map(|path| format!("give {path} a new id"))),
            });
        }
    }
}

/// Reports the three `parent`-kind rules that cross items (SPEC.md §1.3,
/// §1.4, ADR-0031): a question's `parent` must be a story or an epic; no
/// item at all, a question included, may name a question as `parent`; and,
/// among the rest, only a story or a question may point to an epic — an
/// epic groups stories, and a task stays attached to its story. An epic
/// carrying a `parent` at all is reported by the schema, the key being
/// forbidden for its kind.
fn epic_parents(tree: &Tree, scope: Option<&NodePath>, found: &mut Vec<Finding>) {
    let index = Index::new(tree);
    for item in tree.items_within(scope) {
        if item.document.version().is_none() {
            continue;
        }
        let Some(raw) = item.document.text("parent") else {
            continue;
        };
        let Some(target) = index.resolve(raw, &item.node) else {
            continue;
        };
        let reference = || target.reference().unwrap_or_else(|| raw.to_owned());
        if item.kind == Kind::Question {
            if matches!(target.kind, Kind::Story | Kind::Epic) {
                continue;
            }
            found.push(Finding {
                check: Check::ParentKind,
                severity: Severity::Error,
                node: Some(item.node.clone()),
                path: Some(relative(tree, &item.file)),
                message: format!(
                    "a question has the {} `{}` for `parent`: a question's parent is a story or an epic",
                    kind_label(target),
                    reference()
                ),
                remedy: Remedy::human([
                    "set `parent` to a story or an epic".to_owned(),
                    "remove `parent` from the front-matter".to_owned(),
                ]),
            });
            continue;
        }
        if target.kind == Kind::Question {
            found.push(Finding {
                check: Check::ParentKind,
                severity: Severity::Error,
                node: Some(item.node.clone()),
                path: Some(relative(tree, &item.file)),
                message: format!(
                    "a {} has the question `{}` for `parent`: no item names a question as parent",
                    kind_label(item),
                    reference()
                ),
                remedy: Remedy::human([
                    "remove `parent` from the front-matter".to_owned(),
                    "name this item in the question's dependents instead, through its own `depends_on`".to_owned(),
                ]),
            });
            continue;
        }
        if matches!(item.kind, Kind::Story | Kind::Epic) {
            continue;
        }
        if target.kind == Kind::Epic {
            found.push(Finding {
                check: Check::ParentKind,
                severity: Severity::Error,
                node: Some(item.node.clone()),
                path: Some(relative(tree, &item.file)),
                message: format!(
                    "a {} has the epic `{}` for `parent`: an epic only groups stories",
                    kind_label(item),
                    reference()
                ),
                remedy: Remedy::human([
                    format!("set `parent` to a story of `{}`", reference()),
                    "move the item to `stories/` if it is a story".to_owned(),
                    "remove `parent` from the front-matter".to_owned(),
                ]),
            });
        }
    }
}

/// Warns on open work whose effective release is closed (ADR-0029): a task,
/// or a story or an epic not split yet, outside `archives/`, whose status is
/// neither done nor dropped.
fn closed_releases(tree: &Tree, scope: Option<&NodePath>, found: &mut Vec<Finding>) {
    for (node, file) in &tree.configs.files {
        let Some(releases) = &file.release else {
            continue;
        };
        let closed: Vec<(&str, &str)> = releases
            .iter()
            .filter_map(|release| Some((release.name.as_str(), release.closed.as_deref()?)))
            .collect();
        if closed.is_empty() {
            continue;
        }
        let next = |name: &str| {
            releases
                .iter()
                .skip_while(|release| release.name != name)
                .skip(1)
                .find(|release| !release.parking && release.closed.is_none())
                .map(|release| release.name.clone())
        };
        for listed in crate::release::listed(tree, node) {
            let item = listed.item;
            if item.archived
                || !listed.is_work()
                || listed.is_closed()
                || scope.is_some_and(|scope| !item.node.is_within(scope))
            {
                continue;
            }
            let Some((name, date)) = closed
                .iter()
                .find(|(name, _)| listed.release == Some(*name))
            else {
                continue;
            };
            let mut resolutions = vec![format!(
                "finish it or drop it, then move it to archives/{}",
                match item.kind {
                    Kind::Epic => "epics/",
                    Kind::Story => "stories/",
                    _ => "tasks/",
                }
            )];
            if let Some(next) = next(name) {
                resolutions.push(format!(
                    "plan it in a later release: `ariane release assign {} {next}`",
                    item.reference().unwrap_or_default()
                ));
            }
            found.push(Finding {
                check: Check::OpenInClosedRelease,
                severity: Severity::Warning,
                node: Some(item.node.clone()),
                path: Some(relative(tree, &item.file)),
                message: format!("open work in the release `{name}`, closed on {date}"),
                remedy: Remedy::human(resolutions),
            });
        }
    }
}

/// Reports the `depends_on` of a `[[release]]` that names an unknown node, an
/// unknown release or a parking one, and the releases whose dependencies loop
/// (ADR-0030). A reference is in the scope of the node declaring it; a cycle
/// in the scope of any of its releases, reported once from its first one.
fn release_dependencies(tree: &Tree, scope: Option<&NodePath>, found: &mut Vec<Finding>) {
    use crate::release::depends::{self, Target};
    let in_scope = |node: &NodePath| scope.is_none_or(|scope| node.is_within(scope));
    let path_of = |node: &NodePath| Some(relative(tree, &tree.node_dir(node).join(NODE_FILE)));
    let dependencies = depends::all(tree);
    for dependency in &dependencies {
        let from = &dependency.from;
        if !in_scope(&from.list) {
            continue;
        }
        let written = &dependency.written;
        let (message, resolutions) = match &dependency.target {
            Target::Found { parking: false, .. } => continue,
            Target::Found { key, .. } => (
                format!(
                    "the release `{}` depends on `{written}`, a parking release that is never delivered",
                    from.name
                ),
                vec![
                    format!(
                        "make `{key}` a scheduled release: `ariane release set {} {} --no-parking`",
                        key.list, key.name
                    ),
                    format!(
                        "remove `{written}` from the `depends_on` of `{}`",
                        from.name
                    ),
                ],
            ),
            Target::UnknownNode(node) => (
                format!(
                    "the release `{}` depends on `{written}`, but `{node}` is not a node",
                    from.name
                ),
                vec![
                    format!("write the path of an existing node before `@` in `{written}`"),
                    format!(
                        "remove `{written}` from the `depends_on` of `{}`",
                        from.name
                    ),
                ],
            ),
            Target::UnknownRelease { node, name, list } => (
                match list {
                    Some(list) => format!(
                        "the release `{}` depends on `{written}`, but `{list}`, whose list `{node}` plans against, declares no release `{name}`",
                        from.name
                    ),
                    None => format!(
                        "the release `{}` depends on `{written}`, but no release list applies to `{node}`",
                        from.name
                    ),
                },
                vec![
                    format!(
                        "write the name of a release `{node}` plans against after `@` in `{written}`"
                    ),
                    format!(
                        "declare `{name}` first: `ariane release add {} {name}`",
                        list.as_ref().unwrap_or(node)
                    ),
                    format!(
                        "remove `{written}` from the `depends_on` of `{}`",
                        from.name
                    ),
                ],
            ),
        };
        found.push(Finding {
            check: Check::UnknownReleaseDependency,
            severity: Severity::Error,
            node: Some(from.list.clone()),
            path: path_of(&from.list),
            message,
            remedy: Remedy::human(resolutions),
        });
    }
    for cycle in depends::cycles(&depends::graph(&dependencies)) {
        if !cycle.iter().any(|key| in_scope(&key.list)) {
            continue;
        }
        let first = &cycle[0];
        let shown: Vec<String> = cycle.iter().map(ToString::to_string).collect();
        let resolutions: Vec<String> = cycle
            .windows(2)
            .map(|pair| {
                format!(
                    "remove `{}` from the `depends_on` of `{}`",
                    pair[1], pair[0]
                )
            })
            .collect();
        found.push(Finding {
            check: Check::ReleaseDependencyCycle,
            severity: Severity::Error,
            node: Some(first.list.clone()),
            path: path_of(&first.list),
            message: format!(
                "releases wait for each other, so none can be delivered: {}",
                shown.join(" -> ")
            ),
            remedy: Remedy::human(resolutions),
        });
    }
}

/// Every `(node, id)` pair of the tree, to resolve references against.
fn known_ids(tree: &Tree) -> HashSet<(NodePath, String)> {
    tree.items
        .iter()
        .filter_map(|item| Some((item.node.clone(), item.document.text("id")?.to_owned())))
        .collect()
}

/// Checks a custom key's value against its declared type; returns what was expected when it does not match, `None` when it does.
fn mismatch(decl: &FieldDecl, value: &Value, node: &NodePath) -> Option<String> {
    let ok = match decl.kind {
        FieldType::String => value.is_string(),
        FieldType::Integer => value.is_i64() || value.is_u64(),
        FieldType::Number => value.is_number(),
        FieldType::Boolean => value.is_bool(),
        FieldType::Date => value.as_str().is_some_and(is_date),
        FieldType::Ref => value
            .as_str()
            .is_some_and(|raw| parse_reference(raw, node).is_some()),
        FieldType::ListOfStrings => string_list(value).is_some(),
        FieldType::ListOfRefs => string_list(value)
            .is_some_and(|list| list.iter().all(|raw| parse_reference(raw, node).is_some())),
        FieldType::Enum => value
            .as_str()
            .is_some_and(|text| decl.values.iter().any(|allowed| allowed == text)),
    };
    if ok {
        return None;
    }
    Some(match decl.kind {
        FieldType::String => "a string".to_owned(),
        FieldType::Integer => "an integer".to_owned(),
        FieldType::Number => "a number".to_owned(),
        FieldType::Boolean => "a boolean".to_owned(),
        FieldType::Date => "a YYYY-MM-DD date".to_owned(),
        FieldType::Ref => "a reference".to_owned(),
        FieldType::ListOfStrings => "a list of strings".to_owned(),
        FieldType::ListOfRefs => "a list of references".to_owned(),
        FieldType::Enum => format!("one of: {}", decl.values.join(", ")),
    })
}

/// The value as a string when it is one and is not blank.
fn non_empty(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| !text.trim().is_empty())
}

/// The item's kind as a word, for messages.
pub(super) fn kind_label(item: &Item) -> String {
    kind_word(item.kind)
}

/// A kind as its JSON word, such as `ressource`.
fn kind_word(kind: crate::item::Kind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_else(|| "item".to_owned())
}

/// The value as a list of string slices, or `None` if it is not a list or one
/// entry is not a string: collecting an iterator of `Option` into an `Option`
/// stops at the first `None`.
fn string_list(value: &Value) -> Option<Vec<&str>> {
    value.as_sequence()?.iter().map(Value::as_str).collect()
}

/// A value as it would read in YAML, for messages.
fn display(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => yaml_serde::to_string(other)
            .map(|text| text.trim_end().to_owned())
            .unwrap_or_else(|_| "?".to_owned()),
    }
}

/// A path relative to the repository root, for messages.
pub(super) fn relative(tree: &Tree, path: &Path) -> String {
    path.strip_prefix(&tree.root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}
