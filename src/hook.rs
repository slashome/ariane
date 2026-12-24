//! `ariane hook claude-code`: what Ariane does before and after each shell
//! command of a Claude Code session.
//!
//! Before the command, as a `PreToolUse` hook, it names the agent to the
//! commands that write who holds a task ([`crate::identify`]). After it,
//! Claude Code runs it as a `PostToolUse` hook on `Bash` and sends the event
//! as JSON on standard input: the session id, the subagent's id when a
//! subagent ran the command, its directory, the command and its output.
//! Three commands matter:
//!
//! - `ariane focus <ref>`: the agent now works on that item ([`crate::focus`]);
//! - a branch created (`git switch -c`, `git checkout -b`, `git branch <name>`,
//!   `git worktree add -b`): `<owner>/<repo>:<branch>` may go into the item's
//!   `branches`;
//! - `gh pr create`: the URL it prints may go into the item's `pull_requests`.
//!
//! Each agent has its own focus, which lapses after a working day, and a link
//! goes into the focused item only when its name names the item or its
//! repository hosts the item's node ([`crate::focus::tie`]); otherwise the
//! agent is told to record it by hand. A branch made in a temporary directory
//! (a clone or a worktree under `/tmp`) is a helper, never recorded. Without
//! a focus, a link made where Ariane's rules apply waits in the agent's
//! notes, and the agent is reminded to attach the discussion to its item; the
//! focus records it then, under the same rule. This is not a git hook
//! (ADR-0003): it lives in the agent's harness, touches no host repository,
//! and only sees what goes through it. `ariane links` catches up with the
//! rest.
//!
//! A hook must never get in the way: whatever happens, it exits `0`, and says
//! what it did to the agent through `additionalContext`.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use serde::Deserialize;
use serde_json::json;

use crate::focus::{self, Attached, Candidate, LinkKind, Sessions};
use crate::tree::Tree;
use crate::work;

/// The part of a `PreToolUse` or `PostToolUse` event this hook reads.
#[derive(Debug, Default, Deserialize)]
pub struct Event {
    #[serde(default)]
    pub hook_event_name: String,
    #[serde(default)]
    pub session_id: String,
    /// The subagent that ran the command; absent for the main conversation.
    #[serde(default)]
    pub agent_id: Option<String>,
    #[serde(default)]
    pub cwd: PathBuf,
    #[serde(default)]
    pub tool_name: String,
    #[serde(default)]
    pub tool_input: Input,
    #[serde(default)]
    pub tool_response: serde_json::Value,
}

/// The input of a `Bash` tool call.
#[derive(Debug, Default, Deserialize)]
pub struct Input {
    #[serde(default)]
    pub command: String,
}

/// What one shell command line did, as far as Ariane is concerned.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// The reference given to `ariane focus`, if the line ran it.
    pub focus: Option<String>,
    /// Branches created.
    pub branches: Vec<Created>,
    /// The directory `gh pr create` ran in, if the line ran it.
    pub pull_request: Option<PathBuf>,
}

/// A branch a command line created.
#[derive(Debug, PartialEq, Eq)]
pub struct Created {
    /// The directory of the repository it was created in.
    pub repository: PathBuf,
    /// Its name.
    pub name: String,
    /// The directory `git worktree add` checked it out in, if it did.
    pub worktree: Option<PathBuf>,
}

/// Where the hook looks, so tests can stand elsewhere.
pub struct Places<'a> {
    /// The state file of the agents' notes.
    pub state: &'a Path,
    /// The directories whose branches are helpers, never recorded.
    pub temporary: &'a [PathBuf],
    /// The configuration file whose `[clones]` the hook fills; `None` to
    /// leave every configuration alone.
    pub config: Option<&'a Path>,
}

/// Runs the hook on the event read from standard input; always exits `0`.
pub fn run() -> ExitCode {
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        return ExitCode::SUCCESS;
    }
    let Ok(event) = serde_json::from_str::<Event>(&input) else {
        return ExitCode::SUCCESS;
    };
    if event.hook_event_name == "PreToolUse" {
        if let Some(answer) = before(&event, &input) {
            println!("{answer}");
        }
        return ExitCode::SUCCESS;
    }
    let state = focus::file();
    let temporary = temporary_directories();
    let config = crate::config::file();
    let places = Places {
        state: &state,
        temporary: &temporary,
        config: Some(&config),
    };
    if let Some(message) = handle(&event, &places) {
        let output = json!({
            "hookSpecificOutput": { "hookEventName": "PostToolUse", "additionalContext": message }
        });
        println!("{output}");
    }
    ExitCode::SUCCESS
}

