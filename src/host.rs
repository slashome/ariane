//! The host repositories of a node, read on this machine (ADR-0041).
//!
//! A node names its host repositories in the `repositories` key of its
//! `node.toml`, as `<owner>/<repo>`; that list is shared with everyone who
//! reads the content. Where a repository is cloned is personal: the
//! `[clones]` table of `config.toml` maps `<owner>/<repo>` to a local path,
//! filled by [`learn`] when Ariane runs inside a clone it can tie to the tree.
//!
//! Everything here only reads, and only through git, from the default branch
//! of the clone as last fetched (`origin/HEAD`): the working tree is never
//! opened, so an uncommitted file, a path that climbs out with `..` or a
//! symbolic link pointing outside the clone cannot be read. A symbolic link is
//! shown as one, never followed.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde::Serialize;

use crate::tree::{NodePath, Tree};

/// The largest file shown, in bytes; a larger one is reported by its size.
pub const MAX_FILE_SIZE: u64 = 1024 * 1024;

/// The `[clones]` table of `config.toml`: the local path of each repository
/// cloned on this machine, by `<owner>/<repo>`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Clones(pub BTreeMap<String, PathBuf>);

impl Clones {
    /// The clones of this machine's configuration; none when it cannot be read.
    pub fn load() -> Clones {
        crate::config::load(&crate::config::file())
            .map(|loaded| loaded.config.clones())
            .unwrap_or_default()
    }

    /// The local path of `repository`, when it is configured.
    pub fn path(&self, repository: &str) -> Option<&Path> {
        self.0.get(repository).map(PathBuf::as_path)
    }
}

/// Whether `name` names a repository as `<owner>/<repo>`: two segments of
/// letters, digits, `.`, `_` and `-`, neither `.` nor `..`.
pub fn is_repository(name: &str) -> bool {
    let mut segments = name.split('/');
    let valid = |segment: Option<&str>| {
        segment.is_some_and(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment.chars().all(|character| {
                    character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-')
                })
        })
    };
    valid(segments.next()) && valid(segments.next()) && segments.next().is_none()
}

/// The repositories of `node`: its own `repositories`, or those of its
/// nearest ancestor that declares some, with the node they come from.
pub fn repositories_of<'a>(tree: &'a Tree, node: &NodePath) -> Option<(&'a [String], NodePath)> {
    node.ancestors_from_root()
        .into_iter()
        .rev()
        .find_map(|ancestor| {
            let declared = tree.configs.files.get(&ancestor)?.repositories.as_deref()?;
            Some((declared, ancestor))
        })
}

/// The branch to read in each repository of `node`, by `<owner>/<repo>`: its
/// own `[read_branches]`, or that of its nearest ancestor that declares one.
pub fn read_branches_of<'a>(
    tree: &'a Tree,
    node: &NodePath,
) -> Option<(&'a BTreeMap<String, String>, NodePath)> {
    node.ancestors_from_root()
        .into_iter()
        .rev()
        .find_map(|ancestor| {
            let declared = tree.configs.files.get(&ancestor)?.read_branches.as_ref()?;
            Some((declared, ancestor))
        })
}

/// The branch `node` reads in `repository`, when one is configured.
pub fn read_branch<'a>(tree: &'a Tree, node: &NodePath, repository: &str) -> Option<&'a str> {
    read_branches_of(tree, node)?
        .0
        .get(repository)
        .map(String::as_str)
}

/// Whether `name` can name a git branch: not empty, no whitespace, no `..`,
/// `@{`, `//`, nor any of `~^:?*[\`, not starting with `-` or `/`, not
/// ending with `/`, `.` or `.lock`.
pub fn is_branch_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(['-', '/'])
        && !name.ends_with(['/', '.'])
        && !name.ends_with(".lock")
        && !name.contains("..")
        && !name.contains("@{")
        && !name.contains("//")
        && !name.chars().any(|character| {
            character.is_whitespace()
                || character.is_control()
                || matches!(character, '~' | '^' | ':' | '?' | '*' | '[' | '\\')
        })
}

