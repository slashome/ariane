//! `ariane set`: changes keys of an existing item's header (SPEC.md §1.3
//! *Changing a key*). The new header is built in memory, checked as
//! `ariane doctor` checks it among the items of its node, and written only
//! when it brings no error the item did not already have; a new `title`
//! renames the file after it, the links to it rewritten as `ariane fix`
//! rewrites them. It is never committed.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use serde_json::json;
use yaml_serde::{Mapping, Value};

use super::{Assignment, Caller, Target, apply, blocks, owner, refused};
use crate::cli::SetArgs;
use crate::doctor::Finding;
use crate::item::{self, Document};
use crate::relations::Index;
use crate::tree::{NodePath, Tree};

/// What `ariane set` is about to write.
struct Change {
    /// The index of the item in the tree.
    position: usize,
    /// The item's reference, `<node>#<id>`.
    reference: String,
    /// The node holding the item.
    node: NodePath,
    /// The item's file.
    file: PathBuf,
    /// The item's file from the root of the content repository.
    path: String,
    /// The text of the file once changed.
    text: String,
    /// Each key changed, in the new header's order then the removed ones,
    /// with its new value, `None` when removed.
    changed: Vec<(String, Option<Value>)>,
    /// The file the item takes when its title changes its name.
    renamed: Option<PathBuf>,
    /// What the pairs warn about without refusing, such as an entry `-=`
    /// did not find.
    notices: Vec<String>,
}

/// The file renamed after a new title, and the links rewritten for it.
struct Renaming {
    /// The new path, from the root of the content repository.
    path: String,
    /// Each file whose links to the item were rewritten, with how many.
    rewritten: std::collections::BTreeMap<String, usize>,
    /// The files that still mention the former name in prose.
    mentioned: Vec<String>,
}

/// Runs `ariane set`: refuses with the reason, writing nothing, or writes the
/// item and prints what changed.
///
/// # Errors
///
/// Fails when the header cannot be rendered or the file cannot be written.
pub fn run(mut tree: Tree, args: &SetArgs, here: Option<&NodePath>) -> Result<ExitCode> {
    let change = match prepare(&tree, args, here)? {
        Ok(change) => change,
        Err(reason) => return refused(&reason, args.json),
    };
    if change.changed.is_empty() {
        return report(&change, &[], None, args.json);
    }
    let before = crate::doctor::findings_on(&tree, &change.node, &change.file);
    tree.items[change.position].document = Document::parse(&change.text);
    let after = crate::doctor::findings_on(&tree, &change.node, &change.file);
    let fresh: Vec<&Finding> = after
        .iter()
        .filter(|finding| {
            !before
                .iter()
                .any(|old| old.check == finding.check && old.message == finding.message)
        })
        .collect();
    let (blocking, warnings): (Vec<&Finding>, Vec<&Finding>) =
        fresh.into_iter().partition(|finding| blocks(finding));
    if !blocking.is_empty() {
        let reasons: Vec<&str> = blocking
            .iter()
            .map(|finding| finding.message.as_str())
            .collect();
        return refused(&reasons.join("; "), args.json);
    }
    std::fs::write(&change.file, &change.text)
        .with_context(|| format!("writing {}", change.file.display()))?;
    let renaming = match &change.renamed {
        Some(target) => Some(rename(&tree, &change.file, target)?),
        None => None,
    };
    report(&change, &warnings, renaming.as_ref(), args.json)
}

/// Moves the item's file `file` to `target`, every link to it in the
/// Markdown files of the repository rewritten as `ariane fix` rewrites them.
///
/// # Errors
///
/// Fails when a file cannot be read, written or moved.
fn rename(tree: &Tree, file: &Path, target: &Path) -> Result<Renaming> {
    let moves = vec![(file.to_path_buf(), target.to_path_buf())];
    let (mut references, texts) = crate::fix::plan_relocation(tree, &moves)?;
    crate::fix::relocate(&texts, &moves)?;
    let references = references.pop().unwrap_or_default();
    Ok(Renaming {
        path: target
            .strip_prefix(&tree.root)
            .unwrap_or(target)
            .to_string_lossy()
            .into_owned(),
        rewritten: references.rewritten,
        mentioned: references.mentioned,
    })
}

/// The file the item must take for its new title, `<id>-<slug>.md` beside
/// the current one; `None` when the title did not change or keeps the name.
///
/// # Errors
///
/// The reason, when another file already has that name.
fn renamed(file: &Path, original: &Mapping, header: &Mapping) -> Result<Option<PathBuf>, String> {
    let title = header.get("title").and_then(Value::as_str);
    let Some(title) =
        title.filter(|title| original.get("title").and_then(Value::as_str) != Some(*title))
    else {
        return Ok(None);
    };
    let Some(id) = header.get("id").and_then(Value::as_str) else {
        return Ok(None);
    };
    let Some(directory) = file.parent() else {
        return Ok(None);
    };
    let target = directory.join(format!("{id}-{}.md", crate::create::slug(title)));
    if target == file {
        return Ok(None);
    }
    if target.exists() {
        return Err(format!(
            "the new title names the file `{}`, which already exists",
            target.file_name().unwrap_or_default().to_string_lossy()
        ));
    }
    Ok(Some(target))
}

