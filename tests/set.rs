//! End-to-end tests of `ariane set` (SPEC.md §1.3 *Changing a key*): the
//! binary run on a content repository written to a temporary directory.

use std::process::{Command, Output};

/// A content repository: node `hermes` declares a person, a release, a
/// number and a boolean custom key, and holds an epic, a story under it, two
/// tasks, a reflexion and a task whose `priority` is already out of its
/// vocabulary.
struct Fixture {
    repo: tempfile::TempDir,
    config: tempfile::TempDir,
}

/// The task most tests change.
const TASK: &str = "tree/hermes/tasks/T002-weigh-the-parcel.md";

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
                "[people.hermes]\nname = \"Hermes\"\n\n[[release]]\nname = \"1.1\"\n\n[fields.weight]\ntype = \"number\"\n\n[fields.fragile]\ntype = \"boolean\"\n",
            )
            .write(
                "tree/hermes/epics/E001-courier-network.md",
                &item("hermes", "E001", "Courier network", "todo", ""),
            )
            .write(
                "tree/hermes/stories/S002-track-a-parcel.md",
                &item("hermes", "S002", "Track a parcel", "todo", "parent: E001\n"),
            )
            .write(
                TASK,
                "---\nariane: 3\nnode: hermes\nid: T002\ntitle: Weigh the parcel\nstatus: todo\nparent: S002\nsize: 3\ncreated: 2026-01-05\nrefs:\n- docs/scale.md\nfragile: false\n---\n\n## Why\n\nThe courier pays by weight.\n",
            )
            .write(
                "tree/hermes/tasks/T003-seal-the-parcel.md",
                &item("hermes", "T003", "Seal the parcel", "todo", ""),
            )
            .write(
                "tree/hermes/tasks/T004-old-habit.md",
                &item("hermes", "T004", "Old habit", "todo", "priority: urgent\n"),
            )
            .write(
                "tree/hermes/reflexions/R005-wings-or-sandals.md",
                &item("hermes", "R005", "Wings or sandals", "open", ""),
            );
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

    /// Runs `ariane` with `arguments` from the repository's root.
    fn run(&self, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ariane"))
            .args(arguments)
            .current_dir(self.repo.path())
            .env("XDG_CONFIG_HOME", self.config.path())
            .env_remove("ARIANE_REPO")
            .output()
            .unwrap()
    }

    /// Asserts that `ariane doctor --all` finds nothing but
    /// `missing_history`, which the fixture's items, written without
    /// `history`, raise, and the `priority` of `T004`, out of its vocabulary
    /// from the start.
    fn assert_doctor_clean(&self) {
        let output = self.run(&["doctor", "--all", "--json"]);
        let findings: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
        let findings: Vec<&serde_json::Value> = findings
            .iter()
            .filter(|finding| finding["check"] != "missing_history")
            .filter(|finding| finding["path"] != "tree/hermes/tasks/T004-old-habit.md")
            .collect();
        assert!(
            findings.is_empty(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
    }

    /// Runs `arguments`, asserts it is refused with a reason containing
    /// `reason`, and that the task's file did not change.
    fn assert_refused(&self, arguments: &[&str], reason: &str) {
        let before = self.read(TASK);
        let output = self.run(arguments);
        assert_eq!(output.status.code(), Some(1), "{arguments:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(reason), "{arguments:?}: {stderr}");
        assert_eq!(self.read(TASK), before, "{arguments:?}");
    }
}

/// An item header of `node` with `id`, `title`, `status`, then `extra`.
fn item(node: &str, id: &str, title: &str, status: &str, extra: &str) -> String {
    format!(
        "---\nariane: 3\nnode: {node}\nid: {id}\ntitle: {title}\nstatus: {status}\n{extra}created: 2026-01-05\n---\n"
    )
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
fn each_key_is_written_as_its_type_in_the_canonical_order_and_the_body_kept() {
    let fixture = Fixture::new();
    let printed = stdout(&fixture.run(&[
        "set",
        "hermes#T002",
        "size=5",
        "priority=high",
        "type=feature",
        "target=2027-03-01",
        "touches+=src/scale",
        "external+=monday:7",
        "weight=2.5",
        "fragile=true",
    ]));
    assert!(printed.contains("hermes#T002  size: 5\n"), "{printed}");
    assert!(
        printed.contains("hermes#T002  touches: src/scale\n"),
        "{printed}"
    );
    assert_eq!(
        fixture.read(TASK),
        "---\nariane: 3\nnode: hermes\nid: T002\ntitle: Weigh the parcel\nstatus: todo\ntype: feature\nparent: S002\nsize: 5\npriority: high\ncreated: 2026-01-05\ntarget: 2027-03-01\nrefs:\n- docs/scale.md\nexternal:\n- monday:7\ntouches:\n- src/scale\nfragile: true\nweight: 2.5\n---\n\n## Why\n\nThe courier pays by weight.\n"
    );
    fixture.assert_doctor_clean();
}

#[test]
fn list_entries_are_added_and_removed_one_by_one() {
    let fixture = Fixture::new();
    stdout(&fixture.run(&[
        "set",
        "hermes#T002",
        "depends_on+=hermes#T003",
        "depends_on+=R005",
        "depends_on+=T003",
        "refs+=https://example.com/pr/2",
        "excludes+=T003",
    ]));
    let text = fixture.read(TASK);
    assert!(text.contains("\ndepends_on:\n- T003\n- R005\n"), "{text}");
    assert!(
        text.contains("\nrefs:\n- docs/scale.md\n- https://example.com/pr/2\n"),
        "{text}"
    );
    assert!(text.contains("\nexcludes:\n- T003\n"), "{text}");
    let removed = json(&fixture.run(&[
        "set",
        "hermes#T002",
        "depends_on-=hermes#T003",
        "refs-=docs/scale.md",
        "excludes-=T003",
        "--json",
    ]));
    assert_eq!(removed["reference"], "hermes#T002");
    assert_eq!(removed["path"], TASK);
    assert_eq!(
        removed["changed"],
        serde_json::json!({
            "depends_on": ["R005"],
            "refs": ["https://example.com/pr/2"],
            "excludes": null,
        })
    );
    let text = fixture.read(TASK);
    assert!(text.contains("\ndepends_on:\n- R005\n"), "{text}");
    assert!(!text.contains("excludes"), "{text}");
    fixture.assert_doctor_clean();
}

#[test]
fn an_empty_value_removes_the_key_and_an_unchanged_header_writes_nothing() {
    let fixture = Fixture::new();
    let printed = stdout(&fixture.run(&["set", "hermes#T002", "size=", "refs=", "fragile="]));
    assert!(printed.contains("hermes#T002  size removed\n"), "{printed}");
    let text = fixture.read(TASK);
    for key in ["size", "refs", "fragile"] {
        assert!(!text.contains(&format!("\n{key}:")), "{text}");
    }
    let unchanged = json(&fixture.run(&["set", "hermes#T002", "size=", "--json"]));
    assert_eq!(unchanged["changed"], serde_json::json!({}));
    assert!(
        stdout(&fixture.run(&["set", "hermes#T002", "parent=S002"])).contains("nothing to change")
    );
    assert_eq!(fixture.read(TASK), text);
    fixture.assert_doctor_clean();
}

#[test]
fn keys_owned_by_a_dedicated_command_are_refused_with_that_command() {
    let fixture = Fixture::new();
    let cases = [
        ("status=done", "ariane status hermes#T002 <status>"),
        ("release=1.1", "ariane release assign hermes#T002 <name>"),
        ("claimed_by=hermes", "ariane claim hermes#T002"),
        ("waiting_for+=hermes", "<waiting status> --for <handle>"),
        ("waiting_on=review", "<waiting status> --for <handle>"),
        (
            "waiting_since=2026-01-01",
            "<waiting status> --for <handle>",
        ),
        ("closed=2026-01-01", "written by `ariane status`"),
        ("history=", "change a status or a holder"),
        ("answer=yes", "ariane answer"),
        ("options=", "ariane ask --option"),
        ("id=T9", "never changes"),
        ("node=delphi", "never changes"),
        ("created=2026-01-01", "never changes"),
        ("ariane=4", "ariane migrate"),
        ("rank=2", "ariane rank hermes#T002"),
    ];
    for (pair, reason) in cases {
        fixture.assert_refused(&["set", "hermes#T002", "size=8", pair], reason);
    }
    let output = fixture.run(&["set", "hermes#T002", "status=done", "--json"]);
    let refusal: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        refusal["refused"],
        "`status` changes with `ariane status hermes#T002 <status>`"
    );
}

#[test]
fn values_and_headers_doctor_would_report_are_refused_and_nothing_is_written() {
    let fixture = Fixture::new();
    fixture.assert_refused(
        &["set", "hermes#T002", "size=4"],
        "`size` takes 1, 2, 3, 5, 8 or 13",
    );
    fixture.assert_refused(
        &["set", "hermes#T002", "weight=heavy"],
        "`weight` takes a number",
    );
    fixture.assert_refused(&["set", "hermes#T002", "fragile=yes"], "`true` or `false`");
    fixture.assert_refused(&["set", "hermes#T002", "size+=5"], "`size` is not a list");
    fixture.assert_refused(&["set", "hermes#T002", "size"], "is not `<key>=<value>`");
    fixture.assert_refused(
        &["set", "hermes#T002", "priority=urgent"],
        "`priority: urgent` is outside low, medium, high",
    );
    fixture.assert_refused(
        &["set", "hermes#T002", "depends_on+=T999"],
        "`depends_on: T999` points to no existing item",
    );
    fixture.assert_refused(&["set", "hermes#T002", "parent=E001"], "epic");
    fixture.assert_refused(&["set", "hermes#T002", "target=soon"], "target");
    fixture.assert_refused(&["set", "hermes#T999", "size=5"], "no item `hermes#T999`");
    let before = fixture.read("tree/hermes/stories/S002-track-a-parcel.md");
    let output = fixture.run(&["set", "hermes#S002", "roles+=courier"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("`roles` is not read"));
    assert_eq!(
        fixture.read("tree/hermes/stories/S002-track-a-parcel.md"),
        before
    );
    fixture.assert_doctor_clean();
}

#[test]
fn an_error_the_item_already_had_does_not_block_another_change() {
    let fixture = Fixture::new();
    stdout(&fixture.run(&["set", "hermes#T004", "size=2"]));
    assert!(
        fixture
            .read("tree/hermes/tasks/T004-old-habit.md")
            .contains("\nstatus: todo\nsize: 2\npriority: urgent\n")
    );
    stdout(&fixture.run(&["set", "hermes#T004", "priority=low"]));
    assert!(
        fixture
            .read("tree/hermes/tasks/T004-old-habit.md")
            .contains("\npriority: low\n")
    );
}

#[test]
fn a_bare_id_names_an_item_of_the_current_node() {
    let fixture = Fixture::new();
    let output = Command::new(env!("CARGO_BIN_EXE_ariane"))
        .args(["set", "T003", "size=1"])
        .current_dir(fixture.repo.path().join("tree/hermes"))
        .env("XDG_CONFIG_HOME", fixture.config.path())
        .env_remove("ARIANE_REPO")
        .output()
        .unwrap();
    assert!(stdout(&output).contains("hermes#T003  size: 1"));
    assert!(
        fixture
            .read("tree/hermes/tasks/T003-seal-the-parcel.md")
            .contains("\nsize: 1\n")
    );
}

#[test]
fn removing_an_entry_that_is_not_there_warns_and_applies_the_rest() {
    let fixture = Fixture::new();
    let output = fixture.run(&["set", "hermes#T002", "refs-=docs/old.md", "size=8"]);
    assert!(stdout(&output).contains("hermes#T002  size: 8\n"));
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("ariane: warning: `docs/old.md` is not in `refs`, nothing removed")
    );
    assert!(fixture.read(TASK).contains("\nrefs:\n- docs/scale.md\n"));
    let again = json(&fixture.run(&["set", "hermes#T002", "refs-=docs/old.md", "--json"]));
    assert_eq!(again["changed"], serde_json::json!({}));
    assert_eq!(
        again["warnings"],
        serde_json::json!(["`docs/old.md` is not in `refs`, nothing removed"])
    );
    fixture.assert_doctor_clean();
}

#[test]
fn a_new_title_renames_the_file_and_rewrites_the_links_to_it() {
    let fixture = Fixture::new();
    fixture.write(
        "tree/hermes/tasks/T003-seal-the-parcel.md",
        &(item("hermes", "T003", "Seal the parcel", "todo", "")
            + "\nAfter [the weighing](T002-weigh-the-parcel.md).\n"),
    );
    let renamed = json(&fixture.run(&[
        "set",
        "hermes#T002",
        "title=Weigh the heavy parcel",
        "--json",
    ]));
    let new = "tree/hermes/tasks/T002-weigh-the-heavy-parcel.md";
    assert_eq!(renamed["path"], new);
    assert_eq!(renamed["renamed"]["from"], TASK);
    assert_eq!(renamed["renamed"]["to"], new);
    assert_eq!(
        renamed["renamed"]["rewritten"],
        serde_json::json!({"tree/hermes/tasks/T003-seal-the-parcel.md": 1})
    );
    assert!(!fixture.repo.path().join(TASK).exists());
    let text = fixture.read(new);
    assert!(text.contains("\ntitle: Weigh the heavy parcel\n"), "{text}");
    assert!(
        text.ends_with("## Why\n\nThe courier pays by weight.\n"),
        "{text}"
    );
    assert!(
        fixture
            .read("tree/hermes/tasks/T003-seal-the-parcel.md")
            .contains("[the weighing](T002-weigh-the-heavy-parcel.md)")
    );
    fixture.assert_doctor_clean();
    fixture.write("tree/hermes/tasks/T002-seal-the-parcel.md", "taken\n");
    let output = fixture.run(&["set", "hermes#T002", "title=Seal the parcel"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("already exists"));
    assert!(
        fixture
            .read(new)
            .contains("\ntitle: Weigh the heavy parcel\n")
    );
}
