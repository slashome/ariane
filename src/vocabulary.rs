//! What the directories of rights, roles and personas share (ADR-0018,
//! ADR-0038): the form of their ids, the node that declares an id, and the
//! edits of their tables in `node.toml`, made in place, comments and order
//! kept.
//!
//! Each of the three is declared on a node and inherited by its sub-nodes,
//! the nearest declaration winning. [`crate::rights`], [`crate::roles`] and
//! [`crate::personas`] build on this module to list them with what names
//! each, and to keep those names true when an id is renamed or removed.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use toml_edit::{DocumentMut, Item as TomlItem, Table, TableLike, value};
use yaml_serde::Value;

use crate::item::{Document, Header, render};
use crate::node::features::Feature;
use crate::node::{FILE as NODE_FILE, NodeFile, set_text};
use crate::tree::{Item, NodePath, Tree};

/// One of the three tables of `node.toml` this module edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vocabulary {
    /// `[rights."<id>"]`, named by roles.
    Rights,
    /// `[roles."<id>"]`, named by personas and by stories.
    Roles,
    /// `[personas."<id>"]`, named by stories.
    Personas,
}

impl Vocabulary {
    /// The name of the table, which is also the header key of a story that
    /// names its ids, for roles and personas.
    pub fn key(self) -> &'static str {
        match self {
            Vocabulary::Rights => "rights",
            Vocabulary::Roles => "roles",
            Vocabulary::Personas => "personas",
        }
    }

    /// What one entry is called in messages.
    pub fn noun(self) -> &'static str {
        match self {
            Vocabulary::Rights => "right",
            Vocabulary::Roles => "role",
            Vocabulary::Personas => "persona",
        }
    }

    /// Whether `file` declares `id` in this table.
    pub fn declares(self, file: &NodeFile, id: &str) -> bool {
        match self {
            Vocabulary::Rights => file.rights.contains_key(id),
            Vocabulary::Roles => file.roles.contains_key(id),
            Vocabulary::Personas => file.personas.contains_key(id),
        }
    }

    /// Whether `file` declares anything in this table.
    fn declares_any(self, file: &NodeFile) -> bool {
        match self {
            Vocabulary::Rights => !file.rights.is_empty(),
            Vocabulary::Roles => !file.roles.is_empty(),
            Vocabulary::Personas => !file.personas.is_empty(),
        }
    }
}

/// Why a change was refused.
#[derive(Debug, PartialEq)]
pub enum Refusal {
    /// The request is malformed: a bad id, an unknown node or entry.
    Invalid(String),
    /// The entry is still named by these items, roles or personas.
    Used(Vec<String>),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::Invalid(message) => f.write_str(message),
            Refusal::Used(users) => write!(
                f,
                "still named by {}: take it out of them first",
                users.join(", ")
            ),
        }
    }
}

/// Whether `id` reads `[<group>:]<name>`, each part matching
/// `^[a-z][a-z0-9-]*$`: `member`, `penelope`, `hermes:admin`, `user:rh`.
pub fn is_id(id: &str) -> bool {
    match id.split_once(':') {
        Some((group, name)) => crate::people::is_handle(group) && crate::people::is_handle(name),
        None => crate::people::is_handle(id),
    }
}

/// The refusal of an id that is not `[<group>:]<name>`.
pub fn bad_id(vocabulary: Vocabulary, id: &str) -> Refusal {
    Refusal::Invalid(format!(
        "`{id}` is not a {} id: `[<group>:]<name>`, each in lower case letters, digits and `-`",
        vocabulary.noun()
    ))
}

/// The nearest node, from `node` up, that declares `id` in `vocabulary`.
pub fn declarer(
    tree: &Tree,
    node: &NodePath,
    vocabulary: Vocabulary,
    id: &str,
) -> Option<NodePath> {
    node.ancestors_from_root()
        .into_iter()
        .rev()
        .find(|ancestor| {
            tree.configs
                .files
                .get(ancestor)
                .is_some_and(|file| vocabulary.declares(file, id))
        })
}

/// The items within `node` whose header key `vocabulary` names `id` as
/// declared at `node`: a sub-node that redeclares the id has its own entry.
pub fn items_naming<'a>(
    tree: &'a Tree,
    node: &'a NodePath,
    vocabulary: Vocabulary,
    id: &str,
) -> Vec<&'a Item> {
    tree.items_within(Some(node))
        .filter(|item| item.document.texts(vocabulary.key()).contains(&id))
        .filter(|item| declarer(tree, &item.node, vocabulary, id).as_ref() == Some(node))
        .collect()
}

