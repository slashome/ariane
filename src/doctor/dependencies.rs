//! The checks of `depends_on` between items (SPEC.md §1.6, ADR-0042 §7):
//! a dependency on dropped work, and work that waits on itself through a
//! loop of dependencies.
//!
//! Both read the rule *Ready* of [`crate::ready`], inheritance from the
//! story and the epic included: they report what the resolver finds, never
//! compute it again.

use std::collections::BTreeMap;

use super::check::relative;
use super::finding::{Check, Finding, Remedy, Severity};
use crate::item::{Kind, SCHEMA_VERSION};
use crate::node::Category;
use crate::ready::{Reason, Resolver, Status};
use crate::tree::{Item, NodePath, Tree};

/// Runs both checks on the work of `scope`.
pub(super) fn dependencies<'t>(
    tree: &'t Tree,
    scope: Option<&NodePath>,
    ready: &Resolver<'t>,
    found: &mut Vec<Finding>,
) {
    dropped(tree, scope, ready, found);
    cycles(tree, scope, ready, found);
}

/// Tells whether `item` is a task, a story or an epic with a header of the
/// current schema version.
fn is_work(item: &Item) -> bool {
    matches!(item.kind, Kind::Task | Kind::Story | Kind::Epic)
        && item.document.version() == Some(SCHEMA_VERSION)
}

/// The category of `item`'s status in its node's workflow, if known.
fn category(tree: &Tree, item: &Item) -> Option<Category> {
    tree.configs
        .category(&item.node, item.document.text("status")?)
}

/// Warns about each `depends_on` naming dropped work that open work waits
/// on, its own or inherited from its story or its epic. One finding per
/// written dependency, on the item that writes it, naming every open item
/// that waits on it: a story's dependency is not repeated on each of its
/// tasks.
fn dropped<'t>(
    tree: &'t Tree,
    scope: Option<&NodePath>,
    ready: &Resolver<'t>,
    found: &mut Vec<Finding>,
) {
    let mut waiting: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for item in tree.items.iter().filter(|item| is_work(item)) {
        if category(tree, item).is_none_or(Category::is_closed) {
            continue;
        }
        let Some(reference) = item.reference() else {
            continue;
        };
        for dependency in ready.dependencies(item) {
            if dependency.status != Status::Unmet(Reason::Dropped) {
                continue;
            }
            let holder = dependency
                .inherited_from
                .unwrap_or_else(|| reference.clone());
            waiting
                .entry((holder, dependency.reference))
                .or_default()
                .push(reference.clone());
        }
    }
    for ((holder, dependency), dependents) in waiting {
        let Some(written) = tree
            .items_within(scope)
            .find(|item| item.reference().as_deref() == Some(holder.as_str()))
        else {
            continue;
        };
        let shown: Vec<String> = dependents.iter().map(|one| format!("`{one}`")).collect();
        let who = shown.join(", ");
        let stays = if dependents.len() == 1 {
            "it stays"
        } else {
            "they stay"
        };
        found.push(Finding {
            check: Check::DroppedDependency,
            severity: Severity::Warning,
            node: Some(written.node.clone()),
            path: Some(relative(tree, &written.file)),
            message: format!(
                "`depends_on` names `{dependency}`, which is dropped: {who} can never be ready"
            ),
            remedy: Remedy::human([
                format!("remove `{dependency}` from the `depends_on` of `{holder}`"),
                format!("drop {who} too"),
                format!("keep the dependency knowingly: {stays} not ready"),
            ]),
        });
    }
}

/// Reports each group of work that waits on itself through its
/// dependencies, its stories' and its epics' included, when one of its items
/// lies in `scope`: none of it is ever ready. The finding lists the
/// dependencies that close the loop, one of which a human removes.
fn cycles<'t>(
    tree: &'t Tree,
    scope: Option<&NodePath>,
    ready: &Resolver<'t>,
    found: &mut Vec<Finding>,
) {
    for cycle in ready.cycles() {
        let Some(first) = cycle
            .iter()
            .find(|item| scope.is_none_or(|scope| item.node.is_within(scope)))
        else {
            continue;
        };
        let members: Vec<String> = cycle.iter().filter_map(|item| item.reference()).collect();
        let mut resolutions: Vec<String> = Vec::new();
        for item in cycle {
            let Some(own) = item.reference() else {
                continue;
            };
            for dependency in ready.dependencies(item) {
                if !members.contains(&dependency.reference) {
                    continue;
                }
                let holder = dependency.inherited_from.unwrap_or_else(|| own.clone());
                let resolution = format!(
                    "remove `{}` from the `depends_on` of `{holder}`",
                    dependency.reference
                );
                if !resolutions.contains(&resolution) {
                    resolutions.push(resolution);
                }
            }
        }
        if resolutions.is_empty() {
            resolutions.push(format!(
                "remove one of the dependencies between {}",
                members.join(", ")
            ));
        }
        let shown: Vec<String> = members.iter().map(|one| format!("`{one}`")).collect();
        found.push(Finding {
            check: Check::DependencyCycle,
            severity: Severity::Error,
            node: Some(first.node.clone()),
            path: Some(relative(tree, &first.file)),
            message: format!(
                "work waits on itself through `depends_on`, so none of it is ever ready: {}",
                shown.join(", ")
            ),
            remedy: Remedy::human(resolutions),
        });
    }
}
