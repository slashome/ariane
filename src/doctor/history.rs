//! The checks of an item's `history` (SPEC.md §1.6, ADR-0045 §6): an item
//! with a status has one, which `ariane fix` recovers from monday or git
//! ([`crate::recover`]); every line reads, a holder only on a task, the lines
//! in chronological order, and the last line naming the item's `status` and
//! `claimed_by`, which `ariane fix` repairs by appending the deduced line of
//! the change (SPEC.md §1.6).
//!
//! The grammar of a line is [`crate::status::history`]'s; these checks only
//! report what it says. They never read the clock (ADR-0042), so a date in the
//! future goes unnoticed.

use yaml_serde::Value;

use super::check::{kind_label, relative};
use super::finding::{Check, Finding, Remedy, Severity};
use crate::item::{Kind, SCHEMA_VERSION};
use crate::status::history::Line;
use crate::tree::{Item, NodePath, Tree};

/// Runs the checks of `history` on the items of `scope` that can carry it.
pub(super) fn history(tree: &Tree, scope: Option<&NodePath>, found: &mut Vec<Finding>) {
    for item in tree.items_within(scope) {
        if item.document.version() != Some(SCHEMA_VERSION) || item.kind == Kind::Ressource {
            continue;
        }
        let mut report = Report { tree, item, found };
        match item
            .document
            .mapping()
            .and_then(|mapping| mapping.get("history"))
        {
            Some(value) => report.check(value),
            None => report.missing(),
        }
    }
}

/// The findings of one item.
struct Report<'a> {
    tree: &'a Tree,
    item: &'a Item,
    found: &'a mut Vec<Finding>,
}

impl Report<'_> {
    /// Appends a finding about the current item.
    fn push(&mut self, check: Check, severity: Severity, message: String, remedy: Remedy) {
        self.found.push(Finding {
            check,
            severity,
            node: Some(self.item.node.clone()),
            path: Some(relative(self.tree, &self.item.file)),
            message,
            remedy,
        });
    }

    /// Warns about an item that has a status and no `history`.
    fn missing(&mut self) {
        if self.item.document.text("status").is_none() {
            return;
        }
        let node = self.item.node.clone();
        self.push(
            Check::MissingHistory,
            Severity::Warning,
            "the item has a status and no `history`: when it went through its statuses is not recorded".to_owned(),
            Remedy::fix(&node),
        );
    }

    /// Checks the lines of `value`, then, when every one reads, their order
    /// and the last one against the header.
    fn check(&mut self, value: &Value) {
        let Some(lines) = self.lines(value) else {
            return;
        };
        self.order(&lines);
        if let Some((_, last)) = lines.last() {
            self.last(last);
        }
    }

    /// The lines of `value`, or `None` after reporting each one that does
    /// not read.
    fn lines(&mut self, value: &Value) -> Option<Vec<(String, Line)>> {
        let Some(entries) = value.as_sequence() else {
            self.invalid(
                "`history` is not a list of strings".to_owned(),
                "write `history` as a list, one `<date> <status>[ <holder>][ ~]` string per line",
            );
            return None;
        };
        let task = self.item.kind == Kind::Task;
        let mut lines = Vec::new();
        let mut readable = true;
        for entry in entries {
            let Some(text) = entry.as_str() else {
                readable = false;
                self.invalid(
                    format!(
                        "`history` entry `{}` is not a string",
                        yaml_serde::to_string(entry).unwrap_or_default().trim_end()
                    ),
                    "write it as one `<date> <status>[ <holder>][ ~]` string",
                );
                continue;
            };
            match Line::parse(text) {
                Err(why) => {
                    readable = false;
                    self.invalid(
                        format!("`history` line `{text}` does not read as `<date> <status>[ <holder>][ ~]`: {why}"),
                        "write it as `<date> <status>[ <holder>][ ~]`, e.g. `2026-12-27T10:02+01:00 in_progress agent:3f2a/t072`",
                    );
                }
                Ok(line) if !task && line.holder.is_some() => {
                    readable = false;
                    let kind = kind_label(self.item);
                    self.invalid(
                        format!("`history` line `{text}` names a holder on a {kind}: only a task is held"),
                        "remove the holder from the line",
                    );
                }
                Ok(line) => lines.push((text.to_owned(), line)),
            }
        }
        readable.then_some(lines)
    }

    /// Reports an `invalid_history` line, for a human to fix.
    fn invalid(&mut self, message: String, fix: &str) {
        self.push(
            Check::InvalidHistory,
            Severity::Error,
            message,
            Remedy::human([
                fix.to_owned(),
                "remove the line if it records no change of the status or the holder".to_owned(),
            ]),
        );
    }

    /// Warns about the first line dated before the one above it.
    fn order(&mut self, lines: &[(String, Line)]) {
        let Some(pair) = lines.windows(2).find(|pair| pair[1].1.at < pair[0].1.at) else {
            return;
        };
        let (earlier, later) = (&pair[0].0, &pair[1].0);
        self.push(
            Check::HistoryOutOfOrder,
            Severity::Warning,
            format!("`history` line `{later}` is dated before the line above it, `{earlier}`: the lines go oldest first"),
            Remedy::human([
                "correct the date that is wrong, keeping its UTC offset",
                "move the line to its place in time, if the order is what is wrong",
            ]),
        );
    }

    /// Warns when the last line names another status than `status`, or
    /// another holder than `claimed_by`.
    fn last(&mut self, last: &Line) {
        let Some(status) = self.item.document.text("status") else {
            return;
        };
        let holder = self.item.document.text("claimed_by");
        let mut differences = Vec::new();
        if last.status != status {
            differences.push(format!(
                "the status `{}` where `status` is `{status}`",
                last.status
            ));
        }
        if self.item.kind == Kind::Task && last.holder.as_deref() != holder {
            differences.push(match (&last.holder, holder) {
                (Some(named), Some(holder)) => {
                    format!("the holder `{named}` where `claimed_by` is `{holder}`")
                }
                (Some(named), None) => format!("the holder `{named}` where nobody holds the task"),
                (None, Some(holder)) => format!("no holder where `claimed_by` is `{holder}`"),
                (None, None) => unreachable!("the holders differ"),
            });
        }
        if differences.is_empty() {
            return;
        }
        let node = self.item.node.clone();
        self.push(
            Check::HistoryMismatch,
            Severity::Warning,
            format!(
                "the last `history` line names {}: the header changed without its line",
                differences.join(", and ")
            ),
            Remedy::fix(&node),
        );
    }
}
