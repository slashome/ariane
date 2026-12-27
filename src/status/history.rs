//! The lines of an item's `history` (SPEC.md §1.3 *History*, ADR-0045):
//! each change of its status or holder, `<date> <status>[ <holder>][ ~]`.
//!
//! [`Line::parse`] reads one line and says why it does not read; `doctor`
//! reports what it finds. [`record`] appends the line of a change, the one
//! writer every tool that changes a status or a holder calls in the same
//! write as the change; [`catch_up`] appends the deduced line `ariane fix`
//! writes when the header changed without its line; [`rename_status`] and
//! [`rename_holder`] rewrite the lines when a status id or a handle is
//! renamed.

use std::fmt;

use jiff::Timestamp;
use jiff::Zoned;
use jiff::civil::DateTime;
use jiff::tz::Offset;
use yaml_serde::{Mapping, Value};

use crate::claimant::Claimant;
use crate::item::{self, Kind};
use crate::node::Category;
use crate::schema;

/// The suffix of a line whose date is deduced rather than observed.
pub const DEDUCED: &str = "~";

/// One change of an item's status or holder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// When the change happened, as an instant: lines written with different
    /// offsets compare by it.
    pub at: Timestamp,
    /// The status after the change.
    pub status: String,
    /// The holder after the change, as written in `claimed_by`; `None` when
    /// nobody holds the item.
    pub holder: Option<String>,
    /// Whether the date is deduced (`~`): recovered from a tracker or git, or
    /// added by `ariane fix`.
    pub deduced: bool,
}

/// Why a line does not read as `<date> <status>[ <holder>][ ~]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unreadable {
    /// Not two to four fields separated by one space each.
    Fields,
    /// A date that is not `YYYY-MM-DDTHH:MM±HH:MM`, or no such instant.
    Date(String),
    /// A status that is not a status id.
    Status(String),
    /// A holder that is not a `claimed_by`.
    Holder(String),
    /// A fourth field other than `~`.
    Suffix(String),
}

impl fmt::Display for Unreadable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unreadable::Fields => {
                formatter.write_str("its fields are not separated by exactly one space each")
            }
            Unreadable::Date(date) => write!(
                formatter,
                "`{date}` is not a date to the minute with its UTC offset, `YYYY-MM-DDTHH:MM±HH:MM`"
            ),
            Unreadable::Status(status) => write!(formatter, "`{status}` is not a status id"),
            Unreadable::Holder(holder) => write!(
                formatter,
                "`{holder}` is neither `agent:<session>`, `agent:<session>/<agent>` nor a handle"
            ),
            Unreadable::Suffix(suffix) => {
                write!(formatter, "`{suffix}` is not `~`, the only suffix")
            }
        }
    }
}

impl Line {
    /// Reads one line of `history`.
    ///
    /// # Errors
    ///
    /// Says which field does not read.
    pub fn parse(text: &str) -> Result<Line, Unreadable> {
        let fields: Vec<&str> = text.split(' ').collect();
        if !(2..=4).contains(&fields.len()) || fields.iter().any(|field| field.is_empty()) {
            return Err(Unreadable::Fields);
        }
        let at = instant(fields[0]).ok_or_else(|| Unreadable::Date(fields[0].to_owned()))?;
        let status = fields[1];
        if !is_status_id(status) {
            return Err(Unreadable::Status(status.to_owned()));
        }
        let (holder, suffix) = match fields[2..] {
            [] => (None, None),
            [DEDUCED] => (None, Some(DEDUCED)),
            [holder] => (Some(holder), None),
            [holder, suffix] => (Some(holder), Some(suffix)),
            _ => return Err(Unreadable::Fields),
        };
        if let Some(holder) = holder
            && Claimant::parse(holder).is_err()
        {
            return Err(Unreadable::Holder(holder.to_owned()));
        }
        if let Some(suffix) = suffix.filter(|suffix| *suffix != DEDUCED) {
            return Err(Unreadable::Suffix(suffix.to_owned()));
        }
        Ok(Line {
            at,
            status: status.to_owned(),
            holder: holder.map(str::to_owned),
            deduced: suffix.is_some(),
        })
    }
}