/// What to answer before the Bash command of `event`, whose raw text is
/// `input`: the command with the agent named, if it needs it.
pub fn before(event: &Event, input: &str) -> Option<serde_json::Value> {
    if event.tool_name != "Bash" {
        return None;
    }
    let raw: serde_json::Value = serde_json::from_str(input).ok()?;
    crate::identify::before(
        &event.session_id,
        event.agent_id.as_deref(),
        &raw["tool_input"],
    )
}

/// The system's temporary directories: `$TMPDIR`, `/tmp` and `/var/tmp`.
pub fn temporary_directories() -> Vec<PathBuf> {
    vec![
        std::env::temp_dir(),
        PathBuf::from("/tmp"),
        PathBuf::from("/var/tmp"),
    ]
}

/// Acts on one event with the notes and directories of `places`; returns
/// what to tell the agent, if anything.
pub fn handle(event: &Event, places: &Places) -> Option<String> {
    if event.tool_name != "Bash" || event.session_id.is_empty() {
        return None;
    }
    if let Some(config) = places.config {
        let declared = || {
            crate::repo::discover_from(None, &event.cwd)
                .map(|location| crate::host::declared_on_disk(&location.root.join("tree")))
                .unwrap_or_default()
        };
        let _ = crate::host::learn(&event.cwd, config, places.temporary, declared);
    }
    let key = focus::key(&event.session_id, event.agent_id.as_deref());
    let seen = read_line(&event.tool_input.command, &event.cwd);
    if let Some(reference) = &seen.focus {
        return focus_on(event, &key, reference, places.state);
    }
    let candidates = candidates(event, &seen, places.temporary);
    if candidates.is_empty() {
        return None;
    }
    let mut sessions = Sessions::load(places.state);
    let now = focus::now();
    let session = sessions.0.get(&key);
    let lapsed = session
        .filter(|session| session.current(now).is_none())
        .and_then(|session| session.item.clone());
    match session.and_then(|session| session.current(now).map(str::to_owned)) {
        Some(reference) => {
            sessions.touch(&key);
            let _ = sessions.save(places.state);
            Some(record_in(event, &reference, &candidates))
        }
        None if crate::repo::in_a_node(&event.cwd)
            || candidates.iter().any(|candidate| candidate.host.is_some()) =>
        {
            let entry = sessions.touch(&key);
            for candidate in &candidates {
                if !entry
                    .waiting
                    .iter()
                    .any(|waiting| waiting.value == candidate.value)
                {
                    entry.waiting.push(candidate.clone());
                }
            }
            let _ = sessions.save(places.state);
            let names = candidates
                .iter()
                .map(focus::name)
                .collect::<Vec<_>>()
                .join(", ");
            let lapsed = lapsed
                .map(|item| format!(" The focus on {item} has lapsed: it holds a working day."))
                .unwrap_or_default();
            Some(format!(
                "Ariane: {names} is attached to no item yet.{lapsed} Attach this discussion to its item — find it, or create the task, story, reflexion or ressource — then run `ariane focus <node>#<id>`; it will be recorded in that item if its name carries the item's id or its repository hosts the item's node."
            ))
        }
        None => None,
    }
}

/// The branches and pull requests `seen` made that may be recorded: a
/// branch that exists, outside the `temporary` directories, and every pull
/// request URL the command printed.
fn candidates(event: &Event, seen: &Seen, temporary: &[PathBuf]) -> Vec<Candidate> {
    let now = focus::now();
    let mut found = Vec::new();
    for created in &seen.branches {
        let helper = is_temporary(&created.repository, temporary)
            || created
                .worktree
                .as_deref()
                .is_some_and(|worktree| is_temporary(worktree, temporary));
        if helper || !branch_exists(&created.repository, &created.name) {
            continue;
        }
        if let Some(repository) = work::repository(&created.repository) {
            found.push(Candidate {
                kind: LinkKind::Branch,
                value: format!("{repository}:{}", created.name),
                host: host_of(&created.repository),
                text: created.name.clone(),
                seen: now,
            });
        }
    }
    if let Some(dir) = &seen.pull_request {
        let text = format!(
            "{} {}",
            current_branch(dir).unwrap_or_default(),
            event.tool_input.command
        );
        for url in pull_request_urls(&event.tool_response) {
            found.push(Candidate {
                kind: LinkKind::PullRequest,
                value: url,
                host: host_of(dir),
                text: text.clone(),
                seen: now,
            });
        }
    }
    found
}

