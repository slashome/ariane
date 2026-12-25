//! The lock of a claim: one item file committed alone and pushed to the
//! content repository's default branch, where git's refusal of a push that is
//! not a fast-forward tells that someone pushed first (ADR-0042 §6).
//!
//! These are the only git writes of the CLI. They never stage anything but
//! the item's file, never rebase, never force a push, and leave the clone as
//! they found it when they fail: a commit that could not be pushed is undone
//! and the file given back its committed text. Every step runs through
//! [`Clone`], which holds the clone's lock ([`crate::clone_lock`]) from the
//! moment it opens until it is dropped: `ariane serve` and any other claim on
//! the same clone wait until the claim's push is settled.

use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use anyhow::{Context, Result, bail};

use super::Refusal;
use crate::clone_lock::{self, Busy, Held};

/// The only remote a claim reads and pushes to.
const REMOTE: &str = "origin";

/// A content repository checked out on its default branch, tracking it.
#[derive(Debug)]
pub struct Clone<'h> {
    /// The repository's root.
    root: PathBuf,
    /// The default branch, checked out.
    branch: String,
    /// The clone's lock, held as long as the clone is open; `None` when the
    /// caller already holds it ([`Clone::open_held`]).
    _held: Option<Held>,
    /// The lock the caller holds, borrowed for as long as the clone is open.
    _borrowed: PhantomData<&'h Held>,
}

/// What a push came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Pushed {
    /// The remote took the commit: the claim holds.
    Done,
    /// The remote moved since the last fetch: the commit was undone.
    Rejected,
}