/// Every repository some `node.toml` of the tree declares.
pub fn declared(tree: &Tree) -> Vec<&str> {
    let mut all: Vec<&str> = tree
        .configs
        .files
        .values()
        .filter_map(|file| file.repositories.as_deref())
        .flatten()
        .map(String::as_str)
        .collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// Every repository the `node.toml` files under `tree_dir` declare, read
/// without loading the items: what the hook needs on every command.
pub fn declared_on_disk(tree_dir: &Path) -> Vec<String> {
    #[derive(serde::Deserialize)]
    struct Declared {
        repositories: Option<Vec<String>>,
    }
    let mut found = Vec::new();
    let mut pending = vec![tree_dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                pending.push(path);
            } else if entry.file_name() == crate::node::FILE
                && let Ok(text) = std::fs::read_to_string(&path)
                && let Ok(Declared {
                    repositories: Some(repositories),
                }) = toml::from_str(&text)
            {
                found.extend(repositories);
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

/// A clone of a repository on this machine, read at its default branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkout {
    /// `<owner>/<repo>`.
    pub repository: String,
    /// The root of the clone.
    pub root: PathBuf,
    /// The branch read, as last fetched: `origin/<branch>` when the node
    /// configures one that the clone has, else the default branch, such as
    /// `origin/main`.
    pub branch: String,
    /// The branch the node configures when the clone does not have it, and
    /// the default branch is read instead.
    pub missing_branch: Option<String>,
}

/// What a path of a repository is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    File,
    Directory,
    /// A symbolic link, shown with its target and never followed.
    Link,
    /// A git submodule, whose content lives in another repository.
    Submodule,
}

/// One entry of a directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// Its name in the directory.
    pub name: String,
    /// Its path from the root of the repository.
    pub path: String,
    pub kind: Kind,
    /// Its size in bytes, for a file or a link.
    pub size: Option<u64>,
}

/// What reading a file gives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Content {
    /// UTF-8 text without a NUL byte.
    Text { text: String, size: u64 },
    /// Anything else.
    Binary { size: u64 },
    /// Larger than [`MAX_FILE_SIZE`].
    TooLarge { size: u64 },
    /// A symbolic link and the path it names.
    Link { target: String },
    /// A git submodule, whose files live in another repository.
    Submodule,
}

/// Checks that `path` is a relative path inside a repository and returns it
/// without its trailing `/`; the empty path is the root.
///
/// # Errors
///
/// Fails on an absolute path, an empty, `.` or `..` segment, a backslash, a
/// NUL or a line break.
pub fn checked(path: &str) -> Result<String> {
    let trimmed = path.strip_suffix('/').unwrap_or(path);
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.starts_with('/') {
        bail!("`{path}` is absolute: give a path from the root of the repository");
    }
    if trimmed.contains(['\\', '\0', '\n', '\r']) {
        bail!("`{path}` holds a character a path of the repository cannot");
    }
    if trimmed
        .split('/')
        .any(|segment| segment.is_empty() || segment == "." || segment == "..")
    {
        bail!("`{path}` has an empty, `.` or `..` segment");
    }
    Ok(trimmed.to_owned())
}

impl Checkout {
    /// The clone of `repository` configured in `clones`, when its path is a
    /// git repository with a branch to read: `origin/<wanted>` when it is
    /// given and the clone has it, else the default branch.
    pub fn of(repository: &str, clones: &Clones, wanted: Option<&str>) -> Option<Checkout> {
        let root = clones.path(repository)?;
        let configured = wanted.and_then(|branch| {
            let remote = format!("origin/{branch}");
            has_commit(root, &format!("refs/remotes/{remote}")).then_some(remote)
        });
        let (branch, missing_branch) = match configured {
            Some(branch) => (branch, None),
            None => (default_branch(root)?, wanted.map(str::to_owned)),
        };
        Some(Checkout {
            repository: repository.to_owned(),
            root: root.to_path_buf(),
            branch,
            missing_branch,
        })
    }

