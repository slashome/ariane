//! `ariane people`: the directory of the people an item may wait for
//! (`[people.<handle>]` of `node.toml`, ADR-0015).
//!
//! People are declared where a node binds a tracker, and inherited by its
//! sub-nodes. This module lists them with how many items wait for each, and
//! changes them while keeping items true to them: a renamed handle is
//! rewritten in every key of an item that names a person — `waiting_for`,
//! `asked_to`, `asked_by` and `claimed_by` ([`PERSON_KEYS`]), and in the
//! holders of `history` (ADR-0045 §5), an agent never being a handle; a person still awaited, or still holding a task, is not
//! removed — the items are listed instead, for the owner to settle. A name or
//! a tracker id changes no item. `node.toml` is edited in
//! place, comments and order kept.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use serde::Serialize;
use toml_edit::{DocumentMut, Item as TomlItem, Table, value};
use yaml_serde::Value;

use crate::cli::{PeopleArgs, PeopleCommand};
use crate::item::{Document, Header, render};
use crate::node::FILE as NODE_FILE;
use crate::status::history;
use crate::tree::{Item, NodePath, Tree};

/// One person as listed: where declared, and who waits for them.
#[derive(Debug, Serialize)]
pub struct Entry {
    pub handle: String,
    pub name: String,
    pub monday: Option<i64>,
    /// References of the items that wait for this person.
    pub awaited_by: Vec<String>,
    /// References of the tasks this person holds (`claimed_by`).
    pub holds: Vec<String>,
}

/// A node that declares a tracker, with the people it declares.
#[derive(Debug, Serialize)]
pub struct Directory {
    pub node: NodePath,
    /// The tracker kind and account, such as `monday` and `hermes-express`.
    pub tracker: Option<String>,
    pub account: Option<String>,
    pub people: Vec<Entry>,
}

