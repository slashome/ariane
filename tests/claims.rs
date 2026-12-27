//! End-to-end tests of `ariane claim`, `ariane next` and `ariane unclaim`
//! (SPEC.md §1.3 *Claims and concurrency*, ADR-0042): the binary run in
//! clones of a bare repository written to a temporary directory, racing for
//! the same tasks, and against `ariane serve` in the same clone.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

/// A bare remote holding a content repository, and clones of it, each with
/// its own git identity, configuration and agent state.
struct Fixture {
    _directory: tempfile::TempDir,
    remote: PathBuf,
    clones: Vec<PathBuf>,
    home: PathBuf,
}

const NODE: &str = "[people.daedalus]\nname = \"Daedalus\"\n[people.icarus]\nname = \"Icarus\"\n";

fn task(id: &str, status: &str, extra: &str) -> String {
    format!(
        "---\nariane: 3\nnode: hermes\nid: {id}\ntitle: Task {id}\nstatus: {status}\n{extra}---\n\nBody.\n"
    )
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

impl Fixture {
    /// A remote whose tree holds `files`, `(path under tree/, text)`, and
    /// `clones` clones of it.
    fn new(files: &[(&str, String)], clones: usize) -> Fixture {
        let directory = tempfile::tempdir().unwrap();
        let remote = directory.path().join("remote.git");
        let seed = directory.path().join("seed");
        std::fs::create_dir_all(&remote).unwrap();
        std::fs::create_dir_all(&seed).unwrap();
        git(&remote, &["init", "-q", "--bare", "-b", "main"]);
        git(&seed, &["init", "-q", "-b", "main"]);
        identify(&seed, "seed");
        for (path, text) in files {
            let file = seed.join("tree").join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        git(&seed, &["add", "-A"]);
        git(&seed, &["commit", "-q", "-m", "seed"]);
        git(&seed, &["push", "-q", remote.to_str().unwrap(), "main"]);
        let clones = (0..clones)
            .map(|index| {
                let clone = directory.path().join(format!("clone{index}"));
                git(
                    directory.path(),
                    &[
                        "clone",
                        "-q",
                        remote.to_str().unwrap(),
                        clone.to_str().unwrap(),
                    ],
                );
                identify(&clone, &format!("clone{index}"));
                clone
            })
            .collect();
        let home = directory.path().join("home");
        Fixture {
            _directory: directory,
            remote,
            clones,
            home,
        }
    }

    /// The usual tree: two tasks to do, the second touching what the third,
    /// waiting on a review, holds.
    fn usual(clones: usize) -> Fixture {
        Fixture::new(
            &[
                ("hermes/node.toml", NODE.to_owned()),
                ("hermes/tasks/T1-a.md", task("T1", "todo", "")),
                (
                    "hermes/tasks/T2-b.md",
                    task("T2", "todo", "touches: [src/api]\n"),
                ),
                (
                    "hermes/tasks/T3-c.md",
                    task(
                        "T3",
                        "waiting",
                        "waiting_for: [icarus]\nwaiting_on: review\nwaiting_since: 2026-12-01\nclaimed_by: agent:s9\ntouches: [src]\n",
                    ),
                ),
            ],
            clones,
        )
    }

    /// The command running `ariane` in clone `index`, with its own
    /// configuration and agent state, outside any agent session.
    fn command(&self, index: usize, arguments: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ariane"));
        command
            .args(arguments)
            .current_dir(&self.clones[index])
            .env("XDG_CONFIG_HOME", self.home.join("config"))
            .env("XDG_STATE_HOME", self.home.join(format!("state{index}")))
            .env_remove("ARIANE_REPO")
            .env_remove("ARIANE_CLAIMANT")
            .env_remove("CLAUDE_CODE_SESSION_ID");
        command
    }

    fn run(&self, index: usize, arguments: &[&str]) -> Output {
        self.command(index, arguments).output().unwrap()
    }

    fn read(&self, index: usize, relative: &str) -> String {
        std::fs::read_to_string(self.clones[index].join("tree").join(relative)).unwrap()
    }

    /// The subject of the remote's last commit.
    fn last_message(&self) -> String {
        git(&self.remote, &["log", "-1", "--format=%s", "main"])
    }

    /// Asserts that clone `index` has no change and no commit the remote
    /// lacks.
    fn assert_clean(&self, index: usize) {
        let clone = &self.clones[index];
        assert_eq!(git(clone, &["status", "--porcelain"]), "");
        git(clone, &["fetch", "-q"]);
        assert_eq!(git(clone, &["rev-list", "--count", "@{u}..HEAD"]), "0");
    }

    /// The lines of the `history` of `relative` in clone `index`.
    fn history(&self, index: usize, relative: &str) -> Vec<String> {
        history_of(&self.read(index, relative))
    }

    /// Asserts that `ariane doctor --all` finds nothing in clone `index` but
    /// `missing_history`, which the fixture's items, written without
    /// `history`, raise until `ariane fix` recovers it.
    fn assert_doctor_clean(&self, index: usize) {
        let output = self.run(index, &["doctor", "--all", "--json"]);
        let findings: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
        let findings: Vec<&serde_json::Value> = findings
            .iter()
            .filter(|finding| finding["check"] != "missing_history")
            .collect();
        assert!(findings.is_empty(), "{}", stdout(&output));
    }

    /// Makes clone `index` run `arguments` in clone `other` right after its
    /// next commit, once: the other clone pushes first, and the push of
    /// `index` is refused.
    fn race_after_commit(&self, index: usize, other: usize, arguments: &[&str]) {
        let marker = self.home.join(format!("raced{index}"));
        std::fs::create_dir_all(&self.home).unwrap();
        let script = format!(
            "#!/bin/sh\n[ -e '{marker}' ] && exit 0\ntouch '{marker}'\ncd '{other}' && env -u GIT_DIR -u GIT_INDEX_FILE -u GIT_WORK_TREE -u GIT_PREFIX XDG_CONFIG_HOME='{config}' XDG_STATE_HOME='{state}' '{binary}' {arguments} >/dev/null 2>&1\nexit 0\n",
            marker = marker.display(),
            other = self.clones[other].display(),
            config = self.home.join("config").display(),
            state = self.home.join(format!("state{other}")).display(),
            binary = env!("CARGO_BIN_EXE_ariane"),
            arguments = arguments.join(" "),
        );
        let hook = self.clones[index].join(".git/hooks/post-commit");
        std::fs::write(&hook, script).unwrap();
        let status = Command::new("chmod").arg("+x").arg(&hook).status().unwrap();
        assert!(status.success());
    }
}

impl Fixture {
    /// Makes the next commit of clone `index` stop for `seconds` in its
    /// `pre-commit` hook, once, after touching the returned marker: the
    /// item's file is then written and not committed yet.
    fn pause_before_commit(&self, index: usize, seconds: u32) -> PathBuf {
        let marker = self.home.join(format!("paused{index}"));
        std::fs::create_dir_all(&self.home).unwrap();
        let script = format!(
            "#!/bin/sh\n[ -e '{marker}' ] && exit 0\ntouch '{marker}'\nsleep {seconds}\nexit 0\n",
            marker = marker.display(),
        );
        let hook = self.clones[index].join(".git/hooks/pre-commit");
        std::fs::write(&hook, script).unwrap();
        let status = Command::new("chmod").arg("+x").arg(&hook).status().unwrap();
        assert!(status.success());
        marker
    }

    /// Runs `ariane serve` in clone `index` on free ports, with `wait` as
    /// `ARIANE_LOCK_WAIT` when given, and returns once it answers.
    fn serve(&self, index: usize, wait: Option<&str>) -> Server {
        let config = self.home.join("config/ariane");
        std::fs::create_dir_all(&config).unwrap();
        let port = free_port();
        std::fs::write(
            config.join("config.toml"),
            format!(
                "[server]\nport = {port}\n\n[proxy]\nport = {}\n",
                free_port()
            ),
        )
        .unwrap();
        let mut command = self.command(index, &["serve", "--port", &port.to_string()]);
        command.stdout(Stdio::null()).stderr(Stdio::null());
        if let Some(wait) = wait {
            command.env("ARIANE_LOCK_WAIT", wait);
        }
        let server = Server {
            child: command.spawn().unwrap(),
            base: format!("http://127.0.0.1:{port}"),
            agent: ureq::Agent::config_builder()
                .http_status_as_error(false)
                .build()
                .into(),
        };
        let deadline = Instant::now() + Duration::from_secs(30);
        while server
            .agent
            .get(format!("{}/api/repo", server.base))
            .call()
            .is_err()
        {
            assert!(Instant::now() < deadline, "ariane serve never answered");
            std::thread::sleep(Duration::from_millis(50));
        }
        server
    }
}

/// A running `ariane serve`, stopped when dropped.
struct Server {
    child: Child,
    base: String,
    agent: ureq::Agent,
}

impl Server {
    /// Posts `body` to `path` and returns the status and the JSON answer.
    fn post(&self, path: &str, body: &serde_json::Value) -> (u16, serde_json::Value) {
        let mut response = self
            .agent
            .post(format!("{}{path}", self.base))
            .send_json(body)
            .unwrap();
        let status = response.status().as_u16();
        let text = response.body_mut().read_to_string().unwrap();
        (status, serde_json::from_str(&text).unwrap_or_default())
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A port of `127.0.0.1` nothing listens on.
fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.local_addr().unwrap().port()
}

/// Waits until `marker` exists.
fn wait_for(marker: &Path) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !marker.exists() {
        assert!(
            Instant::now() < deadline,
            "{} never appeared",
            marker.display()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn identify(dir: &Path, name: &str) {
    git(dir, &["config", "user.name", name]);
    git(
        dir,
        &["config", "user.email", &format!("{name}@example.com")],
    );
    git(dir, &["config", "commit.gpgsign", "false"]);
}

/// The lines of the `history` key of an item file's `text`.
fn history_of(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if line == "history:" {
            inside = true;
        } else if inside && let Some(entry) = line.strip_prefix("- ") {
            lines.push(entry.to_owned());
        } else if inside {
            break;
        }
    }
    lines
}

/// Asserts that `line` is an observed line, `<date> <rest>`, its date to the
/// minute with its UTC offset.
fn assert_observed(line: &str, rest: &str) {
    let (date, tail) = line.split_once(' ').unwrap();
    assert_eq!(tail, rest, "{line}");
    let bytes = date.as_bytes();
    assert_eq!(bytes.len(), 22, "{line}");
    assert_eq!(bytes[10], b'T', "{line}");
    assert!(matches!(bytes[16], b'+' | b'-'), "{line}");
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn a_claim_commits_the_task_alone_pushes_it_and_focuses_the_agent() {
    let fixture = Fixture::usual(1);
    std::fs::write(
        fixture.clones[0].join("tree/hermes/tasks/T2-b.md"),
        "owner's edit\n",
    )
    .unwrap();
    let output = fixture.run(0, &["claim", "hermes#T1", "--as", "agent:s1/a1"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).starts_with("claimed hermes#T1  Task T1  for agent:s1/a1"));
    assert_eq!(fixture.last_message(), "Claim hermes#T1 for agent:s1/a1");
    assert_eq!(
        git(
            &fixture.remote,
            &["show", "--name-only", "--format=", "main"]
        ),
        "tree/hermes/tasks/T1-a.md"
    );
    let text = fixture.read(0, "hermes/tasks/T1-a.md");
    assert!(text.contains("status: in_progress\n"), "{text}");
    assert!(text.contains("claimed_by: agent:s1/a1\n"), "{text}");
    let lines = fixture.history(0, "hermes/tasks/T1-a.md");
    assert_eq!(lines.len(), 1, "{text}");
    assert_observed(&lines[0], "in_progress agent:s1/a1");
    assert_eq!(
        history_of(&git(
            &fixture.remote,
            &["show", "main:tree/hermes/tasks/T1-a.md"]
        )),
        lines
    );
    assert_eq!(
        git(&fixture.clones[0], &["status", "--porcelain"]),
        "M tree/hermes/tasks/T2-b.md"
    );
    let sessions =
        std::fs::read_to_string(fixture.home.join("state0/ariane/sessions.json")).unwrap();
    assert!(sessions.contains("\"s1/a1\""), "{sessions}");
    assert!(sessions.contains("hermes#T1"), "{sessions}");
    git(
        &fixture.clones[0],
        &["checkout", "--", "tree/hermes/tasks/T2-b.md"],
    );
    fixture.assert_doctor_clean(0);
}

#[test]
fn a_clone_that_loses_the_push_answers_already_taken_and_stays_clean() {
    let fixture = Fixture::usual(2);
    fixture.race_after_commit(1, 0, &["claim", "hermes#T1", "--as", "daedalus"]);
    let output = fixture.run(1, &["claim", "hermes#T1", "--as", "icarus"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("hermes#T1 is already taken by daedalus"),
        "{}",
        stderr(&output)
    );
    assert_eq!(fixture.last_message(), "Claim hermes#T1 for daedalus");
    fixture.assert_clean(1);
    assert_eq!(
        git(&fixture.clones[1], &["rev-parse", "HEAD"]),
        git(&fixture.remote, &["rev-parse", "main"])
    );
}

#[test]
fn next_claim_moves_on_when_it_loses_the_race() {
    let fixture = Fixture::new(
        &[
            ("hermes/node.toml", NODE.to_owned()),
            ("hermes/tasks/T1-a.md", task("T1", "todo", "")),
            ("hermes/tasks/T2-b.md", task("T2", "todo", "")),
        ],
        2,
    );
    fixture.race_after_commit(1, 0, &["claim", "hermes#T1", "--as", "daedalus"]);
    let output = fixture.run(
        1,
        &["next", "hermes", "--claim", "--as", "icarus", "--json"],
    );
    assert!(output.status.success(), "{}", stderr(&output));
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["claimed"]["reference"], "hermes#T2");
    assert_eq!(json["claimed"]["claimed_by"], "icarus");
    fixture.assert_clean(1);
    let lines = fixture.history(1, "hermes/tasks/T2-b.md");
    assert_eq!(lines.len(), 1);
    assert_observed(&lines[0], "in_progress icarus");
    fixture.assert_doctor_clean(1);
}

#[test]
fn agents_racing_at_once_never_get_the_same_task() {
    let fixture = Fixture::new(
        &[
            ("hermes/node.toml", NODE.to_owned()),
            ("hermes/tasks/T1-a.md", task("T1", "todo", "")),
            ("hermes/tasks/T2-b.md", task("T2", "todo", "")),
        ],
        3,
    );
    let children: Vec<_> = (0..3)
        .map(|index| {
            fixture
                .command(
                    index,
                    &[
                        "next",
                        "hermes",
                        "--claim",
                        "--as",
                        &format!("agent:s{index}"),
                    ],
                )
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let outputs: Vec<Output> = children
        .into_iter()
        .map(|child| child.wait_with_output().unwrap())
        .collect();
    let won: Vec<String> = outputs
        .iter()
        .filter(|output| output.status.success())
        .map(|output| stdout(output).split_whitespace().nth(1).unwrap().to_owned())
        .collect();
    let mut sorted = won.clone();
    sorted.sort();
    assert_eq!(sorted, ["hermes#T1", "hermes#T2"], "{won:?}");
    let lost: Vec<&Output> = outputs
        .iter()
        .filter(|output| !output.status.success())
        .collect();
    assert_eq!(lost.len(), 1);
    assert_eq!(lost[0].status.code(), Some(2), "{}", stderr(lost[0]));
    for index in 0..3 {
        fixture.assert_clean(index);
    }
}

#[test]
fn claim_refuses_a_held_concurrent_or_unready_task_with_its_reason() {
    let fixture = Fixture::new(
        &[
            ("hermes/node.toml", NODE.to_owned()),
            (
                "hermes/tasks/T1-a.md",
                task(
                    "T1",
                    "in_progress",
                    "claimed_by: daedalus\ntouches: [src]\n",
                ),
            ),
            (
                "hermes/tasks/T2-b.md",
                task("T2", "todo", "touches: [src/api]\n"),
            ),
            (
                "hermes/tasks/T3-c.md",
                task("T3", "todo", "depends_on: [T1]\n"),
            ),
        ],
        1,
    );
    for (reference, reason) in [
        ("hermes#T1", "already taken by daedalus"),
        ("hermes#T2", "hermes#T1 (zones overlap)"),
        ("hermes#T3", "hermes#T1 (not done)"),
    ] {
        let output = fixture.run(0, &["claim", reference, "--as", "icarus", "--json"]);
        assert_eq!(output.status.code(), Some(1), "{reference}");
        assert!(stderr(&output).contains(reason), "{}", stderr(&output));
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(json["refused"].as_str().unwrap().contains(reason));
        assert_eq!(json["task"]["reference"], reference);
    }
    let json: serde_json::Value =
        serde_json::from_slice(&fixture.run(0, &["show", "hermes#T2", "--json"]).stdout).unwrap();
    assert_eq!(json["availability"], "concurrent");
    assert_eq!(
        json["concurrent_with"],
        serde_json::json!([{ "reference": "hermes#T1", "reason": "zone" }])
    );
    assert_eq!(fixture.last_message(), "seed");
    fixture.assert_clean(0);
}

#[test]
fn a_waiting_task_is_taken_over_by_name_never_by_next() {
    let fixture = Fixture::usual(1);
    let output = fixture.run(0, &["next", "hermes", "--json"]);
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["reference"], "hermes#T1");
    assert_eq!(json["availability"], "available");

    let output = fixture.run(0, &["claim", "hermes#T3", "--as", "daedalus"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("(taken over from agent:s9)"));
    assert_eq!(
        fixture.last_message(),
        "Claim hermes#T3 for daedalus (taken over from agent:s9)"
    );
    let text = fixture.read(0, "hermes/tasks/T3-c.md");
    assert!(text.contains("status: in_progress\n"), "{text}");
    assert!(text.contains("claimed_by: daedalus\n"), "{text}");
    assert!(!text.contains("waiting_"), "{text}");
    let lines = fixture.history(0, "hermes/tasks/T3-c.md");
    assert_eq!(lines.len(), 1, "{text}");
    assert_observed(&lines[0], "in_progress daedalus");
    fixture.assert_doctor_clean(0);
}

#[test]
fn unclaim_releases_ones_own_claim_or_anyones_with_force() {
    let fixture = Fixture::usual(1);
    assert!(
        fixture
            .run(0, &["claim", "hermes#T1", "--as", "daedalus"])
            .status
            .success()
    );
    let output = fixture.run(0, &["unclaim", "hermes#T1", "--as", "icarus"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("held by daedalus, not by icarus"),
        "{}",
        stderr(&output)
    );

    let output = fixture.run(0, &["unclaim", "hermes#T1", "--force"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        fixture.last_message(),
        "Unclaim hermes#T1 (held by daedalus)"
    );
    let text = fixture.read(0, "hermes/tasks/T1-a.md");
    assert!(
        text.contains("status: todo\n") && !text.contains("claimed_by"),
        "{text}"
    );
    let lines = fixture.history(0, "hermes/tasks/T1-a.md");
    assert_eq!(lines.len(), 2, "{text}");
    assert_observed(&lines[0], "in_progress daedalus");
    assert_observed(&lines[1], "todo");

    let output = fixture.run(0, &["unclaim", "hermes#T3", "--as", "agent:s9", "--json"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["held_by"], "agent:s9");
    assert_eq!(json["unclaimed"]["status"], "waiting");
    let lines = fixture.history(0, "hermes/tasks/T3-c.md");
    assert_eq!(lines.len(), 1);
    assert_observed(&lines[0], "waiting");
    fixture.assert_doctor_clean(0);

    let doctor = fixture.run(0, &["doctor", "--all"]);
    assert!(
        doctor.status.success(),
        "{}{}",
        stdout(&doctor),
        stderr(&doctor)
    );
    fixture.assert_clean(0);
}

#[test]
fn a_clone_that_cannot_lock_is_refused_before_writing() {
    let fixture = Fixture::usual(1);
    let clone = &fixture.clones[0];
    std::fs::write(
        clone.join("tree/hermes/tasks/T1-a.md"),
        task("T1", "todo", "priority: high\n"),
    )
    .unwrap();
    let output = fixture.run(0, &["claim", "hermes#T1", "--as", "daedalus"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("uncommitted changes"),
        "{}",
        stderr(&output)
    );
    git(clone, &["checkout", "-q", "--", "."]);

    git(clone, &["checkout", "-q", "-b", "feature"]);
    let output = fixture.run(0, &["claim", "hermes#T1", "--as", "daedalus"]);
    assert!(
        stderr(&output).contains("not on its default branch"),
        "{}",
        stderr(&output)
    );
    git(clone, &["checkout", "-q", "main"]);

    std::fs::write(clone.join("tree/hermes/tasks/T2-b.md"), "local\n").unwrap();
    git(clone, &["commit", "-q", "-am", "local"]);
    let output = fixture.run(0, &["next", "hermes", "--claim", "--as", "daedalus"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("not pushed yet"),
        "{}",
        stderr(&output)
    );
    assert_eq!(fixture.last_message(), "seed");
}

#[test]
fn a_person_not_declared_in_the_node_cannot_claim() {
    let fixture = Fixture::usual(1);
    let output = fixture.run(0, &["claim", "hermes#T1", "--as", "minos"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("not declared under the [people] of hermes"));
    fixture.assert_clean(0);
}

#[test]
fn next_without_anything_available_exits_two() {
    let fixture = Fixture::new(
        &[
            ("hermes/node.toml", NODE.to_owned()),
            ("hermes/tasks/T1-a.md", task("T1", "backlog", "")),
        ],
        1,
    );
    let output = fixture.run(0, &["next", "hermes", "--json"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stdout(&output).trim(), "null");
}

/// The owner's edit of the second task, beside the claim of the first.
fn owners_edit(fixture: &Fixture) {
    std::fs::write(
        fixture.clones[0].join("tree/hermes/tasks/T2-b.md"),
        task("T2", "todo", "touches: [src/api]\npriority: high\n"),
    )
    .unwrap();
}

/// Starts `ariane claim hermes#T1` in clone 0, and returns once it has written
/// the task's file and stopped before committing it.
fn claim_paused(fixture: &Fixture, seconds: u32) -> Child {
    let marker = fixture.pause_before_commit(0, seconds);
    let claim = fixture
        .command(0, &["claim", "hermes#T1", "--as", "daedalus"])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for(&marker);
    claim
}

#[test]
fn a_serve_commit_during_a_claim_waits_for_it_and_never_sweeps_its_file() {
    let fixture = Fixture::usual(1);
    let server = fixture.serve(0, None);
    owners_edit(&fixture);
    let claim = claim_paused(&fixture, 2);
    let (status, body) = server.post(
        "/api/commit",
        &serde_json::json!({ "message": "Owner's work" }),
    );
    let claim = claim.wait_with_output().unwrap();
    assert!(claim.status.success(), "{}", stderr(&claim));
    assert_eq!(status, 200, "{body}");
    let clone = &fixture.clones[0];
    assert_eq!(fixture.last_message(), "Claim hermes#T1 for daedalus");
    assert_eq!(git(clone, &["log", "-1", "--format=%s"]), "Owner's work");
    assert_eq!(
        git(clone, &["show", "--name-only", "--format=", "HEAD"]),
        "tree/hermes/tasks/T2-b.md"
    );
    assert_eq!(
        git(clone, &["show", "--name-only", "--format=", "HEAD~1"]),
        "tree/hermes/tasks/T1-a.md"
    );
    assert_eq!(git(clone, &["status", "--porcelain"]), "");
}

#[test]
fn a_serve_discard_during_a_claim_waits_for_it_and_never_reverts_it() {
    let fixture = Fixture::usual(1);
    let server = fixture.serve(0, None);
    owners_edit(&fixture);
    let claim = claim_paused(&fixture, 2);
    let (status, body) = server.post("/api/discard", &serde_json::json!({}));
    let claim = claim.wait_with_output().unwrap();
    assert!(claim.status.success(), "{}", stderr(&claim));
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        body["discarded"],
        serde_json::json!(["tree/hermes/tasks/T2-b.md"])
    );
    let text = fixture.read(0, "hermes/tasks/T1-a.md");
    assert!(text.contains("claimed_by: daedalus\n"), "{text}");
    assert_eq!(fixture.last_message(), "Claim hermes#T1 for daedalus");
    fixture.assert_clean(0);
}

#[test]
fn a_write_that_waits_past_the_bound_is_told_the_clone_is_busy() {
    let fixture = Fixture::usual(1);
    let server = fixture.serve(0, Some("1"));
    owners_edit(&fixture);
    let claim = claim_paused(&fixture, 4);
    let (status, body) = server.post(
        "/api/commit",
        &serde_json::json!({ "message": "Owner's work" }),
    );
    assert_eq!(status, 423, "{body}");
    assert!(body["error"].as_str().unwrap().contains("busy"), "{body}");
    let pull = fixture
        .command(0, &["pull"])
        .env("ARIANE_LOCK_WAIT", "1")
        .output()
        .unwrap();
    assert!(!pull.status.success());
    assert!(stderr(&pull).contains("busy"), "{}", stderr(&pull));
    let claim = claim.wait_with_output().unwrap();
    assert!(claim.status.success(), "{}", stderr(&claim));
    let (status, body) = server.post(
        "/api/commit",
        &serde_json::json!({ "message": "Owner's work" }),
    );
    assert_eq!(status, 200, "{body}");
}