    /// What `path` is on the default branch; `None` when it does not exist.
    ///
    /// # Errors
    ///
    /// Fails when the path is refused by [`checked`] or git cannot read the
    /// repository.
    pub fn kind_of(&self, path: &str) -> Result<Option<Kind>> {
        let path = checked(path)?;
        if path.is_empty() {
            return Ok(Some(Kind::Directory));
        }
        let (parent, name) = path.rsplit_once('/').unwrap_or(("", path.as_str()));
        Ok(self
            .list(parent)?
            .and_then(|entries| entries.into_iter().find(|entry| entry.name == name))
            .map(|entry| entry.kind))
    }

    /// The entries of the directory `path`, directories first, then by name;
    /// `None` when `path` is not a directory of the default branch.
    ///
    /// # Errors
    ///
    /// Fails when the path is refused by [`checked`] or git cannot read the
    /// repository.
    pub fn list(&self, path: &str) -> Result<Option<Vec<Entry>>> {
        let path = checked(path)?;
        if !self.object_is(&path, "tree")? {
            return Ok(None);
        }
        let listing = self.git(&["ls-tree", "-z", "-l", &self.spec(&path)])?;
        let mut entries: Vec<Entry> = listing
            .split(|byte| *byte == 0)
            .filter(|record| !record.is_empty())
            .filter_map(|record| entry(record, &path))
            .collect();
        entries.sort_by(|left, right| {
            (left.kind != Kind::Directory, &left.name)
                .cmp(&(right.kind != Kind::Directory, &right.name))
        });
        Ok(Some(entries))
    }

    /// The content of the file `path` on the default branch; `None` when it is
    /// not a file, a link or a submodule there.
    ///
    /// # Errors
    ///
    /// Fails when the path is refused by [`checked`] or git cannot read the
    /// repository.
    pub fn read(&self, path: &str) -> Result<Option<Content>> {
        let path = checked(path)?;
        if path.is_empty() {
            return Ok(None);
        }
        let (parent, name) = path.rsplit_once('/').unwrap_or(("", path.as_str()));
        let Some(found) = self
            .list(parent)?
            .and_then(|entries| entries.into_iter().find(|entry| entry.name == name))
        else {
            return Ok(None);
        };
        let size = found.size.unwrap_or(0);
        match found.kind {
            Kind::Directory => Ok(None),
            Kind::Submodule => Ok(Some(Content::Submodule)),
            Kind::Link => {
                let target = self.git(&["cat-file", "blob", &self.spec(&path)])?;
                Ok(Some(Content::Link {
                    target: String::from_utf8_lossy(&target).into_owned(),
                }))
            }
            Kind::File if size > MAX_FILE_SIZE => Ok(Some(Content::TooLarge { size })),
            Kind::File => {
                let bytes = self.git(&["cat-file", "blob", &self.spec(&path)])?;
                Ok(Some(match String::from_utf8(bytes) {
                    Ok(text) if !text.contains('\0') => Content::Text { text, size },
                    _ => Content::Binary { size },
                }))
            }
        }
    }

    /// `<branch>:<path>`, the object `path` names on the default branch.
    fn spec(&self, path: &str) -> String {
        format!("{}:{path}", self.branch)
    }

    /// Whether `path` names an object of type `kind` on the default branch.
    fn object_is(&self, path: &str, kind: &str) -> Result<bool> {
        let output = git_command(&self.root)
            .args(["cat-file", "-t", &self.spec(path)])
            .output()
            .with_context(|| format!("running git in {}", self.root.display()))?;
        Ok(output.status.success() && String::from_utf8_lossy(&output.stdout).trim() == kind)
    }

