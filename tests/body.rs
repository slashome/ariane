//! End-to-end tests of `ariane body` (SPEC.md §1.3 *Writing the body*): the
//! binary run on a content repository written to a temporary directory.

use std::io::Write;
use std::process::{Command, Output, Stdio};

/// A content repository: node `hermes` holds a task whose body opens on its
/// heading and has a section, a task without a body, a ressource, and a file
/// without a header.
struct Fixture {
    repo: tempfile::TempDir,
    config: tempfile::TempDir,
}

/// The task with a heading and a `## Why` section.
const TASK: &str = "tree/hermes/tasks/T002-weigh-the-parcel.md";

/// The header of [`TASK`], exactly as written.
const HEADER: &str = "---\nariane: 3\nnode: hermes\nid: T002\ntitle: Weigh the parcel\nstatus: todo\nsize:   3\ncreated: 2026-01-05\nrefs:\n  - docs/scale.md\n---\n";

/// The task without a body.
const BARE: &str = "tree/hermes/tasks/T003-seal-the-parcel.md";

impl Fixture {
    fn new() -> Fixture {
        let fixture = Fixture {
            repo: tempfile::tempdir().unwrap(),
            config: tempfile::tempdir().unwrap(),
        };
        std::fs::create_dir_all(fixture.repo.path().join(".git")).unwrap();
        fixture
            .write("tree/hermes/node.toml", "[people.hermes]\nname = \"Hermes\"\n")
            .write(
                TASK,
                &format!(
                    "{HEADER}\n# T002 — Weigh the parcel\n\n## Why\n\nThe courier pays by weight.\n\n## Notes\n\nScale in the hall.\n"
                ),
            )
            .write(
                BARE,
                "---\nariane: 3\nnode: hermes\nid: T003\ntitle: Seal the parcel\nstatus: todo\ncreated: 2026-01-05\n---\n",
            )
            .write(
                "tree/hermes/ressources/D004-courier-rates.md",
                "---\nariane: 3\nnode: hermes\nid: D004\ntitle: Courier rates\ncreated: 2026-01-05\n---\n\nBy weight.\n",
            )
            .write("tree/hermes/tasks/T005-legacy.md", "# Legacy\n\nNo header.\n");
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

    /// The body of `relative`: what follows its header.
    fn body(&self, relative: &str) -> String {
        let text = self.read(relative);
        let rest = text.strip_prefix("---\n").unwrap();
        let end = rest.find("\n---\n").unwrap();
        rest[end + 5..].to_owned()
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

    /// Asserts that `ariane doctor --all` finds nothing on the items with a
    /// header but `missing_history`, which the fixture's items, written
    /// without `history`, raise.
    fn assert_doctor_clean(&self) {
        let output = self.run(&["doctor", "--all", "--json"]);
        let findings: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
        let findings: Vec<&serde_json::Value> = findings
            .iter()
            .filter(|finding| finding["check"] != "missing_history")
            .filter(|finding| finding["path"] != "tree/hermes/tasks/T005-legacy.md")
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
        assert_ne!(output.status.code(), Some(0), "{arguments:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(reason), "{arguments:?}: {stderr}");
        assert_eq!(self.read(TASK), before, "{arguments:?}");
    }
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
fn append_adds_a_block_at_the_end_and_leaves_the_header_as_written() {
    let fixture = Fixture::new();
    let printed =
        stdout(&fixture.run(&["body", "hermes#T002", "--append", "- [x] scale calibrated"]));
    assert_eq!(printed, "hermes#T002  body: block appended\n");
    assert_eq!(
        fixture.read(TASK),
        format!(
            "{HEADER}\n# T002 — Weigh the parcel\n\n## Why\n\nThe courier pays by weight.\n\n## Notes\n\nScale in the hall.\n\n- [x] scale calibrated\n"
        )
    );
    stdout(&fixture.run(&["body", "hermes#T003", "--append", "First words."]));
    assert_eq!(fixture.body(BARE), "\nFirst words.\n");
    fixture.assert_doctor_clean();
}

#[test]
fn section_adds_under_an_existing_heading_before_the_next_one() {
    let fixture = Fixture::new();
    let printed = stdout(&fixture.run(&[
        "body",
        "hermes#T002",
        "--section",
        "Why",
        "Fragile parcels cost more.",
    ]));
    assert_eq!(
        printed,
        "hermes#T002  body: block added to section `## Why`\n"
    );
    assert_eq!(
        fixture.body(TASK),
        "\n# T002 — Weigh the parcel\n\n## Why\n\nThe courier pays by weight.\n\nFragile parcels cost more.\n\n## Notes\n\nScale in the hall.\n"
    );
    fixture.assert_doctor_clean();
}

#[test]
fn section_is_created_at_the_end_when_missing() {
    let fixture = Fixture::new();
    let output = json(&fixture.run(&[
        "body",
        "hermes#T002",
        "--section",
        "Progress",
        "Scale ordered.",
        "--json",
    ]));
    assert_eq!(output["reference"], "hermes#T002");
    assert_eq!(output["path"], TASK);
    assert_eq!(output["mode"], "section");
    assert_eq!(output["section"]["heading"], "Progress");
    assert_eq!(output["section"]["created"], true);
    assert_eq!(output["changed"], true);
    assert!(
        fixture
            .body(TASK)
            .ends_with("## Notes\n\nScale in the hall.\n\n## Progress\n\nScale ordered.\n")
    );
    let output = json(&fixture.run(&[
        "body",
        "hermes#T002",
        "--section",
        "Progress",
        "Scale delivered.",
        "--json",
    ]));
    assert_eq!(output["section"]["created"], false);
    assert!(
        fixture
            .body(TASK)
            .ends_with("## Progress\n\nScale ordered.\n\nScale delivered.\n")
    );
    fixture.assert_doctor_clean();
}

#[test]
fn replace_keeps_the_leading_heading() {
    let fixture = Fixture::new();
    let printed = stdout(&fixture.run(&["body", "hermes#T002", "--replace", "Weigh it twice."]));
    assert_eq!(printed, "hermes#T002  body: replaced, heading kept\n");
    assert_eq!(
        fixture.read(TASK),
        format!("{HEADER}\n# T002 — Weigh the parcel\n\nWeigh it twice.\n")
    );
    let output = json(&fixture.run(&[
        "body",
        "hermes#T002",
        "--replace",
        "# T002 — Weigh the parcel\n\nWeigh it twice.",
        "--json",
    ]));
    assert_eq!(output["mode"], "replace");
    assert_eq!(output["heading_kept"], true);
    assert_eq!(output["changed"], false);
    fixture.assert_doctor_clean();
}

#[test]
fn a_ressource_has_a_body_too() {
    let fixture = Fixture::new();
    stdout(&fixture.run(&[
        "body",
        "hermes#D004",
        "--replace",
        "By weight and distance.",
    ]));
    assert_eq!(
        fixture.body("tree/hermes/ressources/D004-courier-rates.md"),
        "\nBy weight and distance.\n"
    );
    fixture.assert_doctor_clean();
}

#[test]
fn a_dash_reads_the_text_from_standard_input() {
    let fixture = Fixture::new();
    stdout(&fixture.run_with_input(
        &["body", "hermes#T003", "--append", "-"],
        "Line one.\nLine two.\n",
    ));
    assert_eq!(fixture.body(BARE), "\nLine one.\nLine two.\n");
    stdout(&fixture.run_with_input(
        &["body", "hermes#T003", "--section", "Progress", "-"],
        "\n\nSealed.\n\n",
    ));
    assert_eq!(
        fixture.body(BARE),
        "\nLine one.\nLine two.\n\n## Progress\n\nSealed.\n"
    );
    stdout(&fixture.run_with_input(&["body", "hermes#T003", "--replace", "-"], "Rewritten.\n"));
    assert_eq!(fixture.body(BARE), "\nRewritten.\n");
    fixture.assert_doctor_clean();
}

#[test]
fn a_bare_id_names_an_item_of_the_current_node() {
    let fixture = Fixture::new();
    let output = Command::new(env!("CARGO_BIN_EXE_ariane"))
        .args(["body", "T003", "--append", "From the node."])
        .current_dir(fixture.repo.path().join("tree/hermes"))
        .env("XDG_CONFIG_HOME", fixture.config.path())
        .env_remove("ARIANE_REPO")
        .output()
        .unwrap();
    assert_eq!(stdout(&output), "hermes#T003  body: block appended\n");
}

#[test]
fn refusals_name_their_reason_and_write_nothing() {
    let fixture = Fixture::new();
    fixture.assert_refused(&["body", "hermes#T099", "--append", "x"], "T099");
    fixture.assert_refused(
        &["body", "hermes#T002", "--append", "  \n"],
        "the text is empty",
    );
    fixture.assert_refused(
        &["body", "hermes#T002", "--section", "## ", "x"],
        "the section's heading is empty",
    );
    fixture.assert_refused(
        &["body", "hermes#T002", "--replace", "# Another title\n\nx"],
        "the body keeps its heading `# T002 — Weigh the parcel`",
    );
    fixture.assert_refused(
        &["body", "hermes#T002", "--append", "a", "--replace", "b"],
        "cannot be used with",
    );
    fixture.assert_refused(&["body", "hermes#T002"], "required");
    let legacy = fixture.read("tree/hermes/tasks/T005-legacy.md");
    let output = fixture.run(&["body", "hermes#T005", "--append", "x", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    let refused: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(refused["refused"].as_str().unwrap().contains("T005"));
    assert_eq!(fixture.read("tree/hermes/tasks/T005-legacy.md"), legacy);
}
