//! Fixture tests of the forecast engine: content repositories written to a
//! temporary directory, a calendar given as text, and `now` fixed.

use std::collections::HashMap;
use std::path::PathBuf;

use jiff::Timestamp;

use super::*;
use crate::calendar;
use crate::history::{History, Transition};
use crate::tree::fixture::Repo;

/// Releases `1.0` and `2.0` and a parking `later`, sizes priced 1 to 16
/// hours, no testing.
const NODE: &str = "[[release]]\nname = \"1.0\"\n\n[[release]]\nname = \"2.0\"\n\n[[release]]\nname = \"later\"\nparking = true\n\n[estimates]\n1 = 1\n2 = 2\n3 = 4\n5 = 8\n8 = 16\ntest_ratio = 0\n";

/// Mondays 09:00–13:00 in Paris at half focus, the 23rd of November off.
const PARIS: &str = "version = 1\ntimezone = \"Europe/Paris\"\ndays_off = [\"2026-11-23\"]\n\n[node.\"p\"]\nfocus = 0.5\nblocks = [{ days = \"mon\", from = \"09:00\", to = \"13:00\" }]\n";

/// An item of node `node` with `id`, `status` and extra header lines.
fn item_of(node: &str, id: &str, status: &str, extra: &str) -> String {
    format!(
        "---\nariane: 3\nnode: {node}\nid: {id}\ntitle: {id}\nstatus: {status}\n{extra}---\n# {id}\n"
    )
}

/// An item of node `p`.
fn item(id: &str, status: &str, extra: &str) -> String {
    item_of("p", id, status, extra)
}

/// A repository whose node `p` declares `node_toml`.
fn repo(node_toml: &str) -> Repo {
    let repo = Repo::new();
    repo.write("p/node.toml", node_toml);
    repo
}

/// [`NODE`] with testing at half the hours, by `tester`.
fn tested_by(tester: &str) -> String {
    format!(
        "{}tester = \"{tester}\"\n",
        NODE.replace("test_ratio = 0", "test_ratio = 0.5")
    )
}

/// `node_toml` with the default workflow and a status `a-tester` of the
/// `in_progress` category at the `testing` stage.
fn with_testing(node_toml: &str) -> String {
    let mut text = node_toml.to_owned();
    for category in [
        "backlog",
        "todo",
        "in_progress",
        "waiting",
        "blocked",
        "done",
        "dropped",
    ] {
        text.push_str(&format!(
            "\n[[workflow]]\nid = \"{category}\"\nlabel = \"{category}\"\ncategory = \"{category}\"\n"
        ));
    }
    text.push_str(
        "\n[[workflow]]\nid = \"a-tester\"\nlabel = \"À tester\"\ncategory = \"in_progress\"\nstage = \"testing\"\n",
    );
    text
}

/// The moment `text`, RFC 3339.
fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

/// A Monday morning, before any block.
fn monday() -> Timestamp {
    at("2026-11-16T07:00:00Z")
}

/// The forecast of `node` in `repo`, with the calendar `calendar` if any.
fn forecast_of(repo: &Repo, node: &str, calendar: Option<&str>, now: Timestamp) -> Forecast {
    let tree = Tree::load(repo.root()).unwrap();
    let calendar = calendar.map(|text| calendar::check(text, |_| true).calendar.unwrap());
    build(&tree, calendar.as_ref(), None, &NodePath::new(node), now)
}

/// The forecast of node `p` without calendar.
fn relative(repo: &Repo) -> Forecast {
    forecast_of(repo, "p", None, monday())
}

/// Every piece of work of the forecast, in release, epic and story order.
fn works(forecast: &Forecast) -> Vec<&WorkPlan> {
    forecast
        .releases
        .iter()
        .flat_map(|release| &release.epics)
        .flat_map(|epic| &epic.stories)
        .flat_map(|story| &story.work)
        .collect()
}

/// The references of the owner's sequence, in order.
fn sequence(forecast: &Forecast) -> Vec<String> {
    let mut placed: Vec<(usize, String)> = works(forecast)
        .into_iter()
        .filter_map(|work| Some((work.sequence?, work.reference.clone())))
        .collect();
    placed.sort();
    placed.into_iter().map(|(_, reference)| reference).collect()
}

/// The piece of work `reference`.
fn work<'a>(forecast: &'a Forecast, reference: &str) -> &'a WorkPlan {
    works(forecast)
        .into_iter()
        .find(|work| work.reference == reference)
        .unwrap()
}