    /// Runs git in the clone and returns its standard output.
    fn git(&self, args: &[&str]) -> Result<Vec<u8>> {
        let output = git_command(&self.root)
            .args(args)
            .output()
            .with_context(|| format!("running git in {}", self.root.display()))?;
        if !output.status.success() {
            bail!(
                "git {} failed in {}: {}",
                args.join(" "),
                self.root.display(),
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        Ok(output.stdout)
    }
}

/// `git -C <root>`, with no pager, no replacement objects and no lazy fetch of
/// missing objects, so that reading never reaches the network.
fn git_command(root: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(root)
        .args(["--no-pager", "--no-replace-objects"])
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0");
    command
}

/// One record of `git ls-tree -l -z`: `<mode> <type> <object> <size>\t<name>`.
fn entry(record: &[u8], directory: &str) -> Option<Entry> {
    let text = String::from_utf8_lossy(record);
    let (meta, name) = text.split_once('\t')?;
    let mut fields = meta.split_whitespace();
    let mode = fields.next()?;
    let kind = match (mode, fields.next()?) {
        ("040000", _) => Kind::Directory,
        ("120000", _) => Kind::Link,
        ("160000", _) => Kind::Submodule,
        (_, "blob") => Kind::File,
        _ => return None,
    };
    let size = fields.nth(1).and_then(|size| size.parse().ok());
    let path = if directory.is_empty() {
        name.to_owned()
    } else {
        format!("{directory}/{name}")
    };
    Some(Entry {
        name: name.to_owned(),
        path,
        kind,
        size,
    })
}

/// Whether `reference` names a commit in the clone at `root`.
fn has_commit(root: &Path, reference: &str) -> bool {
    git_command(root)
        .args([
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{reference}^{{commit}}"),
        ])
        .output()
        .is_ok_and(|output| output.status.success())
}

/// The default branch of the clone at `root`, as last fetched: the target of
/// `origin/HEAD`, else `origin/main` or `origin/master`, else the local `HEAD`.
fn default_branch(root: &Path) -> Option<String> {
    let run = |args: &[&str]| {
        git_command(root)
            .args(args)
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
            .filter(|text| !text.is_empty())
    };
    if let Some(remote) = run(&[
        "symbolic-ref",
        "--quiet",
        "--short",
        "refs/remotes/origin/HEAD",
    ]) {
        return Some(remote);
    }
    ["origin/main", "origin/master", "HEAD"]
        .into_iter()
        .find(|candidate| {
            run(&[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("{candidate}^{{commit}}"),
            ])
            .is_some()
        })
        .map(str::to_owned)
}

/// Where a pointer leads among the repositories of its node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Resolution {
    /// In exactly one repository.
    Found {
        repository: String,
        /// The branch read.
        branch: String,
        kind: Kind,
        /// The branch the node configures, absent from the clone, when the
        /// default branch was read instead.
        #[serde(skip_serializing_if = "Option::is_none")]
        missing_branch: Option<String>,
    },
    /// In several repositories: the pointer must say which.
    Ambiguous { repositories: Vec<String> },
    /// In none, every repository of the node being cloned here; `branches`
    /// gives the branch read in each.
    Missing {
        repositories: Vec<String>,
        branches: Vec<String>,
    },
    /// In none of the clones found here, while some repository of the node has
    /// no clone on this machine: nothing can be said.
    Unknown { without_clone: Vec<String> },
    /// The node declares no repository.
    NoRepository,
}

/// Looks `path` up in each of `repositories`, through `clones`, on the branch
/// `read_branches` gives for it or else on its default branch.
pub fn resolve(
    repositories: &[String],
    read_branches: &BTreeMap<String, String>,
    clones: &Clones,
    path: &str,
) -> Resolution {
    if repositories.is_empty() {
        return Resolution::NoRepository;
    }
    let mut found = Vec::new();
    let mut missing = Vec::new();
    let mut without_clone = Vec::new();
    for repository in repositories {
        let wanted = read_branches.get(repository).map(String::as_str);
        let Some(checkout) = Checkout::of(repository, clones, wanted) else {
            without_clone.push(repository.clone());
            continue;
        };
        match checkout.kind_of(path) {
            Ok(Some(kind)) => found.push((checkout, kind)),
            Ok(None) => missing.push(checkout),
            Err(_) => without_clone.push(repository.clone()),
        }
    }
    match found.len() {
        0 if without_clone.is_empty() => Resolution::Missing {
            branches: missing
                .iter()
                .map(|checkout| checkout.branch.clone())
                .collect(),
            repositories: missing
                .into_iter()
                .map(|checkout| checkout.repository)
                .collect(),
        },
        0 => Resolution::Unknown { without_clone },
        1 => {
            let (checkout, kind) = found.remove(0);
            Resolution::Found {
                repository: checkout.repository,
                branch: checkout.branch,
                kind,
                missing_branch: checkout.missing_branch,
            }
        }
        _ => Resolution::Ambiguous {
            repositories: found
                .into_iter()
                .map(|(checkout, _)| checkout.repository)
                .collect(),
        },
    }
}

/// A pointer of an item with where it leads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Resolved {
    #[serde(flatten)]
    pub pointer: crate::pointer::Pointer,
    pub resolution: Resolution,
}

