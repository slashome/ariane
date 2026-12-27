//! What git remembers of each item file: when it last changed, the statuses
//! it went through, and the status and holder of each of its versions.
//!
//! One `git log --raw` walks the history of `tree/` once. Newest commit first,
//! the first date met for a path is its latest change; a file never committed
//! has no date, and a moved file is dated from its move. Oldest commit first,
//! with renames followed, the `status` of every version of a file gives the
//! statuses it went through and the date of each change: the record S020
//! builds on, from which [`crate::closed::approximate`] approaches the closing
//! date of an item finished before `closed` existed (ADR-0027). The same walk
//! keeps each change of the status or of the holder, `claimed_by`, dated to the
//! minute with the committer's offset, from which `ariane fix` dates the line
//! it appends to a `history` that fell behind its header (ADR-0045). The
//! headers of those versions are read in one `git cat-file --batch`.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::item::Document;

/// Separates the date of a commit from the files it touched in the log output.
const DATE_MARK: char = '\u{0}';

/// The keys a header gave its status under, current first, then the French
/// key of the talos headers before the migration to version 1 (ADR-0009).
const STATUS_KEYS: [&str; 2] = ["status", "statut"];

/// One status a file took, from the commit that gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition {
    /// The commit date, `YYYY-MM-DD`.
    pub date: String,
    /// The `status` of the file's header from then on; `None` without one.
    pub status: Option<String>,
}

/// What git remembers of the item files, by path relative to the repository
/// root. Empty when the root is not a git repository or git cannot run: dates
/// are a nicety, never a failure.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    /// The date (`YYYY-MM-DD`) of the latest commit touching each file.
    pub updated: HashMap<PathBuf, String>,
    /// The statuses each file went through, oldest first, renames followed,
    /// one entry per change of status.
    pub statuses: HashMap<PathBuf, Vec<Transition>>,
    /// The versions of each file, oldest first, renames followed, one entry
    /// per change of its status or of its holder.
    pub versions: HashMap<PathBuf, Vec<Version>>,
}

/// One version of a file whose status or holder differs from the version
/// before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// The commit instant to the minute with the committer's UTC offset,
    /// `YYYY-MM-DDTHH:MM±HH:MM`.
    pub at: String,
    /// The `status` of the file's header; `None` without one.
    pub status: Option<String>,
    /// The `claimed_by` of the file's header; `None` without one.
    pub holder: Option<String>,
}

/// What a version of an item file says of its state: its status and its
/// holder.
type State = (Option<String>, Option<String>);

impl History {
    /// Reads the history of `tree/` under `root`.
    pub fn read(root: &Path) -> History {
        let output = Command::new("git")
            .arg("-C")
            .arg(root)
            .args([
                "-c",
                "core.quotePath=false",
                "log",
                "-M",
                "--raw",
                "--no-abbrev",
                "--format=%x00%cI",
                "--",
                "tree",
            ])
            .output();
        let commits = match output {
            Ok(output) if output.status.success() => {
                parse(&String::from_utf8_lossy(&output.stdout))
            }
            _ => return History::default(),
        };
        let blobs: HashSet<&str> = commits
            .iter()
            .flat_map(|commit| &commit.changes)
            .filter(|change| change.kind != 'D')
            .map(|change| change.blob.as_str())
            .collect();
        let states = states_of(root, &blobs);
        History::from_commits(&commits, &states)
    }

    /// The statuses the file at `path` went through, oldest first; empty when
    /// git knows nothing of it.
    pub fn transitions(&self, path: &Path) -> &[Transition] {
        self.statuses.get(path).map_or(&[], Vec::as_slice)
    }

    /// The instant of the commit where git first saw the file at `path` in a
    /// state `matches` accepts, within the run of such versions that reaches
    /// its last commit; `None` when its last version is not accepted or git
    /// knows nothing of it.
    pub fn first_seen(&self, path: &Path, matches: impl Fn(&Version) -> bool) -> Option<&str> {
        let versions = self.versions.get(path)?;
        let run = versions
            .iter()
            .rev()
            .take_while(|version| matches(version))
            .count();
        (run > 0).then(|| versions[versions.len() - run].at.as_str())
    }