/// The references a warning of `kind` flags, checking its count.
fn flagged(forecast: &Forecast, kind: WarningKind) -> Vec<String> {
    forecast
        .warnings
        .iter()
        .find(|warning| warning.kind == kind)
        .map(|warning| {
            assert_eq!(warning.count, warning.items.len());
            warning
                .items
                .iter()
                .map(|item| item.reference.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// `(hours, at)` of a moment.
fn moment(moment: &Option<Moment>) -> (f64, Option<&str>) {
    let moment = moment.as_ref().unwrap();
    (moment.hours, moment.at.as_deref())
}

/// The release named `name`.
fn release<'a>(forecast: &'a Forecast, name: &str) -> &'a ReleasePlan {
    forecast
        .releases
        .iter()
        .find(|release| release.name == name)
        .unwrap()
}

/// `(start, end)` hours of a span.
fn hours(span: &Option<Span>) -> (f64, f64) {
    let span = span.as_ref().unwrap();
    (span.start.hours, span.end.hours)
}

#[test]
fn work_follows_releases_then_epics_then_stories_then_rank() {
    let repo = repo(NODE);
    repo.write(
        "p/epics/E1-a.md",
        &item("E1", "todo", "release: '1.0'\nrank: 2000\n"),
    )
    .write(
        "p/epics/E2-b.md",
        &item("E2", "todo", "release: '1.0'\nrank: 1000\n"),
    )
    .write(
        "p/stories/S1-a.md",
        &item("S1", "todo", "parent: E1\nrank: 1\n"),
    )
    .write("p/stories/S2-b.md", &item("S2", "todo", "parent: E2\n"))
    .write(
        "p/stories/S3-c.md",
        &item("S3", "todo", "parent: E1\nrank: 2\n"),
    )
    .write(
        "p/tasks/T1-a.md",
        &item("T1", "todo", "parent: S1\nsize: 2\nrank: 20\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "todo", "parent: S1\nsize: 2\nrank: 10\n"),
    )
    .write(
        "p/tasks/T3-c.md",
        &item("T3", "todo", "parent: S2\nsize: 2\n"),
    )
    .write(
        "p/tasks/T4-d.md",
        &item("T4", "todo", "parent: S3\nsize: 2\n"),
    )
    .write(
        "p/tasks/T5-e.md",
        &item("T5", "todo", "release: '1.0'\nsize: 2\n"),
    )
    .write(
        "p/tasks/T6-f.md",
        &item("T6", "todo", "parent: S2\nrelease: '2.0'\nsize: 2\n"),
    );
    let forecast = relative(&repo);
    assert_eq!(
        sequence(&forecast),
        ["p#T3", "p#T2", "p#T1", "p#T4", "p#T5", "p#T6"]
    );
    let first = release(&forecast, "1.0");
    let epics: Vec<Option<&str>> = first
        .epics
        .iter()
        .map(|epic| epic.reference.as_deref())
        .collect();
    assert_eq!(epics, [Some("p#E2"), Some("p#E1"), None]);
    let stories: Vec<Option<&str>> = first.epics[1]
        .stories
        .iter()
        .map(|story| story.reference.as_deref())
        .collect();
    assert_eq!(stories, [Some("p#S1"), Some("p#S3")]);
    assert_eq!(first.epics[2].stories[0].reference, None);
    assert_eq!((first.summary.hours, first.summary.open), (10.0, 5));
    assert_eq!(hours(&first.summary.span), (0.0, 10.0));
    let second = release(&forecast, "2.0");
    assert_eq!(second.epics[0].reference.as_deref(), Some("p#E2"));
    assert_eq!(moment(&work(&forecast, "p#T6").start), (10.0, None));
    assert_eq!(forecast.hours, 12.0);
    assert!(!forecast.dated);
}

#[test]
fn dependencies_on_tasks_stories_and_epics_pass_over_work_not_ready() {
    let repo = repo(NODE);
    repo.write(
        "p/epics/E0-a.md",
        &item("E0", "todo", "release: '1.0'\nrank: 1\n"),
    )
    .write(
        "p/epics/E1-b.md",
        &item("E1", "todo", "release: '1.0'\nrank: 2\n"),
    )
    .write(
        "p/stories/S0-a.md",
        &item("S0", "todo", "parent: E0\nrank: 1\n"),
    )
    .write(
        "p/stories/S4-b.md",
        &item("S4", "todo", "parent: E0\nrank: 2\ndepends_on:\n- E1\n"),
    )
    .write(
        "p/stories/S1-c.md",
        &item("S1", "todo", "parent: E1\nrank: 1\n"),
    )
    .write(
        "p/stories/S5-d.md",
        &item("S5", "todo", "parent: E1\nrank: 2\n"),
    )
    .write(
        "p/tasks/T0-a.md",
        &item("T0", "todo", "parent: S0\nsize: 2\ndepends_on:\n- S1\n"),
    )
    .write(
        "p/tasks/T7-b.md",
        &item("T7", "todo", "parent: S4\nsize: 2\n"),
    )
    .write(
        "p/tasks/T1-c.md",
        &item("T1", "todo", "parent: S1\nsize: 2\nrank: 1\n"),
    )
    .write(
        "p/tasks/T2-d.md",
        &item("T2", "todo", "parent: S1\nsize: 2\nrank: 2\n"),
    )
    .write(
        "p/tasks/T8-e.md",
        &item("T8", "todo", "parent: S5\nsize: 2\n"),
    )
    .write(
        "p/tasks/T5-f.md",
        &item(
            "T5",
            "todo",
            "release: '1.0'\nsize: 2\nrank: 5\ndepends_on:\n- T6\n",
        ),
    )
    .write(
        "p/tasks/T6-g.md",
        &item("T6", "todo", "release: '1.0'\nsize: 2\nrank: 6\n"),
    )
    .write(
        "p/tasks/T9-h.md",
        &item(
            "T9",
            "todo",
            "release: '1.0'\nsize: 2\nrank: 9\ndepends_on:\n- T10\n",
        ),
    )
    .write(
        "p/tasks/T10-i.md",
        &item("T10", "done", "release: '1.0'\nsize: 2\n"),
    );
    let forecast = relative(&repo);
    assert_eq!(
        sequence(&forecast),
        [
            "p#T1", "p#T2", "p#T0", "p#T8", "p#T7", "p#T6", "p#T5", "p#T9"
        ]
    );
    let epic = &release(&forecast, "1.0").epics[0];
    assert_eq!(epic.reference.as_deref(), Some("p#E0"));
    assert_eq!(hours(&epic.summary.span), (4.0, 10.0));
    assert!(forecast.unscheduled.is_empty());
    assert!(flagged(&forecast, WarningKind::DependencyCycle).is_empty());
}

#[test]
fn a_dependency_cycle_is_left_unscheduled_with_what_waits_on_it() {
    let repo = repo(NODE);
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "todo", "release: '1.0'\ndepends_on:\n- T2\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "todo", "release: '1.0'\ndepends_on:\n- T1\n"),
    )
    .write(
        "p/tasks/T3-c.md",
        &item("T3", "todo", "release: '1.0'\ndepends_on:\n- T1\n"),
    )
    .write("p/tasks/T4-d.md", &item("T4", "todo", "release: '1.0'\n"));
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T4"]);
    let reasons: Vec<(&str, Reason)> = forecast
        .unscheduled
        .iter()
        .map(|entry| (entry.reference.as_str(), entry.reason))
        .collect();
    assert_eq!(
        reasons,
        [
            ("p#T1", Reason::Cycle),
            ("p#T2", Reason::Cycle),
            ("p#T3", Reason::BlockedByCycle)
        ]
    );
    assert_eq!(
        flagged(&forecast, WarningKind::DependencyCycle),
        ["p#T1", "p#T2"]
    );
}

#[test]
fn an_open_question_unschedules_what_depends_on_it_directly_or_through_a_chain() {
    let repo = repo(NODE);
    repo.write(
        "p/questions/Q1-q.md",
        "---\nariane: 3\nnode: p\nid: Q1\ntitle: Q1\nstatus: open\nasked_to: [slashome]\n---\n",
    )
    .write(
        "p/questions/Q2-q.md",
        "---\nariane: 3\nnode: p\nid: Q2\ntitle: Q2\nstatus: answered\nasked_to: [slashome]\nanswer: yes\nanswered: 2026-11-26\n---\n",
    )
    .write(
        "p/tasks/T1-a.md",
        &item("T1", "todo", "release: '1.0'\ndepends_on:\n- Q1\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "todo", "release: '1.0'\ndepends_on:\n- T1\n"),
    )
    .write(
        "p/tasks/T3-c.md",
        &item("T3", "todo", "release: '1.0'\ndepends_on:\n- Q2\n"),
    )
    .write("p/tasks/T4-d.md", &item("T4", "todo", "release: '1.0'\n"));
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T3", "p#T4"]);
    let reasons: Vec<(&str, Reason)> = forecast
        .unscheduled
        .iter()
        .map(|entry| (entry.reference.as_str(), entry.reason))
        .collect();
    assert_eq!(
        reasons,
        [
            ("p#T1", Reason::OpenQuestion),
            ("p#T2", Reason::OpenQuestion)
        ]
    );
    assert!(flagged(&forecast, WarningKind::UnscheduledDependency).is_empty());
    assert!(flagged(&forecast, WarningKind::DependencyCycle).is_empty());
}

#[test]
fn an_open_question_of_a_story_blocks_every_task_inside_it() {
    let repo = repo(NODE);
    repo.write(
        "p/questions/Q1-q.md",
        "---\nariane: 3\nnode: p\nid: Q1\ntitle: Q1\nstatus: open\nasked_to: [slashome]\nparent: S1\n---\n",
    )
    .write(
        "p/stories/S1-s.md",
        &item("S1", "todo", "release: '1.0'\ndepends_on:\n- Q1\n"),
    )
    .write("p/tasks/T1-a.md", &item("T1", "todo", "parent: S1\n"))
    .write("p/tasks/T2-b.md", &item("T2", "todo", "release: '1.0'\n"));
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T2"]);
    let reasons: Vec<(&str, Reason)> = forecast
        .unscheduled
        .iter()
        .map(|entry| (entry.reference.as_str(), entry.reason))
        .collect();
    assert_eq!(reasons, [("p#T1", Reason::OpenQuestion)]);
}

#[test]
fn dropped_work_unschedules_what_depends_on_it_directly_or_through_a_chain() {
    let repo = repo(NODE);
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "dropped", "release: '1.0'\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "todo", "release: '1.0'\ndepends_on:\n- T1\n"),
    )
    .write(
        "p/tasks/T3-c.md",
        &item("T3", "todo", "release: '1.0'\ndepends_on:\n- T2\n"),
    )
    .write("p/tasks/T4-d.md", &item("T4", "todo", "release: '1.0'\n"));
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T4"]);
    let reasons: Vec<(&str, Reason)> = forecast
        .unscheduled
        .iter()
        .map(|entry| (entry.reference.as_str(), entry.reason))
        .collect();
    assert_eq!(
        reasons,
        [
            ("p#T2", Reason::DroppedDependency),
            ("p#T3", Reason::DroppedDependency)
        ]
    );
    assert!(flagged(&forecast, WarningKind::UnscheduledDependency).is_empty());
}

#[test]
fn a_dropped_story_named_by_a_story_holds_back_every_task_inside_it() {
    let repo = repo(NODE);
    repo.write("p/stories/S1-s.md", &item("S1", "dropped", ""))
        .write("p/tasks/T1-a.md", &item("T1", "done", "parent: S1\n"))
        .write(
            "p/stories/S2-s.md",
            &item("S2", "todo", "release: '1.0'\ndepends_on:\n- S1\n"),
        )
        .write("p/tasks/T2-b.md", &item("T2", "todo", "parent: S2\n"))
        .write("p/tasks/T3-c.md", &item("T3", "todo", "release: '1.0'\n"));
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T3"]);
    let reasons: Vec<(&str, Reason)> = forecast
        .unscheduled
        .iter()
        .map(|entry| (entry.reference.as_str(), entry.reason))
        .collect();
    assert_eq!(reasons, [("p#T2", Reason::DroppedDependency)]);
}

#[test]
fn finished_work_naming_dropped_work_holds_nothing_back() {
    let repo = repo(NODE);
    repo.write("p/tasks/T1-a.md", &item("T1", "dropped", ""))
        .write("p/stories/S1-s.md", &item("S1", "todo", "release: '1.0'\n"))
        .write(
            "p/tasks/T2-b.md",
            &item("T2", "dropped", "parent: S1\ndepends_on:\n- T1\n"),
        )
        .write("p/tasks/T3-c.md", &item("T3", "todo", "parent: S1\n"))
        .write(
            "p/tasks/T4-d.md",
            &item("T4", "todo", "release: '1.0'\ndepends_on:\n- S1\n"),
        );
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T3", "p#T4"]);
    assert!(forecast.unscheduled.is_empty());
}

#[test]
fn an_open_question_comes_before_dropped_work_as_the_reason() {
    let repo = repo(NODE);
    repo.write(
        "p/questions/Q1-q.md",
        "---\nariane: 3\nnode: p\nid: Q1\ntitle: Q1\nstatus: open\nasked_to: [slashome]\n---\n",
    )
    .write("p/tasks/T1-a.md", &item("T1", "dropped", ""))
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "todo", "release: later\ndepends_on:\n- T1\n- Q1\n"),
    )
    .write(
        "p/tasks/T3-c.md",
        &item("T3", "todo", "release: later\ndepends_on:\n- T1\n"),
    );
    let forecast = relative(&repo);
    let reasons: Vec<(&str, Reason)> = forecast
        .unscheduled
        .iter()
        .map(|entry| (entry.reference.as_str(), entry.reason))
        .collect();
    assert_eq!(
        reasons,
        [
            ("p#T2", Reason::OpenQuestion),
            ("p#T3", Reason::DroppedDependency)
        ]
    );
}