/// The pointers of `item`'s body, each resolved among its node's repositories.
pub fn pointers_of(tree: &Tree, item: &crate::tree::Item, clones: &Clones) -> Vec<Resolved> {
    let pointers = crate::pointer::of_item(&item.file, &item.document.body);
    if pointers.is_empty() {
        return Vec::new();
    }
    let repositories = repositories_of(tree, &item.node).map_or(&[][..], |(declared, _)| declared);
    let none = BTreeMap::new();
    let read_branches = read_branches_of(tree, &item.node).map_or(&none, |(declared, _)| declared);
    pointers
        .into_iter()
        .map(|pointer| Resolved {
            resolution: resolve(repositories, read_branches, clones, &pointer.path),
            pointer,
        })
        .collect()
}

/// Records in `[clones]` of the configuration file `config` the clone that
/// holds `dir`, when it can be tied to the tree: its main working tree has a
/// content link, or its `origin` remote is one of the `declared` repositories.
///
/// A clone already recorded at a path that still exists is left as it is, and
/// so is a directory under one of the `temporary` ones. Returns the repository
/// and the path recorded, if any.
///
/// # Errors
///
/// Fails when the configuration file cannot be read, parsed or written.
pub fn learn(
    dir: &Path,
    config: &Path,
    temporary: &[PathBuf],
    declared: impl FnOnce() -> Vec<String>,
) -> Result<Option<(String, PathBuf)>> {
    let Some(main) = main_working_tree(dir) else {
        return Ok(None);
    };
    if temporary.iter().any(|root| {
        let root = root.canonicalize().unwrap_or_else(|_| root.clone());
        main.starts_with(&root)
    }) {
        return Ok(None);
    }
    let Some(repository) =
        crate::work::repository(&main).filter(|name| !name.starts_with("local/"))
    else {
        return Ok(None);
    };
    let known = crate::config::load(config)?.config.clones();
    if known.path(&repository).is_some_and(Path::exists) {
        return Ok(None);
    }
    let linked = main.join(crate::config::dir_name()).exists();
    if !linked && !declared().contains(&repository) {
        return Ok(None);
    }
    crate::config::set_clone(config, &repository, &main)?;
    Ok(Some((repository, main)))
}

/// The main working tree of the git repository holding `dir`: the parent of
/// its common git directory, so that a linked worktree yields its clone.
fn main_working_tree(dir: &Path) -> Option<PathBuf> {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    let common = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
    if common.file_name()? != ".git" {
        return None;
    }
    let main = common.parent()?.to_path_buf();
    Some(main.canonicalize().unwrap_or(main))
}