impl<'h> Clone<'h> {
    /// Checks that `root` stands on its default branch — the branch
    /// `origin/HEAD` names, else `origin/main`, else `origin/master` —,
    /// tracks it on `origin`, and holds no commit the remote lacks, after
    /// taking the clone's lock within [`clone_lock::CLI_WAIT`], or
    /// `ARIANE_LOCK_WAIT` seconds.
    ///
    /// # Errors
    ///
    /// Fails with a [`Refusal`] naming what is wrong — the lock held by
    /// another process past the wait included —, or when git cannot run.
    pub fn open(root: &Path) -> Result<Clone<'static>> {
        Clone::open_waiting(root, clone_lock::wait(clone_lock::CLI_WAIT))
    }

    /// [`Clone::open`] for a caller that already holds the clone's lock, such
    /// as a write of `ariane serve`: the lock is not taken a second time,
    /// which would wait on itself. `_held` is the proof that it is held, and
    /// the clone cannot outlive it.
    ///
    /// # Errors
    ///
    /// As [`Clone::open`], the wait for the lock aside.
    pub fn open_held(root: &Path, _held: &'h Held) -> Result<Clone<'h>> {
        Clone::checked(root, None)
    }

    /// [`Clone::open`], waiting at most `wait` for the clone's lock.
    fn open_waiting(root: &Path, wait: std::time::Duration) -> Result<Clone<'static>> {
        let held =
            clone_lock::hold(root, wait).map_err(|error| match error.downcast::<Busy>() {
                Ok(busy) => anyhow::Error::new(Refusal::new(busy.to_string())),
                Err(error) => error,
            })?;
        Clone::checked(root, Some(held))
    }

    /// The clone at `root`, once its branch is checked, keeping `held`.
    fn checked(root: &Path, held: Option<Held>) -> Result<Clone<'h>> {
        let Some(branch) = optional(root, &["symbolic-ref", "--quiet", "--short", "HEAD"])? else {
            bail!(Refusal::new(
                "the content repository is not on a branch: check out its default branch to claim"
            ));
        };
        let Some(default) = default_branch(root)? else {
            bail!(Refusal::new(
                "the content repository has no default branch on `origin` (origin/HEAD, origin/main or origin/master): a claim must be pushed where everyone reads"
            ));
        };
        if branch != default {
            bail!(Refusal::new(format!(
                "the content repository is on `{branch}`, not on its default branch `{default}`: a claim pushed elsewhere locks nothing"
            )));
        }
        let expected = format!("{REMOTE}/{default}");
        let upstream = optional(
            root,
            &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
        )?;
        if upstream.as_deref() != Some(expected.as_str()) {
            bail!(Refusal::new(format!(
                "`{branch}` does not track `{expected}`: a claim kept local locks nothing (`git branch -u {expected}`)"
            )));
        }
        let clone = Clone {
            root: root.to_path_buf(),
            branch,
            _held: held,
            _borrowed: PhantomData,
        };
        clone.refuse_unpushed()?;
        Ok(clone)
    }

    /// Refuses when the branch holds commits its upstream lacks: the push
    /// would publish them under the claim's message.
    fn refuse_unpushed(&self) -> Result<()> {
        let ahead = run(&self.root, &["rev-list", "--count", "@{u}..HEAD"])?;
        let ahead: u32 = ahead.trim().parse().unwrap_or(0);
        if ahead > 0 {
            bail!(Refusal::new(format!(
                "`{}` has {ahead} commit{} not pushed yet: push or drop {} before claiming, so that the claim publishes nothing else",
                self.branch,
                if ahead == 1 { "" } else { "s" },
                if ahead == 1 { "it" } else { "them" },
            )));
        }
        Ok(())
    }

    /// Refuses when `relative`, a path from the repository's root, has
    /// uncommitted changes, staged or not, or is not committed at all.
    ///
    /// # Errors
    ///
    /// Fails with a [`Refusal`], or when git cannot run.
    pub fn refuse_dirty(&self, relative: &Path) -> Result<()> {
        let status = run_paths(
            &self.root,
            &["status", "--porcelain=v1", "--untracked-files=all", "--"],
            &[relative],
        )?;
        if !status.trim().is_empty() {
            bail!(Refusal::new(format!(
                "{} has uncommitted changes: commit or discard them first, or the claim would publish them",
                relative.display()
            )));
        }
        Ok(())
    }

    /// Fetches the remote and fast-forwards the branch to it, so that what
    /// is read next is what everyone sees.
    ///
    /// # Errors
    ///
    /// Fails when the remote cannot be reached, or with a [`Refusal`] when
    /// the fast-forward would touch an uncommitted file.
    pub fn sync(&self) -> Result<()> {
        run(&self.root, &["fetch", "-q", REMOTE, &self.branch])
            .context("fetching the content repository: a claim needs its remote")?;
        self.refuse_unpushed()?;
        if let Err(error) = run(&self.root, &["merge", "--ff-only", "-q", "@{u}"]) {
            bail!(Refusal::new(format!(
                "cannot fast-forward `{}` to its upstream: {error:#}",
                self.branch
            )));
        }
        Ok(())
    }

    /// Writes `text` into `relative`, commits that file alone with
    /// `message`, and pushes. A push refused because the remote moved, and
    /// any failure after the file is written, undo the commit and give the
    /// file back its committed text, every other file left as it was.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be written, the commit cannot be made, or
    /// the push fails for another reason than the remote having moved.
    pub fn publish(&self, relative: &Path, text: &str, message: &str) -> Result<Pushed> {
        let before = run(&self.root, &["rev-parse", "HEAD"])?.trim().to_owned();
        let file = self.root.join(relative);
        if let Err(error) = std::fs::write(&file, text) {
            self.restore(&before, relative)?;
            return Err(error).with_context(|| format!("writing {}", relative.display()));
        }
        if let Err(error) = run_paths(
            &self.root,
            &["commit", "-q", "--only", "-m", message, "--"],
            &[relative],
        ) {
            self.restore(&before, relative)?;
            return Err(error.context("committing the claim"));
        }
        let pushed = self.push();
        match pushed {
            Ok(Pushed::Done) => Ok(Pushed::Done),
            Ok(Pushed::Rejected) => {
                self.undo(&before, relative)?;
                Ok(Pushed::Rejected)
            }
            Err(error) => {
                self.undo(&before, relative)?;
                Err(error.context("pushing the claim; it was undone"))
            }
        }
    }

    /// Pushes the branch to its upstream, telling a refusal because the
    /// remote moved from any other failure.
    fn push(&self) -> Result<Pushed> {
        let refspec = format!("HEAD:refs/heads/{}", self.branch);
        let output = git(&self.root)
            .args(["push", "--porcelain", REMOTE, &refspec])
            .output()
            .context("running git push")?;
        if output.status.success() {
            return Ok(Pushed::Done);
        }
        if moved(&output) {
            return Ok(Pushed::Rejected);
        }
        bail!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout).trim(),
            String::from_utf8_lossy(&output.stderr).trim()
        )
    }

    /// Undoes the commit made after `before`, and gives `relative` back its
    /// text there, in the index and on disk.
    fn undo(&self, before: &str, relative: &Path) -> Result<()> {
        run(&self.root, &["reset", "-q", "--soft", before])?;
        self.restore(before, relative)
    }

    /// Gives `relative` back its text at `before`, in the index and on disk.
    fn restore(&self, before: &str, relative: &Path) -> Result<()> {
        run_paths(&self.root, &["checkout", "-q", before, "--"], &[relative])
            .map(|_| ())
            .with_context(|| format!("restoring {}", relative.display()))
    }
}