#[test]
fn parking_unplanned_and_undeclared_work_is_shown_not_scheduled() {
    let repo = repo(NODE);
    repo.write("p/tasks/T1-a.md", &item("T1", "todo", "release: later\n"))
        .write("p/tasks/T2-b.md", &item("T2", "todo", ""))
        .write("p/tasks/T3-c.md", &item("T3", "todo", "release: '9.9'\n"))
        .write(
            "p/tasks/T4-d.md",
            &item("T4", "todo", "release: '1.0'\nsize: 2\ndepends_on:\n- T1\n"),
        )
        .write(
            "p/tasks/T5-e.md",
            &item("T5", "dropped", "release: '1.0'\n"),
        );
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T4"]);
    assert_eq!(forecast.releases.len(), 2);
    let reasons: Vec<(&str, Reason, Option<&str>)> = forecast
        .unscheduled
        .iter()
        .map(|entry| {
            (
                entry.reference.as_str(),
                entry.reason,
                entry.release.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        reasons,
        [
            ("p#T1", Reason::Parking, Some("later")),
            ("p#T2", Reason::NoRelease, None),
            ("p#T3", Reason::UndeclaredRelease, Some("9.9")),
        ]
    );
    assert_eq!(flagged(&forecast, WarningKind::WithoutRelease), ["p#T2"]);
    assert_eq!(flagged(&forecast, WarningKind::UndeclaredRelease), ["p#T3"]);
    assert_eq!(
        flagged(&forecast, WarningKind::UnscheduledDependency),
        ["p#T4"]
    );
    assert_eq!(release(&forecast, "1.0").summary.open, 1);
}

#[test]
fn a_closed_release_is_delivered_its_finished_work_shown_and_its_open_work_not_scheduled() {
    let repo = repo(&NODE.replace("name = \"1.0\"\n", "name = \"1.0\"\nclosed = 2026-11-10\n"));
    repo.write(
        "p/archives/tasks/T1-a.md",
        &item(
            "T1",
            "done",
            "release: '1.0'\nclosed: 2026-11-09\nsize: 2\n",
        ),
    )
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "todo", "release: '1.0'\nsize: 2\n"),
    )
    .write(
        "p/tasks/T3-c.md",
        &item("T3", "todo", "release: '2.0'\nsize: 2\n"),
    );
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T3"]);
    let closed = release(&forecast, "1.0");
    assert_eq!(closed.closed_on.as_deref(), Some("2026-11-10"));
    assert!(closed.summary.span.is_none());
    assert_eq!((closed.summary.done, closed.summary.open), (1, 0));
    assert_eq!(release(&forecast, "2.0").closed_on, None);
    let json = serde_json::to_value(closed).unwrap();
    assert_eq!(json["closed_on"], "2026-11-10");
    assert_eq!(json["closed"]["to"], "2026-11-09");
    assert_eq!(forecast.unscheduled.len(), 1);
    assert_eq!(forecast.unscheduled[0].reference, "p#T2");
    assert_eq!(forecast.unscheduled[0].reason, Reason::ClosedRelease);
    assert_eq!(forecast.unscheduled[0].release.as_deref(), Some("1.0"));
}

#[test]
fn an_unsplit_story_or_epic_is_one_block_at_its_provisional_size() {
    let repo = repo(NODE);
    repo.write("p/epics/E1-a.md", &item("E1", "todo", "release: '1.0'\n"))
        .write(
            "p/epics/E2-b.md",
            &item("E2", "todo", "release: '1.0'\nsize: 8\n"),
        )
        .write("p/stories/S2-a.md", &item("S2", "todo", "parent: E2\n"))
        .write(
            "p/stories/S1-b.md",
            &item("S1", "todo", "release: '1.0'\nsize: 5\n"),
        )
        .write(
            "p/tasks/T1-a.md",
            &item("T1", "todo", "parent: S2\nsize: 2\n"),
        );
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#E1", "p#T1", "p#S1"]);
    let epic = work(&forecast, "p#E1");
    assert_eq!(
        (epic.kind, epic.hours, epic.basis),
        (Kind::Epic, 4.0, Basis::Default)
    );
    let story = work(&forecast, "p#S1");
    assert_eq!(
        (story.kind, story.hours, story.basis),
        (Kind::Story, 8.0, Basis::Provisional)
    );
    assert_eq!(
        flagged(&forecast, WarningKind::Provisional),
        ["p#E1", "p#S1"]
    );
    assert_eq!(forecast.hours, 14.0);
}

#[test]
fn the_owner_tests_with_hours_and_others_validate_while_the_next_task_proceeds() {
    let owner = repo(&tested_by("owner"));
    let others = repo(&tested_by("others"));
    for repo in [&owner, &others] {
        repo.write(
            "p/tasks/T1-a.md",
            &item("T1", "todo", "release: '1.0'\nsize: 2\nrank: 1\n"),
        )
        .write(
            "p/tasks/T2-b.md",
            &item("T2", "todo", "release: '1.0'\nsize: 2\nrank: 2\n"),
        );
    }
    let forecast = relative(&owner);
    let first = work(&forecast, "p#T1");
    let phases: Vec<(Phase, f64, f64)> = first
        .segments
        .iter()
        .map(|segment| (segment.phase, segment.start.hours, segment.end.hours))
        .collect();
    assert_eq!(phases, [(Phase::Work, 0.0, 2.0), (Phase::Test, 2.0, 3.0)]);
    assert_eq!(first.validation, None);
    assert_eq!(moment(&work(&forecast, "p#T2").start), (3.0, None));
    assert_eq!(hours(&release(&forecast, "1.0").summary.span).1, 6.0);

    let forecast = relative(&others);
    let first = work(&forecast, "p#T1");
    assert_eq!(first.segments.len(), 1);
    assert_eq!(moment(&first.end), (2.0, None));
    assert_eq!(hours(&first.validation), (2.0, 3.0));
    assert_eq!(moment(&first.delivered), (3.0, None));
    assert_eq!(moment(&work(&forecast, "p#T2").start), (2.0, None));
    assert_eq!(hours(&release(&forecast, "1.0").summary.span), (0.0, 5.0));
    assert_eq!(forecast.test_hours, 2.0);
}

#[test]
fn waiting_work_is_a_delay_and_work_in_progress_counts_all_its_hours() {
    let repo = repo(&tested_by("owner"));
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "waiting", "release: '1.0'\nsize: 2\nrank: 1\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "in_progress", "release: '1.0'\nsize: 3\nrank: 2\n"),
    );
    let forecast = relative(&repo);
    let waiting = work(&forecast, "p#T1");
    assert_eq!((waiting.stage, waiting.sequence), (Stage::Waiting, None));
    assert!(waiting.segments.is_empty());
    assert_eq!(hours(&waiting.validation), (0.0, 1.0));
    let started = work(&forecast, "p#T2");
    assert_eq!(
        (started.stage, started.sequence, started.hours),
        (Stage::InProgress, Some(0), 4.0)
    );
    assert_eq!(moment(&started.end), (6.0, None));
}

#[test]
fn work_in_testing_counts_only_its_testing_in_the_owners_hours() {
    let repo = repo(&with_testing(&tested_by("owner")));
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "a-tester", "release: '1.0'\nsize: 3\nrank: 2\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "todo", "release: '1.0'\nsize: 2\nrank: 1\n"),
    );
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T1", "p#T2"]);
    let testing = work(&forecast, "p#T1");
    assert_eq!(
        (testing.stage, testing.hours, testing.test_hours),
        (Stage::Testing, 0.0, 2.0)
    );
    let phases: Vec<(Phase, f64, f64)> = testing
        .segments
        .iter()
        .map(|segment| (segment.phase, segment.start.hours, segment.end.hours))
        .collect();
    assert_eq!(phases, [(Phase::Test, 0.0, 2.0)]);
    assert_eq!(testing.validation, None);
    assert_eq!(moment(&work(&forecast, "p#T2").start), (2.0, None));
    assert_eq!(forecast.hours, 2.0);
    assert_eq!(forecast.test_hours, 3.0);
}