/// Test helper: host repositories on disk.
#[cfg(test)]
pub mod fixture {
    use std::path::Path;
    use std::process::Command;

    /// Runs git in `dir` under a fixed identity, and checks it succeeded.
    pub fn git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Hermes")
            .env("GIT_AUTHOR_EMAIL", "hermes@olympus.example")
            .env("GIT_COMMITTER_NAME", "Hermes")
            .env("GIT_COMMITTER_EMAIL", "hermes@olympus.example")
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    /// Writes `text` at `relative` under `root`, creating its directories.
    pub fn write(root: &Path, relative: &str, text: &[u8]) {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// A clone holding `files` and a symbolic link `escape` to `/etc/hosts`,
    /// committed, its `origin/HEAD` pointing to `origin/main`.
    pub fn clone_of(files: &[(&str, &[u8])]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "--quiet", "--initial-branch=main"]);
        for (relative, text) in files {
            write(dir.path(), relative, text);
        }
        std::os::unix::fs::symlink("/etc/hosts", dir.path().join("escape")).unwrap();
        git(dir.path(), &["add", "--all"]);
        git(
            dir.path(),
            &[
                "-c",
                "commit.gpgsign=false",
                "commit",
                "--quiet",
                "-m",
                "start",
            ],
        );
        git(
            dir.path(),
            &["update-ref", "refs/remotes/origin/main", "HEAD"],
        );
        git(
            dir.path(),
            &[
                "symbolic-ref",
                "refs/remotes/origin/HEAD",
                "refs/remotes/origin/main",
            ],
        );
        dir
    }
}

/// Unit tests of reading host repositories.
#[cfg(test)]
mod tests {
    use super::fixture::{clone_of, git, write};
    use super::*;

    fn clones(pairs: &[(&str, &Path)]) -> Clones {
        Clones(
            pairs
                .iter()
                .map(|(name, path)| ((*name).to_owned(), path.to_path_buf()))
                .collect(),
        )
    }

    #[test]
    fn a_repository_is_owner_slash_name() {
        assert!(is_repository("hermes/express"));
        assert!(is_repository("daedalus/icarus-wings.v2"));
        for wrong in [
            "hermes", "hermes/", "/express", "a/b/c", "../x", "a/..", "a b/c",
        ] {
            assert!(!is_repository(wrong), "{wrong}");
        }
    }

    #[test]
    fn paths_that_could_leave_the_repository_are_refused() {
        assert_eq!(checked("docs/routes/").unwrap(), "docs/routes");
        assert_eq!(checked("").unwrap(), "");
        for refused in [
            "/etc/passwd",
            "../x",
            "docs/../../x",
            "docs/./x",
            "docs//x",
            "a\\b",
            "a\0b",
        ] {
            assert!(checked(refused).is_err(), "{refused}");
        }
    }

    #[test]
    fn the_default_branch_is_read_not_the_working_tree() {
        let dir = clone_of(&[
            ("docs/routes.md", b"# Routes\n"),
            ("README.md", b"Express\n"),
        ]);
        write(dir.path(), "docs/draft.md", b"uncommitted");
        let checkout = Checkout::of(
            "hermes/express",
            &clones(&[("hermes/express", dir.path())]),
            None,
        )
        .unwrap();
        assert_eq!(checkout.branch, "origin/main");
        assert_eq!(checkout.kind_of("docs").unwrap(), Some(Kind::Directory));
        assert_eq!(
            checkout.kind_of("docs/routes.md").unwrap(),
            Some(Kind::File)
        );
        assert_eq!(checkout.kind_of("docs/draft.md").unwrap(), None);
        let names: Vec<String> = checkout
            .list("")
            .unwrap()
            .unwrap()
            .into_iter()
            .map(|entry| entry.name)
            .collect();
        assert_eq!(names, ["docs", "README.md", "escape"]);
        assert_eq!(
            checkout.read("docs/routes.md").unwrap(),
            Some(Content::Text {
                text: "# Routes\n".to_owned(),
                size: 9
            })
        );
        assert_eq!(checkout.read("docs").unwrap(), None);
        assert_eq!(checkout.list("README.md").unwrap(), None);
    }

