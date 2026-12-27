//! The question kind (SPEC.md §1.3 "Questions", ADR-0031): one decision put
//! to someone, never work. `ariane tasks`, `show` and `search` already read
//! a question through the kind-generic code; this module holds what is
//! unique to it: `ariane questions` lists them, [`ask::run`] creates one and
//! [`answer::run`] records its answer, offering to plan the tasks it leads
//! to.
//!
//! Both commands write a fresh item file through [`crate::create`], which
//! `ariane new` shares.

pub mod answer;
pub mod ask;

use std::path::Path;
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use serde::Serialize;
use yaml_serde::Value;

use crate::cli::QuestionsArgs;
use crate::item::{self, Document, Header, Kind};
use crate::relations;
use crate::tree::{Item, NodePath, Tree};

/// One option of a question, as listed (SPEC.md §1.3).
#[derive(Debug, Clone, Serialize)]
pub struct Choice {
    pub id: String,
    pub label: String,
    pub summary: Option<String>,
}

/// One question as listed by `ariane questions`, and as serialized with `--json`.
#[derive(Debug, Serialize)]
pub struct Row<'a> {
    pub node: &'a NodePath,
    pub id: Option<&'a str>,
    /// `<node>#<id>`, the reference that reads the same from any node.
    pub reference: Option<String>,
    pub title: Option<&'a str>,
    pub status: Option<&'a str>,
    /// Handles of the people who must answer, from the node's `[people]`.
    pub asked_to: Vec<&'a str>,
    /// The handle who needs the answer, or `agent`.
    pub asked_by: Option<&'a str>,
    pub created: Option<&'a str>,
    pub options: Vec<Choice>,
    /// The `id` of the recommended option.
    pub recommended: Option<&'a str>,
    /// The `id` of the option chosen, or free text without options.
    pub answer: Option<&'a str>,
    pub answered: Option<&'a str>,
    /// The items the answer produced, as `<node>#<id>`.
    pub outcome: Vec<String>,
    /// The story or the epic this question shows with, as `<node>#<id>`.
    pub parent: Option<String>,
    /// The items that depend on this question, as `<node>#<id>`: what it
    /// blocks (ADR-0031).
    pub blocks: Vec<String>,
    pub refs: Vec<&'a str>,
    pub path: String,
}

/// Builds the row of one question.
pub fn row<'a>(tree: &'a Tree, item: &'a Item) -> Row<'a> {
    let document = &item.document;
    let options = document
        .mapping()
        .and_then(|mapping| mapping.get("options"))
        .and_then(Value::as_sequence)
        .map(|entries| entries.iter().filter_map(choice).collect())
        .unwrap_or_default();
    let blocks = relations::of(tree, item)
        .dependents
        .into_iter()
        .filter_map(|row| row.reference)
        .collect();
    Row {
        node: &item.node,
        id: document.text("id"),
        reference: item.reference(),
        title: document.text("title"),
        status: document.text("status"),
        asked_to: document.texts("asked_to"),
        asked_by: document.text("asked_by"),
        created: document.text("created"),
        options,
        recommended: document.text("recommended"),
        answer: document.text("answer"),
        answered: document.text("answered"),
        outcome: relations::refs(item, "outcome"),
        parent: relations::parent(item),
        blocks,
        refs: document.texts("refs"),
        path: item.relative.to_string_lossy().into_owned(),
    }
}

/// One `options` entry read back as a [`Choice`]; `None` when it is not a
/// mapping with at least `id` and `label`, which `doctor` already reports.
fn choice(entry: &Value) -> Option<Choice> {
    let entry = entry.as_mapping()?;
    Some(Choice {
        id: entry.get("id")?.as_str()?.to_owned(),
        label: entry.get("label")?.as_str()?.to_owned(),
        summary: entry
            .get("summary")
            .and_then(Value::as_str)
            .map(str::to_owned),
    })
}

/// Where a question's status places it in the listing: open first, then
/// answered, then dropped, unknown statuses last.
fn rank(status: Option<&str>) -> u8 {
    match status {
        Some("open") => 0,
        Some("answered") => 1,
        Some("dropped") => 2,
        _ => 3,
    }
}

/// The questions of `scope` (every node when `None`), archived ones left
/// out, filtered by `status` and `asked_to` when given: open first, then by
/// node path, then by id in natural order.
pub fn rows<'a>(
    tree: &'a Tree,
    scope: Option<&'a NodePath>,
    status: Option<&str>,
    asked_to: Option<&str>,
) -> Vec<Row<'a>> {
    let mut rows: Vec<Row> = tree
        .items_within(scope)
        .filter(|item| item.kind == Kind::Question && !item.archived)
        .filter(|item| status.is_none_or(|status| item.document.text("status") == Some(status)))
        .filter(|item| {
            asked_to.is_none_or(|handle| item.document.texts("asked_to").contains(&handle))
        })
        .map(|item| row(tree, item))
        .collect();
    rows.sort_by(|a, b| {
        rank(a.status)
            .cmp(&rank(b.status))
            .then_with(|| a.node.cmp(b.node))
            .then_with(|| crate::rank::compare_ids(a.id, b.id))
    });
    rows
}

