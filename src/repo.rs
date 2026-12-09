//! Finds the Ariane content repository on disk.
//!
//! A content repository is a git repository with a `tree/` directory at its root.
//! It is found, in this order: from `--repo` or the `ARIANE_REPO` environment
//! variable; otherwise from the current directory, first following its content
//! link when there is one (a host repository materializes its node through a
//! symlink named by `dir_name`, `ariane-content` by default, PLAN §4), then
//! walking up the parent directories;
//! last from the `repo` key of `~/.config/ariane/config.toml`, so a command runs
//! from anywhere. Discovery also tells which node the current directory stands
//! in, which becomes the default scope of the commands (PLAN §10).
//!
//! Paths are kept as raw [`PathBuf`](std::path::PathBuf) values, never forced into UTF-8 (ADR-0005):
//! a badly named path must still be reportable.

use std::path::{Path, PathBuf};

use crate::tree::NodePath;
use anyhow::{Context, Result, bail};

/// Where the command runs: the content repository, and the node the current
/// directory stands in, if any.
#[derive(Debug, PartialEq, Eq)]
pub struct Location {
    /// Root of the content repository.
    pub root: PathBuf,
    /// The node of the current directory: the target of its content link, or
    /// the node directory it sits in inside the content repository. `None` when
    /// the command runs from anywhere else, in which case it covers the whole tree.
    pub here: Option<NodePath>,
}

/// Returns the content repository to work on and the node the current directory stands in.
///
/// The repository comes, in this order, from the explicit path (`--repo` or
/// `ARIANE_REPO`), from the current directory (following its content link
/// first, then walking up with `Path::ancestors`, which yields the path itself
/// and then each parent), and last from the `repo` key of `config.toml`, so the
/// command also works from a directory that has nothing to do with Ariane.
///
/// # Errors
///
/// Fails when the explicit or configured path is not a content repository, when
/// `config.toml` cannot be parsed, or when no source yields a repository.
pub fn discover(explicit: Option<&Path>) -> Result<Location> {
    let cwd = std::env::current_dir().context("reading the current directory")?;
    discover_from(explicit, &cwd)
}

/// [`discover`] as if the command ran in `cwd`: a hook is told the directory
/// of the session it reports on, which is not its own.
///
/// # Errors
///
/// As [`discover`].
pub fn discover_from(explicit: Option<&Path>, cwd: &Path) -> Result<Location> {
    discover_with(explicit, cwd, &crate::config::dir_name())
}

/// [`discover_from`] with the name of the content link given.
///
/// # Errors
///
/// As [`discover`].
fn discover_with(explicit: Option<&Path>, cwd: &Path, dir_name: &str) -> Result<Location> {
    let cwd = cwd.to_path_buf();
    if let Some(path) = explicit {
        let root = content_repository(path)?;
        let here = node_of(&root, &cwd);
        return Ok(Location { root, here });
    }
    let start = match cwd.join(dir_name).canonicalize() {
        Ok(materialized) => materialized,
        Err(_) => cwd.clone(),
    };
    if let Some(root) = start.ancestors().find(|dir| is_content_repository(dir)) {
        let here = node_of(root, &start);
        return Ok(Location {
            root: root.to_path_buf(),
            here,
        });
    }
    let config = crate::config::file();
    match crate::config::load(&config)?.config.repo_path() {
        Some(path) => Ok(Location {
            root: content_repository(&path)?,
            here: None,
        }),
        None => bail!(
            "no Ariane content repository found from {}; pass --repo, set ARIANE_REPO, \
             or set `repo` in {}",
            cwd.display(),
            config.display()
        ),
    }
}

/// Resolves `path` and checks that it is a content repository.
///
/// # Errors
///
/// Fails when the path cannot be resolved or is not a content repository.
fn content_repository(path: &Path) -> Result<PathBuf> {
    let root = path
        .canonicalize()
        .with_context(|| format!("reading {}", path.display()))?;
    if !is_content_repository(&root) {
        bail!("{} is not an Ariane content repository", root.display());
    }
    Ok(root)
}

/// Returns the node whose directory contains `dir`, when `dir` lies under `<root>/tree`.
///
/// The node is the path relative to `tree/`; `tree/` itself is the home node.
/// A path segment that is not valid UTF-8 cannot name a node, so it yields `None`.
fn node_of(root: &Path, dir: &Path) -> Option<NodePath> {
    let tree = root.join("tree");
    let relative = dir.strip_prefix(&tree).ok()?;
    let segments = relative
        .components()
        .map(|component| component.as_os_str().to_str())
        .collect::<Option<Vec<_>>>()?;
    Some(NodePath::new(segments.join("/")))
}

/// Whether `dir` or one of its parents materializes a node through a content
/// link (named by `dir_name`), or lies inside a content repository: where
/// Ariane's rules apply.
pub fn in_a_node(dir: &Path) -> bool {
    let dir_name = crate::config::dir_name();
    dir.ancestors()
        .any(|ancestor| ancestor.join(&dir_name).exists() || is_content_repository(ancestor))
}

/// Tells whether `dir` holds both a `tree/` directory and a `.git` entry.
pub fn is_content_repository(dir: &Path) -> bool {
    dir.join("tree").is_dir() && dir.join(".git").exists()
}

/// Unit tests of repository discovery.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_a_directory_with_tree_and_git() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("tree")).unwrap();
        assert!(!is_content_repository(dir.path()));
        std::fs::create_dir(dir.path().join(".git")).unwrap();
        assert!(is_content_repository(dir.path()));
    }

    #[test]
    fn rejects_an_explicit_path_that_is_not_a_content_repository() {
        let dir = tempfile::tempdir().unwrap();
        assert!(discover(Some(dir.path())).is_err());
    }

    #[test]
    fn a_host_repository_is_followed_through_its_configured_link() {
        let content = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(content.path().join("tree/hermes/courier")).unwrap();
        std::fs::create_dir(content.path().join(".git")).unwrap();
        let host = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(
            content.path().join("tree/hermes/courier"),
            host.path().join("_content"),
        )
        .unwrap();
        let location = discover_with(None, host.path(), "_content").unwrap();
        assert_eq!(location.root, content.path().canonicalize().unwrap());
        assert_eq!(location.here, Some(NodePath::new("hermes/courier")));
    }

    #[test]
    fn the_node_of_a_directory_is_its_path_under_tree() {
        let root = Path::new("/repo");
        assert_eq!(
            node_of(root, Path::new("/repo/tree/hermes/courier")),
            Some(NodePath::new("hermes/courier"))
        );
        assert_eq!(
            node_of(root, Path::new("/repo/tree")),
            Some(NodePath::new(""))
        );
        assert_eq!(node_of(root, Path::new("/elsewhere")), None);
    }
}
