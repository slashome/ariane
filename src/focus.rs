//! `ariane focus`: which item an agent works on.
//!
//! When a discussion becomes a task, a story, a reflexion or a ressource, the
//! agent attaches it to that item with `ariane focus <node>#<id>`. The
//! Claude Code hook ([`crate::hook`]) sees that command go by and notes it
//! here, for that agent alone: the main conversation and each of its
//! subagents have their own focus, since subagents share their parent's
//! session id. A focus lapses [`FOCUS_LASTS`] after it was set.
//!
//! A branch or a pull request is recorded in the focused item only when
//! something ties it to that item ([`tie`]): its name or its pull request's
//! text names the item's id, or it was made in a repository that hosts the
//! item's node. One that names another item of the node, or that nothing
//! ties, is left for the agent to record by hand. One created before any
//! focus waits here, and goes into the item when the focus is set, under the
//! same rule.
//!
//! This is machine state, not content: it lives in
//! `$XDG_STATE_HOME/ariane/sessions.json` (`~/.local/state/…`), never in a
//! repository. Agents untouched for 30 days are forgotten.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::cli::FocusArgs;
use crate::tree::{Item, NodePath, Tree};
use crate::work::Links;

/// How long an agent is remembered after its last change, in seconds.
const KEEP: u64 = 30 * 24 * 3600;

/// How long a focus, or a link waiting for one, holds after it was noted,
/// in seconds: a working day, so that a conversation resumed the next day
/// does not record into what it worked on the day before.
pub const FOCUS_LASTS: u64 = 12 * 3600;

/// What is known of one agent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// The item the agent works on, `<node>#<id>`.
    #[serde(default)]
    pub item: Option<String>,
    /// Seconds since the Unix epoch when the item was set.
    #[serde(default)]
    pub focused: u64,
    /// Branches and pull requests created before the agent had an item.
    #[serde(default)]
    pub waiting: Vec<Candidate>,
    /// Seconds since the Unix epoch of the last change.
    #[serde(default)]
    pub touched: u64,
}

impl Session {
    /// The item the agent works on at `now`, unless its focus has lapsed.
    pub fn current(&self, now: u64) -> Option<&str> {
        self.item
            .as_deref()
            .filter(|_| self.focused.saturating_add(FOCUS_LASTS) >= now)
    }
}

/// A branch or a pull request as the hook saw it made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    /// What was made.
    pub kind: LinkKind,
    /// `<owner>/<repo>:<branch>` for a branch, the URL for a pull request.
    pub value: String,
    /// The node the repository it was made in hosts, through its content
    /// link, if any.
    #[serde(default)]
    pub host: Option<String>,
    /// The words that may name its item: the branch's name, or the branch a
    /// pull request comes from and the command line that opened it.
    #[serde(default)]
    pub text: String,
    /// Seconds since the Unix epoch when it was seen.
    #[serde(default)]
    pub seen: u64,
}

/// The two kinds of links the hook records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkKind {
    /// A branch, recorded in `branches`.
    Branch,
    /// A pull request, recorded in `pull_requests`.
    PullRequest,
}

/// Why a candidate goes, or does not go, into the focused item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tie {
    /// Its text names the item's id.
    Named,
    /// It was made in a repository hosting the item's node.
    Hosted,
    /// Its text names another item of the node, by this reference.
    Elsewhere(String),
    /// Nothing ties it to the item.
    Loose,
}

impl Tie {
    /// Whether the candidate is recorded.
    pub fn records(&self) -> bool {
        matches!(self, Tie::Named | Tie::Hosted)
    }
}

/// Every remembered agent, by key ([`key`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sessions(pub BTreeMap<String, Session>);

/// The state file: `$XDG_STATE_HOME/ariane/sessions.json`, falling back to
/// `~/.local/state/ariane/sessions.json`.
pub fn file() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("ariane/sessions.json")
}

/// The key of one agent: the session id, followed by `/<agent id>` for a
/// subagent.
pub fn key(session: &str, agent: Option<&str>) -> String {
    match agent.filter(|agent| !agent.is_empty()) {
        Some(agent) => format!("{session}/{agent}"),
        None => session.to_owned(),
    }
}

