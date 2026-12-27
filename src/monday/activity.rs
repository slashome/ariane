//! What monday remembers of a ticket's status: the label it was created on
//! and every change of its status column, read from the board's activity log
//! (ADR-0045 §8). Only read, never written: `ariane fix` recovers from it the
//! `history` of an item bound to a ticket.
//!
//! The activity log keeps `update_column_value` events, each with the label
//! before and after the change in its `data`, and dates them in units of 100
//! nanoseconds since the Unix epoch. The ticket's `created_at` dates the label
//! it started on, the one before its first change. A ticket whose log holds
//! no change gives nothing: the log may have been trimmed by monday's
//! retention, and its current label alone would date nothing that happened.

use std::collections::BTreeMap;

use anyhow::Result;
use jiff::Timestamp;
use serde_json::{Value, json};

use super::Http;

/// The number of tickets asked for in one request.
const CHUNK: usize = 50;

/// The number of events asked for in one page of the activity log.
const PAGE: usize = 500;

/// The most pages read for one chunk of tickets, a bound on a runaway log.
const MAX_PAGES: usize = 40;

/// One label a ticket's status column took, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelChange {
    /// When the ticket took the label.
    pub at: Timestamp,
    /// The label id, as `[tracker.status]` names it.
    pub label: String,
}

/// The activity log of monday, as the recovery of `history` needs it; faked
/// in tests.
pub trait ActivityLog {
    /// The labels each of `tickets` took in the status `column` of `board`,
    /// oldest first; a ticket whose log holds no change is absent.
    ///
    /// # Errors
    ///
    /// Fails when monday cannot be reached or refuses.
    fn label_changes(
        &self,
        board: u64,
        column: &str,
        tickets: &[u64],
    ) -> Result<BTreeMap<u64, Vec<LabelChange>>>;
}

/// One change of a status column, as an activity log event gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Event {
    ticket: u64,
    at: Timestamp,
    before: Option<String>,
    after: String,
}

impl ActivityLog for Http {
    fn label_changes(
        &self,
        board: u64,
        column: &str,
        tickets: &[u64],
    ) -> Result<BTreeMap<u64, Vec<LabelChange>>> {
        let mut changes = BTreeMap::new();
        for chunk in tickets.chunks(CHUNK) {
            let ids: Vec<String> = chunk.iter().map(u64::to_string).collect();
            let created = created_at(&self.query(
                "query($ids:[ID!]){items(ids:$ids,limit:100){id created_at}}",
                json!({ "ids": ids }),
            )?);
            let mut events = Vec::new();
            for page in 1..=MAX_PAGES {
                let body = self.query(
                    "query($board:[ID!],$ids:[ID!],$column:[String!],$limit:Int,$page:Int){boards(ids:$board){activity_logs(item_ids:$ids,column_ids:$column,limit:$limit,page:$page){event data created_at}}}",
                    json!({
                        "board": [board.to_string()],
                        "ids": ids,
                        "column": [column],
                        "limit": PAGE,
                        "page": page,
                    }),
                )?;
                let read = page_length(&body);
                events.extend(events_of(&body, column));
                if read < PAGE {
                    break;
                }
            }
            changes.extend(timelines(events, &created));
        }
        Ok(changes)
    }
}

/// The number of events a page of the activity log holds.
fn page_length(body: &Value) -> usize {
    body["data"]["boards"][0]["activity_logs"]
        .as_array()
        .map_or(0, Vec::len)
}

/// The creation instant of each ticket of an `items` answer.
fn created_at(body: &Value) -> BTreeMap<u64, Timestamp> {
    body["data"]["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let id = item["id"].as_str()?.parse().ok()?;
            let at = item["created_at"].as_str()?.parse().ok()?;
            Some((id, at))
        })
        .collect()
}

/// The changes of the status `column` an `activity_logs` answer holds.
fn events_of(body: &Value, column: &str) -> Vec<Event> {
    body["data"]["boards"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|board| board["activity_logs"].as_array().into_iter().flatten())
        .filter(|log| log["event"].as_str() == Some("update_column_value"))
        .filter_map(|log| {
            let data: Value = serde_json::from_str(log["data"].as_str()?).ok()?;
            if data["column_id"].as_str() != Some(column) {
                return None;
            }
            Some(Event {
                ticket: number(&data["pulse_id"])?,
                at: tenths_of_microseconds(log["created_at"].as_str()?)?,
                before: label_index(&data["previous_value"]),
                after: label_index(&data["value"])?,
            })
        })
        .collect()
}

/// The labels each ticket took, oldest first: the label before its first
/// change, dated from its creation when monday gives it, then each change.
fn timelines(
    mut events: Vec<Event>,
    created: &BTreeMap<u64, Timestamp>,
) -> BTreeMap<u64, Vec<LabelChange>> {
    events.sort_by_key(|event| (event.ticket, event.at));
    let mut timelines: BTreeMap<u64, Vec<LabelChange>> = BTreeMap::new();
    for event in events {
        let timeline = timelines.entry(event.ticket).or_default();
        if timeline.is_empty()
            && let (Some(before), Some(at)) = (&event.before, created.get(&event.ticket))
            && *at <= event.at
        {
            timeline.push(LabelChange {
                at: *at,
                label: before.clone(),
            });
        }
        if timeline.last().is_none_or(|last| last.label != event.after) {
            timeline.push(LabelChange {
                at: event.at,
                label: event.after,
            });
        }
    }
    timelines
}

/// The label id of a status value, `{"label": {"index": 3, …}}`; `None` for
/// an empty value.
fn label_index(value: &Value) -> Option<String> {
    value["label"]["index"]
        .as_u64()
        .map(|index| index.to_string())
}

/// A number monday writes as a JSON number or as a string.
fn number(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
}

/// An activity log date, in units of 100 nanoseconds since the Unix epoch.
fn tenths_of_microseconds(text: &str) -> Option<Timestamp> {
    let units: i128 = text.parse().ok()?;
    Timestamp::from_nanosecond(units.checked_mul(100)?).ok()
}

/// Unit tests of the reading of recorded monday answers.
#[cfg(test)]
mod tests {
    use super::*;

    const ITEMS: &str = include_str!("fixtures/items_created_at.json");
    const ACTIVITY: &str = include_str!("fixtures/activity_logs.json");

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn an_activity_log_gives_each_ticket_its_labels_from_its_creation() {
        let created = created_at(&serde_json::from_str(ITEMS).unwrap());
        let body: Value = serde_json::from_str(ACTIVITY).unwrap();
        assert_eq!(page_length(&body), 5);
        let timelines = timelines(events_of(&body, "task_status"), &created);
        let change = |when: &str, label: &str| LabelChange {
            at: at(when),
            label: label.to_owned(),
        };
        assert_eq!(
            timelines[&1001],
            [
                change("2026-09-01T08:00:00Z", "5"),
                change("2026-09-03T09:15:30Z", "0"),
                change("2026-09-05T16:40:00Z", "8"),
            ]
        );
        assert_eq!(timelines[&1002], [change("2026-09-10T12:00:00Z", "0")]);
        assert!(!timelines.contains_key(&1003));
    }

    #[test]
    fn an_activity_date_is_in_tenths_of_microseconds() {
        assert_eq!(
            tenths_of_microseconds("17567125300000000"),
            Some(at("2025-09-01T07:42:10Z"))
        );
        assert_eq!(tenths_of_microseconds("soon"), None);
    }
}
