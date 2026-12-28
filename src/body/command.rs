//! `ariane body`: writes an item's body (SPEC.md §1.3 *Writing the body*).
//! The new body is computed by [`super::edit`], the header's text kept as it
//! is in the file, the item checked as `ariane doctor` checks it among the
//! items of its node, and written only when it brings no finding that
//! `ariane set` would refuse. It is never committed.

use std::process::ExitCode;

use anyhow::{Context, Result};
use serde_json::json;

use super::{Edit, Outcome, edit};
use crate::cli::BodyArgs;
use crate::doctor::Finding;
use crate::item::Document;
use crate::set::{fresh, refused};
use crate::tree::{NodePath, Tree};

/// Runs `ariane body`: refuses with the reason, writing nothing, or writes
/// the item and prints what changed.
///
/// # Errors
///
/// Fails when the text cannot be read from standard input, or the item's
/// file cannot be read or written.
pub fn run(mut tree: Tree, args: &BodyArgs, here: Option<&NodePath>) -> Result<ExitCode> {
    let change = asked(args)?;
    let item = match crate::show::find(&tree, &args.reference, here) {
        Ok(item) => item,
        Err(error) => return refused(&error.to_string(), args.json),
    };
    let reference = item.reference().unwrap_or_else(|| args.reference.clone());
    let node = item.node.clone();
    let file = item.file.clone();
    let path = item.relative.to_string_lossy().into_owned();
    let original =
        std::fs::read_to_string(&file).with_context(|| format!("reading {}", file.display()))?;
    let body = item.document.body.clone();
    let Some(header) = original.strip_suffix(body.as_str()) else {
        return refused("the item's file changed while it was read", args.json);
    };
    let (written, outcome) = match edit(&body, &change) {
        Ok(result) => result,
        Err(reason) => return refused(&reason, args.json),
    };
    let report = Report {
        reference,
        path,
        outcome,
        section: match &change {
            Edit::Section { heading, .. } => Some(heading.trim().trim_start_matches('#').trim()),
            _ => None,
        },
        changed: written != body,
    };
    if !report.changed {
        return report.print(&[], args.json);
    }
    let text = format!("{header}{written}");
    let position = tree
        .items
        .iter()
        .position(|candidate| candidate.file == file)
        .context("the item is not in the tree")?;
    let before = crate::doctor::findings_on(&tree, &node, &file);
    tree.items[position].document = Document::parse(&text);
    let after = crate::doctor::findings_on(&tree, &node, &file);
    let (blocking, warnings) = fresh(&before, &after);
    if !blocking.is_empty() {
        let reasons: Vec<&str> = blocking
            .iter()
            .map(|finding| finding.message.as_str())
            .collect();
        return refused(&reasons.join("; "), args.json);
    }
    std::fs::write(&file, &text).with_context(|| format!("writing {}", file.display()))?;
    report.print(&warnings, args.json)
}

/// The change the arguments ask for, a text of `-` read from standard input.
///
/// # Errors
///
/// Fails when standard input cannot be read.
fn asked(args: &BodyArgs) -> Result<Edit> {
    if let Some(text) = &args.append {
        return Ok(Edit::Append(crate::create::text_or_stdin(text)?));
    }
    if let Some(text) = &args.replace {
        return Ok(Edit::Replace(crate::create::text_or_stdin(text)?));
    }
    let (heading, text) = match args.section.as_deref() {
        Some([heading, text]) => (heading.clone(), text.as_str()),
        _ => anyhow::bail!("`--section` takes a heading and a text"),
    };
    Ok(Edit::Section {
        heading,
        text: crate::create::text_or_stdin(text)?,
    })
}

/// What `ariane body` did, to print.
struct Report<'a> {
    /// The item's reference, `<node>#<id>`.
    reference: String,
    /// The item's file from the root of the content repository.
    path: String,
    /// What the change did.
    outcome: Outcome,
    /// The section's title, for `--section`.
    section: Option<&'a str>,
    /// Whether the body differs from what it was.
    changed: bool,
}

impl Report<'_> {
    /// Prints one line, `<node>#<id>  body: <what changed>` or `nothing to
    /// change`, then the new warnings on stderr; with `--json`, `reference`,
    /// `path`, `mode`, `section` (`heading`, `created`, or `null`),
    /// `heading_kept`, `changed` and `warnings`.
    ///
    /// # Errors
    ///
    /// Fails only if the JSON cannot be written.
    fn print(&self, warnings: &[&Finding], json: bool) -> Result<ExitCode> {
        let messages: Vec<&str> = warnings
            .iter()
            .map(|finding| finding.message.as_str())
            .collect();
        if json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "reference": self.reference,
                    "path": self.path,
                    "mode": self.outcome.mode(),
                    "section": self.section.map(|heading| json!({
                        "heading": heading,
                        "created": self.outcome == Outcome::SectionCreated,
                    })),
                    "heading_kept": matches!(self.outcome, Outcome::Replaced { heading_kept: true }),
                    "changed": self.changed,
                    "warnings": messages,
                }))?
            );
            return Ok(ExitCode::SUCCESS);
        }
        println!("{}  body: {}", self.reference, self.summary());
        for message in messages {
            eprintln!("ariane: warning: {message}");
        }
        Ok(ExitCode::SUCCESS)
    }

    /// What changed, in words.
    fn summary(&self) -> String {
        if !self.changed {
            return "nothing to change".to_owned();
        }
        let section = self.section.unwrap_or_default();
        match self.outcome {
            Outcome::Appended => "block appended".to_owned(),
            Outcome::SectionCreated => format!("section `## {section}` created"),
            Outcome::SectionExtended => format!("block added to section `## {section}`"),
            Outcome::Replaced { heading_kept: true } => "replaced, heading kept".to_owned(),
            Outcome::Replaced {
                heading_kept: false,
            } => "replaced".to_owned(),
        }
    }
}
