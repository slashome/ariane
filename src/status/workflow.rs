//! Renaming and removing a status of a node's workflow (SPEC.md §1.5
//! *Changing a workflow*, ADR-0008 §6).
//!
//! Both change the `[[workflow]]` of the `node.toml` that declares it and
//! every task, story and epic that uses the status, archived ones included,
//! in the node and in the descendants that inherit its workflow. A rename
//! keeps every status in its category, so nothing else follows but the lines
//! of `history` that name it, rewritten; a removal
//! moves the items into another status as [`super::change`] moves any item:
//! the keys of waiting, the closing date, the holder, the line of `history`,
//! and the question a drop asks of the dependents.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Serialize;
use toml_edit::{ArrayOfTables, DocumentMut, Item as TomlItem, value};

use super::change::{self, Answers, Move, Plan, Refusal};
use super::history;
use crate::item::{self, Document, Header, Kind};
use crate::node::{Category, FILE as NODE_FILE};
use crate::schema;
use crate::tree::{Item, NodePath, Tree};

/// What a rename or a removal wrote.
#[derive(Debug, Default, Serialize)]
pub struct Outcome {
    /// The `node.toml` changed, from the root of the repository.
    pub node_file: PathBuf,
    /// The items whose status changed, by `<node>#<id>`.
    pub items: Vec<String>,
    /// For a removal, the plan of the items moved and of their dependents.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<Plan>,
}

/// Renames the status `old` of the workflow `node` declares to `new`, in its
/// `node.toml` and in every item that uses it.
///
/// # Errors
///
/// Returns a [`Refusal`] and writes nothing for a node that does not declare
/// its workflow, an unknown `old`, or a `new` that is not a status id or is
/// taken. Fails when a file cannot be read or written.
pub fn rename(
    tree: &Tree,
    node: &NodePath,
    old: &str,
    new: &str,
) -> Result<Result<Outcome, Refusal>> {
    if let Err(refusal) = declarer(tree, node).and_then(|statuses| {
        if !statuses.iter().any(|status| status == old) {
            return Err(unknown(node, old, &statuses));
        }
        if !schema::is_option_id(new) {
            return Err(Refusal::Invalid(format!(
                "`{new}` is not a status id: lower case letters, digits and `-`, starting with a letter"
            )));
        }
        if statuses.iter().any(|status| status == new) {
            return Err(Refusal::Invalid(format!(
                "`{new}` is already a status of the workflow of `{node}`"
            )));
        }
        Ok(())
    }) {
        return Ok(Err(refusal));
    }
    let users = naming(tree, node, old);
    let mut texts = Vec::new();
    for item in &users {
        let text = std::fs::read_to_string(&item.file)
            .with_context(|| format!("reading {}", item.file.display()))?;
        let rewritten = if item.document.text("status") == Some(old) {
            item::set_scalar_line(&text, "status", Some(new))
        } else {
            Some(text)
        };
        let Some(rewritten) = rewritten else {
            return Ok(Err(Refusal::Invalid(format!(
                "{} has no front-matter to rewrite",
                item.relative.display()
            ))));
        };
        texts.push((item, rename_in_history(&rewritten, old, new)?));
    }
    let node_file = tree.node_dir(node).join(NODE_FILE);
    let edited = crate::node::edit(&node_file, |document| {
        let entry = entry(document, old).ok_or_else(|| unknown(node, old, &[]))?;
        entry.insert("id", value(new));
        Ok::<(), Refusal>(())
    })?;
    if let Err(refusal) = edited {
        return Ok(Err(refusal));
    }
    let mut items = Vec::new();
    for (item, text) in texts {
        std::fs::write(&item.file, text)
            .with_context(|| format!("writing {}", item.file.display()))?;
        items.extend(item.reference());
    }
    Ok(Ok(Outcome {
        node_file: relative(tree, &node_file),
        items,
        plan: None,
    }))
}

