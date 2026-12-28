//! `ariane set`: changes keys of an existing item's header (SPEC.md §1.3
//! *Changing a key*). The new header is built in memory, checked as
//! `ariane doctor` checks it among the items of its node, and written only
//! when it brings no error the item did not already have; it is never
//! committed.

use std::path::PathBuf;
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
        return report(&change, &[], args.json);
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
    report(&change, &warnings, args.json)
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
    for assignment in &assignments {
        if let Err(reason) = apply(&mut header, assignment, &target) {
            return Ok(Err(reason));
        }
    }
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
/// header stays as it was, and the new warnings on stderr; with `--json`,
/// `reference`, `path`, `changed` (each key to its new value, `null` when
/// removed) and `warnings`.
///
/// # Errors
///
/// Fails only if the JSON cannot be written.
fn report(change: &Change, warnings: &[&Finding], json: bool) -> Result<ExitCode> {
    let messages: Vec<&str> = warnings
        .iter()
        .map(|finding| finding.message.as_str())
        .collect();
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
                "path": change.path,
                "changed": changed,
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
