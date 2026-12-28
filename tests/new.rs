//! End-to-end tests of `ariane new` (SPEC.md §1.3 *Creating an item*): the
//! binary run on a content repository written to a temporary directory.

use std::io::Write;
use std::process::{Command, Output, Stdio};

/// A content repository: node `hermes` declares a person, two releases (the
/// first closed), and holds a story under an epic, a task, a reflexion and
/// archived work; `hermes/express` declares its own workflow; `minos`
/// switches stories off.
struct Fixture {
    repo: tempfile::TempDir,
    config: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Fixture {
        let fixture = Fixture {
            repo: tempfile::tempdir().unwrap(),
            config: tempfile::tempdir().unwrap(),
        };
        std::fs::create_dir_all(fixture.repo.path().join(".git")).unwrap();
        fixture
            .write(
                "tree/hermes/node.toml",
                "[people.hermes]\nname = \"Hermes\"\n\n[[release]]\nname = \"1.0\"\nclosed = \"2026-01-10\"\n\n[[release]]\nname = \"1.1\"\n",
            )
            .write(
                "tree/hermes/epics/E001-courier-network.md",
                &item("hermes", "E001", "Courier network", "todo"),
            )
            .write(
                "tree/hermes/stories/S002-track-a-parcel.md",
                &item("hermes", "S002", "Track a parcel", "todo").replace(
                    "status: todo\n",
                    "status: todo\nparent: E001\n",
                ),
            )
            .write(
                "tree/hermes/tasks/T002-weigh-the-parcel.md",
                &item("hermes", "T002", "Weigh the parcel", "todo"),
            )
            .write(
                "tree/hermes/archives/tasks/T007-old-scale.md",
                &item("hermes", "T007", "Old scale", "done")
                    .replace("status: done\n", "status: done\nclosed: 2026-01-02\nrelease: '1.0'\n"),
            )
            .write(
                "tree/hermes/reflexions/R003-wings-or-sandals.md",
                &item("hermes", "R003", "Wings or sandals", "open"),
            )
            .write(
                "tree/hermes/express/node.toml",
                "[[workflow]]\nid = \"a-faire\"\nlabel = \"À faire\"\ncategory = \"todo\"\n\n[[workflow]]\nid = \"en-cours\"\nlabel = \"En cours\"\ncategory = \"in_progress\"\n\n[[workflow]]\nid = \"fait\"\nlabel = \"Fait\"\ncategory = \"done\"\n",
            )
            .write("tree/minos/node.toml", "[features]\nstories = false\n");
        fixture
    }

    fn write(&self, relative: &str, text: &str) -> &Fixture {
        let path = self.repo.path().join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
        self
    }

    fn read(&self, relative: &str) -> String {
        std::fs::read_to_string(self.repo.path().join(relative)).unwrap()
    }

    fn exists(&self, relative: &str) -> bool {
        self.repo.path().join(relative).exists()
    }