/// Removes the status `id` from the workflow `node` declares, moving every
/// item that uses it into `into`.
///
/// # Errors
///
/// Returns a [`Refusal`] and writes nothing for a node that does not declare
/// its workflow, an unknown `id` or `into`, the last status of the workflow,
/// a status still in use without `into`, an archived item `into` would
/// reopen, or a move [`change::plan`] refuses. Fails when a file cannot be
/// read or written.
pub fn remove(
    tree: &Tree,
    node: &NodePath,
    id: &str,
    into: Option<&str>,
    answers: &Answers,
    today: &str,
) -> Result<Result<Outcome, Refusal>> {
    let statuses = match declarer(tree, node) {
        Ok(statuses) => statuses,
        Err(refusal) => return Ok(Err(refusal)),
    };
    if !statuses.iter().any(|status| status == id) {
        return Ok(Err(unknown(node, id, &statuses)));
    }
    if statuses.len() == 1 {
        return Ok(Err(Refusal::Invalid(format!(
            "`{id}` is the last status of the workflow of `{node}`: a workflow needs one"
        ))));
    }
    let users = using(tree, node, id);
    let plan = match into {
        Some(into) if into == id => {
            return Ok(Err(Refusal::Invalid(format!(
                "`--into {into}` is the status being removed"
            ))));
        }
        Some(into) if !statuses.iter().any(|status| status == into) => {
            return Ok(Err(unknown(node, into, &statuses)));
        }
        Some(into) => {
            let reopened = reopened(tree, node, &users, into);
            if !reopened.is_empty() {
                return Ok(Err(Refusal::Invalid(format!(
                    "`{into}` is not a closed status, and these archived items use `{id}`: {}",
                    reopened.join(", ")
                ))));
            }
            let moves = users
                .iter()
                .map(|item| Move {
                    item,
                    status: into.to_owned(),
                    wait: None,
                })
                .collect();
            match change::plan(tree, moves, answers, today)? {
                Ok(plan) => Some(plan),
                Err(refusal) => return Ok(Err(refusal)),
            }
        }
        None if !users.is_empty() => {
            let references: Vec<String> =
                users.iter().filter_map(|item| item.reference()).collect();
            return Ok(Err(Refusal::Invalid(format!(
                "`{id}` is still used by {}: say where they go with `--into <status>`",
                references.join(", ")
            ))));
        }
        None => None,
    };
    let node_file = tree.node_dir(node).join(NODE_FILE);
    let edited = crate::node::edit(&node_file, |document| {
        let entries = workflow(document).ok_or_else(|| unknown(node, id, &[]))?;
        let position = entries
            .iter()
            .position(|entry| entry.get("id").and_then(TomlItem::as_str) == Some(id))
            .ok_or_else(|| unknown(node, id, &[]))?;
        entries.remove(position);
        Ok::<(), Refusal>(())
    })?;
    if let Err(refusal) = edited {
        return Ok(Err(refusal));
    }
    if let Some(plan) = &plan {
        plan.write()?;
    }
    Ok(Ok(Outcome {
        node_file: relative(tree, &node_file),
        items: users.iter().filter_map(|item| item.reference()).collect(),
        plan,
    }))
}

/// The status ids of the workflow `node` declares in its own `node.toml`;
/// a refusal naming the node to change when it inherits its workflow or uses
/// the default one.
fn declarer(tree: &Tree, node: &NodePath) -> Result<Vec<String>, Refusal> {
    if let Some(workflow) = tree
        .configs
        .files
        .get(node)
        .and_then(|file| file.workflow.as_ref())
    {
        return Ok(workflow.iter().map(|status| status.id.clone()).collect());
    }
    let shown = if node.is_home() {
        "the home node"
    } else {
        node.as_str()
    };
    Err(Refusal::Invalid(
        match tree.configs.effective(node).workflow_from {
            Some(from) => format!(
                "{shown} inherits its workflow from `{}`: change it there",
                if from.is_home() {
                    "the home node"
                } else {
                    from.as_str()
                }
            ),
            None => format!(
                "{shown} uses the default workflow: declare a `[[workflow]]` in its node.toml first"
            ),
        },
    ))
}

/// A refusal naming a status the workflow of `node` does not have.
fn unknown(node: &NodePath, id: &str, statuses: &[String]) -> Refusal {
    if statuses.is_empty() {
        Refusal::Invalid(format!("no status `{id}` in the workflow of `{node}`"))
    } else {
        Refusal::Invalid(format!(
            "no status `{id}` in the workflow of `{node}` ({})",
            statuses.join(", ")
        ))
    }
}

/// The text of an item file once the status `old` is renamed `new` in the
/// lines of its `history` (ADR-0045 §5); the text as it is when no line
/// names `old`.
fn rename_in_history(text: &str, old: &str, new: &str) -> Result<String> {
    let document = Document::parse(text);
    let Header::Present(mut header) = document.header else {
        return Ok(text.to_owned());
    };
    if !history::rename_status(&mut header, old, new) {
        return Ok(text.to_owned());
    }
    item::render(&header, &document.body)
}

/// The tasks, stories and epics, archived ones included, under the workflow
/// `node` declares, that name the status `id` in `status` or in a line of
/// their `history`.
fn naming<'a>(tree: &'a Tree, node: &NodePath, id: &str) -> Vec<&'a Item> {
    tree.items
        .iter()
        .filter(|item| matches!(item.kind, Kind::Task | Kind::Story | Kind::Epic))
        .filter(|item| {
            item.document.text("status") == Some(id)
                || item
                    .document
                    .mapping()
                    .is_some_and(|header| history::names_status(header, id))
        })
        .filter(|item| tree.configs.effective(&item.node).workflow_from.as_ref() == Some(node))
        .collect()
}