/// Whether `path`, as written or resolved, lies in one of the `temporary`
/// directories, themselves taken as written and resolved.
fn is_temporary(path: &Path, temporary: &[PathBuf]) -> bool {
    let resolved = |path: &Path| {
        let mut forms = vec![path.to_path_buf()];
        if let Ok(real) = path.canonicalize() {
            forms.push(real);
        }
        forms
    };
    let paths = resolved(path);
    temporary
        .iter()
        .flat_map(|root| resolved(root))
        .any(|root| paths.iter().any(|path| path.starts_with(&root)))
}

/// The node the repository at `dir` hosts through the content link of its
/// main working tree, if any.
fn host_of(dir: &Path) -> Option<String> {
    let common = git_output(
        dir,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?;
    let main = Path::new(&common).parent()?;
    let here = crate::repo::discover_from(None, main).ok()?.here?;
    Some(here.as_str().to_owned())
}

fn current_branch(dir: &Path) -> Option<String> {
    git_output(dir, &["branch", "--show-current"])
}

fn git_output(dir: &Path, args: &[&str]) -> Option<String> {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .filter(|text| !text.is_empty())
}

/// Notes the focus of the agent `key` and records its waiting links.
fn focus_on(event: &Event, key: &str, reference: &str, state: &Path) -> Option<String> {
    let tree = load_tree(&event.cwd)?;
    let here = crate::repo::discover_from(None, &event.cwd).ok()?.here;
    let item = crate::show::find(
        &tree,
        reference,
        here.as_ref().filter(|node| !node.is_home()),
    )
    .ok()?;
    let reference = item.reference()?;
    match focus::attach(&tree, key, &reference, state) {
        Ok(outcome) => {
            let mut message = format!(
                "Ariane: this agent works on {reference} for a working day; the branches and pull requests it creates will be recorded there when their name carries the item's id or their repository hosts the item's node."
            );
            if !outcome.recorded.is_empty() {
                message.push_str(&format!(
                    " Recorded {}.",
                    focus::describe(&outcome.recorded)
                ));
            }
            push_left(&mut message, &outcome, &reference);
            Some(message)
        }
        Err(failure) => Some(format!(
            "Ariane: could not focus on {reference}: {failure:#}"
        )),
    }
}

/// Records in the item `reference` the `candidates` it ties, and says what
/// was recorded and what was not.
fn record_in(event: &Event, reference: &str, candidates: &[Candidate]) -> String {
    let result = load_tree(&event.cwd)
        .ok_or_else(|| anyhow::anyhow!("no content repository found"))
        .and_then(|tree| {
            let item = crate::show::find(&tree, reference, None)?;
            focus::record(&tree, item, candidates)
        });
    match result {
        Ok(outcome) => {
            let mut message = if !outcome.recorded.is_empty() {
                format!(
                    "Ariane: recorded {} in {reference}.",
                    focus::describe(&outcome.recorded)
                )
            } else if outcome.left.len() < candidates.len() {
                format!("Ariane: already recorded in {reference}.")
            } else {
                "Ariane:".to_owned()
            };
            push_left(&mut message, &outcome, reference);
            message
        }
        Err(failure) => format!("Ariane: could not record in {reference}: {failure:#}"),
    }
}

/// Appends to `message` why each link left out of `reference` was.
fn push_left(message: &mut String, outcome: &Attached, reference: &str) {
    for (candidate, tie) in &outcome.left {
        message.push_str(" Not recorded: ");
        message.push_str(&focus::explain(candidate, tie, reference));
    }
}

fn load_tree(cwd: &Path) -> Option<Tree> {
    let location = crate::repo::discover_from(None, cwd).ok()?;
    Tree::load(&location.root).ok()
}

/// Reads a shell command line the way the hook needs: split at `&&`, `||`,
/// `;`, `|` and new lines, following `cd <dir>` and `git -C <dir>` (a leading
/// `~` or `$HOME` expanded, git's other options skipped). A
/// command wrapped by a rewriting proxy (`rtk git …`, `rtk proxy gh …`) is
/// read as the command it wraps.
/// Quoting is only stripped, never interpreted: the line is a hint, and each
/// branch is checked against the repository before it is recorded.
pub fn read_line(line: &str, cwd: &Path) -> Seen {
    let mut seen = Seen::default();
    let mut dir = cwd.to_path_buf();
    for part in line.split(['\n', ';', '|', '&']) {
        let mut words: Vec<String> = part
            .split_whitespace()
            .map(|word| word.trim_matches(['"', '\'']).to_owned())
            .collect();
        if words.first().map(String::as_str) == Some("rtk") {
            let wrapper = if words.get(1).map(String::as_str) == Some("proxy") {
                2
            } else {
                1
            };
            words.drain(..wrapper.min(words.len()));
        }
        let Some(program) = words.first() else {
            continue;
        };
        match program.as_str() {
            "cd" => {
                if let Some(target) = words.get(1) {
                    dir = resolve(&dir, target);
                }
            }
            "ariane" => {
                if let Some(index) = words.iter().position(|word| word == "focus") {
                    seen.focus = words[index + 1..]
                        .iter()
                        .find(|word| !word.starts_with('-'))
                        .cloned();
                }
            }
            "gh" if words.get(1).map(String::as_str) == Some("pr")
                && words.get(2).map(String::as_str) == Some("create") =>
            {
                seen.pull_request = Some(dir.clone());
            }
            "git" => {
                let (repository, rest) = git_subcommand(&dir, &words[1..]);
                if let Some((name, worktree)) = created_branch(rest) {
                    let worktree = worktree.map(|path| resolve(&repository, &path));
                    seen.branches.push(Created {
                        repository,
                        name,
                        worktree,
                    });
                }
            }
            _ => {}
        }
    }
    seen
}

/// The repository a git command line works in and its subcommand's words,
/// past git's own options: each `-C <dir>` moves from `dir` as git does,
/// `-c <name>=<value>` and the other options taking a value are skipped
/// with it.
fn git_subcommand<'a>(dir: &Path, words: &'a [String]) -> (PathBuf, &'a [String]) {
    let mut repository = dir.to_path_buf();
    let mut index = 0;
    while let Some(word) = words.get(index) {
        match word.as_str() {
            "-C" => {
                if let Some(target) = words.get(index + 1) {
                    repository = resolve(&repository, target);
                }
                index += 2;
            }
            "-c" | "--git-dir" | "--work-tree" | "--namespace" | "--config-env" => index += 2,
            option if option.starts_with('-') => index += 1,
            _ => break,
        }
    }
    (repository, &words[index.min(words.len())..])
}

