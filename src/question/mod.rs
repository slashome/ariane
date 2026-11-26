//! The question kind (SPEC.md §1.3 "Questions", ADR-0031): one decision put
//! to someone, never work. `ariane tasks`, `show` and `search` already read
//! a question through the kind-generic code; this module holds what is
//! unique to it: `ariane questions` lists them, [`ask::run`] creates one and
//! [`answer::run`] records its answer, offering to plan the tasks it leads
//! to.
//!
//! Both commands write a fresh item file, which no command did before: a
//! header built in the canonical key order of SPEC.md §1.3 ([`header`]), a
//! file name of the next free id of its kind in the node and a slug of its
//! title ([`write_new_item`]), the way `ariane migrate` numbers ids and
//! `ariane fix` names files.

pub mod answer;
pub mod ask;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use serde::Serialize;
use yaml_serde::{Mapping, Value};

use crate::cli::QuestionsArgs;
use crate::item::{self, Document, Header, Kind};
use crate::relations;
use crate::schema;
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

/// Builds a fresh header mapping in the canonical key order of SPEC.md §1.3:
/// `entries` must already be in that order, and only the keys whose value is
/// `Some` are written.
fn header(entries: Vec<(&str, Option<Value>)>) -> Mapping {
    let mut mapping = Mapping::new();
    for (key, value) in entries {
        if let Some(value) = value {
            mapping.insert(Value::String(key.to_owned()), value);
        }
    }
    mapping
}

/// The next `count` free ids of `kind` in `node`, in order: the highest
/// number already used after the kind's prefix, archived items included,
/// then one more each (SPEC.md §1.4), the way `ariane migrate` numbers new
/// ids. Asking for several at once lets a single command create more than
/// one item without repeating an id the loaded tree does not know about yet.
fn next_ids(tree: &Tree, node: &NodePath, kind: Kind, count: usize) -> Vec<String> {
    let prefix = schema::id_prefix(kind);
    let mut next = tree
        .items_within(Some(node))
        .filter(|item| item.node == *node)
        .filter_map(Item::id)
        .filter_map(|id| id.strip_prefix(prefix)?.parse::<u32>().ok())
        .max()
        .unwrap_or(0)
        + 1;
    (0..count)
        .map(|_| {
            let id = format!("{prefix}{next}");
            next += 1;
            id
        })
        .collect()
}

/// The next free id of `kind` in `node` (see [`next_ids`]).
fn next_id(tree: &Tree, node: &NodePath, kind: Kind) -> String {
    next_ids(tree, node, kind, 1).remove(0)
}

/// A lower-case, hyphenated slug of `title`, for the file name: common Latin
/// accented letters folded to their plain form, every other run of
/// characters that are not a letter or a digit becomes one `-`, trimmed at
/// both ends; `item` when nothing is left.
fn slug(title: &str) -> String {
    let mut slug = String::new();
    let mut last_was_dash = true;
    for ch in title.chars() {
        for folded in fold(ch).chars() {
            if folded.is_ascii_alphanumeric() {
                slug.push(folded.to_ascii_lowercase());
                last_was_dash = false;
            } else if !last_was_dash {
                slug.push('-');
                last_was_dash = true;
            }
        }
    }
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        "item".to_owned()
    } else {
        slug.to_owned()
    }
}

/// `ch`'s plain letters, the common Latin accents it folds to (French,
/// Spanish, German) — `é` and `è` to `e`, `œ` to `oe`, and so on — or `ch`
/// itself, unfolded.
fn fold(ch: char) -> String {
    match ch {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => {
            "a".to_owned()
        }
        'ç' | 'Ç' => "c".to_owned(),
        'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => "e".to_owned(),
        'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => "i".to_owned(),
        'ñ' | 'Ñ' => "n".to_owned(),
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' => "o".to_owned(),
        'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => "u".to_owned(),
        'œ' | 'Œ' => "oe".to_owned(),
        'æ' | 'Æ' => "ae".to_owned(),
        other => other.to_string(),
    }
}

/// `target`'s reference as written from `from`: its bare id within the same
/// node, `<node>#<id>` across nodes, matching how a person writes it by hand
/// (SPEC.md §1.4).
fn short_reference(target: &Item, from: &NodePath) -> Option<String> {
    if target.node == *from {
        target.id().map(str::to_owned)
    } else {
        target.reference()
    }
}

/// Writes a new item file of `kind` in `node`, at `<id>-<slug of title>.md`
/// under its item directory, creating it if needed.
///
/// # Errors
///
/// Fails when the directory cannot be created, the header cannot be
/// rendered, or the file cannot be written.
fn write_new_item(
    tree: &Tree,
    node: &NodePath,
    kind: Kind,
    id: &str,
    title: &str,
    header: Mapping,
) -> Result<PathBuf> {
    let dir_name = kind
        .dir_name()
        .with_context(|| format!("{kind:?} has no item directory"))?;
    let dir = tree.node_dir(node).join(dir_name);
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    let file = dir.join(format!("{id}-{}.md", slug(title)));
    let text = item::render(&header, "")?;
    std::fs::write(&file, text).with_context(|| format!("writing {}", file.display()))?;
    Ok(file)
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

/// Unit tests of listing, id allocation and slugs.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::fixture::Repo;

    fn question_item(node: &str, id: &str, status: &str, extra: &str) -> String {
        format!(
            "---\nariane: 2\nnode: {node}\nid: {id}\ntitle: Title {id}\nstatus: {status}\nasked_to: [slashome]\n{extra}---\n"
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
                "---\nariane: 2\nnode: p\nid: T1\ntitle: T1\nstatus: todo\ndepends_on: [Q1]\n---\n",
            );
        let tree = Tree::load(repo.root()).unwrap();
        let rows = rows(&tree, None, None, None);
        assert_eq!(rows[0].blocks, ["p#T1"]);
    }

    #[test]
    fn the_next_id_follows_the_highest_already_used_archived_included() {
        let repo = Repo::new();
        repo.write("p/questions/Q3-a.md", "---\nid: Q3\n---\n")
            .write("p/archives/questions/Q5-b.md", "---\nid: Q5\n---\n")
            .write("q/questions/Q1-c.md", "---\nid: Q1\n---\n");
        let tree = Tree::load(repo.root()).unwrap();
        assert_eq!(next_id(&tree, &NodePath::new("p"), Kind::Question), "Q6");
        assert_eq!(next_id(&tree, &NodePath::new("q"), Kind::Question), "Q2");
        assert_eq!(next_id(&tree, &NodePath::new("r"), Kind::Question), "Q1");
        assert_eq!(
            next_ids(&tree, &NodePath::new("r"), Kind::Task, 3),
            ["T1", "T2", "T3"]
        );
    }

    #[test]
    fn a_slug_folds_accents_and_collapses_punctuation() {
        assert_eq!(
            slug("Comment identifier une entité ?"),
            "comment-identifier-une-entite"
        );
        assert_eq!(slug("Déjà vu : où, quand ?"), "deja-vu-ou-quand");
        assert_eq!(slug("!!!"), "item");
    }
}
