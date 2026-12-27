//! The recovery of `history` for an item written before the key existed
//! (SPEC.md §1.3 *History*, ADR-0045 §8): the lines `ariane fix` gives an
//! item that has a status and no `history`, every one marked deduced (`~`).
//!
//! The lines come from one source, in this order:
//!
//! - **monday**, when the item names a ticket of a board its node is bound
//!   to: each label the ticket's status column took, read as the status of
//!   the node's workflow in the category `[tracker.status]` gives the label.
//!   A label that reads as no category, or as a category with several
//!   statuses in the workflow, is ambiguous, and the whole item falls back on
//!   git; so does a ticket whose activity log holds no change.
//! - **git**, otherwise: each committed version of the file whose status or
//!   holder differs from the one before, renames followed, the holder read
//!   from its `claimed_by`.
//!
//! A version whose status is not a status id, such as a legacy value, is
//! skipped. A date earlier than the line above takes that line's date, so
//! the lines stay in order. When the last line does not name the header's
//! status and holder, a line that does is appended, dated as `ariane fix`
//! dates a catch-up: from the commit where git first saw them, else now.
//! With nothing from either source, that line is the only one.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde::Serialize;

use crate::claimant::Claimant;
use crate::history::Version;
use crate::item::Kind;
use crate::monday::activity::LabelChange;
use crate::node::Status;
use crate::status::history::{self as lines, DEDUCED, Line, Mark};

/// Where the recovered lines come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// The activity log of the item's monday ticket.
    Monday,
    /// The versions of the file in the content repository's git history.
    Git,
    /// Nothing: one line, the header's state dated now.
    Now,
}

/// One state of an item, dated, before it becomes a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    /// `YYYY-MM-DDTHH:MM±HH:MM`.
    pub at: String,
    pub status: String,
    pub holder: Option<String>,
}

/// The states of `versions`, git's versions of a file of `kind`, oldest
/// first: those with a status, the holder kept on a task only.
pub fn from_git(kind: Kind, versions: &[Version]) -> Vec<Draft> {
    versions
        .iter()
        .filter_map(|version| {
            Some(Draft {
                at: version.at.clone(),
                status: version.status.clone()?,
                holder: version.holder.clone().filter(|_| kind == Kind::Task),
            })
        })
        .collect()
}

/// The states of a ticket's `changes`, each label read through `status_of`;
/// `None` when a label is ambiguous or when there is no change.
pub fn from_monday(
    changes: &[LabelChange],
    status_of: impl Fn(&str) -> Option<String>,
) -> Option<Vec<Draft>> {
    if changes.is_empty() {
        return None;
    }
    changes
        .iter()
        .map(|change| {
            Some(Draft {
                at: to_the_minute(change.at),
                status: status_of(&change.label)?,
                holder: None,
            })
        })
        .collect()
}

/// The status of `workflow` a monday `label` reads as through `reads`
/// (`[tracker.status]`, label → category): the only status of that category;
/// `None` when the label reads as none, or as a category with several.
pub fn status_of_label(
    reads: &std::collections::BTreeMap<String, crate::node::Category>,
    workflow: &[Status],
    label: &str,
) -> Option<String> {
    let category = reads.get(label)?;
    let mut statuses = workflow
        .iter()
        .filter(|status| status.category == *category);
    match (statuses.next(), statuses.next()) {
        (Some(status), None) => Some(status.id.clone()),
        _ => None,
    }
}

/// The lines of `history` for an item of `kind` whose header has `header`,
/// from `drafts`, oldest first: the states that read, each one differing from
/// the one before, in order, then the header's state when the last one is not
/// it, dated `since`, else `now`. Every line is marked deduced.
pub fn lines(
    kind: Kind,
    drafts: Vec<Draft>,
    header: &Mark,
    since: Option<&str>,
    now: &str,
) -> Vec<String> {
    let mut kept: Vec<(Timestamp, String, Draft)> = Vec::new();
    for draft in drafts {
        let holder = draft
            .holder
            .filter(|holder| kind == Kind::Task && Claimant::parse(holder).is_ok());
        let draft = Draft { holder, ..draft };
        if kept
            .last()
            .is_some_and(|(_, _, last)| last.status == draft.status && last.holder == draft.holder)
        {
            continue;
        }
        push(&mut kept, draft);
    }
    let Some(status) = header.status.clone() else {
        return Vec::new();
    };
    let holder = header.holder.clone().filter(|_| kind == Kind::Task);
    if kept
        .last()
        .is_none_or(|(_, _, last)| last.status != status || last.holder != holder)
    {
        let at = since.unwrap_or(now).to_owned();
        push(&mut kept, Draft { at, status, holder });
    }
    kept.into_iter().map(|(_, line, _)| line).collect()
}

/// Appends `draft` to `kept` when its line reads, its date taken back to the
/// last line's when earlier.
fn push(kept: &mut Vec<(Timestamp, String, Draft)>, mut draft: Draft) {
    let Some(mut at) = lines::instant(&draft.at) else {
        return;
    };
    if let Some((last_at, _, last)) = kept.last()
        && at < *last_at
    {
        at = *last_at;
        draft.at.clone_from(&last.at);
    }
    let line = match &draft.holder {
        Some(holder) => format!("{} {} {holder} {DEDUCED}", draft.at, draft.status),
        None => format!("{} {} {DEDUCED}", draft.at, draft.status),
    };
    if Line::parse(&line).is_ok() {
        kept.push((at, line, draft));
    }
}

