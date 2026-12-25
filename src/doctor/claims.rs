//! The checks of claims and concurrency (SPEC.md §1.6, ADR-0042 §7): who
//! holds a task, the zones it touches, the items it excludes, two held tasks
//! that should never run together, and a claim older than the rest of the
//! history.
//!
//! The rules themselves come from [`crate::claimant`] (the form of a
//! holder), [`crate::availability`] (zones, pairs and held tasks) and
//! [`crate::ready`] (stories and epics): these checks only report what they
//! say, never decide it again.

use std::collections::BTreeSet;
use std::path::Path;

use super::check::{kind_label, relative};
use super::finding::{Check, Finding, Remedy, Severity};
use crate::availability::{Claims, Overlap, parse_touch};
use crate::claimant::Claimant;
use crate::item::{Kind, SCHEMA_VERSION};
use crate::node::{Category, Effective, FILE as NODE_FILE};
use crate::ready::Resolver;
use crate::relations::Index;
use crate::tree::{Item, NodePath, Tree};

/// How many days a claim may be older than the content repository's last
/// commit before `doctor` points at it (ADR-0042 §7).
pub const OLD_CLAIM_DAYS: i64 = 14;

/// The categories a claim does not survive (ADR-0042 §4).
const UNCLAIMED: [Category; 4] = [
    Category::Backlog,
    Category::Todo,
    Category::Done,
    Category::Dropped,
];

/// The categories a claim lasts in.
const CLAIMED: [Category; 3] = [Category::InProgress, Category::Waiting, Category::Blocked];

/// Runs every check of claims on the items of `scope`, readiness and
/// containers read from `ready`.
pub(super) fn claims<'t>(
    tree: &'t Tree,
    scope: Option<&NodePath>,
    ready: &Resolver<'t>,
    found: &mut Vec<Finding>,
) {
    let last = tree
        .items_within(scope)
        .any(|item| current(item) && item.document.text("claimed_by").is_some())
        .then(|| crate::history::last_commit(&tree.root))
        .flatten();
    let mut configs: std::collections::HashMap<NodePath, Effective> =
        std::collections::HashMap::new();
    for item in tree.items_within(scope).filter(|item| current(item)) {
        if item.kind != Kind::Task {
            continue;
        }
        let effective = configs
            .entry(item.node.clone())
            .or_insert_with(|| tree.configs.effective(&item.node));
        let mut report = Report { tree, item, found };
        report.claimant(effective);
        report.stale(effective);
        report.touches();
        if let Some(last) = &last {
            report.old(last);
        }
    }
    excludes(tree, scope, ready, found);
    concurrent(tree, scope, ready, found);
}

/// The items of `tree` within `scope`, borrowed for as long as the tree.
fn within_scope<'t>(tree: &'t Tree, scope: Option<&NodePath>) -> impl Iterator<Item = &'t Item> {
    tree.items
        .iter()
        .filter(move |item| current(item) && scope.is_none_or(|scope| item.node.is_within(scope)))
}

/// Tells whether `item` has a header of the current schema version: the
/// others get a single `migrate` finding and nothing else.
fn current(item: &Item) -> bool {
    item.document.version() == Some(SCHEMA_VERSION)
}

/// The findings of one item.
struct Report<'a> {
    tree: &'a Tree,
    item: &'a Item,
    found: &'a mut Vec<Finding>,
}