#[test]
fn work_in_testing_by_others_is_a_validation_from_now() {
    let repo = repo(&with_testing(&tested_by("others")));
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "a-tester", "release: '1.0'\nsize: 3\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "todo", "release: '1.0'\nsize: 2\n"),
    );
    let forecast = relative(&repo);
    let testing = work(&forecast, "p#T1");
    assert_eq!((testing.stage, testing.sequence), (Stage::Testing, None));
    assert!(testing.segments.is_empty());
    assert_eq!(hours(&testing.validation), (0.0, 2.0));
    assert_eq!(moment(&testing.delivered), (2.0, None));
    assert_eq!(sequence(&forecast), ["p#T2"]);
    assert_eq!(moment(&work(&forecast, "p#T2").start), (0.0, None));
}

#[test]
fn work_in_progress_comes_first_within_its_release_dependencies_kept() {
    let repo = repo(&with_testing(NODE));
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "todo", "release: '1.0'\nsize: 2\nrank: 1\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "todo", "release: '1.0'\nsize: 2\nrank: 2\n"),
    )
    .write(
        "p/tasks/T3-c.md",
        &item("T3", "in_progress", "release: '2.0'\nsize: 2\nrank: 5\n"),
    )
    .write(
        "p/tasks/T4-d.md",
        &item("T4", "a-tester", "release: '2.0'\nsize: 2\nrank: 4\n"),
    )
    .write(
        "p/tasks/T7-g.md",
        &item("T7", "todo", "release: '2.0'\nsize: 2\nrank: 1\n"),
    )
    .write(
        "p/tasks/T5-e.md",
        &item("T5", "in_progress", "release: '1.0'\nsize: 2\nrank: 9\n"),
    )
    .write(
        "p/tasks/T6-f.md",
        &item(
            "T6",
            "in_progress",
            "release: '1.0'\nsize: 2\nrank: 8\ndepends_on: [T2]\n",
        ),
    );
    let forecast = relative(&repo);
    assert_eq!(
        sequence(&forecast),
        ["p#T5", "p#T1", "p#T2", "p#T6", "p#T4", "p#T3", "p#T7"]
    );
    assert_eq!(hours(&release(&forecast, "1.0").summary.span), (0.0, 8.0));
    assert_eq!(hours(&release(&forecast, "2.0").summary.span), (8.0, 12.0));
    assert_eq!(
        flagged(&forecast, WarningKind::StartedOutOfOrder),
        ["p#T4", "p#T3"]
    );
    let first = release(&forecast, "1.0");
    let shown: Vec<&str> = first.epics[0].stories[0]
        .work
        .iter()
        .map(|work| work.reference.as_str())
        .collect();
    assert_eq!(shown, ["p#T1", "p#T2", "p#T6", "p#T5"]);
}

#[test]
fn finished_work_sits_at_its_closing_date_and_takes_no_hours() {
    let repo = repo(NODE);
    repo.write(
        "p/tasks/T1-a.md",
        &item(
            "T1",
            "done",
            "release: '1.0'\nsize: 2\nclosed: 2026-11-02\n",
        ),
    )
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "done", "release: '1.0'\nsize: 2\n"),
    )
    .write(
        "p/tasks/T3-c.md",
        &item("T3", "done", "release: '1.0'\nsize: 2\n"),
    )
    .write(
        "p/tasks/T4-d.md",
        &item("T4", "todo", "release: '1.0'\nsize: 2\n"),
    );
    let tree = Tree::load(repo.root()).unwrap();
    let transition = |date: &str, status: &str| Transition {
        date: date.to_owned(),
        status: Some(status.to_owned()),
    };
    let history = History {
        updated: HashMap::new(),
        statuses: HashMap::from([(
            PathBuf::from("tree/p/tasks/T2-b.md"),
            vec![
                transition("2026-10-01", "todo"),
                transition("2026-10-09", "done"),
            ],
        )]),
        ..History::default()
    };
    let forecast = build(&tree, None, Some(&history), &NodePath::new("p"), monday());
    assert_eq!(sequence(&forecast), ["p#T4"]);
    assert_eq!(moment(&work(&forecast, "p#T4").start), (0.0, None));
    let exact = work(&forecast, "p#T1");
    assert_eq!(
        (exact.stage, exact.sequence, exact.hours),
        (Stage::Done, None, 2.0)
    );
    assert_eq!(
        exact.closed,
        Some(ClosedDate {
            date: "2026-11-02".to_owned(),
            approximate: false
        })
    );
    assert_eq!(
        work(&forecast, "p#T2").closed,
        Some(ClosedDate {
            date: "2026-10-09".to_owned(),
            approximate: true
        })
    );
    assert_eq!(work(&forecast, "p#T3").closed, None);
    let summary = &release(&forecast, "1.0").summary;
    assert_eq!((summary.done, summary.open, summary.hours), (3, 1, 2.0));
    assert_eq!(
        summary.closed,
        Some(DateRange {
            from: "2026-10-09".to_owned(),
            to: "2026-11-02".to_owned()
        })
    );
}

#[test]
fn the_calendar_dates_the_work_block_by_block_with_focus_and_days_off() {
    let node =
        tested_by("owner").replace("name = \"1.0\"\n", "name = \"1.0\"\ntarget = 2026-12-01\n");
    let repo = repo(&node);
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "todo", "release: '1.0'\nsize: 2\nrank: 1\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item(
            "T2",
            "todo",
            "release: '1.0'\nsize: 1\nrank: 2\ntarget: 2026-12-01\n",
        ),
    );
    let forecast = forecast_of(&repo, "p", Some(PARIS), monday());
    assert!(forecast.dated);
    assert_eq!(forecast.timezone.as_deref(), Some("Europe/Paris"));
    assert_eq!(forecast.now, "2026-11-16T08:00:00+01:00");
    assert_eq!(forecast.carrier, Some(NodePath::new("p")));
    let segments: Vec<(Phase, &str, &str)> = work(&forecast, "p#T1")
        .segments
        .iter()
        .map(|segment| {
            (
                segment.phase,
                segment.start.at.as_deref().unwrap(),
                segment.end.at.as_deref().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        segments,
        [
            (
                Phase::Work,
                "2026-11-16T09:00:00+01:00",
                "2026-11-16T13:00:00+01:00"
            ),
            (
                Phase::Test,
                "2026-11-30T09:00:00+01:00",
                "2026-11-30T11:00:00+01:00"
            ),
        ]
    );
    let second = work(&forecast, "p#T2");
    assert_eq!(
        moment(&second.start),
        (3.0, Some("2026-11-30T11:00:00+01:00"))
    );
    assert_eq!(
        moment(&second.delivered),
        (4.5, Some("2026-12-07T10:00:00+01:00"))
    );
    assert_eq!(second.segments.len(), 2);
    let missed: Vec<(String, Option<String>)> = forecast
        .warnings
        .iter()
        .find(|warning| warning.kind == WarningKind::MissedTarget)
        .unwrap()
        .items
        .iter()
        .map(|item| (item.reference.clone(), item.detail.clone()))
        .collect();
    let detail = Some("target 2026-12-01, forecast 2026-12-07".to_owned());
    assert_eq!(
        missed,
        [
            ("p#T2".to_owned(), detail.clone()),
            ("release 1.0".to_owned(), detail),
        ]
    );
}

#[test]
fn busy_slots_take_their_time_out_of_the_blocks_only_in_the_weeks_they_apply() {
    let repo = repo(NODE);
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "todo", "release: '1.0'\nsize: 3\n"),
    );
    let calendar = "version = 1\ntimezone = \"Europe/Paris\"\nbusy = [{ days = \"mon\", from = \"10:00\", to = \"11:00\", every = 2, since = \"2026-11-16\", label = \"Choir\" }]\n\n[node.\"p\"]\nblocks = [{ days = \"mon\", from = \"09:00\", to = \"13:00\" }]\n";
    let forecast = forecast_of(&repo, "p", Some(calendar), monday());
    let pieces: Vec<(&str, &str)> = work(&forecast, "p#T1")
        .segments
        .iter()
        .map(|segment| {
            (
                segment.start.at.as_deref().unwrap(),
                segment.end.at.as_deref().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        pieces,
        [
            ("2026-11-16T09:00:00+01:00", "2026-11-16T10:00:00+01:00"),
            ("2026-11-16T11:00:00+01:00", "2026-11-16T13:00:00+01:00"),
            ("2026-11-23T09:00:00+01:00", "2026-11-23T10:00:00+01:00"),
        ]
    );
    let later = calendar.replace("2026-11-16", "2026-11-23");
    let forecast = forecast_of(&repo, "p", Some(&later), monday());
    assert_eq!(
        moment(&work(&forecast, "p#T1").delivered),
        (4.0, Some("2026-11-16T13:00:00+01:00"))
    );
}

#[test]
fn blocks_are_read_in_the_calendars_time_zone_from_now_on() {
    let repo = repo(NODE);
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "todo", "release: '1.0'\nsize: 1\n"),
    );
    let calendar = "version = 1\ntimezone = \"America/New_York\"\n\n[node.\"p\"]\nblocks = [{ days = \"mon\", from = \"09:00\", to = \"10:00\" }]\n";
    let forecast = forecast_of(&repo, "p", Some(calendar), at("2026-11-16T14:30:00Z"));
    let pieces: Vec<(&str, &str)> = work(&forecast, "p#T1")
        .segments
        .iter()
        .map(|segment| {
            (
                segment.start.at.as_deref().unwrap(),
                segment.end.at.as_deref().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        pieces,
        [
            ("2026-11-16T09:30:00-05:00", "2026-11-16T10:00:00-05:00"),
            ("2026-11-23T09:00:00-05:00", "2026-11-23T09:30:00-05:00"),
        ]
    );
}

#[test]
fn the_carrier_pools_the_work_of_its_descendants_in_one_sequence() {
    let repo = repo(NODE);
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "todo", "release: '2.0'\nsize: 2\n"),
    )
    .write(
        "p/q/tasks/T1-a.md",
        &item_of("p/q", "T1", "todo", "release: '1.0'\nsize: 2\n"),
    )
    .write("p/r/node.toml", "[[release]]\nname = \"1.0\"\n")
    .write(
        "p/r/tasks/T1-a.md",
        &item_of("p/r", "T1", "todo", "release: '1.0'\nsize: 2\n"),
    );
    let forecast = forecast_of(&repo, "p", Some(PARIS), monday());
    assert_eq!(forecast.node, NodePath::new("p"));
    let releases: Vec<(&str, &str)> = forecast
        .releases
        .iter()
        .map(|release| (release.name.as_str(), release.declared_by.as_str()))
        .collect();
    assert_eq!(releases, [("1.0", "p"), ("1.0", "p/r"), ("2.0", "p")]);
    assert_eq!(sequence(&forecast), ["p/q#T1", "p/r#T1", "p#T1"]);
    let alone = forecast_of(&repo, "p/q", None, monday());
    assert_eq!((alone.node.as_str(), alone.carrier.as_ref()), ("p/q", None));
    assert_eq!(sequence(&alone), ["p/q#T1"]);
}