/// What a line of `history` records of a header: its status, and the holder
/// of a task.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mark {
    /// The `status`, when the header has one.
    pub status: Option<String>,
    /// The `claimed_by` of a task; always `None` on another kind.
    pub holder: Option<String>,
}

impl Mark {
    /// The mark of `header`, an item of `kind`.
    pub fn of(header: &Mapping, kind: Kind) -> Mark {
        let text = |key: &str| header.get(key).and_then(Value::as_str).map(str::to_owned);
        Mark {
            status: text("status"),
            holder: if kind == Kind::Task {
                text("claimed_by")
            } else {
                None
            },
        }
    }
}

/// The current instant as the date of an observed line: the local time to
/// the minute with its UTC offset, `YYYY-MM-DDTHH:MM±HH:MM`.
pub fn now() -> String {
    Zoned::now().strftime("%Y-%m-%dT%H:%M%:z").to_string()
}

/// Appends to `header`, an item of `kind` whose mark was `before`, the
/// observed line of its change dated `at`, when its status or its holder
/// changed and it still has a status. A header without `history` gets its
/// first line; a `history` that is not a list is left for `doctor` to report.
/// A new item is recorded from [`Mark::default`].
pub fn record(header: &mut Mapping, kind: Kind, before: &Mark, at: &str) {
    append(header, kind, before, at, false);
}

/// Appends to `header`, an item of `kind` whose `history` reads and whose
/// last line names another status or holder than its header, the deduced
/// line that names them, dated `at` or, when `at` is earlier, as the last
/// line, so the lines stay in order. Gives the line appended; `None`, writing
/// nothing, when the last line already names them, when a line does not
/// read, or when there is no `history` to catch up with.
pub fn catch_up(header: &mut Mapping, kind: Kind, at: &str) -> Option<String> {
    let entries = header.get("history")?.as_sequence()?;
    let lines = entries
        .iter()
        .map(|entry| Line::parse(entry.as_str()?).ok())
        .collect::<Option<Vec<Line>>>()?;
    let last = lines.last()?;
    let at = match instant(at) {
        Some(instant) if instant >= last.at => at.to_owned(),
        _ => entries.last()?.as_str()?.split(' ').next()?.to_owned(),
    };
    let before = Mark {
        status: Some(last.status.clone()),
        holder: last.holder.clone().filter(|_| kind == Kind::Task),
    };
    append(header, kind, &before, &at, true)
}

/// Appends the line of the change from `before` to the mark of `header`,
/// dated `at` and marked deduced when `deduced`; gives the line appended.
fn append(
    header: &mut Mapping,
    kind: Kind,
    before: &Mark,
    at: &str,
    deduced: bool,
) -> Option<String> {
    let after = Mark::of(header, kind);
    if after == *before {
        return None;
    }
    let status = after.status.as_ref()?;
    let mut line = match &after.holder {
        Some(holder) => format!("{at} {status} {holder}"),
        None => format!("{at} {status}"),
    };
    if deduced {
        line.push(' ');
        line.push_str(DEDUCED);
    }
    let mut lines = match header.get("history") {
        None => Vec::new(),
        Some(Value::Sequence(lines)) => lines.clone(),
        Some(_) => return None,
    };
    lines.push(Value::String(line.clone()));
    item::set_key(header, "history", Some(Value::Sequence(lines)));
    Some(line)
}

/// Rewrites the status `old` as `new` in every line of `header`'s `history`
/// that reads and names it; tells whether one was.
pub fn rename_status(header: &mut Mapping, old: &str, new: &str) -> bool {
    rewrite_lines(header, |line, fields| {
        if line.status == old {
            fields[1] = new.to_owned();
            true
        } else {
            false
        }
    })
}

/// Rewrites the holder `old` as `new` in every line of `header`'s `history`
/// that reads and names it; tells whether one was.
pub fn rename_holder(header: &mut Mapping, old: &str, new: &str) -> bool {
    rewrite_lines(header, |line, fields| {
        if line.holder.as_deref() == Some(old) {
            fields[2] = new.to_owned();
            true
        } else {
            false
        }
    })
}