impl Report<'_> {
    /// Appends a finding about the current item.
    fn push(&mut self, check: Check, severity: Severity, message: String, remedy: Remedy) {
        self.found.push(Finding {
            check,
            severity,
            node: Some(self.item.node.clone()),
            path: Some(relative(self.tree, &self.item.file)),
            message,
            remedy,
        });
    }

    /// `<node>#<id>` of the item, or its path without an id.
    fn reference(&self) -> String {
        self.item
            .reference()
            .unwrap_or_else(|| relative(self.tree, &self.item.file))
    }

    /// Reports a `claimed_by` that is neither an agent nor a declared handle.
    fn claimant(&mut self, effective: &Effective) {
        let Some(holder) = self.item.document.text("claimed_by") else {
            return;
        };
        if holder.trim().is_empty() {
            return;
        }
        match Claimant::parse(holder) {
            Err(_) => self.push(
                Check::InvalidClaimant,
                Severity::Error,
                format!(
                    "`claimed_by: {holder}` is neither `agent:<session>`, `agent:<session>/<agent>` nor a handle"
                ),
                Remedy::human([
                    "write the agent that holds it as `agent:<session>` or `agent:<session>/<agent>`, each part letters, digits, `.`, `_` or `-`".to_owned(),
                    "write the handle of the person who holds it, declared under `[people]`".to_owned(),
                    "remove `claimed_by` if no one holds the task".to_owned(),
                ]),
            ),
            Ok(Claimant::Person(handle)) if !effective.people.contains_key(&handle) => {
                let known: Vec<&str> = effective.people.keys().map(String::as_str).collect();
                let mut resolutions = vec![format!(
                    "declare `[people.{handle}]` with its `name` in the node's {NODE_FILE}"
                )];
                if !known.is_empty() {
                    resolutions.push(format!("use one of: {}", known.join(", ")));
                }
                resolutions.push("remove `claimed_by` if no one holds the task".to_owned());
                self.push(
                    Check::InvalidClaimant,
                    Severity::Error,
                    format!("`claimed_by: {handle}` is no one declared under `[people]`"),
                    Remedy::human(resolutions),
                );
            }
            Ok(_) => {}
        }
    }

    /// Warns about a claim on a task of a category a claim does not survive.
    fn stale(&mut self, effective: &Effective) {
        let Some(holder) = self.item.document.text("claimed_by") else {
            return;
        };
        let Some(status) = self.item.document.text("status") else {
            return;
        };
        let Some(category) = effective.status(status).map(|status| status.category) else {
            return;
        };
        if !UNCLAIMED.contains(&category) {
            return;
        }
        let keeping: Vec<&str> = effective
            .workflow
            .iter()
            .filter(|status| CLAIMED.contains(&status.category))
            .map(|status| status.id.as_str())
            .collect();
        let reference = self.reference();
        let mut resolutions = vec![format!("release it: `ariane unclaim {reference} --force`")];
        if !keeping.is_empty() {
            resolutions.push(format!(
                "set `status` to one that keeps the claim: {}",
                keeping.join(", ")
            ));
        }
        self.push(
            Check::StaleClaim,
            Severity::Warning,
            format!(
                "`claimed_by: {holder}` on a task whose status `{status}` is in the `{}` category: a claim lasts only while the task is in progress, waiting or blocked",
                category.id()
            ),
            Remedy::human(resolutions),
        );
    }

    /// Reports the `touches` entries that are not a zone of the node: not a
    /// path, a repository the node does not have, a bare path where the node
    /// has several, or an entry the list repeats.
    fn touches(&mut self) {
        let repositories: Vec<String> = crate::host::repositories_of(self.tree, &self.item.node)
            .map(|(repositories, _)| repositories.to_vec())
            .unwrap_or_default();
        let declared_in = crate::host::repositories_of(self.tree, &self.item.node)
            .map_or_else(|| self.item.node.clone(), |(_, node)| node);
        let mut seen: BTreeSet<(Option<String>, Vec<String>)> = BTreeSet::new();
        for raw in self.item.document.texts("touches") {
            let Some((repository, segments)) = parse_touch(raw) else {
                self.invalid_touch(
                    format!("`touches` entry `{raw}` is not `<path>` or `<owner>/<repo>:<path>`: a path from the repository root, without a leading `/`, an empty, `.` or `..` segment, nor a `\\`"),
                    vec![
                        "write it as `<path>` or `<owner>/<repo>:<path>`, e.g. `src/doctor/` or `slashome/ariane:Cargo.toml`".to_owned(),
                        format!("remove `{raw}` from `touches`"),
                    ],
                );
                continue;
            };
            match repository {
                Some(repository) if !repositories.iter().any(|known| known == repository) => {
                    let mut resolutions = Vec::new();
                    if !repositories.is_empty() {
                        resolutions.push(format!(
                            "name one of the node's repositories instead: {}",
                            repositories.join(", ")
                        ));
                    }
                    resolutions.push(format!(
                        "add `{repository}` to `repositories` in tree/{}/{NODE_FILE}",
                        declared_in.as_str()
                    ));
                    resolutions.push(format!("remove `{raw}` from `touches`"));
                    self.invalid_touch(
                        format!(
                            "`touches` entry `{raw}` names `{repository}`, which is not a repository of the node ({})",
                            if repositories.is_empty() { "none".to_owned() } else { repositories.join(", ") }
                        ),
                        resolutions,
                    );
                    continue;
                }
                None if repositories.len() > 1 => {
                    let path = raw;
                    self.invalid_touch(
                        format!(
                            "`touches` entry `{raw}` is a bare path, but the node has several repositories ({}): it would lie in each",
                            repositories.join(", ")
                        ),
                        repositories
                            .iter()
                            .map(|repository| format!("write it `{repository}:{path}`"))
                            .chain([format!("remove `{raw}` from `touches`")])
                            .collect(),
                    );
                    continue;
                }
                _ => {}
            }
            let place = repository
                .map(str::to_owned)
                .or_else(|| (repositories.len() == 1).then(|| repositories[0].clone()));
            if !seen.insert((place, segments)) {
                self.invalid_touch(
                    format!("`touches` names the zone `{raw}` more than once"),
                    vec![format!("remove the repeated `{raw}` from `touches`")],
                );
            }
        }
    }

    /// Reports one `touches` entry that is not a zone of the node.
    fn invalid_touch(&mut self, message: String, resolutions: Vec<String>) {
        self.push(
            Check::InvalidTouch,
            Severity::Error,
            message,
            Remedy::human(resolutions),
        );
    }

    /// Warns about a claim whose commit is more than [`OLD_CLAIM_DAYS`] older
    /// than the content repository's `last` commit: measured on the history,
    /// never on today's date, so `doctor` gives the same answer any day.
    fn old(&mut self, last: &crate::history::Moment) {
        let Some(holder) = self.item.document.text("claimed_by") else {
            return;
        };
        let path = self
            .item
            .file
            .strip_prefix(&self.tree.root)
            .unwrap_or(&self.item.file);
        let Some(claimed) =
            crate::history::last_change_of_key(&self.tree.root, Path::new(path), "claimed_by")
        else {
            return;
        };
        let days = (last.seconds - claimed.seconds) / 86_400;
        if days <= OLD_CLAIM_DAYS {
            return;
        }
        let reference = self.reference();
        self.push(
            Check::OldClaim,
            Severity::Warning,
            format!(
                "held by `{holder}` since {}, {days} days before the content repository's last commit ({}): claims never expire, the holder may have stopped",
                claimed.date, last.date
            ),
            Remedy::human([
                format!(
                    "once `{holder}` is known to have stopped, release it: `ariane unclaim {reference} --force`"
                ),
                format!("keep it, while `{holder}` is still on it"),
            ]),
        );
    }
}