#[test]
fn a_child_node_reads_its_part_of_the_carriers_sequence() {
    let node = NODE.replace("name = \"2.0\"\n", "name = \"2.0\"\ntarget = 2026-11-20\n");
    let repo = repo(&node);
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "todo", "release: '1.0'\nsize: 2\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "todo", "release: '2.0'\nsize: 1\n"),
    )
    .write("p/r/node.toml", "[[release]]\nname = \"1.0\"\n")
    .write(
        "p/r/tasks/T1-a.md",
        &item_of("p/r", "T1", "todo", "release: '1.0'\n"),
    )
    .write(
        "p/q/tasks/T1-a.md",
        &item_of("p/q", "T1", "todo", "release: '2.0'\nsize: 2\n"),
    )
    .write(
        "p/q/tasks/T2-b.md",
        &item_of(
            "p/q",
            "T2",
            "done",
            "release: '1.0'\nsize: 1\nclosed: 2026-11-02\n",
        ),
    );
    let pooled = forecast_of(&repo, "p", Some(PARIS), monday());
    assert_eq!(sequence(&pooled), ["p#T1", "p/r#T1", "p#T2", "p/q#T1"]);
    let child = forecast_of(&repo, "p/q", Some(PARIS), monday());
    assert_eq!(child.node, NodePath::new("p/q"));
    assert_eq!(child.carrier, Some(NodePath::new("p")));
    let releases: Vec<(&str, &str)> = child
        .releases
        .iter()
        .map(|release| (release.name.as_str(), release.declared_by.as_str()))
        .collect();
    assert_eq!(releases, [("1.0", "p"), ("2.0", "p")]);
    assert_eq!(sequence(&child), ["p/q#T1"]);
    let own = work(&child, "p/q#T1");
    assert_eq!(own, work(&pooled, "p/q#T1"));
    assert_eq!(own.sequence, Some(3));
    let first = release(&child, "1.0");
    assert_eq!((first.summary.done, first.summary.open), (1, 0));
    assert_eq!(
        (first.summary.hours, first.summary.span.as_ref()),
        (0.0, None)
    );
    let second = &release(&child, "2.0").summary;
    assert_eq!((second.hours, hours(&second.span)), (2.0, (7.0, 9.0)));
    assert_eq!(release(&pooled, "2.0").summary.hours, 3.0);
    assert_eq!((child.hours, pooled.hours), (2.0, 9.0));
    assert_eq!(flagged(&child, WarningKind::MissedTarget), ["release 2.0"]);
    assert_eq!(flagged(&child, WarningKind::WithoutStory), ["p/q#T1"]);
    assert_eq!(flagged(&pooled, WarningKind::Unsized), ["p/r#T1"]);
    assert_eq!(child.warnings.len(), 2, "{:?}", child.warnings);
    assert!(child.unscheduled.is_empty());
}

#[test]
fn warnings_count_guesses_gaps_in_the_hierarchy_and_targets() {
    let node = NODE.replace("name = \"1.0\"\n", "name = \"1.0\"\ntarget = 2026-12-31\n");
    let repo = repo(&node);
    repo.write(
        "p/epics/E1-a.md",
        &item("E1", "todo", "release: '1.0'\ntarget: 2026-12-01\n"),
    )
    .write(
        "p/stories/S1-a.md",
        &item("S1", "todo", "release: '1.0'\ntarget: 2027-01-01\n"),
    )
    .write(
        "p/stories/S3-b.md",
        &item("S3", "todo", "parent: E1\ntarget: 2026-12-15\n"),
    )
    .write("p/tasks/T1-a.md", &item("T1", "todo", "release: '1.0'\n"))
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "todo", "parent: S1\nsize: 2\ntarget: 2027-01-10\n"),
    )
    .write(
        "p/tasks/T3-c.md",
        &item("T3", "todo", "parent: S3\nsize: 2\n"),
    )
    .write(
        "p/tasks/T4-d.md",
        &item(
            "T4",
            "done",
            "release: '1.0'\nsize: 2\nclosed: 2026-11-10\ntarget: 2026-11-01\n",
        ),
    );
    let forecast = relative(&repo);
    assert_eq!(flagged(&forecast, WarningKind::Unsized), ["p#T1"]);
    assert_eq!(flagged(&forecast, WarningKind::WithoutStory), ["p#T1"]);
    assert_eq!(flagged(&forecast, WarningKind::WithoutEpic), ["p#S1"]);
    assert_eq!(flagged(&forecast, WarningKind::MissedTarget), ["p#T4"]);
    assert_eq!(
        flagged(&forecast, WarningKind::ContradictoryTarget),
        ["p#T2", "p#S3"]
    );
    let kinds: Vec<WarningKind> = forecast
        .warnings
        .iter()
        .map(|warning| warning.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            WarningKind::Unsized,
            WarningKind::WithoutStory,
            WarningKind::WithoutEpic,
            WarningKind::MissedTarget,
            WarningKind::ContradictoryTarget,
        ]
    );
    let json = serde_json::to_value(&forecast).unwrap();
    assert_eq!(json["releases"][0]["name"], "1.0");
    assert!(json["releases"][0]["span"].is_object());
    assert_eq!(json["warnings"][0]["kind"], "unsized");
}

/// Releases `1.0`, `2.0` and `3.0`, each declared with its extra lines, sizes
/// priced 1 to 16 hours, no testing.
fn chained(first: &str, second: &str, third: &str) -> String {
    format!(
        "[[release]]\nname = \"1.0\"\n{first}\n[[release]]\nname = \"2.0\"\n{second}\n[[release]]\nname = \"3.0\"\n{third}\n[estimates]\n1 = 1\n2 = 2\n3 = 4\n5 = 8\n8 = 16\ntest_ratio = 0\n"
    )
}