    #[test]
    fn a_symbolic_link_is_shown_never_followed() {
        let dir = clone_of(&[("README.md", b"x")]);
        let checkout = Checkout::of(
            "hermes/express",
            &clones(&[("hermes/express", dir.path())]),
            None,
        )
        .unwrap();
        assert_eq!(checkout.kind_of("escape").unwrap(), Some(Kind::Link));
        assert_eq!(
            checkout.read("escape").unwrap(),
            Some(Content::Link {
                target: "/etc/hosts".to_owned()
            })
        );
        assert_eq!(checkout.list("escape").unwrap(), None);
        assert!(checkout.read("escape/x").unwrap().is_none());
    }

    #[test]
    fn binary_and_large_files_are_not_returned_as_text() {
        let large = vec![b'a'; usize::try_from(MAX_FILE_SIZE).unwrap() + 1];
        let dir = clone_of(&[("logo.png", b"\x89PNG\0\x01"), ("big.txt", &large)]);
        let checkout = Checkout::of(
            "hermes/express",
            &clones(&[("hermes/express", dir.path())]),
            None,
        )
        .unwrap();
        assert_eq!(
            checkout.read("logo.png").unwrap(),
            Some(Content::Binary { size: 6 })
        );
        assert_eq!(
            checkout.read("big.txt").unwrap(),
            Some(Content::TooLarge {
                size: MAX_FILE_SIZE + 1
            })
        );
    }

    #[test]
    fn a_configured_branch_is_read_and_its_absence_falls_back_on_the_default_one() {
        let dir = clone_of(&[("README.md", b"x")]);
        git(dir.path(), &["checkout", "--quiet", "-b", "develop"]);
        write(dir.path(), "docs/market/README.md", b"# Market\n");
        git(dir.path(), &["add", "--all"]);
        git(
            dir.path(),
            &[
                "-c",
                "commit.gpgsign=false",
                "commit",
                "--quiet",
                "-m",
                "study",
            ],
        );
        git(
            dir.path(),
            &["update-ref", "refs/remotes/origin/develop", "HEAD"],
        );
        let known = clones(&[("hermes/express", dir.path())]);
        let express = ["hermes/express".to_owned()];
        let develop: BTreeMap<String, String> =
            [("hermes/express".to_owned(), "develop".to_owned())]
                .into_iter()
                .collect();
        assert_eq!(
            resolve(&express, &develop, &known, "docs/market"),
            Resolution::Found {
                repository: "hermes/express".to_owned(),
                branch: "origin/develop".to_owned(),
                kind: Kind::Directory,
                missing_branch: None,
            }
        );
        assert_eq!(
            resolve(&express, &BTreeMap::new(), &known, "docs/market"),
            Resolution::Missing {
                repositories: express.to_vec(),
                branches: vec!["origin/main".to_owned()],
            }
        );
        let release: BTreeMap<String, String> =
            [("hermes/express".to_owned(), "release".to_owned())]
                .into_iter()
                .collect();
        assert_eq!(
            resolve(&express, &release, &known, "README.md"),
            Resolution::Found {
                repository: "hermes/express".to_owned(),
                branch: "origin/main".to_owned(),
                kind: Kind::File,
                missing_branch: Some("release".to_owned()),
            }
        );
        let checkout = Checkout::of("hermes/express", &known, Some("release")).unwrap();
        assert_eq!(checkout.branch, "origin/main");
        assert_eq!(checkout.missing_branch.as_deref(), Some("release"));
    }