/// `target` as a directory reached from `dir`, a leading `~`, `$HOME` or
/// `${HOME}` standing for the home directory as the shell expands it.
fn resolve(dir: &Path, target: &str) -> PathBuf {
    let home = std::env::var_os("HOME").filter(|home| !home.is_empty());
    for mark in ["~", "$HOME", "${HOME}"] {
        if let (Some(home), Some(rest)) = (&home, target.strip_prefix(mark))
            && (rest.is_empty() || rest.starts_with('/'))
        {
            return Path::new(home).join(rest.trim_start_matches('/'));
        }
    }
    dir.join(target)
}

/// The branch a git subcommand creates, if it creates one, with the
/// directory `git worktree add` checks it out in, as written.
fn created_branch(words: &[String]) -> Option<(String, Option<String>)> {
    let after = |flags: &[&str]| {
        words.iter().enumerate().find_map(|(index, word)| {
            if flags.contains(&word.as_str()) {
                return words.get(index + 1).cloned();
            }
            word.strip_prefix("--create=").map(str::to_owned)
        })
    };
    match words.first()?.as_str() {
        "switch" => after(&["-c", "-C", "--create", "--force-create"]).map(|name| (name, None)),
        "checkout" => after(&["-b", "-B"]).map(|name| (name, None)),
        "worktree" if words.get(1).map(String::as_str) == Some("add") => {
            let name = after(&["-b", "-B"])?;
            Some((name, worktree_path(&words[2..])))
        }
        "branch" => words
            .get(1)
            .filter(|name| !name.starts_with('-'))
            .map(|name| (name.clone(), None)),
        _ => None,
    }
}