#[test]
fn a_release_listed_before_the_release_it_depends_on_moves_after_it() {
    let repo = repo(&chained("depends_on = [\"@3.0\"]\n", "", ""));
    for (id, release) in [("T1", "1.0"), ("T2", "2.0"), ("T3", "3.0")] {
        repo.write(
            &format!("p/tasks/{id}-a.md"),
            &item(id, "todo", &format!("release: '{release}'\nsize: 2\n")),
        );
    }
    let forecast = relative(&repo);
    let order: Vec<(&str, Vec<&str>)> = forecast
        .releases
        .iter()
        .map(|release| {
            (
                release.name.as_str(),
                release.depends_on.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        order,
        [("2.0", vec![]), ("3.0", vec![]), ("1.0", vec!["p@3.0"])]
    );
    assert_eq!(sequence(&forecast), ["p#T2", "p#T3", "p#T1"]);
    assert!(flagged(&forecast, WarningKind::DependencyCycle).is_empty());
    assert!(flagged(&forecast, WarningKind::UnscheduledDependency).is_empty());
}

#[test]
fn started_work_waits_for_the_releases_its_release_depends_on_through_an_empty_one() {
    let repo = repo(&chained(
        "",
        "depends_on = [\"@1.0\"]\n",
        "depends_on = [\"@2.0\"]\n",
    ));
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "todo", "release: '1.0'\nsize: 2\n"),
    )
    .write(
        "p/tasks/T3-c.md",
        &item("T3", "in_progress", "release: '3.0'\nsize: 2\n"),
    );
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T1", "p#T3"]);
    assert_eq!(moment(&work(&forecast, "p#T3").start), (2.0, None));
    repo.write("p/node.toml", &chained("", "", ""));
    assert_eq!(sequence(&relative(&repo)), ["p#T1", "p#T3"]);
}

#[test]
fn a_closed_release_is_delivered_and_holds_nothing_back() {
    let repo = repo(&chained(
        "closed = 2026-11-01\n",
        "depends_on = [\"@1.0\"]\n",
        "",
    ));
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "todo", "release: '1.0'\nsize: 2\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "in_progress", "release: '2.0'\nsize: 2\n"),
    );
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T2"]);
    assert_eq!(moment(&work(&forecast, "p#T2").start), (0.0, None));
}

#[test]
fn a_cycle_of_releases_keeps_the_declared_order_and_is_warned_about() {
    let repo = repo(&chained(
        "depends_on = [\"@2.0\"]\n",
        "depends_on = [\"@1.0\"]\n",
        "",
    ));
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "todo", "release: '1.0'\nsize: 2\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "todo", "release: '2.0'\nsize: 2\n"),
    );
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T1", "p#T2"]);
    assert_eq!(
        flagged(&forecast, WarningKind::DependencyCycle),
        ["release 1.0"]
    );
    assert_eq!(forecast, relative(&repo));
}

#[test]
fn a_dependency_outside_the_forecast_is_ignored_and_warned_about() {
    let repo = repo(&chained("depends_on = [\"o@1.0\"]\n", "", ""));
    repo.write("o/node.toml", "[[release]]\nname = \"1.0\"\n")
        .write(
            "o/tasks/T1-a.md",
            &item_of("o", "T1", "todo", "release: '1.0'\nsize: 2\n"),
        )
        .write(
            "p/tasks/T1-a.md",
            &item("T1", "todo", "release: '1.0'\nsize: 2\n"),
        );
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T1"]);
    assert_eq!(release(&forecast, "1.0").depends_on, ["o@1.0"]);
    assert_eq!(
        flagged(&forecast, WarningKind::UnscheduledDependency),
        ["release 1.0"]
    );
}

#[test]
fn started_work_of_a_later_release_waits_in_its_place_and_is_warned_about() {
    let repo = repo(NODE);
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "todo", "release: '1.0'\nsize: 2\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "in_progress", "release: '2.0'\nsize: 2\n"),
    )
    .write(
        "p/tasks/T3-c.md",
        &item("T3", "in_progress", "release: '1.0'\nsize: 2\nrank: 9\n"),
    );
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T3", "p#T1", "p#T2"]);
    assert_eq!(hours(&release(&forecast, "2.0").summary.span), (4.0, 6.0));
    assert!(release(&forecast, "2.0").depends_on.is_empty());
    let warning = forecast
        .warnings
        .iter()
        .find(|warning| warning.kind == WarningKind::StartedOutOfOrder)
        .unwrap();
    assert_eq!(warning.count, 1);
    assert_eq!(warning.items[0].reference, "p#T2");
    assert_eq!(
        warning.items[0].detail.as_deref(),
        Some("started in p@2.0 before p@1.0 is delivered")
    );
    let json = serde_json::to_value(&forecast).unwrap();
    assert!(
        json["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| warning["kind"] == "started_out_of_order")
    );
}

#[test]
fn a_gap_in_a_release_is_filled_by_another_list_not_by_the_next_release() {
    let repo = repo(&tested_by("others"));
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "todo", "release: '1.0'\nsize: 2\nrank: 1\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item(
            "T2",
            "todo",
            "release: '1.0'\nsize: 2\nrank: 2\ndepends_on: [T1]\n",
        ),
    )
    .write(
        "p/tasks/T3-c.md",
        &item("T3", "todo", "release: '2.0'\nsize: 2\n"),
    );
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T1", "p#T2", "p#T3"]);
    assert_eq!(moment(&work(&forecast, "p#T2").start), (3.0, None));
    assert_eq!(moment(&work(&forecast, "p#T3").start), (6.0, None));

    repo.write("p/r/node.toml", "[[release]]\nname = \"1.0\"\n")
        .write(
            "p/r/tasks/T1-a.md",
            &item_of("p/r", "T1", "todo", "release: '1.0'\nsize: 2\n"),
        );
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T1", "p/r#T1", "p#T2", "p#T3"]);
    assert_eq!(moment(&work(&forecast, "p/r#T1").start), (2.0, None));
    assert_eq!(
        moment(&work(&forecast, "p#T3").start),
        moment(&work(&forecast, "p#T2").delivered)
    );
}

#[test]
fn a_parking_release_holds_nothing_back_and_its_started_work_is_not_scheduled() {
    let repo = repo(&format!(
        "[[release]]\nname = \"someday\"\nparking = true\n\n{NODE}"
    ));
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "in_progress", "release: someday\nsize: 2\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "in_progress", "release: '1.0'\nsize: 2\n"),
    );
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T2"]);
    assert_eq!(moment(&work(&forecast, "p#T2").start), (0.0, None));
    assert_eq!(forecast.unscheduled[0].reason, Reason::Parking);
    assert!(flagged(&forecast, WarningKind::StartedOutOfOrder).is_empty());
}

#[test]
fn a_closed_or_delivered_earlier_release_lets_the_next_one_start() {
    let repo = repo(&chained("closed = 2026-11-01\n", "", ""));
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "todo", "release: '1.0'\nsize: 2\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "in_progress", "release: '2.0'\nsize: 2\n"),
    );
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T2"]);
    assert_eq!(moment(&work(&forecast, "p#T2").start), (0.0, None));
    assert!(flagged(&forecast, WarningKind::StartedOutOfOrder).is_empty());

    repo.write("p/node.toml", &chained("", "", "")).write(
        "p/tasks/T1-a.md",
        &item(
            "T1",
            "done",
            "release: '1.0'\nsize: 2\nclosed: 2026-11-10\n",
        ),
    );
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T2"]);
    assert_eq!(moment(&work(&forecast, "p#T2").start), (0.0, None));
    assert!(flagged(&forecast, WarningKind::StartedOutOfOrder).is_empty());
}