/// Reports the `excludes` references of a task, a story or an epic that
/// name what cannot be excluded: an item that is not work, the item itself,
/// its own story or epic, or work under it. A missing item is reported as
/// `dangling_reference`, with the other references.
fn excludes<'t>(
    tree: &'t Tree,
    scope: Option<&NodePath>,
    ready: &Resolver<'t>,
    found: &mut Vec<Finding>,
) {
    let index = Index::new(tree);
    for item in within_scope(tree, scope) {
        if !matches!(item.kind, Kind::Task | Kind::Story | Kind::Epic) {
            continue;
        }
        for raw in item.document.texts("excludes") {
            let Some(target) = index.resolve(raw, &item.node) else {
                continue;
            };
            let within = |container: (Option<&Item>, Option<&Item>), member: &Item| {
                [container.0, container.1]
                    .into_iter()
                    .flatten()
                    .any(|one| std::ptr::eq(one, member))
            };
            let why = if !matches!(target.kind, Kind::Task | Kind::Story | Kind::Epic) {
                format!(
                    "`excludes` names the {} `{raw}`: only a task, a story or an epic runs",
                    kind_label(target)
                )
            } else if std::ptr::eq(target, item) {
                format!("`excludes` names `{raw}`, the item itself")
            } else if within(ready.containers(item), target) {
                format!(
                    "`excludes` names `{raw}`, the item's own {}: an item never excludes what contains it",
                    kind_label(target)
                )
            } else if within(ready.containers(target), item) {
                format!(
                    "`excludes` names `{raw}`, a {} under this {}: an item never excludes its own work",
                    kind_label(target),
                    kind_label(item)
                )
            } else {
                continue;
            };
            found.push(Finding {
                check: Check::InvalidExclude,
                severity: Severity::Error,
                node: Some(item.node.clone()),
                path: Some(relative(tree, &item.file)),
                message: why,
                remedy: Remedy::human([
                    format!("remove `{raw}` from `excludes`"),
                    "name instead the task, the story or the epic that must never run at the same time".to_owned(),
                ]),
            });
        }
    }
}

/// Warns about two held tasks that are concurrent, by zone or by pair: what
/// claims exist to prevent, written by hand. Each pair is reported once, on
/// the first of the two in tree order that lies in `scope`.
fn concurrent<'t>(
    tree: &'t Tree,
    scope: Option<&NodePath>,
    ready: &Resolver<'t>,
    found: &mut Vec<Finding>,
) {
    let claims = Claims::new(tree, ready);
    let mut reported: BTreeSet<(String, String)> = BTreeSet::new();
    for item in within_scope(tree, scope) {
        if !claims.is_held(item) {
            continue;
        }
        let Some(reference) = item.reference() else {
            continue;
        };
        for other in claims.concurrent_with(item) {
            let pair = if reference < other.reference {
                (reference.clone(), other.reference.clone())
            } else {
                (other.reference.clone(), reference.clone())
            };
            if !reported.insert(pair) {
                continue;
            }
            let (how, separate) = match other.reason {
                Overlap::Zone => (
                    "their `touches` overlap",
                    "narrow the `touches` of one of them, if their zones do not really meet",
                ),
                Overlap::Pair => (
                    "an `excludes` pairs them",
                    "remove the `excludes` that pairs them, if they may run together after all",
                ),
            };
            let other = other.reference;
            found.push(Finding {
                check: Check::ConcurrentClaims,
                severity: Severity::Warning,
                node: Some(item.node.clone()),
                path: Some(relative(tree, &item.file)),
                message: format!(
                    "`{reference}` and `{other}` are both held, and {how}: they must never run at the same time"
                ),
                remedy: Remedy::human([
                    format!("release `{reference}`: `ariane unclaim {reference} --force`"),
                    format!("release `{other}`: `ariane unclaim {other} --force`"),
                    separate.to_owned(),
                ]),
            });
        }
    }
}