/// The tasks, stories and epics, archived ones included, that write `id` in
/// `status` under the workflow `node` declares.
fn using<'a>(tree: &'a Tree, node: &NodePath, id: &str) -> Vec<&'a Item> {
    tree.items
        .iter()
        .filter(|item| matches!(item.kind, Kind::Task | Kind::Story | Kind::Epic))
        .filter(|item| item.document.text("status") == Some(id))
        .filter(|item| tree.configs.effective(&item.node).workflow_from.as_ref() == Some(node))
        .collect()
}

/// The archived items of `users` that the status `into` would take out of
/// the `done` and `dropped` categories.
fn reopened(tree: &Tree, node: &NodePath, users: &[&Item], into: &str) -> Vec<String> {
    let closed = tree
        .configs
        .category(node, into)
        .is_some_and(Category::is_closed);
    if closed {
        return Vec::new();
    }
    users
        .iter()
        .filter(|item| item.archived)
        .filter_map(|item| item.reference())
        .collect()
}

/// The `[[workflow]]` entries of `document`.
fn workflow(document: &mut DocumentMut) -> Option<&mut ArrayOfTables> {
    document
        .get_mut("workflow")
        .and_then(TomlItem::as_array_of_tables_mut)
}

/// The `[[workflow]]` entry of `document` whose id is `id`.
fn entry<'d>(document: &'d mut DocumentMut, id: &str) -> Option<&'d mut toml_edit::Table> {
    workflow(document)?
        .iter_mut()
        .find(|entry| entry.get("id").and_then(TomlItem::as_str) == Some(id))
}

/// `file` from the root of the repository.
fn relative(tree: &Tree, file: &Path) -> PathBuf {
    file.strip_prefix(&tree.root).unwrap_or(file).to_path_buf()
}