/// The first operand of `git worktree add`, its directory: the words past
/// `add`, options and the values of `-b`, `-B` and `--reason` skipped.
fn worktree_path(words: &[String]) -> Option<String> {
    let mut index = 0;
    while let Some(word) = words.get(index) {
        match word.as_str() {
            "-b" | "-B" | "--reason" => index += 2,
            option if option.starts_with('-') => index += 1,
            _ => return Some(word.clone()),
        }
    }
    None
}

fn branch_exists(dir: &Path, name: &str) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "--verify", "--quiet"])
        .arg(format!("refs/heads/{name}"))
        .output()
        .is_ok_and(|output| output.status.success())
}

/// The pull request URLs `gh pr create` printed, read from the tool's output
/// whatever its shape.
fn pull_request_urls(response: &serde_json::Value) -> Vec<String> {
    let text = response.to_string().replace("\\n", " ");
    let mut urls: Vec<String> = text
        .split(|c: char| c.is_whitespace() || c == '"' || c == '\\')
        .map(|word| word.trim_end_matches(['.', ',', ')']))
        .filter(|word| is_pull_request_url(word))
        .map(str::to_owned)
        .collect();
    urls.dedup();
    urls
}

/// A pull request's own address ends in `/pull/<number>`: the
/// `/pull/new/<branch>` that `git push` suggests on a branch's first push is
/// not one.
fn is_pull_request_url(word: &str) -> bool {
    word.starts_with("https://")
        && word.rsplit_once("/pull/").is_some_and(|(_, number)| {
            !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
        })
}