/// Whether `handle` matches `^[a-z][a-z0-9-]*$` (SPEC.md §1.5).
pub fn is_handle(handle: &str) -> bool {
    let mut chars = handle.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The header keys whose values are handles of `[people]`, alone or in a
/// list: whom an item waits for, whom a question is asked to and by, who holds
/// a task.
pub const PERSON_KEYS: [&str; 4] = ["waiting_for", "asked_to", "asked_by", "claimed_by"];

/// The items within `node` whose `key` names `handle` as declared at `node`:
/// a sub-node that redeclares the handle has its own person.
fn naming<'a>(tree: &'a Tree, node: &'a NodePath, handle: &str, key: &str) -> Vec<&'a Item> {
    tree.items_within(Some(node))
        .filter(|item| names(item, key, handle))
        .filter(|item| declarer(tree, &item.node, handle).as_ref() == Some(node))
        .collect()
}

/// Whether the header key `key` of `item` names `handle`, as a string or in a
/// list.
fn names(item: &Item, key: &str, handle: &str) -> bool {
    item.document.text(key) == Some(handle) || item.document.texts(key).contains(&handle)
}

/// The items within `node` that wait for `handle` as declared at `node`.
fn waiting_for<'a>(tree: &'a Tree, node: &'a NodePath, handle: &str) -> Vec<&'a Item> {
    naming(tree, node, handle, "waiting_for")
}

/// The tasks within `node` that `handle`, as declared at `node`, holds.
fn holding<'a>(tree: &'a Tree, node: &'a NodePath, handle: &str) -> Vec<&'a Item> {
    naming(tree, node, handle, "claimed_by")
}

/// The items within `node` that name `handle`, as declared at `node`, in any
/// of [`PERSON_KEYS`] or as a holder in `history`, each once, in the order
/// of the tree.
fn named_anywhere<'a>(tree: &'a Tree, node: &'a NodePath, handle: &str) -> Vec<&'a Item> {
    tree.items_within(Some(node))
        .filter(|item| {
            PERSON_KEYS.iter().any(|key| names(item, key, handle))
                || item
                    .document
                    .mapping()
                    .is_some_and(|header| history::names_holder(header, handle))
        })
        .filter(|item| declarer(tree, &item.node, handle).as_ref() == Some(node))
        .collect()
}

/// The nearest node, from `node` up, that declares `handle`.
fn declarer(tree: &Tree, node: &NodePath, handle: &str) -> Option<NodePath> {
    node.ancestors_from_root()
        .into_iter()
        .rev()
        .find(|ancestor| {
            tree.configs
                .files
                .get(ancestor)
                .is_some_and(|file| file.people.contains_key(handle))
        })
}

/// Whether an ancestor of `node`, the root included but `node` itself
/// excluded, also declares `handle`: removing it from `node` would then
/// leave every item that waits for it pointing at that ancestor's person
/// instead, still valid (SPEC.md §1.5 "nearest declaration wins").
fn declared_above(tree: &Tree, node: &NodePath, handle: &str) -> bool {
    let ancestors = node.ancestors_from_root();
    ancestors[..ancestors.len().saturating_sub(1)]
        .iter()
        .any(|ancestor| {
            tree.configs
                .files
                .get(ancestor)
                .is_some_and(|file| file.people.contains_key(handle))
        })
}

/// The nodes that declare a tracker, or people, within `scope`, with their people.
pub fn list(tree: &Tree, scope: Option<&NodePath>) -> Vec<Directory> {
    tree.configs
        .files
        .iter()
        .filter(|(node, file)| {
            (file.tracker.is_some() || !file.people.is_empty())
                && scope.is_none_or(|scope| node.is_within(scope) || scope.is_within(node))
        })
        .map(|(node, file)| {
            let field = |key: &str| {
                file.tracker
                    .as_ref()
                    .and_then(|tracker| tracker.get(key))
                    .and_then(toml::Value::as_str)
                    .map(str::to_owned)
            };
            Directory {
                node: node.clone(),
                tracker: field("kind"),
                account: field("account"),
                people: file
                    .people
                    .iter()
                    .map(|(handle, person)| Entry {
                        handle: handle.clone(),
                        name: person.name.clone(),
                        monday: person.ids.get("monday").and_then(toml::Value::as_integer),
                        awaited_by: waiting_for(tree, node, handle)
                            .into_iter()
                            .filter_map(Item::reference)
                            .collect(),
                        holds: holding(tree, node, handle)
                            .into_iter()
                            .filter_map(Item::reference)
                            .collect(),
                    })
                    .collect(),
            }
        })
        .collect()
}

/// What can be changed about a person.
#[derive(Debug, Default, Clone)]
pub struct Change {
    pub name: Option<String>,
    /// `Some(None)` removes the monday id.
    pub monday: Option<Option<i64>>,
}

/// Why a change was refused.
#[derive(Debug, PartialEq)]
pub enum Refusal {
    /// The request is malformed: a bad handle, an unknown node or person.
    Invalid(String),
    /// The person is still awaited by the items of `awaited`, or still holds
    /// the tasks of `held`; at least one is not empty.
    InUse {
        awaited: Vec<String>,
        held: Vec<String>,
    },
}

impl Refusal {
    /// Every item that keeps the person in use, awaited first, each once.
    pub fn items(&self) -> Vec<String> {
        match self {
            Refusal::Invalid(_) => Vec::new(),
            Refusal::InUse { awaited, held } => {
                let mut items = awaited.clone();
                items.extend(held.iter().filter(|item| !awaited.contains(item)).cloned());
                items
            }
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::Invalid(message) => f.write_str(message),
            Refusal::InUse { awaited, held } => {
                let mut reasons = Vec::new();
                if !awaited.is_empty() {
                    reasons.push(format!(
                        "still awaited by {}: take them out of waiting, or wait for someone else, first",
                        awaited.join(", ")
                    ));
                }
                if !held.is_empty() {
                    reasons.push(format!(
                        "still holds {}: `ariane unclaim <ref> --force` releases each, first",
                        held.join(", ")
                    ));
                }
                f.write_str(&reasons.join("; "))
            }
        }
    }
}

/// The `node.toml` of `node`.
fn node_file(tree: &Tree, node: &NodePath) -> PathBuf {
    tree.node_dir(node).join(NODE_FILE)
}

fn people_table(document: &mut DocumentMut) -> &mut Table {
    if !document.contains_table("people") {
        let mut table = Table::new();
        table.set_implicit(true);
        document.insert("people", TomlItem::Table(table));
    }
    document["people"]
        .as_table_mut()
        .expect("people is a table")
}

/// Declares a person at `node`.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses a bad handle, an
/// unknown node, or a handle already declared there.
pub fn add(
    tree: &Tree,
    node: &NodePath,
    handle: &str,
    name: &str,
    monday: Option<i64>,
) -> Result<Result<(), Refusal>> {
    if !is_handle(handle) {
        return Ok(Err(Refusal::Invalid(format!(
            "`{handle}` is not a handle: lower case letters, digits and `-`, starting with a letter"
        ))));
    }
    if name.trim().is_empty() {
        return Ok(Err(Refusal::Invalid("a person needs a name".to_owned())));
    }
    if !tree.node_dir(node).is_dir() {
        return Ok(Err(Refusal::Invalid(format!("`{node}` is not a node"))));
    }
    crate::node::edit(&node_file(tree, node), |document| {
        let people = people_table(document);
        if people.contains_key(handle) {
            return Err(Refusal::Invalid(format!(
                "`{handle}` is already declared in `{node}`"
            )));
        }
        let mut person = Table::new();
        person.insert("name", value(name.trim()));
        if let Some(id) = monday {
            person.insert("monday", value(id));
        }
        people.insert(handle, TomlItem::Table(person));
        Ok(())
    })
}

/// Changes the name or the monday id of a person declared at `node`.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses an unknown person.
pub fn set(
    tree: &Tree,
    node: &NodePath,
    handle: &str,
    change: &Change,
) -> Result<Result<(), Refusal>> {
    crate::node::edit(&node_file(tree, node), |document| {
        let people = people_table(document);
        let Some(person) = people.get_mut(handle).and_then(TomlItem::as_table_like_mut) else {
            return Err(Refusal::Invalid(format!(
                "no `{handle}` declared in `{node}`"
            )));
        };
        if let Some(name) = &change.name {
            if name.trim().is_empty() {
                return Err(Refusal::Invalid("a person needs a name".to_owned()));
            }
            person.insert("name", value(name.trim()));
        }
        match change.monday {
            Some(Some(id)) => {
                person.insert("monday", value(id));
            }
            Some(None) => {
                person.remove("monday");
            }
            None => {}
        }
        Ok(())
    })
}

/// Renames a handle declared at `node`, in `node.toml` and in every
/// [`PERSON_KEYS`] of every item that names that person; returns the items
/// rewritten.
///
/// # Errors
///
/// Fails when a file cannot be read or written; refuses a bad or taken handle,
/// or an unknown person.
pub fn rename(
    tree: &Tree,
    node: &NodePath,
    old: &str,
    new: &str,
) -> Result<Result<Vec<String>, Refusal>> {
    if !is_handle(new) {
        return Ok(Err(Refusal::Invalid(format!(
            "`{new}` is not a handle: lower case letters, digits and `-`, starting with a letter"
        ))));
    }
    let items = named_anywhere(tree, node, old);
    let renamed = crate::node::edit(&node_file(tree, node), |document| {
        let people = people_table(document);
        if people.contains_key(new) {
            return Err(Refusal::Invalid(format!(
                "`{new}` is already declared in `{node}`"
            )));
        }
        let Some(person) = people.remove(old) else {
            return Err(Refusal::Invalid(format!("no `{old}` declared in `{node}`")));
        };
        people.insert(new, person);
        Ok(())
    })?;
    if let Err(refusal) = renamed {
        return Ok(Err(refusal));
    }
    let mut rewritten = Vec::new();
    for item in items {
        replace_handle(&item.file, old, new)?;
        rewritten.extend(item.reference());
    }
    Ok(Ok(rewritten))
}

/// Replaces `old` by `new` in every [`PERSON_KEYS`] of the item file `file`,
/// whether the key holds a string or a list, and in the holders of its
/// `history`.
fn replace_handle(file: &Path, old: &str, new: &str) -> Result<()> {
    let text =
        std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
    let document = Document::parse(&text);
    let Header::Present(mut header) = document.header else {
        return Ok(());
    };
    for key in PERSON_KEYS {
        match header.get_mut(key) {
            Some(Value::Sequence(list)) => {
                for entry in list.iter_mut() {
                    if entry.as_str() == Some(old) {
                        *entry = Value::String(new.to_owned());
                    }
                }
            }
            Some(entry) if entry.as_str() == Some(old) => {
                *entry = Value::String(new.to_owned());
            }
            _ => {}
        }
    }
    history::rename_holder(&mut header, old, new);
    std::fs::write(file, render(&header, &document.body)?)
        .with_context(|| format!("writing {}", file.display()))
}

/// Removes a person declared at `node`, unless items still wait for them or
/// tasks are still held by them, and no ancestor declares the same handle to
/// fall back on.
///
/// # Errors
///
/// Fails when `node.toml` cannot be read or written; refuses an unknown
/// person, or one still awaited or holding a task without such a fallback.
pub fn remove(tree: &Tree, node: &NodePath, handle: &str) -> Result<Result<(), Refusal>> {
    if !declared_above(tree, node, handle) {
        let references = |items: Vec<&Item>| -> Vec<String> {
            items.into_iter().filter_map(Item::reference).collect()
        };
        let awaited = references(waiting_for(tree, node, handle));
        let held = references(holding(tree, node, handle));
        if !awaited.is_empty() || !held.is_empty() {
            return Ok(Err(Refusal::InUse { awaited, held }));
        }
    }
    crate::node::edit(&node_file(tree, node), |document| {
        if people_table(document).remove(handle).is_none() {
            return Err(Refusal::Invalid(format!(
                "no `{handle}` declared in `{node}`"
            )));
        }
        Ok(())
    })
}

/// Runs `ariane people`.
///
/// # Errors
///
/// Fails when a file cannot be read or written, or a change is refused.
pub fn run(tree: &Tree, args: &PeopleArgs, scope: Option<&NodePath>) -> Result<ExitCode> {
    let outcome = match &args.command {
        None => {
            let directories = list(tree, scope);
            if args.json {
                println!("{}", serde_json::to_string_pretty(&directories)?);
            } else {
                for directory in &directories {
                    println!(
                        "{}  {}",
                        directory.node,
                        directory.account.as_deref().unwrap_or("")
                    );
                    for person in &directory.people {
                        let monday = person
                            .monday
                            .map(|id| format!("  monday:{id}"))
                            .unwrap_or_default();
                        let awaited = if person.awaited_by.is_empty() {
                            String::new()
                        } else {
                            format!("  awaited by {}", person.awaited_by.join(", "))
                        };
                        println!("  {:12} {}{monday}{awaited}", person.handle, person.name);
                    }
                }
            }
            return Ok(ExitCode::SUCCESS);
        }
        Some(PeopleCommand::Add {
            node,
            handle,
            name,
            monday,
        }) => add(tree, &NodePath::new(node), handle, name, *monday),
        Some(PeopleCommand::Set {
            node,
            handle,
            name,
            monday,
            no_monday,
        }) => set(
            tree,
            &NodePath::new(node),
            handle,
            &Change {
                name: name.clone(),
                monday: if *no_monday {
                    Some(None)
                } else {
                    monday.map(Some)
                },
            },
        ),
        Some(PeopleCommand::Rename { node, handle, to }) => {
            rename(tree, &NodePath::new(node), handle, to).map(|outcome| {
                outcome.map(|items| {
                    if !items.is_empty() {
                        println!("rewrote {}", items.join(", "));
                    }
                })
            })
        }
        Some(PeopleCommand::Remove { node, handle }) => remove(tree, &NodePath::new(node), handle),
        Some(PeopleCommand::Find { .. }) => unreachable!("answered before loading the tree"),
    }?;
    match outcome {
        Ok(()) => Ok(ExitCode::SUCCESS),
        Err(refusal) => bail!("{refusal}"),
    }
}

/// Unit tests of the directory and of its changes.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::fixture::Repo;

    fn sample() -> Repo {
        let repo = Repo::new();
        repo.write(
            "hermes/node.toml",
            "# the team\n[tracker]\nkind = \"monday\"\naccount = \"acme\"\nboard = 1\n\n[people.apollo]\nname = \"Apollo\"\nmonday = 42 # Apollo's id\n",
        )
        .write("hermes/lib/tasks/T1-a.md", "---\nariane: 3\nnode: hermes/lib\nid: T1\ntitle: A\nstatus: waiting\nwaiting_for: [apollo]\nwaiting_on: review\n---\n# A\n")
        .write("hermes/lib/tasks/T2-b.md", "---\nariane: 3\nnode: hermes/lib\nid: T2\ntitle: B\nstatus: todo\n---\n");
        repo
    }

    #[test]
    fn the_directory_lists_tracker_nodes_and_who_awaits_whom() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let directories = list(&tree, None);
        assert_eq!(directories.len(), 1);
        assert_eq!(directories[0].account.as_deref(), Some("acme"));
        assert_eq!(directories[0].people[0].handle, "apollo");
        assert_eq!(directories[0].people[0].monday, Some(42));
        assert_eq!(directories[0].people[0].awaited_by, ["hermes/lib#T1"]);
        assert_eq!(list(&tree, Some(&NodePath::new("hermes/lib"))).len(), 1);
        assert!(list(&tree, Some(&NodePath::new("other"))).is_empty());
    }

    #[test]
    fn adding_and_setting_keep_the_file_and_check_their_input() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let hermes = NodePath::new("hermes");
        add(&tree, &hermes, "pythia", "Pythia", None)
            .unwrap()
            .unwrap();
        assert!(matches!(
            add(&tree, &hermes, "pythia", "D", None).unwrap(),
            Err(Refusal::Invalid(_))
        ));
        assert!(matches!(
            add(&tree, &hermes, "Bad Handle", "X", None).unwrap(),
            Err(Refusal::Invalid(_))
        ));
        set(
            &tree,
            &hermes,
            "pythia",
            &Change {
                name: Some("Pythia D.".to_owned()),
                monday: Some(Some(7)),
            },
        )
        .unwrap()
        .unwrap();
        set(
            &tree,
            &hermes,
            "apollo",
            &Change {
                monday: Some(None),
                ..Change::default()
            },
        )
        .unwrap()
        .unwrap();
        let text = std::fs::read_to_string(repo.root().join("tree/hermes/node.toml")).unwrap();
        assert!(text.starts_with("# the team\n"), "{text}");
        let tree = Tree::load(repo.root()).unwrap();
        let people = &tree.configs.effective(&hermes).people;
        assert_eq!(people["pythia"].name, "Pythia D.");
        assert_eq!(people["pythia"].ids["monday"].as_integer(), Some(7));
        assert!(!people["apollo"].ids.contains_key("monday"));
    }

    #[test]
    fn renaming_rewrites_the_items_and_removing_refuses_while_awaited() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let hermes = NodePath::new("hermes");
        assert_eq!(
            remove(&tree, &hermes, "apollo").unwrap(),
            Err(Refusal::InUse {
                awaited: vec!["hermes/lib#T1".to_owned()],
                held: Vec::new(),
            })
        );
        assert_eq!(
            rename(&tree, &hermes, "apollo", "aloxias")
                .unwrap()
                .unwrap(),
            ["hermes/lib#T1"]
        );
        let task =
            std::fs::read_to_string(repo.root().join("tree/hermes/lib/tasks/T1-a.md")).unwrap();
        assert!(task.contains("waiting_for:\n- aloxias\n"), "{task}");
        let tree = Tree::load(repo.root()).unwrap();
        let unknown = crate::doctor::diagnose(&tree, None, false)
            .into_iter()
            .filter(|finding| serde_json::to_value(finding.severity).unwrap() == "error")
            .count();
        assert_eq!(unknown, 0);
        repo.write(
            "hermes/lib/tasks/T1-a.md",
            "---\nariane: 3\nnode: hermes/lib\nid: T1\ntitle: A\nstatus: todo\n---\n",
        );
        let tree = Tree::load(repo.root()).unwrap();
        remove(&tree, &hermes, "aloxias").unwrap().unwrap();
        let tree = Tree::load(repo.root()).unwrap();
        assert!(tree.configs.effective(&hermes).people.is_empty());
    }

    #[test]
    fn renaming_follows_questions_and_claims_and_leaves_agents_alone() {
        let repo = sample();
        repo.write(
            "hermes/lib/questions/Q1-q.md",
            "---\nariane: 3\nnode: hermes/lib\nid: Q1\ntitle: Q\nstatus: open\nasked_to:\n- apollo\nasked_by: apollo\n---\n# Q\n",
        )
        .write(
            "hermes/lib/questions/Q2-q.md",
            "---\nariane: 3\nnode: hermes/lib\nid: Q2\ntitle: Q\nstatus: open\nasked_to:\n- apollo\nasked_by: agent\n---\n# Q\n",
        )
        .write(
            "hermes/lib/tasks/T3-c.md",
            "---\nariane: 3\nnode: hermes/lib\nid: T3\ntitle: C\nstatus: in_progress\nclaimed_by: apollo\n---\n# C\n",
        )
        .write(
            "hermes/lib/tasks/T4-d.md",
            "---\nariane: 3\nnode: hermes/lib\nid: T4\ntitle: D\nstatus: in_progress\nclaimed_by: agent:apollo\n---\n# D\n",
        );
        let tree = Tree::load(repo.root()).unwrap();
        let rewritten = rename(&tree, &NodePath::new("hermes"), "apollo", "aloxias")
            .unwrap()
            .unwrap();
        assert_eq!(
            rewritten,
            [
                "hermes/lib#Q1",
                "hermes/lib#Q2",
                "hermes/lib#T1",
                "hermes/lib#T3"
            ]
        );
        let read = |file: &str| {
            std::fs::read_to_string(repo.root().join("tree/hermes/lib").join(file)).unwrap()
        };
        assert!(
            read("questions/Q1-q.md").contains("asked_to:\n- aloxias\nasked_by: aloxias\n"),
            "{}",
            read("questions/Q1-q.md")
        );
        assert!(read("questions/Q2-q.md").contains("asked_by: agent\n"));
        assert!(read("tasks/T3-c.md").contains("claimed_by: aloxias\n"));
        assert!(read("tasks/T4-d.md").contains("claimed_by: agent:apollo\n"));
        let tree = Tree::load(repo.root()).unwrap();
        let errors: Vec<_> = crate::doctor::diagnose(&tree, None, false)
            .into_iter()
            .filter(|finding| serde_json::to_value(finding.severity).unwrap() == "error")
            .collect();
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn renaming_rewrites_the_holders_of_the_history_even_of_a_task_no_longer_held() {
        let repo = sample();
        repo.write(
            "hermes/lib/tasks/T3-c.md",
            "---\nariane: 3\nnode: hermes/lib\nid: T3\ntitle: C\nstatus: done\nhistory:\n- 2026-12-01T09:00+01:00 in_progress apollo\n- 2026-12-02T09:00+01:00 in_progress agent:apollo\n- 2026-12-03T09:00+01:00 done\n---\n# C\n",
        );
        let tree = Tree::load(repo.root()).unwrap();
        let rewritten = rename(&tree, &NodePath::new("hermes"), "apollo", "aloxias")
            .unwrap()
            .unwrap();
        assert!(
            rewritten.contains(&"hermes/lib#T3".to_owned()),
            "{rewritten:?}"
        );
        let text =
            std::fs::read_to_string(repo.root().join("tree/hermes/lib/tasks/T3-c.md")).unwrap();
        assert_eq!(
            Document::parse(&text).texts("history"),
            [
                "2026-12-01T09:00+01:00 in_progress aloxias",
                "2026-12-02T09:00+01:00 in_progress agent:apollo",
                "2026-12-03T09:00+01:00 done"
            ]
        );
        let tree = Tree::load(repo.root()).unwrap();
        assert_eq!(crate::doctor::diagnose(&tree, None, false), []);
    }

    #[test]
    fn removing_refuses_while_the_person_holds_a_task_and_names_it() {
        let repo = sample();
        repo.write(
            "hermes/lib/tasks/T1-a.md",
            "---\nariane: 3\nnode: hermes/lib\nid: T1\ntitle: A\nstatus: in_progress\nclaimed_by: apollo\n---\n# A\n",
        );
        let tree = Tree::load(repo.root()).unwrap();
        let hermes = NodePath::new("hermes");
        let refusal = remove(&tree, &hermes, "apollo").unwrap().unwrap_err();
        assert_eq!(
            refusal,
            Refusal::InUse {
                awaited: Vec::new(),
                held: vec!["hermes/lib#T1".to_owned()],
            }
        );
        assert_eq!(refusal.items(), ["hermes/lib#T1"]);
        assert!(
            refusal.to_string().contains("still holds hermes/lib#T1"),
            "{refusal}"
        );
        let tree = Tree::load(repo.root()).unwrap();
        assert!(
            tree.configs
                .effective(&hermes)
                .people
                .contains_key("apollo")
        );
        repo.write(
            "hermes/lib/tasks/T1-a.md",
            "---\nariane: 3\nnode: hermes/lib\nid: T1\ntitle: A\nstatus: waiting\nwaiting_for: [apollo]\nwaiting_on: review\nclaimed_by: apollo\n---\n# A\n",
        );
        let tree = Tree::load(repo.root()).unwrap();
        let both = remove(&tree, &hermes, "apollo").unwrap().unwrap_err();
        assert_eq!(both.items(), ["hermes/lib#T1"]);
        assert!(
            both.to_string().contains("still awaited by")
                && both.to_string().contains("still holds"),
            "{both}"
        );
    }

    #[test]
    fn removing_a_handle_shadowed_at_a_child_succeeds_while_the_root_still_declares_it() {
        let repo = sample();
        repo.write(
            "hermes/lib/node.toml",
            "[people.apollo]\nname = \"Apollo at lib\"\n",
        );
        let tree = Tree::load(repo.root()).unwrap();
        let lib = NodePath::new("hermes/lib");
        let hermes = NodePath::new("hermes");
        assert_eq!(declarer(&tree, &lib, "apollo"), Some(lib.clone()));
        assert_eq!(
            waiting_for(&tree, &lib, "apollo")
                .into_iter()
                .filter_map(Item::reference)
                .collect::<Vec<_>>(),
            ["hermes/lib#T1"]
        );
        remove(&tree, &lib, "apollo").unwrap().unwrap();
        let tree = Tree::load(repo.root()).unwrap();
        assert_eq!(declarer(&tree, &lib, "apollo"), Some(hermes.clone()));
        assert_eq!(tree.configs.effective(&lib).people["apollo"].name, "Apollo");
        let errors = crate::doctor::diagnose(&tree, None, false)
            .into_iter()
            .filter(|finding| serde_json::to_value(finding.severity).unwrap() == "error")
            .count();
        assert_eq!(errors, 0);
        assert_eq!(
            remove(&tree, &hermes, "apollo").unwrap(),
            Err(Refusal::InUse {
                awaited: vec!["hermes/lib#T1".to_owned()],
                held: Vec::new(),
            })
        );
    }
}