/// The references of `items`.
pub fn references(items: &[&Item]) -> Vec<String> {
    items.iter().filter_map(|item| item.reference()).collect()
}

/// The nodes the directories list: those that declare a tracker, rights,
/// roles or personas, or switch roles or personas on themselves.
pub fn listed_nodes(tree: &Tree) -> impl Iterator<Item = (&NodePath, &NodeFile)> {
    tree.configs.files.iter().filter(|(_, file)| {
        file.tracker.is_some()
            || [Vocabulary::Rights, Vocabulary::Roles, Vocabulary::Personas]
                .into_iter()
                .any(|vocabulary| vocabulary.declares_any(file))
            || file.features.get(Feature::StoriesRoles) == Some(true)
            || file.features.get(Feature::StoriesPersonas) == Some(true)
    })
}

/// The `node.toml` of `node`.
pub fn node_file(tree: &Tree, node: &NodePath) -> PathBuf {
    tree.node_dir(node).join(NODE_FILE)
}

/// The table of `vocabulary` in `document`, created implicit when absent.
pub fn table_mut(document: &mut DocumentMut, vocabulary: Vocabulary) -> &mut Table {
    let key = vocabulary.key();
    if !document.contains_table(key) {
        let mut table = Table::new();
        table.set_implicit(true);
        document.insert(key, TomlItem::Table(table));
    }
    document[key]
        .as_table_mut()
        .expect("the vocabulary is a table")
}

/// Refuses an empty name.
fn check_name(vocabulary: Vocabulary, name: &str) -> Result<(), Refusal> {
    if name.trim().is_empty() {
        return Err(Refusal::Invalid(format!(
            "a {} needs a name",
            vocabulary.noun()
        )));
    }
    Ok(())
}

/// Declares `id` in the `vocabulary` of `node`, with its name, its
/// description when one is given, and the keys `extra` writes.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses a bad id, an
/// empty name, an unknown node, or an id already declared there.
pub fn add(
    tree: &Tree,
    node: &NodePath,
    vocabulary: Vocabulary,
    id: &str,
    name: &str,
    description: Option<&str>,
    extra: impl FnOnce(&mut Table),
) -> Result<Result<(), Refusal>> {
    if !is_id(id) {
        return Ok(Err(bad_id(vocabulary, id)));
    }
    if let Err(refusal) = check_name(vocabulary, name) {
        return Ok(Err(refusal));
    }
    if !tree.node_dir(node).is_dir() {
        return Ok(Err(Refusal::Invalid(format!("`{node}` is not a node"))));
    }
    crate::node::edit(&node_file(tree, node), |document| {
        let table = table_mut(document, vocabulary);
        if table.contains_key(id) {
            return Err(Refusal::Invalid(format!(
                "`{id}` is already declared in `{node}`"
            )));
        }
        let mut entry = Table::new();
        entry.insert("name", value(name.trim()));
        set_text(&mut entry, "description", description);
        extra(&mut entry);
        table.insert(id, TomlItem::Table(entry));
        Ok(())
    })
}

/// Changes the entry `id` declared in the `vocabulary` of `node` with
/// `change`.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses an unknown
/// entry.
pub fn change(
    tree: &Tree,
    node: &NodePath,
    vocabulary: Vocabulary,
    id: &str,
    change: impl FnOnce(&mut dyn TableLike),
) -> Result<Result<(), Refusal>> {
    crate::node::edit(&node_file(tree, node), |document| {
        let Some(entry) = table_mut(document, vocabulary)
            .get_mut(id)
            .and_then(TomlItem::as_table_like_mut)
        else {
            return Err(Refusal::Invalid(format!("no `{id}` declared in `{node}`")));
        };
        change(entry);
        Ok(())
    })
}

/// Changes the name of an entry declared at `node`.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses an unknown
/// entry or an empty name.
pub fn set_name(
    tree: &Tree,
    node: &NodePath,
    vocabulary: Vocabulary,
    id: &str,
    name: &str,
) -> Result<Result<(), Refusal>> {
    if let Err(refusal) = check_name(vocabulary, name) {
        return Ok(Err(refusal));
    }
    change(tree, node, vocabulary, id, |entry| {
        entry.insert("name", value(name.trim()));
    })
}