    /// Every file under `tree/`, relative to the repository, sorted.
    fn files(&self) -> Vec<String> {
        fn walk(dir: &std::path::Path, root: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, root, found);
                } else {
                    found.push(
                        path.strip_prefix(root)
                            .unwrap()
                            .to_string_lossy()
                            .into_owned(),
                    );
                }
            }
        }
        let mut found = Vec::new();
        walk(&self.repo.path().join("tree"), self.repo.path(), &mut found);
        found.sort();
        found
    }

    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ariane"));
        command
            .args(arguments)
            .current_dir(self.repo.path())
            .env("XDG_CONFIG_HOME", self.config.path())
            .env_remove("ARIANE_REPO");
        command
    }

    /// Runs `ariane` with `arguments` from the repository's root.
    fn run(&self, arguments: &[&str]) -> Output {
        self.command(arguments).output().unwrap()
    }

    /// Runs `ariane` with `arguments`, `input` on its standard input.
    fn run_with_input(&self, arguments: &[&str], input: &str) -> Output {
        let mut child = self
            .command(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }

    /// The lines of the `history` of `relative`, each checked to be an
    /// observed line dated to the minute with its UTC offset, without the
    /// date.
    fn history(&self, relative: &str) -> Vec<String> {
        let text = self.read(relative);
        let mut lines = Vec::new();
        let mut inside = false;
        for line in text.lines() {
            if line == "history:" {
                inside = true;
            } else if inside && let Some(entry) = line.strip_prefix("- ") {
                let entry = entry.trim_matches('\'');
                let (date, rest) = entry.split_once(' ').unwrap();
                let bytes = date.as_bytes();
                assert_eq!(bytes.len(), 22, "{entry}");
                assert_eq!(bytes[10], b'T', "{entry}");
                assert!(matches!(bytes[16], b'+' | b'-'), "{entry}");
                assert!(!rest.ends_with('~'), "{entry}");
                lines.push(rest.to_owned());
            } else if inside {
                break;
            }
        }
        lines
    }

    /// Asserts that `ariane doctor --all` finds nothing but
    /// `missing_history`, which the fixture's items, written without
    /// `history`, raise until `ariane fix` recovers it.
    fn assert_doctor_clean(&self) {
        let output = self.run(&["doctor", "--all", "--json"]);
        let findings: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
        let findings: Vec<&serde_json::Value> = findings
            .iter()
            .filter(|finding| finding["check"] != "missing_history")
            .collect();
        assert!(
            findings.is_empty(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
    }

    /// Runs `arguments`, asserts it is refused with a reason containing
    /// `reason`, and that no file was written.
    fn assert_refused(&self, arguments: &[&str], reason: &str) {
        let before = self.files();
        let output = self.run(arguments);
        assert_eq!(output.status.code(), Some(1), "{arguments:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(reason), "{arguments:?}: {stderr}");
        assert_eq!(self.files(), before, "{arguments:?}");
    }
}

/// An item header of `node` with `id`, `title` and `status`.
fn item(node: &str, id: &str, title: &str, status: &str) -> String {
    format!("---\nariane: 3\nnode: {node}\nid: {id}\ntitle: {title}\nstatus: {status}\n---\n")
}

/// The standard output of a run that succeeded.
fn stdout(output: &Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone()).unwrap()
}

/// The JSON a run that succeeded printed.
fn json(output: &Output) -> serde_json::Value {
    serde_json::from_str(&stdout(output)).unwrap()
}

#[test]
fn each_kind_gets_its_next_id_its_initial_status_and_its_first_history_line() {
    let fixture = Fixture::new();
    let cases = [
        (
            "task",
            "Seal the parcel",
            "tasks/T008-seal-the-parcel.md",
            Some("backlog"),
        ),
        (
            "story",
            "Sign on delivery",
            "stories/S003-sign-on-delivery.md",
            Some("backlog"),
        ),
        (
            "epic",
            "Night deliveries",
            "epics/E002-night-deliveries.md",
            Some("backlog"),
        ),
        (
            "reflexion",
            "Pigeons ?",
            "reflexions/R004-pigeons.md",
            Some("open"),
        ),
        (
            "ressource",
            "Map of Olympus",
            "ressources/D001-map-of-olympus.md",
            None,
        ),
    ];
    for (kind, title, path, status) in cases {
        let created = json(&fixture.run(&["new", "hermes", kind, title, "--json"]));
        let path = format!("tree/hermes/{path}");
        assert_eq!(created["path"], path.as_str());
        let id = path.rsplit('/').next().unwrap().split('-').next().unwrap();
        assert_eq!(created["id"], id);
        assert_eq!(created["reference"], format!("hermes#{id}").as_str());
        let text = fixture.read(&path);
        assert!(text.starts_with(&format!(
            "---\nariane: 3\nnode: hermes\nid: {id}\ntitle: {title}\n"
        )));
        assert!(text.contains("\ncreated: "), "{text}");
        match status {
            Some(status) => {
                assert!(text.contains(&format!("\nstatus: {status}\n")), "{text}");
                assert_eq!(fixture.history(&path), [status]);
            }
            None => {
                assert!(!text.contains("status:"), "{text}");
                assert!(!text.contains("history:"), "{text}");
            }
        }
    }
    fixture.assert_doctor_clean();
}

#[test]
fn the_default_status_is_the_first_backlog_then_todo_status_of_the_workflow() {
    let fixture = Fixture::new();
    let created = json(&fixture.run(&["new", "hermes/express", "task", "Load the van", "--json"]));
    assert_eq!(created["reference"], "hermes/express#T001");
    let path = "tree/hermes/express/tasks/T001-load-the-van.md";
    assert!(fixture.read(path).contains("\nstatus: a-faire\n"));
    assert_eq!(fixture.history(path), ["a-faire"]);
    fixture.assert_doctor_clean();
}

#[test]
fn ids_follow_the_highest_of_the_node_archives_and_gaps_included() {
    let fixture = Fixture::new();
    fixture
        .write(
            "tree/delphi/tasks/T1-a.md",
            &item("delphi", "T1", "A", "todo"),
        )
        .write(
            "tree/delphi/tasks/T4-b.md",
            &item("delphi", "T4", "B", "todo"),
        )
        .write(
            "tree/delphi/archives/tasks/T9-c.md",
            &item("delphi", "T9", "C", "done"),
        );
    assert_eq!(
        json(&fixture.run(&["new", "delphi", "task", "Next", "--json"]))["id"],
        "T10"
    );
    assert_eq!(
        json(&fixture.run(&["new", "delphi", "task", "After", "--json"]))["id"],
        "T11"
    );
    assert_eq!(
        json(&fixture.run(&["new", "hermes", "task", "Padded", "--json"]))["id"],
        "T008"
    );
    assert_eq!(
        json(&fixture.run(&["new", "delphi", "story", "First story", "--json"]))["id"],
        "S1"
    );
    assert!(fixture.exists("tree/delphi/tasks/T11-after.md"));
}

#[test]
fn every_option_lands_in_the_header_and_the_body_follows_it() {
    let fixture = Fixture::new();
    let created = json(&fixture.run(&[
        "new",
        "hermes",
        "task",
        "Print the label",
        "--status",
        "todo",
        "--parent",
        "S002",
        "--release",
        "1.1",
        "--size",
        "3",
        "--impact",
        "high",
        "--priority",
        "medium",
        "--type",
        "feature",
        "--depends-on",
        "T002",
        "--depends-on",
        "hermes#R003",
        "--refs",
        "docs/labels.md",
        "--refs",
        "https://example.com/pr/1",
        "--body",
        "## Why\n\nThe courier reads it.",
        "--json",
    ]));
    assert_eq!(created["reference"], "hermes#T008");
    assert_eq!(created["warnings"], serde_json::json!([]));
    let text = fixture.read("tree/hermes/tasks/T008-print-the-label.md");
    assert!(
        text.starts_with(
            "---\nariane: 3\nnode: hermes\nid: T008\ntitle: Print the label\nstatus: todo\ntype: feature\nparent: S002\ndepends_on:\n- T002\n- R003\nsize: 3\nimpact: high\npriority: medium\ncreated: "
        ),
        "{text}"
    );
    assert!(text.contains("\nrelease: '1.1'\n"), "{text}");
    assert!(
        text.contains("\nrefs:\n- docs/labels.md\n- https://example.com/pr/1\n"),
        "{text}"
    );
    assert!(
        text.ends_with("---\n\n## Why\n\nThe courier reads it.\n"),
        "{text}"
    );
    assert_eq!(
        fixture.history("tree/hermes/tasks/T008-print-the-label.md"),
        ["todo"]
    );
    fixture.assert_doctor_clean();
}

#[test]
fn the_body_is_read_from_standard_input_with_a_dash() {
    let fixture = Fixture::new();
    stdout(&fixture.run_with_input(
        &["new", "hermes", "reflexion", "Faster wings", "--body", "-"],
        "Lighter feathers.\n\n- molt in spring\n",
    ));
    let text = fixture.read("tree/hermes/reflexions/R004-faster-wings.md");
    assert!(
        text.ends_with("---\n\nLighter feathers.\n\n- molt in spring\n"),
        "{text}"
    );
    fixture.assert_doctor_clean();
}

#[test]
fn a_story_under_an_epic_and_a_task_under_a_story_of_another_node() {
    let fixture = Fixture::new();
    let created = json(&fixture.run(&[
        "new",
        "hermes",
        "story",
        "Return to sender",
        "--parent",
        "E001",
        "--json",
    ]));
    assert_eq!(created["id"], "S003");
    stdout(&fixture.run(&[
        "new",
        "hermes/express",
        "task",
        "Scan the return",
        "--parent",
        "hermes#S003",
    ]));
    let text = fixture.read("tree/hermes/express/tasks/T001-scan-the-return.md");
    assert!(text.contains("\nparent: hermes#S003\n"), "{text}");
    fixture.assert_doctor_clean();
}

#[test]
fn a_status_of_the_done_category_writes_closed() {
    let fixture = Fixture::new();
    stdout(&fixture.run(&[
        "new",
        "hermes",
        "task",
        "Already shipped",
        "--status",
        "done",
    ]));
    let path = "tree/hermes/tasks/T008-already-shipped.md";
    let text = fixture.read(path);
    assert!(text.contains("\nclosed: "), "{text}");
    assert_eq!(fixture.history(path), ["done"]);
    fixture.assert_doctor_clean();
}

#[test]
fn the_home_node_is_named_with_a_dot() {
    let fixture = Fixture::new();
    let created = json(&fixture.run(&["new", ".", "ressource", "Glossary", "--json"]));
    assert_eq!(created["path"], "tree/ressources/D001-glossary.md");
    assert!(
        fixture
            .read("tree/ressources/D001-glossary.md")
            .contains("\nnode: ''\n")
    );
    fixture.assert_doctor_clean();
}

#[test]
fn refusals_name_their_reason_and_write_nothing() {
    let fixture = Fixture::new();
    fixture.write(
        "tree/delphi/node.toml",
        "[fields.type]\ntype = \"enum\"\nvalues = [\"bug\", \"feature\"]\n",
    );
    fixture.assert_refused(
        &["new", "delphi", "task", "X", "--type", "chore"],
        "should be one of: bug, feature",
    );
    fixture.assert_refused(&["new", "olympus", "task", "X"], "is not a node");
    fixture.assert_refused(&["new", "hermes", "question", "X"], "ariane ask");
    fixture.assert_refused(&["new", "hermes", "task", "  "], "title is empty");
    fixture.assert_refused(
        &["new", "hermes", "task", "X", "--status", "shipped"],
        "`shipped` is not a status of the workflow of `hermes`",
    );
    fixture.assert_refused(
        &["new", "hermes", "reflexion", "X", "--status", "todo"],
        "not a status of a reflexion",
    );
    fixture.assert_refused(
        &["new", "hermes", "ressource", "X", "--status", "open"],
        "a ressource has no status",
    );
    fixture.assert_refused(
        &["new", "hermes", "task", "X", "--size", "4"],
        "is not a size",
    );
    fixture.assert_refused(
        &["new", "hermes", "task", "X", "--parent", "S999"],
        "`--parent S999` points to no existing item",
    );
    fixture.assert_refused(
        &["new", "hermes", "task", "X", "--depends-on", "T999"],
        "`--depends-on T999` points to no existing item",
    );
    fixture.assert_refused(
        &["new", "hermes", "task", "X", "--release", "2.0"],
        "`2.0` is not a release of `hermes`",
    );
    fixture.assert_refused(
        &["new", "hermes", "task", "X", "--release", "1.0"],
        "was closed on 2026-01-10",
    );
    fixture.assert_refused(
        &["new", "hermes", "reflexion", "X", "--release", "1.1"],
        "only an epic, a story or a task",
    );
    fixture.assert_refused(&["new", "hermes", "task", "X", "--parent", "E001"], "epic");
    fixture.assert_refused(&["new", "hermes", "epic", "X", "--parent", "E001"], "epic");
    fixture.assert_refused(
        &["new", "hermes", "task", "X", "--status", "waiting"],
        "waiting_for",
    );
    fixture.assert_refused(
        &["new", "minos", "story", "X"],
        "the interface does not show it",
    );
    let output = fixture.run(&["new", "olympus", "task", "X", "--json"]);
    let refusal: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(refusal["refused"], "`olympus` is not a node");
    fixture.assert_doctor_clean();
}

#[test]
fn set_pairs_write_the_keys_without_an_option_of_their_own() {
    let fixture = Fixture::new();
    let created = json(&fixture.run(&[
        "new",
        "hermes",
        "task",
        "Wrap the parcel",
        "--depends-on",
        "T002",
        "--set",
        "touches+=src/wrap",
        "--set",
        "excludes+=hermes#T002",
        "--set",
        "target=2027-02-01",
        "--set",
        "external+=monday:7",
        "--set",
        "size=5",
        "--set",
        "depends_on+=S002",
        "--json",
    ]));
    assert_eq!(created["reference"], "hermes#T008");
    let text = fixture.read("tree/hermes/tasks/T008-wrap-the-parcel.md");
    assert!(
        text.contains("\ndepends_on:\n- T002\n- S002\nsize: 5\ncreated: "),
        "{text}"
    );
    assert!(text.contains("\ntarget: 2027-02-01\n"), "{text}");
    assert!(text.contains("\nexternal:\n- monday:7\n"), "{text}");
    assert!(
        text.contains("\ntouches:\n- src/wrap\nexcludes:\n- T002\n"),
        "{text}"
    );
    fixture.assert_doctor_clean();
}

#[test]
fn set_pairs_are_refused_like_ariane_set_refuses_them() {
    let fixture = Fixture::new();
    fixture.assert_refused(
        &["new", "hermes", "task", "X", "--set", "status=todo"],
        "`status` is given with `--status`",
    );
    fixture.assert_refused(
        &["new", "hermes", "task", "X", "--set", "release=1.1"],
        "`--release`",
    );
    fixture.assert_refused(
        &["new", "hermes", "task", "X", "--set", "claimed_by=hermes"],
        "ariane claim",
    );
    fixture.assert_refused(
        &["new", "hermes", "task", "X", "--set", "rank=3"],
        "ariane rank",
    );
    fixture.assert_refused(
        &["new", "hermes", "task", "X", "--set", "size=4"],
        "`size` takes 1, 2, 3, 5, 8 or 13",
    );
    fixture.assert_refused(
        &["new", "hermes", "task", "X", "--set", "size"],
        "is not `<key>=<value>`",
    );
    fixture.assert_refused(
        &["new", "hermes", "task", "X", "--set", "excludes+=T999"],
        "`excludes: T999` points to no existing item",
    );
    fixture.assert_refused(
        &["new", "hermes", "story", "X", "--set", "roles+=courier"],
        "`roles` is not read",
    );
    fixture.assert_doctor_clean();
}
