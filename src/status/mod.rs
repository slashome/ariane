//! Changing the status of an item: the one implementation behind
//! `ariane status`, `ariane status rename` and `remove`, and the interface's
//! edits (SPEC.md §1.3, §1.5).
//!
//! A status is checked against the item's kind and its node's effective
//! workflow ([`check`]). Once the header holds the new status, [`settle`]
//! applies what every writer of a status owes: the keys of waiting, needed in
//! the `waiting` category and removed outside it; the closing date
//! ([`closed::settle`], ADR-0027); the holder ([`crate::claim::settle`],
//! ADR-0042 §4). [`change`] plans a status change and the question a drop
//! asks of its dependents; [`workflow`] renames and removes a status of a
//! node's workflow; [`command`] runs them from the command line;
//! [`history`] reads the dated lines of an item's `history` (ADR-0045).

pub mod change;
pub mod command;
pub mod history;
pub mod workflow;

use yaml_serde::{Mapping, Value};

use crate::closed;
use crate::item::Kind;
use crate::node::Category;
use crate::schema::{self, REFLEXION_STATUSES};
use crate::tree::{Item, Tree};

/// The keys that only mean something while the item waits.
pub const WAITING_KEYS: [&str; 3] = ["waiting_for", "waiting_on", "waiting_since"];

/// The category of the status `header` carries, in the item's node workflow.
pub fn category(tree: &Tree, item: &Item, header: &Mapping) -> Option<Category> {
    let status = header.get("status").and_then(Value::as_str)?;
    tree.configs
        .effective(&item.node)
        .status(status)
        .map(|status| status.category)
}

/// The statuses an item of `item`'s kind may take in its node: the
/// reflexions' vocabulary for a reflexion, the node's effective workflow for
/// the others.
pub fn allowed(tree: &Tree, item: &Item) -> Vec<String> {
    if item.kind == Kind::Reflexion {
        REFLEXION_STATUSES
            .iter()
            .map(|value| (*value).to_owned())
            .collect()
    } else {
        tree.configs
            .effective(&item.node)
            .workflow
            .into_iter()
            .map(|status| status.id)
            .collect()
    }
}

/// Checks a wanted `status` for the item's kind and node: required on the
/// kinds that carry one, absent from a ressource, and one of [`allowed`].
///
/// # Errors
///
/// Returns why the status cannot be written.
pub fn check(tree: &Tree, item: &Item, wanted: Option<&str>) -> Result<(), String> {
    let requirement = schema::core_key("status").map(|key| key.requirement_for(item.kind));
    let Some(status) = wanted else {
        return match requirement {
            Some(schema::Requirement::Must) => {
                Err("a status is required on this kind of item".to_owned())
            }
            _ => Ok(()),
        };
    };
    if requirement == Some(schema::Requirement::MustNot) {
        return Err("a ressource carries no status".to_owned());
    }
    let allowed = allowed(tree, item);
    if allowed.iter().any(|allowed| allowed == status) {
        Ok(())
    } else {
        Err(format!(
            "`status: {status}` is not in the workflow of `{}` ({})",
            item.node,
            allowed.join(", ")
        ))
    }
}

/// After any change of `header`: an item whose status is in the `waiting`
/// category must name someone in `waiting_for`; an item whose status is in
/// another category loses the keys of waiting, which no longer mean anything.
///
/// # Errors
///
/// Returns why a waiting item cannot be written: nobody to wait for.
pub fn settle_waiting(tree: &Tree, item: &Item, header: &mut Mapping) -> Result<(), String> {
    if item.kind == Kind::Reflexion {
        return Ok(());
    }
    let category = category(tree, item, header);
    if category == Some(Category::Waiting) {
        let named = header
            .get("waiting_for")
            .and_then(Value::as_sequence)
            .is_some_and(|list| !list.is_empty());
        if !named {
            return Err("a waiting item needs `waiting_for`: who does it wait for?".to_owned());
        }
    } else if category.is_some() {
        for key in WAITING_KEYS {
            header.shift_remove(key);
        }
    }
    Ok(())
}

/// After a change of status from the category `before`: the closing date of
/// a task, a story or an epic, and the holder of a task.
pub fn settle(
    tree: &Tree,
    item: &Item,
    header: &mut Mapping,
    before: Option<Category>,
    today: &str,
) {
    let after = category(tree, item, header);
    if closed::applies_to(item.kind) {
        closed::settle(header, before, after, today);
    }
    if item.kind == Kind::Task {
        crate::claim::settle(header, after);
    }
}