    /// Builds the history from `commits`, newest first, and the state of
    /// each blob they name.
    fn from_commits(commits: &[Commit], states: &HashMap<String, State>) -> History {
        let mut history = History::default();
        for commit in commits {
            for change in surviving(commit) {
                history
                    .updated
                    .entry(change.path.clone())
                    .or_insert_with(|| commit.date.clone());
            }
        }
        for commit in commits.iter().rev() {
            for change in &commit.changes {
                let mut timeline = match (change.kind, &change.from) {
                    ('D', _) => {
                        history.versions.remove(&change.path);
                        continue;
                    }
                    ('R', Some(from)) => history.versions.remove(from).unwrap_or_default(),
                    ('C', Some(from)) => history.versions.get(from).cloned().unwrap_or_default(),
                    _ => history.versions.remove(&change.path).unwrap_or_default(),
                };
                let (status, holder) = states.get(&change.blob).cloned().unwrap_or_default();
                if timeline
                    .last()
                    .is_none_or(|last| last.status != status || last.holder != holder)
                {
                    timeline.push(Version {
                        at: commit.at.clone(),
                        status,
                        holder,
                    });
                }
                history.versions.insert(change.path.clone(), timeline);
            }
        }
        history.statuses = history
            .versions
            .iter()
            .map(|(path, versions)| (path.clone(), transitions(versions)))
            .collect();
        history
    }
}

/// When a commit was made: seconds since the epoch, and its date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moment {
    /// The commit time, in seconds since the Unix epoch.
    pub seconds: i64,
    /// The commit date, `YYYY-MM-DD`.
    pub date: String,
}

/// The last commit of the repository at `root`; `None` without one, outside
/// a git repository, or when git cannot run.
pub fn last_commit(root: &Path) -> Option<Moment> {
    last_matching(root, &[])
}

/// The last commit that added or removed a line starting with `<key>:` in
/// the file at `path`, relative to `root`, through its moves; `None` when no
/// commit did.
pub fn last_change_of_key(root: &Path, path: &Path, key: &str) -> Option<Moment> {
    let pattern = format!("-G^{key}:");
    let path = path.to_string_lossy();
    last_matching(root, &["--follow", &pattern, "--", &path])
}

/// The newest commit `git log` gives with `filters`.
fn last_matching(root: &Path, filters: &[&str]) -> Option<Moment> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["log", "-1", "--format=%ct %cs"])
        .args(filters)
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    let text = String::from_utf8_lossy(&output.stdout);
    let (seconds, date) = text.trim().split_once(' ')?;
    Some(Moment {
        seconds: seconds.parse().ok()?,
        date: date.to_owned(),
    })
}

/// The changes of status among `versions`, each dated by the day of the
/// version that made it.
fn transitions(versions: &[Version]) -> Vec<Transition> {
    let mut transitions: Vec<Transition> = Vec::new();
    for version in versions {
        if transitions
            .last()
            .is_none_or(|last| last.status != version.status)
        {
            transitions.push(Transition {
                date: day(&version.at).to_owned(),
                status: version.status.clone(),
            });
        }
    }
    transitions
}

/// The `YYYY-MM-DD` day of an instant `YYYY-MM-DDTHH:MM±HH:MM`.
fn day(at: &str) -> &str {
    at.get(..10).unwrap_or(at)
}

/// A strict ISO 8601 commit date, `YYYY-MM-DDTHH:MM:SS±HH:MM`, to the
/// minute, `YYYY-MM-DDTHH:MM±HH:MM`; `Z` as `+00:00`.
fn to_the_minute(iso: &str) -> String {
    let offset = match iso.get(19..) {
        Some("Z") => "+00:00",
        Some(offset) => offset,
        None => "",
    };
    format!("{}{offset}", iso.get(..16).unwrap_or(iso))
}

/// The changes of `commit` that leave a file behind.
fn surviving(commit: &Commit) -> impl Iterator<Item = &Change> {
    commit.changes.iter().filter(|change| change.kind != 'D')
}

/// One commit of the log: its date and the files it changed.
#[derive(Debug)]
struct Commit {
    /// The commit date, `YYYY-MM-DD`.
    date: String,
    /// The commit instant, `YYYY-MM-DDTHH:MM±HH:MM`.
    at: String,
    /// The files it changed, in log order.
    changes: Vec<Change>,
}

/// One file changed by a commit, as a `--raw` line gives it.
#[derive(Debug)]
struct Change {
    /// `A`, `M`, `D`, `R`, `C` or `T`, without the similarity score.
    kind: char,
    /// The former path of a renamed or copied file.
    from: Option<PathBuf>,
    /// The path after the commit.
    path: PathBuf,
    /// The object id of the file after the commit.
    blob: String,
}

/// Reads the output of `git log --raw --no-abbrev --format=%x00%cI`: a line
/// that starts with the mark opens a commit, each `:` line is one file it
/// changed.
fn parse(log: &str) -> Vec<Commit> {
    let mut commits: Vec<Commit> = Vec::new();
    for line in log.lines() {
        if let Some(iso) = line.strip_prefix(DATE_MARK) {
            commits.push(Commit {
                date: day(iso).to_owned(),
                at: to_the_minute(iso),
                changes: Vec::new(),
            });
        } else if let (Some(raw), Some(commit)) = (line.strip_prefix(':'), commits.last_mut())
            && let Some(change) = change(raw)
        {
            commit.changes.push(change);
        }
    }
    commits
}

