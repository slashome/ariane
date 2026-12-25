//! End-to-end tests of `ariane status`, `ariane status rename` and
//! `ariane status remove` (SPEC.md §1.3, §1.5 *Changing a workflow*): the
//! binary run on a content repository written to a temporary directory.

use std::process::{Command, Output};

/// A content repository: node `hermes` declares a person and a workflow,
/// a task in progress held by an agent, a task and a story that depend on
/// it, a task of that story, a question, and an archived task.
struct Fixture {
    repo: tempfile::TempDir,
    config: tempfile::TempDir,
}

const NODE: &str = "[people.apollo]\nname = \"Apollo\"\n\n[[workflow]]\nid = \"todo\"\nlabel = \"To do\"\ncategory = \"todo\"\n\n[[workflow]]\nid = \"doing\"\nlabel = \"Doing\"\ncategory = \"in_progress\"\n\n[[workflow]]\nid = \"review\"\nlabel = \"Review\"\ncategory = \"waiting\"\n\n[[workflow]]\nid = \"done\"\nlabel = \"Done\"\ncategory = \"done\"\n\n[[workflow]]\nid = \"dropped\"\nlabel = \"Dropped\"\ncategory = \"dropped\"\n";

fn item(id: &str, status: &str, extra: &str) -> String {
    format!(
        "---\nariane: 3\nnode: hermes\nid: {id}\ntitle: Item {id}\nstatus: {status}\n{extra}---\n\nBody.\n"
    )
}