    #[test]
    fn branch_names_follow_git() {
        for valid in ["develop", "release/1.0", "feat/x-y_z"] {
            assert!(is_branch_name(valid), "{valid}");
        }
        for wrong in [
            "", "-x", "/x", "x/", "a..b", "a b", "x.lock", "a:b", "a~1", "a^", "a@{1}", "a//b",
            "x.",
        ] {
            assert!(!is_branch_name(wrong), "{wrong}");
        }
    }

    #[test]
    fn a_pointer_is_found_missing_ambiguous_or_unknown() {
        let express = clone_of(&[("docs/routes.md", b"x"), ("docs/shared.md", b"x")]);
        let site = clone_of(&[("docs/shared.md", b"x")]);
        let known = clones(&[
            ("hermes/express", express.path()),
            ("hermes/site", site.path()),
        ]);
        let both = ["hermes/express".to_owned(), "hermes/site".to_owned()];
        assert_eq!(
            resolve(&both, &BTreeMap::new(), &known, "docs/routes.md"),
            Resolution::Found {
                repository: "hermes/express".to_owned(),
                branch: "origin/main".to_owned(),
                kind: Kind::File,
                missing_branch: None,
            }
        );
        assert_eq!(
            resolve(&both, &BTreeMap::new(), &known, "docs/shared.md"),
            Resolution::Ambiguous {
                repositories: both.to_vec()
            }
        );
        assert_eq!(
            resolve(&both, &BTreeMap::new(), &known, "docs/gone.md"),
            Resolution::Missing {
                repositories: both.to_vec(),
                branches: vec!["origin/main".to_owned(), "origin/main".to_owned()],
            }
        );
        let partial = clones(&[("hermes/express", express.path())]);
        assert_eq!(
            resolve(&both, &BTreeMap::new(), &partial, "docs/gone.md"),
            Resolution::Unknown {
                without_clone: vec!["hermes/site".to_owned()]
            }
        );
        assert_eq!(
            resolve(&[], &BTreeMap::new(), &known, "docs/x"),
            Resolution::NoRepository
        );
    }

    #[test]
    fn a_clone_tied_to_the_tree_is_learned_once() {
        let dir = clone_of(&[("README.md", b"x")]);
        git(
            dir.path(),
            &[
                "remote",
                "add",
                "origin",
                "git@github.com:hermes/express.git",
            ],
        );
        let config = tempfile::tempdir().unwrap();
        let file = config.path().join("config.toml");
        std::fs::write(&file, "owner = \"hermes\"\n").unwrap();
        let declared = || vec!["hermes/express".to_owned()];
        let worktree = dir.path().join("docs");
        std::fs::create_dir_all(&worktree).unwrap();
        let learned = learn(&worktree, &file, &[], declared).unwrap();
        let main = dir.path().canonicalize().unwrap();
        assert_eq!(learned, Some(("hermes/express".to_owned(), main.clone())));
        let loaded = crate::config::load(&file).unwrap();
        assert_eq!(loaded.config.owner.as_deref(), Some("hermes"));
        assert_eq!(
            loaded.config.clones().path("hermes/express"),
            Some(main.as_path())
        );
        assert!(loaded.unknown.is_empty());
        assert_eq!(learn(dir.path(), &file, &[], declared).unwrap(), None);
        let other = config.path().join("other.toml");
        assert_eq!(
            learn(dir.path(), &other, &[dir.path().to_path_buf()], declared).unwrap(),
            None
        );
        assert!(!other.exists());
    }

    #[test]
    fn a_clone_nothing_ties_to_the_tree_is_not_learned() {
        let dir = clone_of(&[("README.md", b"x")]);
        git(
            dir.path(),
            &[
                "remote",
                "add",
                "origin",
                "https://github.com/minos/labyrinth",
            ],
        );
        let config = tempfile::tempdir().unwrap();
        let file = config.path().join("config.toml");
        assert_eq!(learn(dir.path(), &file, &[], Vec::new).unwrap(), None);
        assert!(!file.exists());
    }
}