/// An instant as a line's date, in the local time zone to the minute with
/// its offset, `YYYY-MM-DDTHH:MM±HH:MM`.
fn to_the_minute(at: Timestamp) -> String {
    at.to_zoned(TimeZone::system())
        .strftime("%Y-%m-%dT%H:%M%:z")
        .to_string()
}

/// Unit tests of the reconstruction of the lines.
#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::node::{Category, default_workflow};

    fn version(at: &str, status: Option<&str>, holder: Option<&str>) -> Version {
        Version {
            at: at.to_owned(),
            status: status.map(str::to_owned),
            holder: holder.map(str::to_owned),
        }
    }

    fn mark(status: &str, holder: Option<&str>) -> Mark {
        Mark {
            status: Some(status.to_owned()),
            holder: holder.map(str::to_owned),
        }
    }

    const NOW: &str = "2026-12-27T18:00+01:00";

    #[test]
    fn git_versions_become_deduced_lines_ending_on_the_header() {
        let versions = [
            version("2026-10-01T09:00+02:00", None, None),
            version("2026-10-02T09:00+02:00", Some("todo"), None),
            version(
                "2026-10-03T10:00+02:00",
                Some("in_progress"),
                Some("hermes"),
            ),
            version("2026-10-03T11:00+02:00", Some("en_cours"), Some("hermes")),
            version("2026-10-02T08:00+02:00", Some("done"), Some("hermes")),
        ];
        let drafts = from_git(Kind::Task, &versions);
        assert_eq!(
            lines(Kind::Task, drafts, &mark("done", None), None, NOW),
            [
                "2026-10-02T09:00+02:00 todo ~",
                "2026-10-03T10:00+02:00 in_progress hermes ~",
                "2026-10-03T10:00+02:00 done hermes ~",
                "2026-12-27T18:00+01:00 done ~",
            ]
        );
    }

    #[test]
    fn a_holder_is_kept_on_a_task_only_and_repeats_are_dropped() {
        let versions = [
            version("2026-10-02T09:00+02:00", Some("todo"), Some("hermes")),
            version("2026-10-03T09:00+02:00", Some("todo"), Some("minos")),
        ];
        assert_eq!(
            lines(
                Kind::Story,
                from_git(Kind::Story, &versions),
                &mark("todo", None),
                None,
                NOW
            ),
            ["2026-10-02T09:00+02:00 todo ~"]
        );
    }

    #[test]
    fn the_header_line_is_dated_since_git_saw_it_and_never_before_the_last_line() {
        let versions = [version("2026-10-02T09:00+02:00", Some("todo"), None)];
        let drafts = from_git(Kind::Task, &versions);
        assert_eq!(
            lines(
                Kind::Task,
                drafts.clone(),
                &mark("in_progress", Some("agent:3f2a")),
                Some("2026-10-05T09:00+02:00"),
                NOW
            ),
            [
                "2026-10-02T09:00+02:00 todo ~",
                "2026-10-05T09:00+02:00 in_progress agent:3f2a ~",
            ]
        );
        assert_eq!(
            lines(
                Kind::Task,
                drafts,
                &mark("done", None),
                Some("2026-10-01T09:00+02:00"),
                NOW
            )[1],
            "2026-10-02T09:00+02:00 done ~"
        );
    }

    #[test]
    fn nothing_known_gives_the_header_dated_now() {
        assert_eq!(
            lines(Kind::Question, Vec::new(), &mark("open", None), None, NOW),
            ["2026-12-27T18:00+01:00 open ~"]
        );
        assert!(lines(Kind::Task, Vec::new(), &Mark::default(), None, NOW).is_empty());
    }

    #[test]
    fn a_monday_label_reads_as_the_only_status_of_its_category() {
        let reads = BTreeMap::from([
            ("5".to_owned(), Category::Backlog),
            ("0".to_owned(), Category::InProgress),
            ("8".to_owned(), Category::Done),
        ]);
        let workflow = default_workflow();
        assert_eq!(
            status_of_label(&reads, &workflow, "0").as_deref(),
            Some("in_progress")
        );
        assert_eq!(status_of_label(&reads, &workflow, "42"), None);
        let mut testing = workflow.clone();
        testing.push(Status {
            id: "review".to_owned(),
            label: "Review".to_owned(),
            category: Category::InProgress,
            stage: None,
        });
        assert_eq!(status_of_label(&reads, &testing, "0"), None);
        assert_eq!(
            status_of_label(&reads, &testing, "8").as_deref(),
            Some("done")
        );
        let at = |text: &str| text.parse::<Timestamp>().unwrap();
        let changes = [
            LabelChange {
                at: at("2026-09-01T08:00:00Z"),
                label: "5".to_owned(),
            },
            LabelChange {
                at: at("2026-09-03T09:15:30Z"),
                label: "0".to_owned(),
            },
        ];
        let drafts =
            from_monday(&changes, |label| status_of_label(&reads, &workflow, label)).unwrap();
        let statuses: Vec<&str> = drafts.iter().map(|draft| draft.status.as_str()).collect();
        assert_eq!(statuses, ["backlog", "in_progress"]);
        assert_eq!(
            lines::instant(&drafts[1].at),
            Some(at("2026-09-03T09:15:00Z"))
        );
        assert_eq!(
            from_monday(&changes, |label| status_of_label(&reads, &testing, label)),
            None
        );
        assert_eq!(from_monday(&[], |_| Some("todo".to_owned())), None);
    }
}