/// Unit tests of command reading and of the whole hook on a fixture.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::fixture::Repo;

    fn names(line: &str) -> Vec<String> {
        read_line(line, Path::new("/w/app"))
            .branches
            .into_iter()
            .map(|created| created.name)
            .collect()
    }

    #[test]
    fn before_a_command_a_subagent_is_named_from_the_event() {
        let input = json!({
            "hook_event_name": "PreToolUse",
            "session_id": "s1",
            "agent_id": "a1",
            "agent_type": "general-purpose",
            "cwd": "/w/app",
            "tool_name": "Bash",
            "tool_input": { "command": "ariane claim hermes/courier#T004", "description": "Claim" },
            "tool_use_id": "toolu_01",
        })
        .to_string();
        let event: Event = serde_json::from_str(&input).unwrap();
        let answer = before(&event, &input).unwrap();
        assert_eq!(
            answer["hookSpecificOutput"]["updatedInput"],
            json!({ "command": "ariane claim hermes/courier#T004 --as agent:s1/a1", "description": "Claim" })
        );
        let other_tool = input.replace("\"Bash\"", "\"Read\"");
        let event: Event = serde_json::from_str(&other_tool).unwrap();
        assert_eq!(before(&event, &other_tool), None);
    }

    #[test]
    fn a_command_line_tells_focus_branches_and_pull_requests() {
        let cwd = Path::new("/w/app");
        let seen = read_line(
            "cd ../lib && git switch -c fix/keys && gh pr create --fill",
            cwd,
        );
        assert_eq!(
            seen.branches,
            [Created {
                repository: PathBuf::from("/w/app/../lib"),
                name: "fix/keys".to_owned(),
                worktree: None,
            }]
        );
        assert_eq!(seen.pull_request, Some(PathBuf::from("/w/app/../lib")));
        assert_eq!(
            read_line("ariane focus hermes/courier#T009", cwd)
                .focus
                .as_deref(),
            Some("hermes/courier#T009")
        );
        assert_eq!(
            read_line("ariane --repo x focus --json p#T1", cwd)
                .focus
                .as_deref(),
            Some("p#T1")
        );
        assert_eq!(
            names("git checkout -b a; git branch b; git switch --create=c"),
            ["a", "b", "c"]
        );
        assert_eq!(names("git -C ../x worktree add ../y -b d"), ["d"]);
        assert_eq!(
            names(
                "git worktree add -b g ../g; git worktree add -B h ../h origin/main; \
                 git worktree add --track -b i ../i origin/i; git worktree add -q ../j -B j"
            ),
            ["g", "h", "i", "j"]
        );
        assert!(names("git worktree add ../k main; git worktree add --detach ../l").is_empty());
        assert_eq!(
            names("git -c core.x=y --no-pager worktree add -b m ../m"),
            ["m"]
        );
        assert!(names("git switch main; git branch -d old; git checkout x").is_empty());
        assert_eq!(
            names("rtk git switch -c e && rtk proxy git checkout -b f"),
            ["e", "f"]
        );
        assert!(
            read_line("rtk gh pr create --fill", cwd)
                .pull_request
                .is_some()
        );
    }

    #[test]
    fn the_directory_of_a_new_worktree_is_read() {
        let worktrees = |line: &str| {
            read_line(line, Path::new("/w/app"))
                .branches
                .into_iter()
                .map(|created| created.worktree)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            worktrees(
                "git worktree add -b a ../a; git worktree add --reason x -B b /tmp/b HEAD; git switch -c c"
            ),
            [
                Some(PathBuf::from("/w/app/../a")),
                Some(PathBuf::from("/tmp/b")),
                None
            ]
        );
    }

    #[test]
    fn the_repository_follows_home_and_every_dash_c_of_the_line() {
        let cwd = Path::new("/w/app");
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        let repositories = |line: &str| {
            read_line(line, cwd)
                .branches
                .into_iter()
                .map(|created| created.repository)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            repositories("cd ~/src/app && git worktree add -b a ../a"),
            [home.join("src/app")]
        );
        assert_eq!(
            repositories("git -C $HOME/src -C app worktree add -b b ../b"),
            [home.join("src/app")]
        );
        assert_eq!(repositories("cd ${HOME} && git switch -c c"), [home]);
        assert_eq!(
            repositories("cd ~other && git switch -c d"),
            [PathBuf::from("/w/app/~other")]
        );
    }

    #[test]
    fn pull_request_urls_are_read_from_the_output() {
        let response = json!({ "stdout": "Creating pull request\nhttps://github.com/o/r/pull/12\n", "stderr": "" });
        assert_eq!(
            pull_request_urls(&response),
            ["https://github.com/o/r/pull/12"]
        );
        assert!(pull_request_urls(&json!({ "stdout": "nothing" })).is_empty());
    }

    #[test]
    fn the_link_a_first_push_suggests_is_no_pull_request() {
        let response = json!({ "stdout": "", "stderr": "remote: Create a pull request for 'feat/x' on GitHub by visiting:\nremote:      https://github.com/o/r/pull/new/feat/x\nremote:\n" });
        assert!(pull_request_urls(&response).is_empty());
        let response = json!({ "stdout": "See https://github.com/o/r/pull/12/files." });
        assert!(pull_request_urls(&response).is_empty());
    }

    fn git(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .status()
            .unwrap()
            .success();
        assert!(ok, "{args:?}");
    }

    /// A git repository with one commit and the `origin` remote `remote`.
    fn repository(remote: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "-q"]);
        git(dir.path(), &["remote", "add", "origin", remote]);
        git(
            dir.path(),
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@e",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "init",
            ],
        );
        dir
    }

    /// A content repository with two tasks of node `p`, and a host
    /// repository whose content link (named by `dir_name`) points to `p`.
    fn workspace() -> (Repo, tempfile::TempDir) {
        let repo = Repo::new();
        repo.write(
            "p/tasks/T1-a.md",
            "---\nariane: 3\nnode: p\nid: T1\ntitle: A\nstatus: todo\n---\n",
        );
        repo.write(
            "p/tasks/T2-b.md",
            "---\nariane: 3\nnode: p\nid: T2\ntitle: B\nstatus: todo\n---\n",
        );
        let host = repository("git@github.com:acme/app.git");
        std::os::unix::fs::symlink(
            repo.root().join("tree/p"),
            host.path().join(crate::config::dir_name()),
        )
        .unwrap();
        (repo, host)
    }

    fn event(dir: &Path, command: &str, stdout: &str) -> Event {
        Event {
            hook_event_name: "PostToolUse".to_owned(),
            session_id: "s1".to_owned(),
            agent_id: None,
            cwd: dir.to_path_buf(),
            tool_name: "Bash".to_owned(),
            tool_input: Input {
                command: command.to_owned(),
            },
            tool_response: json!({ "stdout": stdout }),
        }
    }

    fn by(agent: &str, mut event: Event) -> Event {
        event.agent_id = Some(agent.to_owned());
        event
    }

    fn task(repo: &Repo, file: &str) -> String {
        std::fs::read_to_string(repo.root().join("tree/p/tasks").join(file)).unwrap()
    }

    fn run(event: &Event, state: &Path) -> Option<String> {
        handle(
            event,
            &Places {
                state,
                temporary: &[],
                config: None,
            },
        )
    }

    fn branch_in(dir: &Path, name: &str) -> String {
        git(dir, &["branch", name]);
        format!("git switch -c {name}")
    }

    #[test]
    fn a_branch_before_the_focus_waits_then_lands_in_the_item_with_the_pull_request() {
        let (repo, host) = workspace();
        let state = repo.root().join("state.json");
        let command = branch_in(host.path(), "feat/a");
        let reminder = run(&event(host.path(), &command, ""), &state).unwrap();
        assert!(reminder.contains("attached to no item"), "{reminder}");
        let focused = run(
            &event(host.path(), "ariane focus T1", "focus: p#T1"),
            &state,
        )
        .unwrap();
        assert!(
            focused.contains("Recorded branch acme/app:feat/a"),
            "{focused}"
        );
        let created = run(
            &event(
                host.path(),
                "gh pr create --fill",
                "https://github.com/acme/app/pull/7\n",
            ),
            &state,
        )
        .unwrap();
        assert!(created.contains("recorded pull request"), "{created}");
        let text = task(&repo, "T1-a.md");
        assert!(text.contains("branches:\n- acme/app:feat/a\n"), "{text}");
        assert!(
            text.contains("pull_requests:\n- https://github.com/acme/app/pull/7\n"),
            "{text}"
        );
        assert!(run(&event(host.path(), "git status", ""), &state).is_none());
    }

    #[test]
    fn a_focus_set_in_another_session_records_nothing() {
        let (repo, host) = workspace();
        let state = repo.root().join("state.json");
        let mut earlier = event(host.path(), "ariane focus T1", "focus: p#T1");
        earlier.session_id = "s0".to_owned();
        run(&earlier, &state).unwrap();
        let command = branch_in(host.path(), "feat/a");
        let reminder = run(&event(host.path(), &command, ""), &state).unwrap();
        assert!(reminder.contains("attached to no item"), "{reminder}");
        assert!(!task(&repo, "T1-a.md").contains("branches"));
    }

    #[test]
    fn a_lapsed_focus_records_nothing() {
        let (repo, host) = workspace();
        let state = repo.root().join("state.json");
        run(
            &event(host.path(), "ariane focus T1", "focus: p#T1"),
            &state,
        )
        .unwrap();
        let mut sessions = Sessions::load(&state);
        sessions.0.get_mut("s1").unwrap().focused = focus::now() - focus::FOCUS_LASTS - 1;
        sessions.save(&state).unwrap();
        let command = branch_in(host.path(), "feat/a");
        let reminder = run(&event(host.path(), &command, ""), &state).unwrap();
        assert!(
            reminder.contains("The focus on p#T1 has lapsed"),
            "{reminder}"
        );
        assert!(!task(&repo, "T1-a.md").contains("branches"));
    }

    #[test]
    fn parallel_agents_of_one_session_record_in_their_own_items() {
        let (repo, host) = workspace();
        let state = repo.root().join("state.json");
        run(
            &event(host.path(), "ariane focus T1", "focus: p#T1"),
            &state,
        )
        .unwrap();
        run(
            &by("a1", event(host.path(), "ariane focus T2", "focus: p#T2")),
            &state,
        )
        .unwrap();
        let command = branch_in(host.path(), "feat/b");
        let recorded = run(&by("a1", event(host.path(), &command, "")), &state).unwrap();
        assert!(recorded.contains("in p#T2"), "{recorded}");
        let command = branch_in(host.path(), "feat/c");
        let reminder = run(&by("a2", event(host.path(), &command, "")), &state).unwrap();
        assert!(reminder.contains("attached to no item"), "{reminder}");
        assert!(task(&repo, "T2-b.md").contains("branches:\n- acme/app:feat/b\n"));
        assert!(!task(&repo, "T1-a.md").contains("branches"));
    }

    #[test]
    fn a_branch_of_an_unrelated_repository_is_recorded_only_when_its_name_carries_the_id() {
        let (repo, host) = workspace();
        let state = repo.root().join("state.json");
        run(
            &event(host.path(), "ariane focus T1", "focus: p#T1"),
            &state,
        )
        .unwrap();
        let other = repository("git@github.com:acme/web.git");
        let command = format!(
            "cd {} && {}",
            other.path().display(),
            branch_in(other.path(), "feat/x")
        );
        let refused = run(&event(host.path(), &command, ""), &state).unwrap();
        assert!(refused.contains("Not recorded: nothing ties"), "{refused}");
        let command = format!(
            "cd {} && {}",
            other.path().display(),
            branch_in(other.path(), "feat/t1-keys")
        );
        let recorded = run(&event(host.path(), &command, ""), &state).unwrap();
        assert!(
            recorded.contains("recorded branch acme/web:feat/t1-keys"),
            "{recorded}"
        );
        let text = task(&repo, "T1-a.md");
        assert!(
            text.contains("branches:\n- acme/web:feat/t1-keys\n"),
            "{text}"
        );
    }

    #[test]
    fn a_branch_naming_another_item_is_left_to_that_item() {
        let (repo, host) = workspace();
        let state = repo.root().join("state.json");
        run(
            &event(host.path(), "ariane focus T1", "focus: p#T1"),
            &state,
        )
        .unwrap();
        let command = branch_in(host.path(), "feat/T2-other");
        let refused = run(&event(host.path(), &command, ""), &state).unwrap();
        assert!(refused.contains("names p#T2, not p#T1"), "{refused}");
        assert!(!task(&repo, "T1-a.md").contains("branches"));
        assert!(!task(&repo, "T2-b.md").contains("branches"));
    }

    #[test]
    fn a_branch_a_worktree_creates_lands_in_the_focused_item_unless_it_is_temporary() {
        let (repo, host) = workspace();
        let state = repo.root().join("state.json");
        run(
            &event(host.path(), "ariane focus T1", "focus: p#T1"),
            &state,
        )
        .unwrap();
        let kept = tempfile::tempdir().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        for (flag, branch, path) in [
            ("-b", "fix/w", kept.path().join("a")),
            ("-B", "fix/x", kept.path().join("b")),
            ("-b", "fix/y", scratch.path().join("c")),
        ] {
            let ok = Command::new("git")
                .arg("-C")
                .arg(host.path())
                .args(["worktree", "add", "-q", flag, branch])
                .arg(path)
                .status()
                .unwrap()
                .success();
            assert!(ok, "{flag} {branch}");
        }
        let command = format!(
            "git worktree add -b fix/w {k}/a 2>&1 | tail -2 && git worktree add {k}/b -B fix/x HEAD && git worktree add -b fix/y {s}/c",
            k = kept.path().display(),
            s = scratch.path().display()
        );
        let temporary = [scratch.path().to_path_buf()];
        let recorded = handle(
            &event(host.path(), &command, ""),
            &Places {
                state: &state,
                temporary: &temporary,
                config: None,
            },
        )
        .unwrap();
        assert!(recorded.contains("acme/app:fix/w"), "{recorded}");
        assert!(!recorded.contains("fix/y"), "{recorded}");
        let text = task(&repo, "T1-a.md");
        assert!(
            text.contains("branches:\n- acme/app:fix/w\n- acme/app:fix/x\n"),
            "{text}"
        );
        assert!(!text.contains("fix/y"), "{text}");
    }

    #[test]
    fn outside_a_node_nothing_happens_without_a_focus() {
        let dir = repository("git@github.com:acme/web.git");
        let state = dir.path().join("state.json");
        let command = branch_in(dir.path(), "x");
        assert!(run(&event(dir.path(), &command, ""), &state).is_none());
    }
}