#[test]
fn a_release_still_waits_for_a_release_of_another_list_it_depends_on() {
    let repo = repo(NODE);
    repo.write(
        "p/r/node.toml",
        "[[release]]\nname = \"1.0\"\ndepends_on = [\"p@2.0\"]\n\n[[release]]\nname = \"2.0\"\n",
    )
    .write(
        "p/r/tasks/T1-a.md",
        &item_of("p/r", "T1", "in_progress", "release: '1.0'\nsize: 2\n"),
    )
    .write(
        "p/r/tasks/T2-b.md",
        &item_of("p/r", "T2", "todo", "release: '2.0'\nsize: 2\n"),
    )
    .write(
        "p/tasks/T1-a.md",
        &item("T1", "todo", "release: '1.0'\nsize: 2\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "todo", "release: '2.0'\nsize: 2\n"),
    );
    let forecast = relative(&repo);
    let order: Vec<(&str, &str)> = forecast
        .releases
        .iter()
        .map(|release| (release.declared_by.as_str(), release.name.as_str()))
        .collect();
    assert_eq!(
        order,
        [("p", "1.0"), ("p", "2.0"), ("p/r", "1.0"), ("p/r", "2.0")]
    );
    assert_eq!(sequence(&forecast), ["p#T1", "p#T2", "p/r#T1", "p/r#T2"]);
    assert_eq!(
        flagged(&forecast, WarningKind::StartedOutOfOrder),
        ["p/r#T1"]
    );
}

#[test]
fn work_an_earlier_release_needs_from_a_later_one_is_pulled_forward_and_warned_about() {
    let repo = repo(NODE);
    repo.write(
        "p/tasks/T1-a.md",
        &item(
            "T1",
            "todo",
            "release: '1.0'\nsize: 2\nrank: 1\ndepends_on: [T2]\n",
        ),
    )
    .write(
        "p/tasks/T4-d.md",
        &item("T4", "todo", "release: '1.0'\nsize: 2\nrank: 2\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item("T2", "todo", "release: '2.0'\nsize: 2\nrank: 2\n"),
    )
    .write(
        "p/tasks/T3-c.md",
        &item("T3", "todo", "release: '2.0'\nsize: 2\nrank: 1\n"),
    );
    let forecast = relative(&repo);
    assert_eq!(sequence(&forecast), ["p#T4", "p#T2", "p#T1", "p#T3"]);
    assert!(forecast.unscheduled.is_empty());
    assert!(flagged(&forecast, WarningKind::DependencyCycle).is_empty());
    assert_eq!(
        flagged(&forecast, WarningKind::DependsOnLaterRelease),
        ["p#T1"]
    );
    assert_eq!(moment(&work(&forecast, "p#T3").start), (6.0, None));
}

/// The forecast of node `p` without calendar, for the owner `owner`.
fn owned_by(repo: &Repo, owner: &str) -> Forecast {
    let tree = Tree::load(repo.root()).unwrap();
    build_for(
        &tree,
        None,
        None,
        Some(owner),
        &NodePath::new("p"),
        monday(),
    )
}

/// `(phase, start, end)` hours of the segments of `work`.
fn phases(work: &WorkPlan) -> Vec<(Phase, f64, f64)> {
    work.segments
        .iter()
        .map(|segment| (segment.phase, segment.start.hours, segment.end.hours))
        .collect()
}

/// A task of release `1.0` in progress, claimed by `holder`, of size 5.
fn claimed(id: &str, holder: &str, extra: &str) -> String {
    item(
        id,
        "in_progress",
        &format!("release: '1.0'\nsize: 5\nclaimed_by: '{holder}'\n{extra}"),
    )
}

#[test]
fn a_task_held_by_an_agent_or_a_colleague_runs_beside_the_owner_for_half_a_day() {
    for holder in ["agent:5d2e7b10", "agent:5d2e7b10/a1", "daedalus"] {
        let repo = repo(NODE);
        repo.write("p/tasks/T1-a.md", &claimed("T1", holder, "rank: 1\n"))
            .write(
                "p/tasks/T2-b.md",
                &item("T2", "todo", "release: '1.0'\nsize: 3\nrank: 2\n"),
            );
        let forecast = owned_by(&repo, "slashome");
        let held = work(&forecast, "p#T1");
        assert_eq!(
            (held.worker.as_str(), held.stage, held.sequence, held.hours),
            (holder, Stage::InProgress, None, 4.0)
        );
        assert_eq!(phases(held), [(Phase::Work, 0.0, 4.0)]);
        assert_eq!(moment(&held.delivered), (4.0, None));
        let owners = work(&forecast, "p#T2");
        assert_eq!((owners.worker.as_str(), owners.sequence), (OWNER, Some(0)));
        assert_eq!(moment(&owners.start), (0.0, None));
        assert_eq!(sequence(&forecast), ["p#T2"]);
        assert_eq!(hours(&release(&forecast, "1.0").summary.span), (0.0, 4.0));
        assert_eq!(forecast.hours, 8.0);
    }
}

#[test]
fn a_task_the_owner_claimed_or_not_in_progress_stays_in_the_owners_sequence() {
    let repo = repo(NODE);
    repo.write("p/tasks/T1-a.md", &claimed("T1", "slashome", "rank: 1\n"))
        .write(
            "p/tasks/T2-b.md",
            &item(
                "T2",
                "todo",
                "release: '1.0'\nsize: 3\nrank: 2\nclaimed_by: 'agent:5d2e7b10'\n",
            ),
        );
    let forecast = owned_by(&repo, "slashome");
    assert_eq!(sequence(&forecast), ["p#T1", "p#T2"]);
    let own = work(&forecast, "p#T1");
    assert_eq!((own.worker.as_str(), own.hours), (OWNER, 8.0));
    assert_eq!(work(&forecast, "p#T2").worker, OWNER);
    assert_eq!(moment(&work(&forecast, "p#T2").start), (8.0, None));

    let anyone = relative(&repo);
    assert_eq!(work(&anyone, "p#T1").worker, "slashome");
    assert_eq!(sequence(&anyone), ["p#T2"]);
}

#[test]
fn a_held_task_in_testing_follows_the_rules_of_testing() {
    let repo = repo(&with_testing(&tested_by("owner")));
    repo.write(
        "p/tasks/T1-a.md",
        &item(
            "T1",
            "a-tester",
            "release: '1.0'\nsize: 3\nclaimed_by: 'agent:5d2e7b10'\n",
        ),
    );
    let forecast = owned_by(&repo, "slashome");
    let testing = work(&forecast, "p#T1");
    assert_eq!(
        (testing.worker.as_str(), testing.sequence, testing.hours),
        (OWNER, Some(0), 0.0)
    );
    assert_eq!(phases(testing), [(Phase::Test, 0.0, 2.0)]);
}

#[test]
fn the_owner_tests_held_work_in_turn_others_validate_it_or_it_is_delivered_untested() {
    let owner = repo(&tested_by("owner"));
    let others = repo(&tested_by("others"));
    let untested = repo(NODE);
    for repo in [&owner, &others, &untested] {
        repo.write(
            "p/tasks/T1-a.md",
            &claimed("T1", "agent:5d2e7b10", "rank: 1\n"),
        )
        .write(
            "p/tasks/T2-b.md",
            &item("T2", "todo", "release: '1.0'\nsize: 1\nrank: 2\n"),
        )
        .write(
            "p/tasks/T3-c.md",
            &item("T3", "todo", "release: '1.0'\nsize: 1\nrank: 3\n"),
        );
    }

    let forecast = owned_by(&owner, "slashome");
    assert_eq!(sequence(&forecast), ["p#T2", "p#T3", "p#T1"]);
    let held = work(&forecast, "p#T1");
    assert_eq!((held.hours, held.test_hours), (4.0, 4.0));
    assert_eq!(
        phases(held),
        [(Phase::Work, 0.0, 4.0), (Phase::Test, 4.0, 8.0)]
    );
    assert_eq!(held.sequence, Some(2));
    assert_eq!(moment(&held.end), (8.0, None));
    assert_eq!(moment(&held.delivered), (8.0, None));
    assert_eq!(held.validation, None);
    assert_eq!(moment(&work(&forecast, "p#T3").start), (1.5, None));

    let forecast = owned_by(&others, "slashome");
    let held = work(&forecast, "p#T1");
    assert_eq!(held.sequence, None);
    assert_eq!(phases(held), [(Phase::Work, 0.0, 4.0)]);
    assert_eq!(moment(&held.end), (4.0, None));
    assert_eq!(hours(&held.validation), (4.0, 8.0));
    assert_eq!(moment(&held.delivered), (8.0, None));
    assert_eq!(sequence(&forecast), ["p#T2", "p#T3"]);

    let forecast = owned_by(&untested, "slashome");
    let held = work(&forecast, "p#T1");
    assert_eq!((held.sequence, held.validation.clone()), (None, None));
    assert_eq!(moment(&held.delivered), (4.0, None));
}

#[test]
fn held_work_ignores_its_dependencies_and_its_releases_waits_and_is_warned_about() {
    let repo = repo(NODE);
    repo.write(
        "p/tasks/T1-a.md",
        &item("T1", "todo", "release: '1.0'\nsize: 3\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &item(
            "T2",
            "in_progress",
            "release: '2.0'\nsize: 5\nclaimed_by: 'agent:5d2e7b10'\ndepends_on:\n- T1\n",
        ),
    )
    .write(
        "p/tasks/T3-c.md",
        &item("T3", "todo", "release: '2.0'\nsize: 1\n"),
    );
    let forecast = owned_by(&repo, "slashome");
    let held = work(&forecast, "p#T2");
    assert_eq!(moment(&held.start), (0.0, None));
    assert_eq!(moment(&held.delivered), (4.0, None));
    assert_eq!(sequence(&forecast), ["p#T1", "p#T3"]);
    assert_eq!(moment(&work(&forecast, "p#T3").start), (4.0, None));
    assert_eq!(flagged(&forecast, WarningKind::StartedOutOfOrder), ["p#T2"]);
    assert!(flagged(&forecast, WarningKind::DependsOnLaterRelease).is_empty());
}

#[test]
fn the_owners_work_of_a_later_release_still_waits_for_held_work_of_an_earlier_one() {
    let repo = repo(&tested_by("owner"));
    repo.write("p/tasks/T1-a.md", &claimed("T1", "daedalus", ""))
        .write(
            "p/tasks/T2-b.md",
            &item("T2", "todo", "release: '2.0'\nsize: 1\n"),
        );
    let forecast = owned_by(&repo, "slashome");
    assert_eq!(sequence(&forecast), ["p#T1", "p#T2"]);
    assert_eq!(moment(&work(&forecast, "p#T1").delivered), (8.0, None));
    assert_eq!(moment(&work(&forecast, "p#T2").start), (8.0, None));
    assert_eq!(hours(&release(&forecast, "1.0").summary.span), (0.0, 8.0));
}

#[test]
fn the_owners_work_concurrent_with_held_work_waits_for_its_delivery_review_included() {
    let owner = repo(&tested_by("owner"));
    let others = repo(&tested_by("others"));
    for repo in [&owner, &others] {
        repo.write(
            "p/tasks/T1-a.md",
            &claimed("T1", "agent:5d2e7b10", "touches:\n- src/forecast/\n"),
        )
        .write(
            "p/tasks/T2-b.md",
            &item(
                "T2",
                "todo",
                "release: '1.0'\nsize: 1\nrank: 1\ntouches:\n- src/forecast/schedule.rs\n",
            ),
        )
        .write(
            "p/tasks/T3-c.md",
            &item(
                "T3",
                "todo",
                "release: '1.0'\nsize: 1\nrank: 2\nexcludes:\n- T2\ntouches:\n- src/forecast/report.rs\n",
            ),
        );
    }

    let forecast = owned_by(&owner, "slashome");
    assert_eq!(sequence(&forecast), ["p#T1", "p#T2", "p#T3"]);
    assert_eq!(moment(&work(&forecast, "p#T1").delivered), (8.0, None));
    assert_eq!(moment(&work(&forecast, "p#T2").start), (8.0, None));
    assert_eq!(moment(&work(&forecast, "p#T3").start), (9.5, None));

    let forecast = owned_by(&others, "slashome");
    assert_eq!(sequence(&forecast), ["p#T2", "p#T3"]);
    assert_eq!(moment(&work(&forecast, "p#T1").delivered), (8.0, None));
    let second = work(&forecast, "p#T2");
    assert_eq!(moment(&second.start), (8.0, None));
    assert_eq!(hours(&second.validation), (9.0, 9.5));
    assert_eq!(moment(&work(&forecast, "p#T3").start), (9.5, None));
}

#[test]
fn concurrent_work_without_claims_never_overlaps_and_other_work_fills_the_wait() {
    let repo = repo(&tested_by("others"));
    repo.write(
        "p/tasks/T1-a.md",
        &item(
            "T1",
            "todo",
            "release: '1.0'\nsize: 2\nrank: 1\ntouches:\n- docs/\n",
        ),
    )
    .write(
        "p/tasks/T2-b.md",
        &item(
            "T2",
            "todo",
            "release: '1.0'\nsize: 2\nrank: 2\ntouches:\n- docs/adr/\n",
        ),
    )
    .write(
        "p/tasks/T3-c.md",
        &item("T3", "todo", "release: '1.0'\nsize: 1\nrank: 3\n"),
    )
    .write(
        "p/tasks/T4-d.md",
        &item(
            "T4",
            "waiting",
            "release: '1.0'\nsize: 2\nexcludes:\n- T3\n",
        ),
    );
    let forecast = owned_by(&repo, "slashome");
    assert_eq!(hours(&work(&forecast, "p#T1").validation), (2.0, 3.0));
    assert_eq!(moment(&work(&forecast, "p#T4").delivered), (1.0, None));
    assert_eq!(sequence(&forecast), ["p#T1", "p#T3", "p#T2"]);
    assert_eq!(moment(&work(&forecast, "p#T3").start), (2.0, None));
    assert_eq!(moment(&work(&forecast, "p#T2").start), (3.0, None));
}

#[test]
fn two_held_tasks_concurrent_with_each_other_both_run_now() {
    let repo = repo(NODE);
    repo.write(
        "p/tasks/T1-a.md",
        &claimed("T1", "agent:one", "touches:\n- web/\n"),
    )
    .write(
        "p/tasks/T2-b.md",
        &claimed("T2", "agent:two", "excludes:\n- T1\ntouches:\n- web/src/\n"),
    );
    let forecast = owned_by(&repo, "slashome");
    for reference in ["p#T1", "p#T2"] {
        assert_eq!(moment(&work(&forecast, reference).start), (0.0, None));
        assert_eq!(moment(&work(&forecast, reference).delivered), (4.0, None));
    }
}

#[test]
fn held_work_lasts_half_a_working_day_of_the_carrier_on_its_blocks() {
    let evenings = "version = 1\ntimezone = \"Europe/Paris\"\n\n[node.\"p\"]\nblocks = [{ days = \"mon-fri\", from = \"19:00\", to = \"22:00\" }]\n";
    let repo = repo(NODE);
    repo.write("p/tasks/T1-a.md", &claimed("T1", "agent:5d2e7b10", ""));
    let tree = Tree::load(repo.root()).unwrap();
    let cases = [
        (
            evenings,
            1.5,
            "2026-11-16T19:00:00+01:00",
            "2026-11-16T20:30:00+01:00",
        ),
        (
            PARIS,
            1.0,
            "2026-11-16T09:00:00+01:00",
            "2026-11-16T11:00:00+01:00",
        ),
    ];
    for (text, half_day, start, end) in cases {
        let calendar = calendar::check(text, |_| true).calendar.unwrap();
        let forecast = build_for(
            &tree,
            Some(&calendar),
            None,
            Some("slashome"),
            &NodePath::new("p"),
            monday(),
        );
        let held = work(&forecast, "p#T1");
        assert_eq!(held.hours, half_day);
        assert_eq!(moment(&held.start), (0.0, Some(start)));
        assert_eq!(moment(&held.delivered), (half_day, Some(end)));
    }
}

#[test]
fn the_json_names_the_worker_of_every_piece_of_work() {
    let repo = repo(NODE);
    repo.write("p/tasks/T1-a.md", &claimed("T1", "agent:5d2e7b10", ""))
        .write(
            "p/tasks/T2-b.md",
            &item("T2", "done", "release: '1.0'\nsize: 1\n"),
        );
    let json = serde_json::to_value(owned_by(&repo, "slashome")).unwrap();
    let work = &json["releases"][0]["epics"][0]["stories"][0]["work"];
    let workers: Vec<(&str, &str)> = work
        .as_array()
        .unwrap()
        .iter()
        .map(|work| {
            (
                work["reference"].as_str().unwrap(),
                work["worker"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(workers, [("p#T1", "agent:5d2e7b10"), ("p#T2", "owner")]);
    assert!(work[0]["sequence"].is_null());
}

#[test]
fn the_owners_testing_of_held_work_of_a_later_release_does_not_wait_for_the_earlier_one() {
    let repo = repo(&tested_by("owner"));
    repo.write(
        "p/tasks/T1-a.md",
        &item(
            "T1",
            "in_progress",
            "release: '2.0'\nsize: 5\nclaimed_by: 'agent:5d2e7b10'\ntouches:\n- web/\n",
        ),
    )
    .write(
        "p/tasks/T2-b.md",
        &item(
            "T2",
            "todo",
            "release: '1.0'\nsize: 1\ntouches:\n- web/src/\n",
        ),
    );
    let forecast = owned_by(&repo, "slashome");
    assert!(forecast.unscheduled.is_empty());
    assert_eq!(sequence(&forecast), ["p#T1", "p#T2"]);
    assert_eq!(
        phases(work(&forecast, "p#T1")),
        [(Phase::Work, 0.0, 4.0), (Phase::Test, 4.0, 8.0)]
    );
    assert_eq!(moment(&work(&forecast, "p#T2").start), (8.0, None));
    assert_eq!(flagged(&forecast, WarningKind::StartedOutOfOrder), ["p#T1"]);
}