/// Seconds since the Unix epoch.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

impl Sessions {
    /// Reads the state file; empty when it is missing or unreadable, since
    /// losing it only loses notes.
    pub fn load(file: &std::path::Path) -> Sessions {
        std::fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Writes the state file, forgetting the agents older than [`KEEP`].
    ///
    /// # Errors
    ///
    /// Fails when the file or its directory cannot be written.
    pub fn save(&mut self, file: &std::path::Path) -> Result<()> {
        let limit = now().saturating_sub(KEEP);
        self.0.retain(|_, session| session.touched >= limit);
        if let Some(directory) = file.parent() {
            std::fs::create_dir_all(directory)
                .with_context(|| format!("creating {}", directory.display()))?;
        }
        std::fs::write(file, serde_json::to_string_pretty(self)?)
            .with_context(|| format!("writing {}", file.display()))
    }

    /// The agent `key`, created when unknown, marked as just changed.
    pub fn touch(&mut self, key: &str) -> &mut Session {
        let session = self.0.entry(key.to_owned()).or_default();
        session.touched = now();
        session
    }
}

/// Runs `ariane focus`: checks that the reference names one item and prints
/// it. With `--session`, as the hook calls it, also notes the focus and
/// records the agent's waiting links that the item ties.
///
/// # Errors
///
/// Fails when the reference names no single item, or the item or the state
/// file cannot be written.
pub fn run(tree: &Tree, args: &FocusArgs, here: Option<&NodePath>) -> Result<ExitCode> {
    let item = crate::show::find(tree, &args.reference, here)?;
    let reference = item.reference().unwrap_or_else(|| args.reference.clone());
    println!(
        "focus: {reference}  {}",
        item.document.text("title").unwrap_or_default()
    );
    if let Some(session) = &args.session {
        let outcome = attach(tree, session, &reference, &file())?;
        if !outcome.recorded.is_empty() {
            println!("recorded {}", describe(&outcome.recorded));
        }
        for (candidate, tie) in &outcome.left {
            println!("not recorded: {}", explain(candidate, tie, &reference));
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// What recording a set of candidates in an item did.
#[derive(Debug, Default)]
pub struct Attached {
    /// The links written into the item.
    pub recorded: Links,
    /// The links left out, with why.
    pub left: Vec<(Candidate, Tie)>,
}

/// Notes that the agent `key` works on `reference` in the state file
/// `state`, and records there the waiting links the item ties; the others,
/// and those that waited longer than [`FOCUS_LASTS`], are dropped.
///
/// # Errors
///
/// Fails when the item or the state file cannot be written.
pub fn attach(
    tree: &Tree,
    key: &str,
    reference: &str,
    state: &std::path::Path,
) -> Result<Attached> {
    let mut sessions = Sessions::load(state);
    let entry = sessions.touch(key);
    entry.item = Some(reference.to_owned());
    entry.focused = entry.touched;
    let limit = entry.touched.saturating_sub(FOCUS_LASTS);
    let waiting: Vec<Candidate> = std::mem::take(&mut entry.waiting)
        .into_iter()
        .filter(|candidate| candidate.seen >= limit)
        .collect();
    let outcome = if waiting.is_empty() {
        Attached::default()
    } else {
        let item = crate::show::find(tree, reference, None)?;
        record(tree, item, &waiting)?
    };
    sessions.save(state)?;
    Ok(outcome)
}

/// Records in `item` the `candidates` it ties, and says what it left out.
///
/// # Errors
///
/// Fails when the item cannot be written.
pub fn record(tree: &Tree, item: &Item, candidates: &[Candidate]) -> Result<Attached> {
    let mut tied = Links::default();
    let mut left = Vec::new();
    for candidate in candidates {
        let verdict = tie(tree, item, candidate);
        if verdict.records() {
            match candidate.kind {
                LinkKind::Branch => tied.branches.push(candidate.value.clone()),
                LinkKind::PullRequest => tied.pull_requests.push(candidate.value.clone()),
            }
        } else {
            left.push((candidate.clone(), verdict));
        }
    }
    let recorded = if tied.is_empty() {
        Links::default()
    } else {
        crate::work::record(&item.file, &tied)?
    };
    Ok(Attached { recorded, left })
}

/// Whether `candidate` belongs to `item`: its text naming the item's id
/// comes first, another item of the node it names next, then a repository
/// hosting the item's node, its parent's or one of its children's (never
/// the home node, which hosts nothing in particular).
pub fn tie(tree: &Tree, item: &Item, candidate: &Candidate) -> Tie {
    let words = words(&candidate.text);
    let Some(id) = item.id() else {
        return Tie::Loose;
    };
    if words.contains(&id.to_ascii_lowercase()) {
        return Tie::Named;
    }
    if let Some(other) = tree
        .items
        .iter()
        .filter(|other| other.node == item.node)
        .filter_map(|other| other.id().map(|id| (other, id)))
        .find(|(_, id)| words.contains(&id.to_ascii_lowercase()))
        .and_then(|(other, _)| other.reference())
    {
        return Tie::Elsewhere(other);
    }
    let hosted = candidate
        .host
        .as_deref()
        .map(NodePath::new)
        .is_some_and(|host| {
            !host.is_home() && (item.node.is_within(&host) || host.is_within(&item.node))
        });
    if hosted { Tie::Hosted } else { Tie::Loose }
}

/// The lowercase alphanumeric words of `text`.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

/// `branch a, pull request b` for messages.
pub fn describe(links: &Links) -> String {
    links
        .branches
        .iter()
        .map(|branch| format!("branch {branch}"))
        .chain(
            links
                .pull_requests
                .iter()
                .map(|url| format!("pull request {url}")),
        )
        .collect::<Vec<_>>()
        .join(", ")
}

/// `branch a` or `pull request b`.
pub fn name(candidate: &Candidate) -> String {
    match candidate.kind {
        LinkKind::Branch => format!("branch {}", candidate.value),
        LinkKind::PullRequest => format!("pull request {}", candidate.value),
    }
}

/// Why `candidate` was not recorded in `reference`, and what to do.
pub fn explain(candidate: &Candidate, tie: &Tie, reference: &str) -> String {
    let what = name(candidate);
    let key = match candidate.kind {
        LinkKind::Branch => "branches",
        LinkKind::PullRequest => "pull_requests",
    };
    match tie {
        Tie::Elsewhere(other) => format!(
            "{what} names {other}, not {reference}; add it to the `{key}` of {other} by hand if it is that item's work."
        ),
        _ => format!(
            "nothing ties {what} to {reference} (its name does not carry the item's id, and its repository does not host the item's node); add it to the item's `{key}` by hand if it is that item's work."
        ),
    }
}

/// Unit tests of the agent notes and of the tie rule.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::fixture::Repo;

    fn branch(value: &str, host: Option<&str>, text: &str) -> Candidate {
        Candidate {
            kind: LinkKind::Branch,
            value: value.to_owned(),
            host: host.map(str::to_owned),
            text: text.to_owned(),
            seen: now(),
        }
    }

    fn courier() -> Repo {
        let repo = Repo::new();
        repo.write(
            "hermes/courier/tasks/T004-a.md",
            "---\nariane: 3\nnode: hermes/courier\nid: T004\ntitle: A\nstatus: todo\n---\n",
        );
        repo.write(
            "hermes/courier/tasks/T005-b.md",
            "---\nariane: 3\nnode: hermes/courier\nid: T005\ntitle: B\nstatus: todo\n---\n",
        );
        repo.write(
            "delphi/tasks/T001-c.md",
            "---\nariane: 3\nnode: delphi\nid: T001\ntitle: C\nstatus: todo\n---\n",
        );
        repo
    }

    #[test]
    fn a_link_is_tied_by_the_id_it_names_or_the_repository_it_was_made_in() {
        let repo = courier();
        let tree = Tree::load(repo.root()).unwrap();
        let t005 = crate::show::find(&tree, "hermes/courier#T005", None).unwrap();
        let tie = |candidate: Candidate| tie(&tree, t005, &candidate);
        assert_eq!(
            tie(branch("acme/lib:fix/t005-keys", None, "fix/t005-keys")),
            Tie::Named
        );
        assert_eq!(
            tie(branch("acme/app:feat/x", Some("hermes/courier"), "feat/x")),
            Tie::Hosted
        );
        assert_eq!(
            tie(branch("acme/app:feat/x", Some("hermes"), "feat/x")),
            Tie::Hosted
        );
        assert_eq!(
            tie(branch(
                "acme/app:feat/T004-x",
                Some("hermes/courier"),
                "feat/T004-x"
            )),
            Tie::Elsewhere("hermes/courier#T004".to_owned())
        );
        assert_eq!(
            tie(branch("acme/web:feat/x", Some("delphi"), "feat/x")),
            Tie::Loose
        );
        assert_eq!(
            tie(branch("acme/web:feat/x", Some(""), "feat/x")),
            Tie::Loose
        );
        assert_eq!(tie(branch("acme/web:feat/x", None, "feat/x")), Tie::Loose);
        assert_eq!(
            tie(branch("acme/web:feat/t0051", None, "feat/t0051")),
            Tie::Loose
        );
    }

    #[test]
    fn focusing_records_the_waiting_links_the_item_ties_and_drops_the_others() {
        let repo = courier();
        let tree = Tree::load(repo.root()).unwrap();
        let state = repo.root().join("state/sessions.json");
        let mut sessions = Sessions::load(&state);
        let mut old = branch("acme/app:feat/old", Some("hermes/courier"), "feat/old");
        old.seen = 1;
        sessions.touch("s1").waiting = vec![
            branch("acme/app:feat/a", Some("hermes/courier"), "feat/a"),
            branch("acme/web:feat/b", Some("delphi"), "feat/b"),
            old,
        ];
        sessions.save(&state).unwrap();
        let outcome = attach(&tree, "s1", "hermes/courier#T005", &state).unwrap();
        assert_eq!(outcome.recorded.branches, ["acme/app:feat/a"]);
        assert_eq!(outcome.left.len(), 1);
        assert_eq!(outcome.left[0].0.value, "acme/web:feat/b");
        let saved = Sessions::load(&state);
        assert_eq!(saved.0["s1"].item.as_deref(), Some("hermes/courier#T005"));
        assert!(saved.0["s1"].waiting.is_empty());
        let text = std::fs::read_to_string(repo.root().join("tree/hermes/courier/tasks/T005-b.md"))
            .unwrap();
        assert!(text.contains("branches:\n- acme/app:feat/a\n"), "{text}");
    }

    #[test]
    fn a_focus_lapses_after_a_working_day() {
        let session = Session {
            item: Some("p#T1".to_owned()),
            focused: 1_000,
            ..Session::default()
        };
        assert_eq!(session.current(1_000 + FOCUS_LASTS), Some("p#T1"));
        assert_eq!(session.current(1_001 + FOCUS_LASTS), None);
    }

    #[test]
    fn each_subagent_has_its_own_key() {
        assert_eq!(key("s1", None), "s1");
        assert_eq!(key("s1", Some("")), "s1");
        assert_eq!(key("s1", Some("a7")), "s1/a7");
    }

    #[test]
    fn a_state_file_of_the_former_shape_loads_without_its_focus() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("sessions.json");
        std::fs::write(
            &state,
            r#"{"s1":{"item":"p#T1","pending":{"branches":["o/r:x"],"pull_requests":[]},"touched":5}}"#,
        )
        .unwrap();
        let sessions = Sessions::load(&state);
        assert_eq!(sessions.0["s1"].current(now()), None);
        assert!(sessions.0["s1"].waiting.is_empty());
    }

    #[test]
    fn old_sessions_are_forgotten_on_save() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("sessions.json");
        let mut sessions = Sessions::default();
        sessions.0.insert(
            "old".to_owned(),
            Session {
                touched: 1,
                ..Session::default()
            },
        );
        sessions.touch("new");
        sessions.save(&state).unwrap();
        assert_eq!(Sessions::load(&state).0.keys().collect::<Vec<_>>(), ["new"]);
    }
}
