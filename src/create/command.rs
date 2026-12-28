//! `ariane new`: creates a task, a story, an epic, a reflexion or a
//! ressource (SPEC.md §1.3 *Creating an item*), the keys without an option of
//! their own given as `ariane set` reads them ([`crate::set`]). The item is built in memory,
//! checked as `ariane doctor` checks it among the items of its node, and
//! written only when nothing is refused; it is never committed.

use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result};
use serde_json::json;
use yaml_serde::{Mapping, Value};

use crate::cli::NewArgs;
use crate::closed;
use crate::doctor::Finding;
use crate::item::{self, Document, Kind};
use crate::node::Category;
use crate::relations::Index;
use crate::release::declare;
use crate::schema::{self, REFLEXION_STATUSES};
use crate::set::{Assignment, Caller, Target, apply, owner};
use crate::tree::{Item, NodePath, Tree};

/// The status a new reflexion takes when none is asked for.
const REFLEXION_INITIAL: &str = "open";

/// Why an item is not created, said to the caller.
struct Refusal(String);

/// What `ariane new` is about to write: the item, as the tree will read it.
struct Candidate {
    item: Item,
    text: String,
    notices: Vec<String>,
}

/// Runs `ariane new`: refuses with the reason, writing nothing, or writes
/// the item and prints its reference.
///
/// # Errors
///
/// Fails when the body cannot be read from standard input, the header cannot
/// be rendered, or the file cannot be written.
pub fn run(mut tree: Tree, args: &NewArgs) -> Result<ExitCode> {
    let body = read_body(args.body.as_deref())?;
    let candidate = match prepare(&tree, args, &body)? {
        Ok(candidate) => candidate,
        Err(refusal) => return refused(&refusal, args.json),
    };
    let node = candidate.item.node.clone();
    let file = candidate.item.file.clone();
    let relative = candidate.item.relative.clone();
    let text = candidate.text.clone();
    let reference = candidate.item.reference().unwrap_or_default();
    let id = candidate.item.id().unwrap_or_default().to_owned();
    let notices = candidate.notices;
    tree.items.push(candidate.item);
    let findings = crate::doctor::findings_on(&tree, &node, &file);
    let (blocking, warnings): (Vec<&Finding>, Vec<&Finding>) = findings
        .iter()
        .partition(|finding| crate::set::blocks(finding));
    if !blocking.is_empty() {
        let reasons: Vec<&str> = blocking
            .iter()
            .map(|finding| finding.message.as_str())
            .collect();
        return refused(&Refusal(reasons.join("; ")), args.json);
    }
    crate::create::write_file(&file, &text)?;
    let path = relative.to_string_lossy().into_owned();
    let warnings: Vec<&str> = notices
        .iter()
        .map(String::as_str)
        .chain(warnings.iter().map(|finding| finding.message.as_str()))
        .collect();
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "reference": reference,
                "id": id,
                "path": path,
                "warnings": warnings,
            }))?
        );
    } else {
        println!("{reference} created: {path}");
        for warning in &warnings {
            eprintln!("ariane: warning: {warning}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Says why nothing was created ([`crate::set::refused`]); exits `1`.
///
/// # Errors
///
/// Fails only if the JSON cannot be written.
fn refused(refusal: &Refusal, json: bool) -> Result<ExitCode> {
    crate::set::refused(&refusal.0, json)
}

/// The body to write: the text of `--body`, standard input for `-`, framed
/// by one blank line after the header and a final newline; empty without
/// one or when it is blank.
///
/// # Errors
///
/// Fails when standard input cannot be read.
fn read_body(raw: Option<&str>) -> Result<String> {
    let text = match raw {
        None => return Ok(String::new()),
        Some("-") => {
            let mut text = String::new();
            std::io::stdin()
                .read_to_string(&mut text)
                .context("reading the body from standard input")?;
            text
        }
        Some(text) => text.to_owned(),
    };
    let text = text.trim_matches(|ch| ch == '\n' || ch == '\r');
    if text.trim().is_empty() {
        Ok(String::new())
    } else {
        Ok(format!("\n{text}\n"))
    }
}

/// The node `raw` names: `.` or an empty string for the home node, a path
/// under `tree/` otherwise, its trailing `/` dropped.
fn node_of(raw: &str) -> NodePath {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed == "." {
        NodePath::default()
    } else {
        NodePath::new(trimmed)
    }
}

/// Builds the item `args` describe, refusing what can be told before
/// `doctor` reads it.
///
/// # Errors
///
/// Fails when the header cannot be rendered.
fn prepare(tree: &Tree, args: &NewArgs, body: &str) -> Result<Result<Candidate, Refusal>> {
    let node = node_of(&args.node);
    if !tree.node_dir(&node).is_dir() {
        return Ok(Err(Refusal(format!("`{}` is not a node", args.node))));
    }
    let kind = args.kind;
    match kind {
        Kind::Task | Kind::Story | Kind::Epic | Kind::Reflexion | Kind::Ressource => {}
        Kind::Question => {
            return Ok(Err(Refusal(
                "a question is created with `ariane ask`".to_owned(),
            )));
        }
        Kind::Unknown => {
            return Ok(Err(Refusal(
                "say which kind: task, story, epic, reflexion or ressource".to_owned(),
            )));
        }
    }
    let title = args.title.trim();
    if title.is_empty() {
        return Ok(Err(Refusal("the title is empty".to_owned())));
    }
    let status = match status_of(tree, &node, kind, args.status.as_deref()) {
        Ok(status) => status,
        Err(refusal) => return Ok(Err(refusal)),
    };
    if let Some(size) = args.size
        && !schema::SIZES.contains(&size)
    {
        return Ok(Err(Refusal(format!(
            "`--size {size}` is not a size: 1, 2, 3, 5, 8 or 13"
        ))));
    }
    let index = Index::new(tree);
    let parent = match &args.parent {
        Some(raw) => match index.resolve(raw, &node) {
            Some(target) => crate::create::short_reference(target, &node),
            None => {
                return Ok(Err(Refusal(format!(
                    "`--parent {raw}` points to no existing item"
                ))));
            }
        },
        None => None,
    };
    let mut depends_on: Vec<String> = Vec::new();
    for raw in &args.depends_on {
        let Some(target) = index.resolve(raw, &node) else {
            return Ok(Err(Refusal(format!(
                "`--depends-on {raw}` points to no existing item"
            ))));
        };
        if let Some(reference) = crate::create::short_reference(target, &node)
            && !depends_on.contains(&reference)
        {
            depends_on.push(reference);
        }
    }

    let id = crate::create::next_id(tree, &node, kind);
    let file = crate::create::new_item_file(tree, &node, kind, &id, title)?;
    if file.exists() {
        return Ok(Err(Refusal(format!(
            "{} already exists",
            relative(tree, &file).display()
        ))));
    }
    let closes = status
        .as_deref()
        .is_some_and(|status| category(tree, &node, kind, status) == Some(Category::Done));
    let text_value = |text: &str| Value::String(text.to_owned());
    let list = |entries: &[String]| {
        (!entries.is_empty())
            .then(|| Value::Sequence(entries.iter().map(|e| text_value(e)).collect()))
    };
    let mut header = Mapping::new();
    let entries: Vec<(&str, Option<Value>)> = vec![
        ("ariane", Some(Value::from(item::SCHEMA_VERSION))),
        ("node", Some(text_value(node.as_str()))),
        ("id", Some(text_value(&id))),
        ("title", Some(text_value(title))),
        ("status", status.as_deref().map(text_value)),
        ("type", args.item_type.as_deref().map(text_value)),
        ("parent", parent.as_deref().map(text_value)),
        ("depends_on", list(&depends_on)),
        ("size", args.size.map(Value::from)),
        ("impact", args.impact.as_deref().map(text_value)),
        ("priority", args.priority.as_deref().map(text_value)),
        ("created", Some(text_value(&closed::today()))),
        ("closed", closes.then(|| text_value(&closed::today()))),
        ("release", args.release.as_deref().map(text_value)),
        ("refs", list(&args.refs)),
    ];
    for (key, value) in entries {
        item::set_key(&mut header, key, value);
    }
    let effective = tree.configs.effective(&node);
    let target = Target {
        node: &node,
        fields: &effective.fields,
        index: &index,
    };
    let reference = format!("{}#{id}", node.as_str());
    let mut notices = Vec::new();
    for raw in &args.set {
        let assignment = match Assignment::parse(raw) {
            Ok(assignment) => assignment,
            Err(reason) => return Ok(Err(Refusal(reason))),
        };
        if let Some(reason) = owner(&assignment.key, &reference, Caller::New) {
            return Ok(Err(Refusal(reason)));
        }
        match apply(&mut header, &assignment, &target) {
            Ok(notice) => notices.extend(notice),
            Err(reason) => return Ok(Err(Refusal(reason))),
        }
    }
    let text = crate::create::new_item_text(header, kind, body)?;
    let candidate = Item {
        node: node.clone(),
        kind,
        archived: false,
        legacy: false,
        relative: relative(tree, &file),
        file,
        document: Document::parse(&text),
    };
    if args.release.is_some()
        && let Err(refusal) = declare::check_assignable(tree, &candidate, args.release.as_deref())
    {
        return Ok(Err(Refusal(refusal.to_string())));
    }
    Ok(Ok(Candidate {
        item: candidate,
        text,
        notices,
    }))
}

/// The status of the new item: `asked` when the kind's vocabulary has it,
/// the kind's initial status otherwise; `None` for a ressource, which has
/// none.
fn status_of(
    tree: &Tree,
    node: &NodePath,
    kind: Kind,
    asked: Option<&str>,
) -> Result<Option<String>, Refusal> {
    if kind == Kind::Ressource {
        return match asked {
            Some(_) => Err(Refusal("a ressource has no status".to_owned())),
            None => Ok(None),
        };
    }
    if kind == Kind::Reflexion {
        return match asked {
            None => Ok(Some(REFLEXION_INITIAL.to_owned())),
            Some(status) if REFLEXION_STATUSES.contains(&status) => Ok(Some(status.to_owned())),
            Some(status) => Err(Refusal(format!(
                "`{status}` is not a status of a reflexion ({})",
                REFLEXION_STATUSES.join(", ")
            ))),
        };
    }
    let effective = tree.configs.effective(node);
    match asked {
        None => Ok(Some(crate::create::initial_status(&effective))),
        Some(status) if effective.workflow.iter().any(|entry| entry.id == status) => {
            Ok(Some(status.to_owned()))
        }
        Some(status) => Err(Refusal(format!(
            "`{status}` is not a status of the workflow of `{node}` ({})",
            effective
                .workflow
                .iter()
                .map(|entry| entry.id.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

/// The category of `status` in the workflow of `node`, for a task, a story
/// or an epic; `None` for another kind.
fn category(tree: &Tree, node: &NodePath, kind: Kind, status: &str) -> Option<Category> {
    if !matches!(kind, Kind::Task | Kind::Story | Kind::Epic) {
        return None;
    }
    tree.configs
        .effective(node)
        .workflow
        .iter()
        .find(|entry| entry.id == status)
        .map(|entry| entry.category)
}

/// `file` relative to the root of the content repository.
fn relative(tree: &Tree, file: &std::path::Path) -> PathBuf {
    file.strip_prefix(&tree.root).unwrap_or(file).to_path_buf()
}
