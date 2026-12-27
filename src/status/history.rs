//! The lines of an item's `history` (SPEC.md §1.3 *History*, ADR-0045):
//! each change of its status or holder, `<date> <status>[ <holder>][ ~]`.
//!
//! [`Line::parse`] reads one line and says why it does not read; `doctor`
//! reports what it finds. Writing the lines is the status writers' job.

use std::fmt;

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::Offset;

use crate::claimant::Claimant;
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

/// Tells whether `status` is written as a status id: a workflow's
/// `^[a-z][a-z0-9-]*$`, or a category id such as `in_progress`, which the
/// default workflow uses.
fn is_status_id(status: &str) -> bool {
    schema::is_option_id(status) || Category::ALL.iter().any(|category| category.id() == status)
}

/// The instant of `YYYY-MM-DDTHH:MM±HH:MM`, when it is one.
fn instant(text: &str) -> Option<Timestamp> {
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
}