/// Builds the change `args` ask for, refusing what can be told before
/// `doctor` reads it: an unknown item, one without a versioned header, a pair
/// that does not parse, a key a dedicated command owns, a value that does
/// not read as its key's type.
///
/// # Errors
///
/// Fails when the header cannot be rendered.
fn prepare(tree: &Tree, args: &SetArgs, here: Option<&NodePath>) -> Result<Result<Change, String>> {
    let item = match crate::show::find(tree, &args.reference, here) {
        Ok(item) => item,
        Err(error) => return Ok(Err(error.to_string())),
    };
    let reference = item.reference().unwrap_or_else(|| args.reference.clone());
    let Some(original) = item.document.mapping() else {
        return Ok(Err(
            "the item has no versioned header; run `ariane migrate` first".to_owned(),
        ));
    };
    let mut assignments = Vec::new();
    for raw in &args.assignments {
        let assignment = match Assignment::parse(raw) {
            Ok(assignment) => assignment,
            Err(reason) => return Ok(Err(reason)),
        };
        if let Some(reason) = owner(&assignment.key, &reference, Caller::Set) {
            return Ok(Err(reason));
        }
        assignments.push(assignment);
    }
    let effective = tree.configs.effective(&item.node);
    let index = Index::new(tree);
    let target = Target {
        node: &item.node,
        fields: &effective.fields,
        index: &index,
    };
    let mut header = original.clone();
    let mut notices = Vec::new();
    for assignment in &assignments {
        match apply(&mut header, assignment, &target) {
            Ok(notice) => notices.extend(notice),
            Err(reason) => return Ok(Err(reason)),
        }
    }
    let renamed = match renamed(&item.file, original, &header) {
        Ok(renamed) => renamed,
        Err(reason) => return Ok(Err(reason)),
    };
    let position = tree
        .items
        .iter()
        .position(|candidate| std::ptr::eq(candidate, item))
        .context("the item is not in the tree")?;
    Ok(Ok(Change {
        position,
        reference,
        node: item.node.clone(),
        file: item.file.clone(),
        path: item.relative.to_string_lossy().into_owned(),
        text: item::render(&header, &item.document.body)?,
        changed: changed(original, &header),
        renamed,
        notices,
    }))
}

/// The keys whose value differs between `before` and `after`: those of
/// `after` in its order, with their value, then those `after` lost.
fn changed(before: &Mapping, after: &Mapping) -> Vec<(String, Option<Value>)> {
    let mut changed: Vec<(String, Option<Value>)> = after
        .iter()
        .filter(|(key, value)| before.get(*key) != Some(*value))
        .filter_map(|(key, value)| Some((key.as_str()?.to_owned(), Some(value.clone()))))
        .collect();
    changed.extend(
        before
            .keys()
            .filter(|key| !after.contains_key(*key))
            .filter_map(|key| Some((key.as_str()?.to_owned(), None))),
    );
    changed
}

/// Prints what changed: one line per key, `nothing to change` when the
/// header stays as it was, the file a new title renamed it to, and the
/// warnings on stderr — the pairs' then the new findings'; with `--json`,
/// `reference`, `path` (the new one after a rename), `changed` (each key to
/// its new value, `null` when removed), `renamed` (`from`, `to`, `rewritten`,
/// `mentioned`, or `null`) and `warnings`.
///
/// # Errors
///
/// Fails only if the JSON cannot be written.
fn report(
    change: &Change,
    warnings: &[&Finding],
    renaming: Option<&Renaming>,
    json: bool,
) -> Result<ExitCode> {
    let messages: Vec<&str> = change
        .notices
        .iter()
        .map(String::as_str)
        .chain(warnings.iter().map(|finding| finding.message.as_str()))
        .collect();
    let path = renaming.map_or(change.path.as_str(), |renaming| renaming.path.as_str());
    if json {
        let changed: serde_json::Map<String, serde_json::Value> = change
            .changed
            .iter()
            .map(|(key, value)| {
                let value = value
                    .as_ref()
                    .map_or(Ok(serde_json::Value::Null), serde_json::to_value)?;
                Ok((key.clone(), value))
            })
            .collect::<Result<_, serde_json::Error>>()?;
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "reference": change.reference,
                "path": path,
                "changed": changed,
                "renamed": renaming.map(|renaming| json!({
                    "from": change.path,
                    "to": renaming.path,
                    "rewritten": renaming.rewritten,
                    "mentioned": renaming.mentioned,
                })),
                "warnings": messages,
            }))?
        );
        return Ok(ExitCode::SUCCESS);
    }
    if change.changed.is_empty() {
        println!("{}  nothing to change", change.reference);
    }
    for (key, value) in &change.changed {
        match value {
            Some(value) => println!("{}  {key}: {}", change.reference, shown(value)),
            None => println!("{}  {key} removed", change.reference),
        }
    }
    if let Some(renaming) = renaming {
        println!("{}  file: {path}", change.reference);
        for (file, count) in &renaming.rewritten {
            println!("{}  links rewritten in {file}: {count}", change.reference);
        }
        for file in &renaming.mentioned {
            eprintln!(
                "ariane: warning: {file} still mentions `{}` in prose",
                change.path
            );
        }
    }
    for message in messages {
        eprintln!("ariane: warning: {message}");
    }
    Ok(ExitCode::SUCCESS)
}

/// A header value on one line: a list's entries separated by commas, a
/// scalar as written.
fn shown(value: &Value) -> String {
    match value {
        Value::Sequence(entries) => entries.iter().map(shown).collect::<Vec<_>>().join(", "),
        Value::String(text) => text.clone(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number.to_string(),
        Value::Null => String::new(),
        other => yaml_serde::to_string(other)
            .map(|text| text.trim_end().to_owned())
            .unwrap_or_default(),
    }
}