/// Reads one `--raw` line without its leading `:`:
/// `<mode> <mode> <blob> <blob> <kind>\t<path>[\t<path>]`.
fn change(raw: &str) -> Option<Change> {
    let (meta, paths) = raw.split_once('\t')?;
    let fields: Vec<&str> = meta.split_whitespace().collect();
    let [_, _, _, blob, kind] = fields.as_slice() else {
        return None;
    };
    let kind = kind.chars().next()?;
    let (from, path) = match paths.split_once('\t') {
        Some((from, to)) => (Some(PathBuf::from(from)), PathBuf::from(to)),
        None => (None, PathBuf::from(paths)),
    };
    Some(Change {
        kind,
        from,
        path,
        blob: (*blob).to_owned(),
    })
}

/// The state of the header of each blob, read in one `git cat-file --batch`;
/// empty when git cannot run.
fn states_of(root: &Path, blobs: &HashSet<&str>) -> HashMap<String, State> {
    let Ok(mut child) = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return HashMap::new();
    };
    let request: String = blobs.iter().map(|blob| format!("{blob}\n")).collect();
    let Some(mut stdin) = child.stdin.take() else {
        return HashMap::new();
    };
    let writer = std::thread::spawn(move || stdin.write_all(request.as_bytes()));
    let states = child
        .stdout
        .take()
        .map(|stdout| read_batch(BufReader::new(stdout)))
        .unwrap_or_default();
    let _ = writer.join();
    let _ = child.wait();
    states
}

/// Reads the answers of `git cat-file --batch`: an `<id> <type> <size>` line,
/// then that many bytes and a newline; a missing object takes one line.
fn read_batch(mut reader: impl BufRead) -> HashMap<String, State> {
    let mut states = HashMap::new();
    let mut line = String::new();
    while reader.read_line(&mut line).is_ok_and(|read| read > 0) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if let [id, _, size] = fields.as_slice()
            && let Ok(size) = size.parse::<usize>()
        {
            let mut content = vec![0; size + 1];
            if reader.read_exact(&mut content).is_err() {
                break;
            }
            let text = String::from_utf8_lossy(&content[..size]);
            let document = Document::parse(&text);
            let holder = document.text("claimed_by").map(str::to_owned);
            states.insert((*id).to_owned(), (status_of(&document), holder));
        }
        line.clear();
    }
    states
}

/// The status a version of an item file gives: its `status`, else the legacy
/// French `statut` its header carried before the migration to version 1, so an
/// item finished before that migration keeps the date it was really finished.
fn status_of(document: &Document) -> Option<String> {
    STATUS_KEYS
        .iter()
        .find_map(|key| document.text(key))
        .map(str::to_owned)
}

/// Unit tests of the log parsing and of the walk over a real repository.
#[cfg(test)]
mod tests {
    use super::*;

    fn transition(date: &str, status: &str) -> Transition {
        Transition {
            date: date.to_owned(),
            status: Some(status.to_owned()),
        }
    }

    #[test]
    fn the_newest_commit_dates_a_file_and_a_rename_carries_its_statuses() {
        let log = "\u{0}2026-10-21T08:30:12+02:00\n\n:100644 100644 b1 b3 R090\ttree/p/tasks/T1-a.md\ttree/p/archives/tasks/T1-a.md\n\u{0}2026-10-05T23:59:59-03:30\n\n:100644 100644 b0 b1 M\ttree/p/tasks/T1-a.md\n:000000 100644 0000 b2 A\ttree/p/tasks/T2-b.md\n\u{0}2026-10-01T09:00:00Z\n\n:000000 100644 0000 b0 A\ttree/p/tasks/T1-a.md\n";
        let states = HashMap::from([
            ("b0".to_owned(), (Some("todo".to_owned()), None)),
            ("b1".to_owned(), (Some("done".to_owned()), None)),
            ("b2".to_owned(), (None, None)),
            ("b3".to_owned(), (Some("done".to_owned()), None)),
        ]);
        let history = History::from_commits(&parse(log), &states);
        let archived = Path::new("tree/p/archives/tasks/T1-a.md");
        assert_eq!(history.updated[archived], "2026-10-21");
        assert_eq!(
            history.updated[Path::new("tree/p/tasks/T2-b.md")],
            "2026-10-05"
        );
        assert_eq!(
            history.transitions(archived),
            [
                transition("2026-10-01", "todo"),
                transition("2026-10-05", "done")
            ]
        );
        assert!(
            history
                .transitions(Path::new("tree/p/tasks/T1-a.md"))
                .is_empty()
        );
    }