/// Tells whether a line of `header`'s `history` names `handle` as its holder.
pub fn names_holder(header: &Mapping, handle: &str) -> bool {
    lines_of(header).any(|line| line.holder.as_deref() == Some(handle))
}

/// Tells whether a line of `header`'s `history` names the status `status`.
pub fn names_status(header: &Mapping, status: &str) -> bool {
    lines_of(header).any(|line| line.status == status)
}

/// The lines of `header`'s `history` that read.
fn lines_of(header: &Mapping) -> impl Iterator<Item = Line> + '_ {
    header
        .get("history")
        .and_then(Value::as_sequence)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter_map(|text| Line::parse(text).ok())
}

/// Lets `change` edit the fields of every line of `header`'s `history` that
/// reads, and writes back the lines it changed; tells whether it changed one.
fn rewrite_lines(
    header: &mut Mapping,
    mut change: impl FnMut(&Line, &mut [String]) -> bool,
) -> bool {
    let Some(Value::Sequence(lines)) = header.get_mut("history") else {
        return false;
    };
    let mut changed = false;
    for entry in lines.iter_mut() {
        let Some(text) = entry.as_str() else {
            continue;
        };
        let Ok(line) = Line::parse(text) else {
            continue;
        };
        let mut fields: Vec<String> = text.split(' ').map(str::to_owned).collect();
        if change(&line, &mut fields) {
            *entry = Value::String(fields.join(" "));
            changed = true;
        }
    }
    changed
}

/// Tells whether `status` is written as a status id: a workflow's
/// `^[a-z][a-z0-9-]*$`, or a category id such as `in_progress`, which the
/// default workflow uses.
fn is_status_id(status: &str) -> bool {
    schema::is_option_id(status) || Category::ALL.iter().any(|category| category.id() == status)
}