/// Runs `ariane questions`.
///
/// # Errors
///
/// Fails only if the rows cannot be serialized to JSON.
pub fn run(tree: &Tree, args: &QuestionsArgs, scope: Option<&NodePath>) -> Result<ExitCode> {
    let rows = rows(
        tree,
        scope,
        args.status.as_deref(),
        args.asked_to.as_deref(),
    );
    if args.json {
        println!("{}", serde_json::to_string_pretty(&rows)?);
    } else {
        print_table(&rows);
    }
    Ok(ExitCode::SUCCESS)
}

/// Prints the rows as one line each, followed by a count.
fn print_table(rows: &[Row]) {
    for row in rows {
        let to = row.asked_to.join(", ");
        let recommended = row
            .recommended
            .map(|id| format!(", recommends {id}"))
            .unwrap_or_default();
        let blocks = if row.blocks.is_empty() {
            String::new()
        } else {
            format!(", blocks {}", row.blocks.join(", "))
        };
        println!(
            "{}  {}  {:8}  {}  asked to {to} since {}{recommended}{blocks}",
            row.node,
            row.id.unwrap_or("-"),
            row.status.unwrap_or("-"),
            row.title.unwrap_or("-"),
            row.created.unwrap_or("-"),
        );
    }
    println!("\n{} questions", rows.len());
}

/// Adds `reference` to the `depends_on` of the item file `file`, already
/// there skipped (ADR-0031 "Blocking", `ariane ask --blocks`).
///
/// # Errors
///
/// Fails when the file cannot be read or written, or has no readable header.
fn add_depends_on(file: &Path, reference: &str) -> Result<()> {
    let text =
        std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
    let document = Document::parse(&text);
    let Header::Present(mut header) = document.header else {
        bail!("{} has no readable front-matter", file.display());
    };
    crate::work::append(&mut header, "depends_on", &[reference.to_owned()])?;
    std::fs::write(file, item::render(&header, &document.body)?)
        .with_context(|| format!("writing {}", file.display()))
}

/// Unit tests of listing questions.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::fixture::Repo;

    fn question_item(node: &str, id: &str, status: &str, extra: &str) -> String {
        format!(
            "---\nariane: 3\nnode: {node}\nid: {id}\ntitle: Title {id}\nstatus: {status}\nasked_to: [slashome]\n{extra}---\n"
        )
    }

    #[test]
    fn questions_list_open_first_then_by_node_and_id() {
        let repo = Repo::new();
        repo.write(
            "p/node.toml",
            "[people.slashome]\nname = \"slashome\"\n[people.apollo]\nname = \"Apollo\"\n",
        )
        .write(
            "p/questions/Q2-b.md",
            &question_item("p", "Q2", "answered", "answer: yes\nanswered: 2026-11-26\n"),
        )
        .write("p/questions/Q1-a.md", &question_item("p", "Q1", "open", ""))
        .write(
            "p/questions/Q3-c.md",
            &question_item("p", "Q3", "open", "asked_to: [apollo]\n")
                .replace("asked_to: [slashome]\n", ""),
        );
        let tree = Tree::load(repo.root()).unwrap();
        let all = rows(&tree, None, None, None);
        let ids: Vec<_> = all.iter().map(|row| row.id).collect();
        assert_eq!(ids, [Some("Q1"), Some("Q3"), Some("Q2")]);
        let mine = rows(&tree, None, None, Some("apollo"));
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].id, Some("Q3"));
        let answered = rows(&tree, None, Some("answered"), None);
        assert_eq!(answered.len(), 1);
        assert_eq!(answered[0].id, Some("Q2"));
    }

    #[test]
    fn a_question_blocks_what_depends_on_it() {
        let repo = Repo::new();
        repo.write("p/node.toml", "[people.slashome]\nname = \"slashome\"\n")
            .write("p/questions/Q1-a.md", &question_item("p", "Q1", "open", ""))
            .write(
                "p/tasks/T1-a.md",
                "---\nariane: 3\nnode: p\nid: T1\ntitle: T1\nstatus: todo\ndepends_on: [Q1]\n---\n",
            );
        let tree = Tree::load(repo.root()).unwrap();
        let rows = rows(&tree, None, None, None);
        assert_eq!(rows[0].blocks, ["p#T1"]);
    }
}