/// Tells whether a failed `git push --porcelain` was refused because the
/// remote moved: a `[rejected]` line (`fetch first`, `non-fast-forward`), or
/// a remote that saw its branch move while it updated it (`cannot lock
/// ref`, `incorrect old value`). Any other `[remote rejected]`, a hook or a
/// protected branch, is not.
fn moved(output: &Output) -> bool {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let raced = |text: &str| {
        text.contains("fetch first")
            || text.contains("non-fast-forward")
            || text.contains("incorrect old value")
            || text.contains("cannot lock ref")
    };
    stdout.lines().any(|line| {
        line.starts_with('!')
            && ((line.contains("[rejected]") && !line.contains("[remote rejected]")) || raced(line))
    }) || raced(&stderr)
}

/// The default branch of `origin`: the one `origin/HEAD` names, else `main`,
/// else `master`, when the remote-tracking branch exists.
fn default_branch(root: &Path) -> Result<Option<String>> {
    if let Some(head) = optional(
        root,
        &[
            "symbolic-ref",
            "--quiet",
            "--short",
            "refs/remotes/origin/HEAD",
        ],
    )? && let Some(branch) = head.strip_prefix("origin/")
    {
        return Ok(Some(branch.to_owned()));
    }
    for candidate in ["main", "master"] {
        let reference = format!("refs/remotes/{REMOTE}/{candidate}");
        if optional(root, &["rev-parse", "--verify", "--quiet", &reference])?.is_some() {
            return Ok(Some(candidate.to_owned()));
        }
    }
    Ok(None)
}

/// A `git -C root` command. Reads take no optional lock, as `ariane serve`'s
/// own git commands do.
fn git(root: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .arg("-C")
        .arg(root)
        .arg("--literal-pathspecs");
    command
}

/// Runs `git -C root <args>` and returns its standard output.
///
/// # Errors
///
/// Fails when git cannot be started, or exits with an error, carrying its
/// stderr.
fn run(root: &Path, args: &[&str]) -> Result<String> {
    run_paths(root, args, &[])
}