/// Sets the description of an entry declared at `node`; an empty one
/// removes it.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses an unknown
/// entry.
pub fn set_description(
    tree: &Tree,
    node: &NodePath,
    vocabulary: Vocabulary,
    id: &str,
    description: &str,
) -> Result<Result<(), Refusal>> {
    change(tree, node, vocabulary, id, |entry| {
        set_text(entry, "description", Some(description));
    })
}

/// Renames `old` to `new` in the `vocabulary` of `node`'s `node.toml` only.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses a bad or taken
/// id, or an unknown entry.
pub fn rename(
    tree: &Tree,
    node: &NodePath,
    vocabulary: Vocabulary,
    old: &str,
    new: &str,
) -> Result<Result<(), Refusal>> {
    if !is_id(new) {
        return Ok(Err(bad_id(vocabulary, new)));
    }
    crate::node::edit(&node_file(tree, node), |document| {
        let table = table_mut(document, vocabulary);
        if table.contains_key(new) {
            return Err(Refusal::Invalid(format!(
                "`{new}` is already declared in `{node}`"
            )));
        }
        let Some(entry) = table.remove(old) else {
            return Err(Refusal::Invalid(format!("no `{old}` declared in `{node}`")));
        };
        table.insert(new, entry);
        Ok(())
    })
}

/// Removes `id` from the `vocabulary` of `node`, unless `users` still name
/// it.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses an unknown or
/// still named entry.
pub fn remove(
    tree: &Tree,
    node: &NodePath,
    vocabulary: Vocabulary,
    id: &str,
    users: Vec<String>,
) -> Result<Result<(), Refusal>> {
    if !users.is_empty() {
        return Ok(Err(Refusal::Used(users)));
    }
    crate::node::edit(&node_file(tree, node), |document| {
        if table_mut(document, vocabulary).remove(id).is_none() {
            return Err(Refusal::Invalid(format!("no `{id}` declared in `{node}`")));
        }
        Ok(())
    })
}

/// Replaces `old` by `new` in the list `key` of the header of the item file
/// `file`.
///
/// # Errors
///
/// Fails when the file cannot be read or written.
pub fn rewrite_header(file: &Path, key: &str, old: &str, new: &str) -> Result<()> {
    let text =
        std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
    let document = Document::parse(&text);
    let Header::Present(mut header) = document.header else {
        return Ok(());
    };
    if let Some(Value::Sequence(list)) = header.get_mut(key) {
        for entry in list.iter_mut() {
            if entry.as_str() == Some(old) {
                *entry = Value::String(new.to_owned());
            }
        }
    }
    std::fs::write(file, render(&header, &document.body)?)
        .with_context(|| format!("writing {}", file.display()))
}

/// Renames the items of `items`: `old` becomes `new` in their header key
/// `key`; returns their references.
///
/// # Errors
///
/// Fails when a file cannot be read or written.
pub fn rewrite_items(items: &[&Item], key: &str, old: &str, new: &str) -> Result<Vec<String>> {
    let mut rewritten = Vec::new();
    for item in items {
        rewrite_header(&item.file, key, old, new)?;
        rewritten.extend(item.reference());
    }
    Ok(rewritten)
}

/// Reads the string list `key` of a TOML table-like, empty when absent.
pub fn string_list(entry: &dyn TableLike, key: &str) -> Vec<String> {
    entry
        .get(key)
        .and_then(TomlItem::as_array)
        .map(|array| {
            array
                .iter()
                .filter_map(|value| value.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Writes `ids` as the string list `key` of a TOML table-like; an empty list
/// removes the key.
pub fn set_string_list(entry: &mut dyn TableLike, key: &str, ids: &[String]) {
    if ids.is_empty() {
        entry.remove(key);
        return;
    }
    let array: toml_edit::Array = ids.iter().map(String::as_str).collect();
    crate::node::set_value(entry, key, toml_edit::Value::Array(array));
}

/// Unit tests of the shared rules.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_has_an_optional_group() {
        for id in ["member", "penelope", "hermes:admin", "user:rh", "a-1:b-2"] {
            assert!(is_id(id), "{id}");
        }
        for id in [
            "", "Member", "1a", "hermes:", ":admin", "a:b:c", "a b", "a_b",
        ] {
            assert!(!is_id(id), "{id}");
        }
    }
}
