//! End-to-end tests of `ariane questions`, `ariane ask` and `ariane answer`
//! (SPEC.md §1.3 "Asking and answering", ADR-0031): the binary run on a
//! content repository written to a temporary directory.

use std::process::{Command, Output};

/// A content repository: node `p` declares one person and a story, with a
/// task that will depend on a question.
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
                "tree/p/node.toml",
                "[people.slashome]\nname = \"slashome\"\n",
            )
            .write(
                "tree/p/stories/S1-s.md",
                "---\nariane: 3\nnode: p\nid: S1\ntitle: S\nstatus: todo\n---\n",
            )
            .write(
                "tree/p/tasks/T1-a.md",
                "---\nariane: 3\nnode: p\nid: T1\ntitle: A\nstatus: todo\n---\n",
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

    fn exists(&self, relative: &str) -> bool {
        self.repo.path().join(relative).exists()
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
}

impl Fixture {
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
                let (date, rest) = entry.split_once(' ').unwrap();
                let bytes = date.as_bytes();
                assert_eq!(bytes.len(), 22, "{entry}");
                assert_eq!(bytes[10], b'T', "{entry}");
                assert!(matches!(bytes[16], b'+' | b'-'), "{entry}");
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

/// The standard error of a run that failed.
fn refused(output: &Output) -> String {
    assert!(!output.status.success());
    String::from_utf8(output.stderr.clone()).unwrap()
}

#[test]
fn asking_writes_a_question_with_its_options_parent_and_blocks() {
    let fixture = Fixture::new();
    stdout(&fixture.run(&[
        "ask",
        "p",
        "Which id?",
        "--to",
        "slashome",
        "--option",
        "uuid=UUID v7:Sortable",
        "--option",
        "hash=Content hash",
        "--recommend",
        "uuid",
        "--parent",
        "S1",
        "--blocks",
        "p#T1",
    ]));
    assert!(fixture.exists("tree/p/questions/Q1-which-id.md"));
    let text = fixture.read("tree/p/questions/Q1-which-id.md");
    assert!(text.contains("status: open\n"));
    assert!(text.contains("parent: S1\n"));
    assert!(text.contains("asked_to:\n- slashome\n"));
    assert!(text.contains("- id: uuid\n  label: UUID v7\n  summary: Sortable\n"));
    assert!(text.contains("recommended: uuid\n"));
    let task = fixture.read("tree/p/tasks/T1-a.md");
    assert!(task.contains("depends_on:\n- p#Q1\n"), "{task}");
    assert_eq!(fixture.history("tree/p/questions/Q1-which-id.md"), ["open"]);
    assert!(fixture.history("tree/p/tasks/T1-a.md").is_empty());
    fixture.assert_doctor_clean();
}

#[test]
fn asking_refuses_an_undeclared_handle_a_duplicate_option_or_an_unknown_recommendation() {
    let fixture = Fixture::new();
    assert!(
        refused(&fixture.run(&["ask", "p", "X", "--to", "nobody"])).contains("no one declared")
    );
    assert!(
        refused(&fixture.run(&[
            "ask", "p", "X", "--to", "slashome", "--option", "a=A", "--option", "a=B"
        ]))
        .contains("already used")
    );
    assert!(
        refused(&fixture.run(&[
            "ask",
            "p",
            "X",
            "--to",
            "slashome",
            "--option",
            "a=A",
            "--recommend",
            "z"
        ]))
        .contains("names no")
    );
}

#[test]
fn questions_lists_open_first_and_filters_by_status_and_asked_to() {
    let fixture = Fixture::new();
    stdout(&fixture.run(&["ask", "p", "First", "--to", "slashome"]));
    stdout(&fixture.run(&["ask", "p", "Second", "--to", "slashome"]));
    stdout(&fixture.run(&["answer", "p#Q1", "--text", "yes", "--no-tasks"]));
    let text = stdout(&fixture.run(&["questions", "p", "--json"]));
    let rows: serde_json::Value = serde_json::from_str(&text).unwrap();
    let ids: Vec<&str> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["Q2", "Q1"]);
    let text = stdout(&fixture.run(&["questions", "p", "--status", "answered", "--json"]));
    let rows: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert_eq!(rows[0]["id"], "Q1");
}

#[test]
fn answering_with_an_option_sets_the_answer_and_plans_a_task_into_the_parent_story() {
    let fixture = Fixture::new();
    stdout(&fixture.run(&[
        "ask",
        "p",
        "Which id?",
        "--to",
        "slashome",
        "--option",
        "uuid=UUID",
        "--parent",
        "S1",
    ]));
    stdout(&fixture.run(&[
        "answer",
        "p#Q1",
        "uuid",
        "--reason",
        "Triable dans le temps.",
        "--task",
        "Implement it",
    ]));
    let question = fixture.read("tree/p/questions/Q1-which-id.md");
    assert!(question.contains("status: answered\n"));
    assert!(question.contains("answer: uuid\n"));
    assert!(question.contains("answered: 2026-"));
    assert!(question.contains("outcome:\n- T2\n"), "{question}");
    assert!(question.contains("## Réponse\n\nTriable dans le temps.\n"));
    assert!(fixture.exists("tree/p/tasks/T2-implement-it.md"));
    let task = fixture.read("tree/p/tasks/T2-implement-it.md");
    assert!(task.contains("parent: S1\n"), "{task}");
    assert!(task.contains("refs:\n- Q1\n"), "{task}");
    assert_eq!(
        fixture.history("tree/p/questions/Q1-which-id.md"),
        ["open", "answered"]
    );
    assert_eq!(
        fixture.history("tree/p/tasks/T2-implement-it.md"),
        ["backlog"]
    );
    fixture.assert_doctor_clean();
}

#[test]
fn answering_without_a_task_flag_creates_nothing_and_refusals_are_reported() {
    let fixture = Fixture::new();
    stdout(&fixture.run(&[
        "ask",
        "p",
        "Which id?",
        "--to",
        "slashome",
        "--option",
        "uuid=UUID",
    ]));
    stdout(&fixture.run(&["answer", "p#Q1", "uuid"]));
    assert!(!fixture.exists("tree/p/tasks/T2-implement-it.md"));
    let question = fixture.read("tree/p/questions/Q1-which-id.md");
    assert!(!question.contains("outcome"), "{question}");
    assert!(refused(&fixture.run(&["answer", "p#Q1", "uuid"])).contains("not open"));
    assert!(refused(&fixture.run(&["answer", "p#Q1", "bogus"])).contains("not open"));
}

#[test]
fn answering_refuses_an_unknown_option_and_other_adds_then_chooses_a_new_one() {
    let fixture = Fixture::new();
    stdout(&fixture.run(&[
        "ask",
        "p",
        "Which id?",
        "--to",
        "slashome",
        "--option",
        "uuid=UUID",
    ]));
    assert!(
        refused(&fixture.run(&["answer", "p#Q1", "bogus", "--no-tasks"]))
            .contains("names no option")
    );
    stdout(&fixture.run(&["ask", "p", "Which cache?", "--to", "slashome"]));
    stdout(&fixture.run(&["answer", "p#Q2", "--other", "redis=Redis", "--no-tasks"]));
    let text = fixture.read("tree/p/questions/Q2-which-cache.md");
    assert!(
        text.contains("options:\n- id: redis\n  label: Redis\n"),
        "{text}"
    );
    assert!(text.contains("answer: redis\n"));
}

#[test]
fn dropping_sets_status_dropped_and_carries_no_answer_key() {
    let fixture = Fixture::new();
    stdout(&fixture.run(&["ask", "p", "Offline mode?", "--to", "slashome"]));
    stdout(&fixture.run(&["answer", "p#Q1", "--drop", "--reason", "Hors scope."]));
    let text = fixture.read("tree/p/questions/Q1-offline-mode.md");
    assert!(text.contains("status: dropped\n"));
    assert!(!text.contains("answer:"));
    assert!(!text.contains("answered:"));
    assert!(text.contains("## Réponse\n\nHors scope.\n"));
    assert_eq!(
        fixture.history("tree/p/questions/Q1-offline-mode.md"),
        ["open", "dropped"]
    );
    fixture.assert_doctor_clean();
}