/// Runs `git -C root <args> <paths>` and returns its standard output.
///
/// # Errors
///
/// See [`run`].
fn run_paths(root: &Path, args: &[&str], paths: &[&Path]) -> Result<String> {
    let output = git(root)
        .args(args)
        .args(paths)
        .output()
        .with_context(|| format!("running git {}", args[0]))?;
    if !output.status.success() {
        bail!("{}", String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The trimmed output of `git -C root <args>`, or `None` when git exits with
/// an error or prints nothing.
fn optional(root: &Path, args: &[&str]) -> Result<Option<String>> {
    let output = git(root)
        .args(args)
        .output()
        .with_context(|| format!("running git {}", args[0]))?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    Ok((output.status.success() && !text.is_empty()).then_some(text))
}

/// Unit tests of the lock on real repositories: a bare remote and clones.
#[cfg(test)]
mod tests {
    use super::*;

    fn git_in(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    fn output(dir: &Path, args: &[&str]) -> String {
        run(dir, args).unwrap().trim().to_owned()
    }

    struct Remote {
        remote: tempfile::TempDir,
        clones: Vec<tempfile::TempDir>,
    }

    fn remote(clones: usize) -> Remote {
        let remote = tempfile::tempdir().unwrap();
        git_in(remote.path(), &["init", "-q", "--bare", "-b", "main"]);
        let seed = tempfile::tempdir().unwrap();
        git_in(seed.path(), &["init", "-q", "-b", "main"]);
        identify(seed.path(), "seed");
        std::fs::create_dir_all(seed.path().join("tree")).unwrap();
        std::fs::write(seed.path().join("tree/a.md"), "a\n").unwrap();
        std::fs::write(seed.path().join("tree/b.md"), "b\n").unwrap();
        git_in(seed.path(), &["add", "-A"]);
        git_in(seed.path(), &["commit", "-q", "-m", "seed"]);
        git_in(
            seed.path(),
            &["push", "-q", remote.path().to_str().unwrap(), "main"],
        );
        let clones = (0..clones)
            .map(|index| {
                let clone = tempfile::tempdir().unwrap();
                git_in(
                    clone.path(),
                    &["clone", "-q", remote.path().to_str().unwrap(), "."],
                );
                identify(clone.path(), &format!("clone{index}"));
                clone
            })
            .collect();
        Remote { remote, clones }
    }

    fn identify(dir: &Path, name: &str) {
        git_in(dir, &["config", "user.name", name]);
        git_in(
            dir,
            &["config", "user.email", &format!("{name}@example.com")],
        );
        git_in(dir, &["config", "commit.gpgsign", "false"]);
    }

    #[test]
    fn a_clone_on_its_default_branch_tracking_it_opens() {
        let remote = remote(1);
        let clone = Clone::open(remote.clones[0].path()).unwrap();
        assert_eq!(clone.branch, "main");
    }

    #[test]
    fn another_branch_no_upstream_or_unpushed_commits_are_refused() {
        let remote = remote(1);
        let root = remote.clones[0].path();
        git_in(root, &["checkout", "-q", "-b", "feature"]);
        let refused = Clone::open(root).unwrap_err();
        assert!(refused.downcast_ref::<Refusal>().is_some(), "{refused:#}");
        assert!(format!("{refused:#}").contains("not on its default branch"));
        git_in(root, &["checkout", "-q", "main"]);
        git_in(root, &["branch", "-q", "--unset-upstream"]);
        assert!(format!("{:#}", Clone::open(root).unwrap_err()).contains("does not track"));
        git_in(root, &["branch", "-q", "-u", "origin/main"]);
        std::fs::write(root.join("tree/b.md"), "local\n").unwrap();
        git_in(root, &["commit", "-q", "-am", "local"]);
        assert!(format!("{:#}", Clone::open(root).unwrap_err()).contains("not pushed yet"));
    }

    #[test]
    fn an_open_clone_holds_the_lock_until_it_is_dropped() {
        let remote = remote(1);
        let root = remote.clones[0].path();
        let clone = Clone::open(root).unwrap();
        let busy = Clone::open_waiting(root, std::time::Duration::from_millis(100)).unwrap_err();
        assert!(busy.downcast_ref::<Refusal>().is_some(), "{busy:#}");
        assert!(format!("{busy:#}").contains("busy"), "{busy:#}");
        assert!(clone_lock::hold(root, std::time::Duration::ZERO).is_err());
        drop(clone);
        clone_lock::hold(root, std::time::Duration::ZERO).unwrap();
    }

    #[test]
    fn a_dirty_or_untracked_item_file_is_refused() {
        let remote = remote(1);
        let root = remote.clones[0].path();
        let clone = Clone::open(root).unwrap();
        clone.refuse_dirty(Path::new("tree/a.md")).unwrap();
        std::fs::write(root.join("tree/a.md"), "changed\n").unwrap();
        assert!(clone.refuse_dirty(Path::new("tree/a.md")).is_err());
        std::fs::write(root.join("tree/c.md"), "new\n").unwrap();
        assert!(clone.refuse_dirty(Path::new("tree/c.md")).is_err());
        clone.refuse_dirty(Path::new("tree/b.md")).unwrap();
    }

    #[test]
    fn a_publish_commits_the_file_alone_and_pushes_it() {
        let remote = remote(1);
        let root = remote.clones[0].path();
        std::fs::write(root.join("tree/b.md"), "owner's work\n").unwrap();
        git_in(root, &["add", "tree/b.md"]);
        let clone = Clone::open(root).unwrap();
        clone.sync().unwrap();
        let pushed = clone
            .publish(Path::new("tree/a.md"), "claimed\n", "Claim p#T1 for x")
            .unwrap();
        assert_eq!(pushed, Pushed::Done);
        assert_eq!(
            output(remote.remote.path(), &["log", "-1", "--format=%s", "main"]),
            "Claim p#T1 for x"
        );
        assert_eq!(
            output(
                remote.remote.path(),
                &["show", "--name-only", "--format=", "main"]
            ),
            "tree/a.md"
        );
        assert_eq!(
            output(root, &["diff", "--cached", "--name-only"]),
            "tree/b.md"
        );
    }

    #[test]
    fn a_push_after_someone_else_is_undone_and_leaves_the_clone_as_it_was() {
        let remote = remote(2);
        let (first, second) = (remote.clones[0].path(), remote.clones[1].path());
        std::fs::write(second.join("tree/b.md"), "owner's work\n").unwrap();
        let late = Clone::open(second).unwrap();
        late.sync().unwrap();
        let head = output(second, &["rev-parse", "HEAD"]);
        let early = Clone::open(first).unwrap();
        early.sync().unwrap();
        assert_eq!(
            early
                .publish(Path::new("tree/a.md"), "first\n", "Claim p#T1 for first")
                .unwrap(),
            Pushed::Done
        );
        assert_eq!(
            late.publish(Path::new("tree/a.md"), "second\n", "Claim p#T1 for second")
                .unwrap(),
            Pushed::Rejected
        );
        assert_eq!(output(second, &["rev-parse", "HEAD"]), head);
        assert_eq!(
            std::fs::read_to_string(second.join("tree/a.md")).unwrap(),
            "a\n"
        );
        assert_eq!(
            std::fs::read_to_string(second.join("tree/b.md")).unwrap(),
            "owner's work\n"
        );
        assert_eq!(output(second, &["status", "--porcelain"]), "M tree/b.md");
        late.sync().unwrap();
        assert_eq!(
            std::fs::read_to_string(second.join("tree/a.md")).unwrap(),
            "first\n"
        );
    }

    #[test]
    fn a_push_failing_for_another_reason_is_undone_and_reported() {
        let remote = remote(1);
        let root = remote.clones[0].path();
        let clone = Clone::open(root).unwrap();
        let head = output(root, &["rev-parse", "HEAD"]);
        git_in(
            root,
            &["remote", "set-url", "origin", "/nonexistent/remote"],
        );
        let error = clone
            .publish(Path::new("tree/a.md"), "claimed\n", "Claim p#T1 for x")
            .unwrap_err();
        assert!(format!("{error:#}").contains("undone"), "{error:#}");
        assert_eq!(output(root, &["rev-parse", "HEAD"]), head);
        assert_eq!(output(root, &["status", "--porcelain"]), "");
    }
}
