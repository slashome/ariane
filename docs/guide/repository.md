# Repository

The Repository page shows the content repository's git state, and lets you commit, push, pull or discard — nothing is committed unless you ask.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/repository-dark.webp">
  <img alt="The Repository page: branch, uncommitted files and commits to push, with commit, push, pull and discard" src="../images/repository-light.webp">
</picture>

## What it shows

- The current branch (or "detached").
- How many files are uncommitted, and how many commits are ahead of the upstream.
- The repository's root path on disk.
- The working tree: every uncommitted file with its git status code, or "Nothing to commit" when it matches the last commit.

## What you can do

- **View a diff.** Click a file's path to see its changes against `HEAD`, line by line.
- **Commit all.** Stages and commits every uncommitted change under `tree/`, `settings.toml` and `calendar.toml` at once, with a message pre-filled (such as "content: update 3 items from ariane serve") and editable before you confirm.
- **Push** the current branch to its upstream; disabled when there is nothing to push.
- **Pull**, which fast-forwards to the upstream and never creates a commit; it reports how many commits came in, or that the repository was already up to date.
- **Discard** one file, or every discardable change at once. Only files under `tree/` or `settings.toml` can be discarded this way; a confirmation explains that a modified file goes back to its last commit and a new one is deleted, and that this cannot be undone.

The same uncommitted-changes indicator, with the same commit, push and discard actions, is also reachable from the header on every page, not only from here.

## From the command line

Only pulling is a CLI command; commit, push and discard belong to the interface:

```sh
ariane pull                   # fast-forward the content repository to its upstream, never creating a commit
ariane pull --repo ~/ariane-content
```

To commit your own changes outside the interface, use `git` directly from the content repository.

One exception is coming: `ariane claim`, `ariane next --claim` and `ariane unclaim` commit and push the one item file they change, on the default branch, so that a claim holds across machines ([ADR-0042](../adr/0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md)). Their commits show up in the history, not as uncommitted files here; they refuse to run while that file has uncommitted changes or the branch has commits to push.

## See also

- [Health](health.md) — what `ariane fix` or `ariane migrate --apply` changes shows up here, uncommitted.
- [Proxy](proxy.md) and [People](people.md) — editing a route or a person writes `node.toml`, left here to commit.
- [Settings](settings.md) — saving the theme or the dashboard pins writes `settings.toml`, shown here like any other change.
