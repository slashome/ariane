//! The size columns of the size × impact matrix (SPEC.md §4, ADR-0033).
//!
//! The matrix places the epics and the work outside any epic by the hours of
//! their computed estimate, in columns of weeks of the node's work calendar:
//! up to 1 week, 2 weeks, a month (4 weeks), a quarter (13 weeks), and more.
//! A week is the focused hours per week of the node's carrier (SPEC.md §2.3),
//! busy slots taken out on average over their recurrence, the calendar's
//! knowledge, which is why the columns are computed here and
//! the interface only reads them from `GET /api/nodes`. Without a carrier, or
//! with one whose blocks give no focused hour, a week is 40 hours.

use serde::Serialize;

use crate::calendar::Calendar;
use crate::tree::NodePath;

/// The weeks each bounded column holds at most, smallest first; a last column
/// holds everything above.
pub const WEEKS: [u32; 4] = [1, 2, 4, 13];

/// The names of the bounded columns, in the order of [`WEEKS`].
const LABELS: [&str; 4] = ["≤ 1 week", "≤ 2 weeks", "≤ 1 month", "≤ 1 quarter"];

/// The name of the last column, unbounded.
const MORE: &str = "more";

/// The hours of a week when the node has no calendar to read them from.
pub const DEFAULT_WEEK_HOURS: f64 = 40.0;

/// How many of the smallest columns hold the quick wins, with a high impact.
pub const QUICK_WIN_COLUMNS: usize = 2;

/// One column of the matrix.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Column {
    /// Its name, such as `≤ 2 weeks`.
    pub label: &'static str,
    /// The weeks it holds at most; `None` for the last column.
    pub weeks: Option<u32>,
    /// The hours it holds at most, an estimate of exactly that many included;
    /// `None` for the last column.
    pub hours: Option<f64>,
}

/// The columns of one node's matrix and where their week comes from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Columns {
    /// The node whose calendar blocks give a week, `None` without one.
    pub carrier: Option<NodePath>,
    /// The hours of one week: the carrier's focused hours, else 40.
    pub week_hours: f64,
    /// How many of the smallest columns hold the quick wins.
    pub quick_win_columns: usize,
    /// The columns, smallest first, the last one unbounded.
    pub columns: Vec<Column>,
}

/// The columns of `node`'s matrix, from the focused hours of its carrier in
/// `calendar`.
pub fn columns(calendar: Option<&Calendar>, node: &NodePath) -> Columns {
    let carrier = calendar.and_then(|calendar| {
        calendar
            .carrier(node)
            .map(|(path, entry)| (path, calendar.focused_hours(entry)))
            .filter(|(_, hours)| *hours > 0.0)
    });
    let week_hours = carrier.map_or(DEFAULT_WEEK_HOURS, |(_, hours)| hours);
    let mut columns: Vec<Column> = WEEKS
        .iter()
        .zip(LABELS)
        .map(|(weeks, label)| Column {
            label,
            weeks: Some(*weeks),
            hours: Some(round(f64::from(*weeks) * week_hours)),
        })
        .collect();
    columns.push(Column {
        label: MORE,
        weeks: None,
        hours: None,
    });
    Columns {
        carrier: carrier.map(|(path, _)| path.clone()),
        week_hours,
        quick_win_columns: QUICK_WIN_COLUMNS,
        columns,
    }
}

/// `value` rounded to the hundredth.
fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// Unit tests of the matrix columns.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::check;

    /// A calendar giving `hermes` 45 hours a week at a focus of 0.6, and
    /// `idle` a table without blocks.
    fn calendar() -> Calendar {
        check(
            "version = 1\ntimezone = \"Europe/Paris\"\n[node.\"hermes\"]\nfocus = 0.6\nblocks = [{ days = \"mon-fri\", from = \"09:00\", to = \"18:00\" }]\n",
            |_| true,
        )
        .calendar
        .unwrap()
    }

    /// The upper bounds of `columns`, in hours.
    fn bounds(columns: &Columns) -> Vec<Option<f64>> {
        columns.columns.iter().map(|column| column.hours).collect()
    }

    #[test]
    fn a_node_with_a_carrier_counts_its_columns_in_weeks_of_focused_hours() {
        let calendar = calendar();
        let columns = columns(Some(&calendar), &NodePath::new("hermes/courier"));
        assert_eq!(columns.carrier, Some(NodePath::new("hermes")));
        assert_eq!(columns.week_hours, 27.0);
        assert_eq!(
            bounds(&columns),
            [Some(27.0), Some(54.0), Some(108.0), Some(351.0), None]
        );
        let labels: Vec<&str> = columns.columns.iter().map(|column| column.label).collect();
        assert_eq!(
            labels,
            ["≤ 1 week", "≤ 2 weeks", "≤ 1 month", "≤ 1 quarter", "more"]
        );
        assert_eq!(columns.quick_win_columns, 2);
    }

    #[test]
    fn without_a_carrier_a_week_is_forty_hours() {
        let calendar = calendar();
        for columns in [
            columns(Some(&calendar), &NodePath::new("slashome")),
            columns(None, &NodePath::new("hermes")),
        ] {
            assert_eq!((&columns.carrier, columns.week_hours), (&None, 40.0));
            assert_eq!(
                bounds(&columns),
                [Some(40.0), Some(80.0), Some(160.0), Some(520.0), None]
            );
        }
    }
}