impl Fixture {
    fn new() -> Fixture {
        let fixture = Fixture {
            repo: tempfile::tempdir().unwrap(),
            config: tempfile::tempdir().unwrap(),
        };
        std::fs::create_dir_all(fixture.repo.path().join(".git")).unwrap();
        fixture
            .write("tree/hermes/node.toml", NODE)
            .write(
                "tree/hermes/tasks/T1-a.md",
                &item("T1", "doing", "claimed_by: agent:s1\n"),
            )
            .write("tree/hermes/tasks/T2-b.md", &item("T2", "todo", "depends_on:\n- T1\n"))
            .write("tree/hermes/tasks/T3-c.md", &item("T3", "todo", "parent: S1\n"))
            .write(
                "tree/hermes/stories/S1-s.md",
                &item("S1", "todo", "depends_on:\n- T1\n"),
            )
            .write(
                "tree/hermes/questions/Q1-q.md",
                "---\nariane: 3\nnode: hermes\nid: Q1\ntitle: Q\nstatus: open\nasked_to:\n- apollo\n---\n",
            )
            .write(
                "tree/hermes/archives/tasks/T9-z.md",
                &item("T9", "done", "closed: 2030-01-01\n"),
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
            .env("XDG_STATE_HOME", self.config.path())
            .env_remove("ARIANE_REPO")
            .output()
            .unwrap()
    }
}

/// The standard output of a run that succeeded.
fn stdout(output: &Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The standard error of a run refused with exit code 1.
fn refused(output: &Output) -> String {
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn a_status_change_writes_the_status_the_closing_date_and_ends_the_claim() {
    let fixture = Fixture::new();
    let output = stdout(&fixture.run(&["status", "hermes#T1", "done"]));
    assert!(output.contains("hermes#T1  doing → done"));
    let text = fixture.read("tree/hermes/tasks/T1-a.md");
    assert!(text.contains("status: done\nclosed: "));
    assert!(!text.contains("claimed_by"));
    stdout(&fixture.run(&["status", "hermes#T1", "doing"]));
    assert!(
        !fixture
            .read("tree/hermes/tasks/T1-a.md")
            .contains("closed:")
    );
}

#[test]
fn waiting_takes_whom_and_why() {
    let fixture = Fixture::new();
    let alone = refused(&fixture.run(&["status", "hermes#T2", "review"]));
    assert!(alone.contains("--for <handle>"));
    let stranger = refused(&fixture.run(&["status", "hermes#T2", "review", "--for", "nobody"]));
    assert!(stranger.contains("nobody"));
    let misplaced = refused(&fixture.run(&["status", "hermes#T2", "doing", "--for", "apollo"]));
    assert!(misplaced.contains("waiting"));
    stdout(&fixture.run(&[
        "status",
        "hermes#T2",
        "review",
        "--for",
        "apollo",
        "--on",
        "review",
    ]));
    let text = fixture.read("tree/hermes/tasks/T2-b.md");
    assert!(text.contains("waiting_for:\n- apollo\nwaiting_on: review\nwaiting_since: "));
    stdout(&fixture.run(&["status", "hermes#T2", "todo"]));
    assert!(
        !fixture
            .read("tree/hermes/tasks/T2-b.md")
            .contains("waiting_")
    );
}

#[test]
fn what_the_command_does_not_change_is_refused() {
    let fixture = Fixture::new();
    assert!(refused(&fixture.run(&["status", "hermes#T1", "doing"])).contains("already"));
    assert!(
        refused(&fixture.run(&["status", "hermes#T1", "shipped"])).contains("not in the workflow")
    );
    assert!(refused(&fixture.run(&["status", "hermes#Q1", "dropped"])).contains("ariane answer"));
    assert!(refused(&fixture.run(&["status", "hermes#T9", "todo"])).contains("archived"));
    assert!(
        refused(&fixture.run(&["status", "hermes#T1", "dropped", "--dependent", "hermes#T2"]))
            .contains("remove|drop|keep")
    );
}

#[test]
fn a_drop_without_answers_lists_its_dependents_as_json_and_writes_nothing() {
    let fixture = Fixture::new();
    let output = fixture.run(&["status", "hermes#T1", "dropped", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let dependents = json["dependents"].as_array().unwrap();
    assert_eq!(dependents.len(), 2);
    assert_eq!(dependents[0]["reference"], "hermes#S1");
    assert_eq!(dependents[0]["inherited_by"][0], "hermes#T3");
    assert_eq!(dependents[1]["reference"], "hermes#T2");
    assert_eq!(dependents[1]["depends_on"], "hermes#T1");
    assert!(
        fixture
            .read("tree/hermes/tasks/T1-a.md")
            .contains("status: doing")
    );
}

#[test]
fn a_drop_takes_one_answer_for_all_and_one_per_dependent() {
    let fixture = Fixture::new();
    let output = stdout(&fixture.run(&[
        "status",
        "hermes#T1",
        "dropped",
        "--dependents",
        "remove",
        "--dependent",
        "hermes#T2=drop",
        "--json",
    ]));
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(json["moved"][1]["reference"], "hermes#T2");
    assert_eq!(json["moved"][1]["dropped_with"], "hermes#T1");
    assert_eq!(json["removed"][0]["reference"], "hermes#S1");
    assert!(
        fixture
            .read("tree/hermes/tasks/T2-b.md")
            .contains("status: dropped")
    );
    assert!(
        !fixture
            .read("tree/hermes/stories/S1-s.md")
            .contains("depends_on")
    );
}

#[test]
fn rename_and_remove_change_the_workflow_and_its_items() {
    let fixture = Fixture::new();
    let renamed = stdout(&fixture.run(&["status", "rename", "hermes", "done", "shipped"]));
    assert!(renamed.contains("hermes#T9"));
    assert!(
        fixture
            .read("tree/hermes/node.toml")
            .contains("id = \"shipped\"")
    );
    assert!(
        fixture
            .read("tree/hermes/archives/tasks/T9-z.md")
            .contains("status: shipped")
    );
    let in_use = refused(&fixture.run(&["status", "remove", "hermes", "doing"]));
    assert!(in_use.contains("--into"));
    stdout(&fixture.run(&["status", "remove", "hermes", "doing", "--into", "todo"]));
    assert!(
        !fixture
            .read("tree/hermes/node.toml")
            .contains("id = \"doing\"")
    );
    let moved = fixture.read("tree/hermes/tasks/T1-a.md");
    assert!(moved.contains("status: todo"));
    assert!(!moved.contains("claimed_by"));
    let doctor = fixture.run(&["doctor", "--all"]);
    assert!(
        doctor.status.success(),
        "{}",
        String::from_utf8_lossy(&doctor.stdout)
    );
}