    #[test]
    fn a_directory_that_is_not_a_repository_has_no_history() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(History::read(dir.path()), History::default());
    }

    #[test]
    fn a_real_repository_gives_each_version_its_status_through_a_move() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let git = |args: &[&str]| {
            let status = Command::new("git")
                .arg("-C")
                .arg(root)
                .args(args)
                .env("GIT_AUTHOR_NAME", "test")
                .env("GIT_AUTHOR_EMAIL", "test@example.com")
                .env("GIT_COMMITTER_NAME", "test")
                .env("GIT_COMMITTER_EMAIL", "test@example.com")
                .stdout(Stdio::null())
                .status()
                .unwrap();
            assert!(status.success(), "git {args:?}");
        };
        let task = |status: &str| {
            format!(
                "---\nariane: 3\nnode: p\nid: T1\ntitle: A\nstatus: {status}\n---\n# A\n\nA body long enough for git to follow the file through its move.\n"
            )
        };
        git(&["init", "-q"]);
        std::fs::create_dir_all(root.join("tree/p/tasks")).unwrap();
        std::fs::create_dir_all(root.join("tree/p/archives/tasks")).unwrap();
        std::fs::write(root.join("tree/p/tasks/T1-a.md"), task("todo")).unwrap();
        git(&["add", "."]);
        git(&["commit", "-qm", "one"]);
        std::fs::write(root.join("tree/p/tasks/T1-a.md"), task("done")).unwrap();
        git(&["commit", "-qam", "two"]);
        git(&[
            "mv",
            "tree/p/tasks/T1-a.md",
            "tree/p/archives/tasks/T1-a.md",
        ]);
        git(&["commit", "-qm", "three"]);
        let history = History::read(root);
        let archived = Path::new("tree/p/archives/tasks/T1-a.md");
        let statuses: Vec<Option<&str>> = history
            .transitions(archived)
            .iter()
            .map(|transition| transition.status.as_deref())
            .collect();
        assert_eq!(statuses, [Some("todo"), Some("done")]);
        assert!(history.updated.contains_key(archived));
    }

    #[test]
    fn a_version_before_the_migration_gives_its_status_under_the_french_key() {
        let batch = "b0 blob 38\n---\nnode: p\nid: T1\nstatut: valide\n---\n\nb1 blob 38\n---\nnode: p\nid: T1\nstatus: valide\n---\n\nb2 blob 23\n---\nnode: p\nid: T1\n---\n\n";
        let states = read_batch(batch.as_bytes());
        assert_eq!(states["b0"].0.as_deref(), Some("valide"));
        assert_eq!(states["b1"].0.as_deref(), Some("valide"));
        assert_eq!(states["b2"].0, None);
    }

    fn version(at: &str, status: &str, holder: Option<&str>) -> Version {
        Version {
            at: at.to_owned(),
            status: Some(status.to_owned()),
            holder: holder.map(str::to_owned),
        }
    }

    #[test]
    fn a_change_of_holder_is_a_version_but_not_a_transition() {
        let log = "\u{0}2026-10-03T11:20:45+01:00\n\n:100644 100644 b1 b2 M\ttree/p/tasks/T1-a.md\n\u{0}2026-10-02T10:00:05+01:00\n\n:100644 100644 b0 b1 M\ttree/p/tasks/T1-a.md\n\u{0}2026-10-01T09:00:00Z\n\n:000000 100644 0000 b0 A\ttree/p/tasks/T1-a.md\n";
        let states = HashMap::from([
            ("b0".to_owned(), (Some("todo".to_owned()), None)),
            (
                "b1".to_owned(),
                (Some("doing".to_owned()), Some("hermes".to_owned())),
            ),
            (
                "b2".to_owned(),
                (Some("doing".to_owned()), Some("minos".to_owned())),
            ),
        ]);
        let history = History::from_commits(&parse(log), &states);
        let path = Path::new("tree/p/tasks/T1-a.md");
        assert_eq!(
            history.versions[path],
            [
                version("2026-10-01T09:00+00:00", "todo", None),
                version("2026-10-02T10:00+01:00", "doing", Some("hermes")),
                version("2026-10-03T11:20+01:00", "doing", Some("minos")),
            ]
        );
        assert_eq!(
            history.transitions(path),
            [
                transition("2026-10-01", "todo"),
                transition("2026-10-02", "doing")
            ]
        );
        let doing = |version: &Version| version.status.as_deref() == Some("doing");
        assert_eq!(
            history.first_seen(path, doing),
            Some("2026-10-02T10:00+01:00")
        );
        let minos = |version: &Version| version.holder.as_deref() == Some("minos");
        assert_eq!(
            history.first_seen(path, minos),
            Some("2026-10-03T11:20+01:00")
        );
        let todo = |version: &Version| version.status.as_deref() == Some("todo");
        assert_eq!(history.first_seen(path, todo), None);
        assert_eq!(
            history.first_seen(Path::new("tree/p/tasks/T9-z.md"), todo),
            None
        );
    }
}
