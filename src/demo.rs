//! `ariane demo`: the fictional content repository of `examples/demo/`,
//! embedded in the binary and served from a temporary directory (ADR-0032).
//!
//! Each run writes the demo into a new directory, makes it a git repository
//! with one commit under a fixed identity, points the process at an empty
//! configuration of its own, and serves it beside the user's own server until
//! Ctrl-C, which removes the directory.

use std::path::Path;
use std::process::{Command, ExitCode};

use anyhow::{Context, Result, bail};
use rust_embed::RustEmbed;

use crate::cli::DemoArgs;

/// The files of `examples/demo`, compiled into the binary.
#[derive(RustEmbed)]
#[folder = "examples/demo"]
struct Demo;

/// The person the demo is the workshop of, who uses its interface.
const OWNER: &str = "daedalus";

/// The author and committer of the demo's single commit.
const IDENTITY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "Ariane demo"),
    ("GIT_AUTHOR_EMAIL", "demo@ariane.invalid"),
    ("GIT_COMMITTER_NAME", "Ariane demo"),
    ("GIT_COMMITTER_EMAIL", "demo@ariane.invalid"),
];

/// Writes the demo into a temporary directory and serves it until Ctrl-C.
///
/// # Errors
///
/// Fails when the directory cannot be written, git cannot commit the demo, or
/// the server cannot start, its port taken included.
pub fn run(args: &DemoArgs) -> Result<ExitCode> {
    let directory = tempfile::Builder::new()
        .prefix("ariane-demo-")
        .tempdir()
        .context("creating the demo's temporary directory")?;
    let config = directory.path().join("config.toml");
    std::fs::write(&config, format!("owner = \"{OWNER}\"\n"))
        .with_context(|| format!("writing {}", config.display()))?;
    crate::config::override_file(config)?;
    let root = directory.path().join("content");
    write(&root)?;
    let tree = crate::tree::Tree::load(&root)?;
    eprintln!(
        "ariane demo: the workshop of Daedalus, written to {}; it is removed when the demo stops",
        root.display()
    );
    let served = crate::serve::run_demo(root, tree, args.port, args.open);
    directory
        .close()
        .context("removing the demo's temporary directory")?;
    served?;
    Ok(ExitCode::SUCCESS)
}

/// Writes the embedded demo into `root`, which must not exist yet, and
/// commits it in a new git repository.
///
/// # Errors
///
/// Fails when a file cannot be written or a git command fails.
pub fn write(root: &Path) -> Result<()> {
    for name in Demo::iter() {
        let file = Demo::get(&name).with_context(|| format!("reading the embedded {name}"))?;
        let path = root.join(name.as_ref());
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        std::fs::write(&path, file.data.as_ref())
            .with_context(|| format!("writing {}", path.display()))?;
    }
    git(root, &["init", "--quiet", "--initial-branch=main"])?;
    git(root, &["add", "--all"])?;
    git(
        root,
        &[
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--quiet",
            "--no-verify",
            "--message",
            "The workshop of Daedalus",
        ],
    )
}

/// Runs git in `root` under the demo's identity.
///
/// # Errors
///
/// Fails when git cannot run or exits with an error, whose output is given.
fn git(root: &Path, arguments: &[&str]) -> Result<()> {
    let output = Command::new("git")
        .args(arguments)
        .current_dir(root)
        .envs(IDENTITY)
        .output()
        .with_context(|| format!("running git {}", arguments.join(" ")))?;
    if !output.status.success() {
        bail!(
            "git {} failed: {}",
            arguments.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_written_demo_is_a_committed_content_repository_with_its_whole_tree() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("content");

        write(&root).unwrap();

        assert!(crate::repo::is_content_repository(&root));
        let status = Command::new("git")
            .args(["status", "--porcelain"])
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(status.stdout.is_empty());
        let tree = crate::tree::Tree::load(&root).unwrap();
        assert!(tree.items.len() > 90);
    }
}