/// The instant of `YYYY-MM-DDTHH:MM±HH:MM`, when it is one.
pub(crate) fn instant(text: &str) -> Option<Timestamp> {
    let bytes = text.as_bytes();
    let shape = bytes.len() == 22
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[10] == b'T'
        && bytes[13] == b':'
        && matches!(bytes[16], b'+' | b'-')
        && bytes[19] == b':'
        && [0..4, 5..7, 8..10, 11..13, 14..16, 17..19, 20..22]
            .into_iter()
            .all(|range| bytes[range].iter().all(u8::is_ascii_digit));
    if !shape {
        return None;
    }
    let number = |range: std::ops::Range<usize>| text[range].parse::<i16>().ok();
    let year = number(0..4)?;
    let [month, day, hour, minute, offset_hours, offset_minutes] =
        [5..7, 8..10, 11..13, 14..16, 17..19, 20..22]
            .map(|range| number(range).and_then(|n| i8::try_from(n).ok()));
    let datetime = DateTime::new(year, month?, day?, hour?, minute?, 0, 0).ok()?;
    let (offset_hours, offset_minutes) = (offset_hours?, offset_minutes?);
    if offset_minutes >= 60 {
        return None;
    }
    let sign = if bytes[16] == b'-' { -1 } else { 1 };
    let seconds = sign * (i32::from(offset_hours) * 3600 + i32::from(offset_minutes) * 60);
    let offset = Offset::from_seconds(seconds).ok()?;
    offset.to_timestamp(datetime).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_reads_its_date_status_holder_and_mark() {
        let line = Line::parse("2026-12-27T10:02+01:00 in_progress agent:3f2a/t072").unwrap();
        assert_eq!(
            line.at,
            "2026-12-27T09:02:00Z".parse::<Timestamp>().unwrap()
        );
        assert_eq!(line.status, "in_progress");
        assert_eq!(line.holder.as_deref(), Some("agent:3f2a/t072"));
        assert!(!line.deduced);
        let line = Line::parse("2026-12-20T09:00-03:30 todo ~").unwrap();
        assert_eq!(
            line.at,
            "2026-12-20T12:30:00Z".parse::<Timestamp>().unwrap()
        );
        assert_eq!(line.holder, None);
        assert!(line.deduced);
        let line = Line::parse("2026-12-20T09:00+00:00 en-cours hermes ~").unwrap();
        assert_eq!(line.holder.as_deref(), Some("hermes"));
        assert!(line.deduced);
        assert!(Line::parse("2026-12-28T09:10+01:00 done").is_ok());
    }

    fn header(text: &str) -> Mapping {
        crate::item::Document::parse(&format!("---\n{text}---\n"))
            .mapping()
            .unwrap()
            .clone()
    }

    fn lines(header: &Mapping) -> Vec<&str> {
        header
            .get("history")
            .and_then(Value::as_sequence)
            .map(|lines| lines.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default()
    }

    #[test]
    fn now_is_an_observed_date_to_the_minute_with_its_offset() {
        let line = Line::parse(&format!("{} todo", now())).unwrap();
        assert!(!line.deduced);
    }

    #[test]
    fn a_change_of_status_or_holder_appends_one_line_and_nothing_else_does() {
        let mut task = header("status: todo\n");
        let before = Mark::of(&task, Kind::Task);
        record(&mut task, Kind::Task, &before, "2026-12-27T10:02+01:00");
        assert!(lines(&task).is_empty());
        item::set_key(&mut task, "status", Some(Value::from("doing")));
        item::set_key(&mut task, "claimed_by", Some(Value::from("agent:s1/a1")));
        record(&mut task, Kind::Task, &before, "2026-12-27T10:02+01:00");
        assert_eq!(lines(&task), ["2026-12-27T10:02+01:00 doing agent:s1/a1"]);
        let before = Mark::of(&task, Kind::Task);
        item::set_key(&mut task, "claimed_by", None);
        record(&mut task, Kind::Task, &before, "2026-12-27T11:00+01:00");
        assert_eq!(
            lines(&task),
            [
                "2026-12-27T10:02+01:00 doing agent:s1/a1",
                "2026-12-27T11:00+01:00 doing"
            ]
        );
        let mut story = header("status: todo\nclaimed_by: apollo\n");
        let before = Mark::of(&story, Kind::Story);
        item::set_key(&mut story, "status", Some(Value::from("done")));
        record(&mut story, Kind::Story, &before, "2026-12-27T12:00-03:30");
        assert_eq!(lines(&story), ["2026-12-27T12:00-03:30 done"]);
        let mut question = header("status: open\n");
        record(
            &mut question,
            Kind::Question,
            &Mark::default(),
            "2026-12-27T12:00+00:00",
        );
        assert_eq!(lines(&question), ["2026-12-27T12:00+00:00 open"]);
        let mut broken = header("status: todo\nhistory: text\n");
        let before = Mark::of(&broken, Kind::Task);
        item::set_key(&mut broken, "status", Some(Value::from("done")));
        record(&mut broken, Kind::Task, &before, "2026-12-27T12:00+00:00");
        assert_eq!(broken.get("history"), Some(&Value::from("text")));
    }

    #[test]
    fn renames_rewrite_the_lines_that_name_the_status_or_the_holder() {
        let mut task = header(
            "history:\n- 2026-12-01T09:00+01:00 doing apollo ~\n- 2026-12-02T09:00+01:00 doing agent:apollo\n- bad line\n- 2026-12-03T09:00+01:00 done\n",
        );
        assert!(names_status(&task, "doing"));
        assert!(names_holder(&task, "apollo"));
        assert!(rename_status(&mut task, "doing", "working"));
        assert!(rename_holder(&mut task, "apollo", "aloxias"));
        assert!(!rename_holder(&mut task, "apollo", "aloxias"));
        assert_eq!(
            lines(&task),
            [
                "2026-12-01T09:00+01:00 working aloxias ~",
                "2026-12-02T09:00+01:00 working agent:apollo",
                "bad line",
                "2026-12-03T09:00+01:00 done"
            ]
        );
    }

    #[test]
    fn a_line_out_of_its_grammar_says_which_field_does_not_read() {
        for (text, expected) in [
            ("2026-12-27T10:02+01:00", Unreadable::Fields),
            ("2026-12-27T10:02+01:00  todo", Unreadable::Fields),
            ("2026-12-27T10:02+01:00 todo ", Unreadable::Fields),
            ("2026-12-27T10:02+01:00 todo hermes ~ ~", Unreadable::Fields),
            (
                "2026-12-27T10:02+01:00 todo ~ hermes",
                Unreadable::Holder("~".to_owned()),
            ),
            ("2026-12-27 todo", Unreadable::Date("2026-12-27".to_owned())),
            (
                "2026-12-27T10:02:00+01:00 todo",
                Unreadable::Date("2026-12-27T10:02:00+01:00".to_owned()),
            ),
            (
                "2026-12-27T10:02Z todo",
                Unreadable::Date("2026-12-27T10:02Z".to_owned()),
            ),
            (
                "2026-12-27T10:02+0100 todo",
                Unreadable::Date("2026-12-27T10:02+0100".to_owned()),
            ),
            (
                "2026-02-30T10:02+01:00 todo",
                Unreadable::Date("2026-02-30T10:02+01:00".to_owned()),
            ),
            (
                "2026-12-27T24:00+01:00 todo",
                Unreadable::Date("2026-12-27T24:00+01:00".to_owned()),
            ),
            (
                "2026-12-27T10:02+01:60 todo",
                Unreadable::Date("2026-12-27T10:02+01:60".to_owned()),
            ),
            (
                "2026-12-27T10:02+01:00 Todo",
                Unreadable::Status("Todo".to_owned()),
            ),
            (
                "2026-12-27T10:02+01:00 to_do",
                Unreadable::Status("to_do".to_owned()),
            ),
            (
                "2026-12-27T10:02+01:00 todo Hermes",
                Unreadable::Holder("Hermes".to_owned()),
            ),
            (
                "2026-12-27T10:02+01:00 todo agent:",
                Unreadable::Holder("agent:".to_owned()),
            ),
            (
                "2026-12-27T10:02+01:00 todo hermes ?",
                Unreadable::Suffix("?".to_owned()),
            ),
        ] {
            assert_eq!(Line::parse(text), Err(expected), "{text}");
        }
    }

    #[test]
    fn catching_up_appends_one_deduced_line_with_the_status_and_holder_of_the_header() {
        let mut task =
            header("status: doing\nclaimed_by: hermes\nhistory:\n- 2026-12-20T09:00+01:00 todo\n");
        assert_eq!(
            catch_up(&mut task, Kind::Task, "2026-12-21T10:30+01:00").as_deref(),
            Some("2026-12-21T10:30+01:00 doing hermes ~")
        );
        assert_eq!(
            lines(&task),
            [
                "2026-12-20T09:00+01:00 todo",
                "2026-12-21T10:30+01:00 doing hermes ~"
            ]
        );
        assert_eq!(
            catch_up(&mut task, Kind::Task, "2026-12-22T10:30+01:00"),
            None
        );
        assert_eq!(lines(&task).len(), 2);
    }

    #[test]
    fn catching_up_never_dates_the_line_before_the_last_one() {
        let mut story =
            header("status: done\nclaimed_by: hermes\nhistory:\n- 2026-12-20T09:00+01:00 doing\n");
        assert_eq!(
            catch_up(&mut story, Kind::Story, "2026-12-20T07:59+00:00").as_deref(),
            Some("2026-12-20T09:00+01:00 done ~")
        );
    }

    #[test]
    fn catching_up_leaves_a_history_that_is_missing_or_does_not_read() {
        let mut bare = header("status: doing\n");
        assert_eq!(
            catch_up(&mut bare, Kind::Task, "2026-12-21T10:30+01:00"),
            None
        );
        assert!(bare.get("history").is_none());
        let mut broken =
            header("status: doing\nhistory:\n- 2026-12-20T09:00+01:00 todo\n- bad line\n");
        assert_eq!(
            catch_up(&mut broken, Kind::Task, "2026-12-21T10:30+01:00"),
            None
        );
        assert_eq!(lines(&broken).len(), 2);
    }
}