/// Unit tests of the renames and removals of a status.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::status::change::Answer;
    use crate::tree::fixture::Repo;

    const WORKFLOW: &str = "# the team's flow\n[[workflow]]\nid = \"todo\"\nlabel = \"To do\"\ncategory = \"todo\"\n\n[[workflow]]\nid = \"doing\"\nlabel = \"Doing\"\ncategory = \"in_progress\"\n\n[[workflow]]\nid = \"done\"\nlabel = \"Done\" # shipped\ncategory = \"done\"\n\n[[workflow]]\nid = \"dropped\"\nlabel = \"Dropped\"\ncategory = \"dropped\"\n";

    fn task(node: &str, id: &str, status: &str, extra: &str) -> String {
        format!(
            "---\nariane: 3\nnode: {node}\nid: {id}\ntitle: Task {id}\nstatus: {status}\n{extra}---\n\nBody.\n"
        )
    }

    fn sample() -> Repo {
        let repo = Repo::new();
        repo.write("hermes/node.toml", WORKFLOW)
            .write(
                "hermes/tasks/T1-a.md",
                &task("hermes", "T1", "doing", "claimed_by: agent:s1\n"),
            )
            .write(
                "hermes/tasks/T2-b.md",
                &task("hermes", "T2", "todo", "depends_on:\n- T1\n"),
            )
            .write(
                "hermes/archives/tasks/T3-c.md",
                &task("hermes", "T3", "done", "closed: 2030-01-01\n"),
            )
            .write(
                "hermes/courier/tasks/T1-d.md",
                &task("hermes/courier", "T1", "done", "closed: 2030-01-02\n"),
            )
            .write(
                "hermes/own/node.toml",
                "[[workflow]]\nid = \"done\"\nlabel = \"Done\"\ncategory = \"done\"\n",
            )
            .write(
                "hermes/own/tasks/T1-e.md",
                &task("hermes/own", "T1", "done", ""),
            )
            .write("delphi/tasks/T1-f.md", &task("delphi", "T1", "done", ""));
        repo
    }

    fn read(repo: &Repo, relative: &str) -> String {
        std::fs::read_to_string(repo.root().join("tree").join(relative)).unwrap()
    }

    #[test]
    fn a_rename_rewrites_the_declaration_and_every_item_under_it_archives_included() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let outcome = rename(&tree, &NodePath::new("hermes"), "done", "shipped")
            .unwrap()
            .unwrap();
        assert_eq!(outcome.items, ["hermes#T3", "hermes/courier#T1"]);
        let file = read(&repo, "hermes/node.toml");
        assert!(file.starts_with("# the team's flow\n"));
        assert!(file.contains("id = \"shipped\"\nlabel = \"Done\" # shipped\n"));
        assert!(
            read(&repo, "hermes/archives/tasks/T3-c.md")
                .contains("status: shipped\nclosed: 2030-01-01\n")
        );
        assert!(read(&repo, "hermes/courier/tasks/T1-d.md").contains("status: shipped"));
        assert!(read(&repo, "hermes/own/tasks/T1-e.md").contains("status: done"));
        assert!(read(&repo, "delphi/tasks/T1-f.md").contains("status: done"));
    }

    #[test]
    fn a_rename_is_refused_where_the_workflow_is_not_declared_or_the_ids_do_not_fit() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let refused =
            |node: &str, old: &str, new: &str| match rename(&tree, &NodePath::new(node), old, new)
                .unwrap()
            {
                Err(Refusal::Invalid(message)) => message,
                other => panic!("expected a refusal, got {other:?}"),
            };
        assert!(
            refused("hermes/courier", "done", "x").contains("inherits its workflow from `hermes`")
        );
        assert!(refused("delphi", "done", "x").contains("default workflow"));
        assert!(refused("hermes", "shipped", "x").contains("no status `shipped`"));
        assert!(refused("hermes", "done", "todo").contains("already a status"));
        assert!(refused("hermes", "done", "Done").contains("not a status id"));
        assert!(read(&repo, "hermes/node.toml").contains("id = \"done\""));
    }

    #[test]
    fn a_removal_needs_somewhere_for_its_items_to_go() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let hermes = NodePath::new("hermes");
        let used = remove(
            &tree,
            &hermes,
            "doing",
            None,
            &Answers::default(),
            "2030-05-01",
        )
        .unwrap();
        assert!(matches!(used, Err(Refusal::Invalid(message)) if message.contains("hermes#T1")));
        let itself = remove(
            &tree,
            &hermes,
            "doing",
            Some("doing"),
            &Answers::default(),
            "2030-05-01",
        )
        .unwrap();
        assert!(itself.is_err());
        let reopen = remove(
            &tree,
            &hermes,
            "done",
            Some("todo"),
            &Answers::default(),
            "2030-05-01",
        )
        .unwrap();
        assert!(matches!(reopen, Err(Refusal::Invalid(message)) if message.contains("hermes#T3")));
        let last = remove(
            &tree,
            &NodePath::new("hermes/own"),
            "done",
            Some("done"),
            &Answers::default(),
            "2030-05-01",
        )
        .unwrap();
        assert!(matches!(last, Err(Refusal::Invalid(message)) if message.contains("last status")));
        assert!(read(&repo, "hermes/node.toml").contains("id = \"doing\""));
    }

    #[test]
    fn a_removal_moves_its_items_with_the_rules_of_a_status_change() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let outcome = remove(
            &tree,
            &NodePath::new("hermes"),
            "doing",
            Some("todo"),
            &Answers::default(),
            "2030-05-01",
        )
        .unwrap()
        .unwrap();
        assert_eq!(outcome.items, ["hermes#T1"]);
        assert!(!read(&repo, "hermes/node.toml").contains("id = \"doing\""));
        let moved = read(&repo, "hermes/tasks/T1-a.md");
        assert!(moved.contains("status: todo"));
        assert!(!moved.contains("claimed_by"));
    }

    #[test]
    fn a_removal_into_a_dropped_status_asks_about_the_dependents() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        let hermes = NodePath::new("hermes");
        let unanswered = remove(
            &tree,
            &hermes,
            "doing",
            Some("dropped"),
            &Answers::default(),
            "2030-05-01",
        )
        .unwrap();
        assert!(
            matches!(unanswered, Err(Refusal::Unanswered(dependents)) if dependents[0].reference == "hermes#T2")
        );
        assert!(read(&repo, "hermes/node.toml").contains("id = \"doing\""));
        let answers = Answers {
            all: Some(Answer::Remove),
            ..Answers::default()
        };
        remove(
            &tree,
            &hermes,
            "doing",
            Some("dropped"),
            &answers,
            "2030-05-01",
        )
        .unwrap()
        .unwrap();
        assert!(!read(&repo, "hermes/tasks/T2-b.md").contains("depends_on"));
        assert!(read(&repo, "hermes/tasks/T1-a.md").contains("status: dropped"));
    }

    #[test]
    fn an_unused_status_is_removed_without_into() {
        let repo = sample();
        let tree = Tree::load(repo.root()).unwrap();
        remove(
            &tree,
            &NodePath::new("hermes"),
            "dropped",
            None,
            &Answers::default(),
            "2030-05-01",
        )
        .unwrap()
        .unwrap();
        assert!(!read(&repo, "hermes/node.toml").contains("dropped"));
    }
}
