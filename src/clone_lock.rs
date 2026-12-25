//! The lock every git write to a content clone takes, so that one process at a
//! time writes there (ADR-0042 §6, amended; SPEC.md §1.3 *Claims and
//! concurrency*).
//!
//! The claim commands hold it from the moment they open the clone until their
//! push is settled; `ariane serve` holds it for each write of the interface —
//! a file written, a commit, a push, a pull, a discard — and for the pull it
//! makes as it starts; `ariane pull` holds it for its pull. A serve commit can
//! then never sweep a claim's file into the owner's commit, and a discard can
//! never revert a claim between its write and its commit.
//!
//! It is an operating-system file lock on `ariane/clone.lock` under the
//! repository's common git directory: the system releases it when the process
//! ends, however it ends, so a crash leaves no lock behind. Waiting for it is
//! bounded; past the bound the caller gets [`Busy`]. A directory that is not
//! a git repository has nothing to lock: [`hold`] then holds nothing.

use std::fmt;
use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

/// How long a command of the CLI waits for the lock by default: a claim of
/// another process holds it for a fetch and a push.
pub const CLI_WAIT: Duration = Duration::from_secs(30);

/// How long `ariane serve` waits for the lock by default before answering
/// that the repository is busy: the interface stays responsive.
pub const SERVE_WAIT: Duration = Duration::from_secs(10);

/// The environment variable that replaces either default, in whole seconds.
pub const WAIT_VARIABLE: &str = "ARIANE_LOCK_WAIT";

/// The lock file, under the repository's common git directory.
const FILE: &str = "ariane/clone.lock";

/// How often a busy lock is tried again.
const POLL: Duration = Duration::from_millis(50);

/// The lock, held until it is dropped.
#[derive(Debug)]
pub struct Held {
    /// The open lock file; `None` outside a git repository.
    _file: Option<File>,
}

/// Another process held the lock for longer than the caller would wait.
#[derive(Debug)]
pub struct Busy {
    /// The lock file.
    path: PathBuf,
    /// How long the caller waited.
    waited: Duration,
}

impl fmt::Display for Busy {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the content repository is busy: another ariane command (a claim, or a write of `ariane serve`) has held {} for more than {} s; try again",
            self.path.display(),
            self.waited.as_secs_f32()
        )
    }
}

impl std::error::Error for Busy {}

/// The time to wait for the lock: [`WAIT_VARIABLE`] when it holds a whole
/// number of seconds, else `default`.
pub fn wait(default: Duration) -> Duration {
    std::env::var(WAIT_VARIABLE)
        .ok()
        .and_then(|seconds| seconds.trim().parse::<u64>().ok())
        .map_or(default, Duration::from_secs)
}

/// Takes the lock of the clone at `root`, waiting at most `wait` for another
/// process to release it.
///
/// # Errors
///
/// Fails with [`Busy`] when the lock stays held past `wait`, or when the lock
/// file cannot be created or locked.
pub fn hold(root: &Path, wait: Duration) -> Result<Held> {
    let Some(path) = lock_file(root) else {
        return Ok(Held { _file: None });
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .with_context(|| format!("opening {}", path.display()))?;
    let deadline = Instant::now() + wait;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Held { _file: Some(file) }),
            Err(TryLockError::WouldBlock) => {
                let now = Instant::now();
                if now >= deadline {
                    return Err(Busy { path, waited: wait }.into());
                }
                std::thread::sleep(POLL.min(deadline - now));
            }
            Err(TryLockError::Error(error)) => {
                return Err(error).with_context(|| format!("locking {}", path.display()));
            }
        }
    }
}

/// The lock file of the repository holding `root`, under its common git
/// directory so that every worktree of one repository shares it; `None` when
/// `root` is not in a git repository.
fn lock_file(root: &Path) -> Option<PathBuf> {
    let output = Command::new("git")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let directory = String::from_utf8(output.stdout).ok()?;
    let directory = directory.trim();
    (!directory.is_empty()).then(|| Path::new(directory).join(FILE))
}

/// Unit tests of the lock, across real processes: the test binary runs again
/// as a holder of the lock.
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Stdio};

    /// Names the repository the holder process locks.
    const HOLDER: &str = "ARIANE_TEST_LOCK_HOLDER";

    /// What the holder process prints once it holds the lock.
    const HELD: &str = "clone lock held";

    fn repository() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let status = Command::new("git")
            .arg("-C")
            .arg(dir.path())
            .args(["init", "-q"])
            .status()
            .unwrap();
        assert!(status.success());
        dir
    }

    /// Starts this test binary again as [`holder`] on `root`, and returns once
    /// it holds the lock.
    fn holder_process(root: &Path) -> Child {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "clone_lock::tests::holder",
                "--exact",
                "--ignored",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(HOLDER, root)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        assert!(
            lines.any(|line| line.is_ok_and(|line| line.contains(HELD))),
            "the holder never took the lock"
        );
        child
    }

    #[test]
    #[ignore = "run by the other tests as a second process"]
    fn holder() {
        let Some(root) = std::env::var_os(HOLDER) else {
            return;
        };
        let _held = hold(Path::new(&root), Duration::from_secs(5)).unwrap();
        println!("{HELD}");
        std::thread::sleep(Duration::from_secs(60));
    }

    #[test]
    fn a_second_process_waits_then_is_told_busy() {
        let dir = repository();
        let mut holder = holder_process(dir.path());
        let started = Instant::now();
        let busy = hold(dir.path(), Duration::from_millis(300)).unwrap_err();
        assert!(started.elapsed() >= Duration::from_millis(300));
        assert!(busy.downcast_ref::<Busy>().is_some(), "{busy:#}");
        assert!(format!("{busy:#}").contains("busy"), "{busy:#}");
        holder.kill().unwrap();
        holder.wait().unwrap();
    }

    #[test]
    fn a_killed_holder_leaves_the_lock_free() {
        let dir = repository();
        let mut holder = holder_process(dir.path());
        holder.kill().unwrap();
        holder.wait().unwrap();
        let started = Instant::now();
        hold(dir.path(), Duration::from_secs(5)).unwrap();
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn the_lock_is_free_again_once_dropped() {
        let dir = repository();
        let held = hold(dir.path(), Duration::ZERO).unwrap();
        assert!(hold(dir.path(), Duration::ZERO).is_err());
        drop(held);
        hold(dir.path(), Duration::ZERO).unwrap();
        assert!(dir.path().join(".git").join(FILE).exists());
    }

    #[test]
    fn a_directory_outside_git_holds_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let _first = hold(dir.path(), Duration::ZERO).unwrap();
        let _second = hold(dir.path(), Duration::ZERO).unwrap();
    }
}
