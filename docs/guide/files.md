# Files

The Files page shows, read-only, the host repositories of the node in scope: the code and the documents an item points to, as their default branch was last fetched.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/files-dark.webp">
  <img alt="The Files page: the tree of a host repository beside a Markdown document rendered" src="../images/files-light.webp">
</picture>

## What it shows

- The repositories the node names in the `repositories` of its `node.toml`, or its nearest parent's; with several, a pill per repository picks one.
- The branch read, `origin/main` for instance: the default branch of the clone as last fetched, or the branch the node names for the repository under `[read_branches]` of its `node.toml` (`"hermes/express" = "develop"`). When the clone has not fetched that branch, a note says so and the default branch is shown. Ariane never fetches, and never reads the working tree, so an uncommitted file, or one only on another branch, is not there.
- The tree of the repository on the left; directories unfold as you open them.
- On the right, what you chose: a directory's entries with their size, and its readme rendered below them; a Markdown file rendered like an item's body, its relative links leading to the files they name; any other text file as is, in a monospace font.
- A message instead of the content for a binary file, a file over 1 MB, a symbolic link (with its target, never followed) or a submodule.

## Pointers

An item's body points to a document of the host repository with a plain link to its path from the root of the repository:

```md
The study now lives in the repository: [docs/market/].
The details are in [the routes](docs/delivery/routes.md).
```

Both open this page on their path. A pointer that leads nowhere is marked with a warning sign, its tooltip saying why; `ariane doctor` reports it on the [Health](health.md) page. Links that start with `./` or `../` stay links between items.

## Before it shows anything

- **No repository**: the node and its parents name none. Add them to the node's `node.toml`: `repositories = ["hermes/express"]`.
- **No clone on this machine**: Ariane records the path of a clone under `[clones]` of `config.toml` as soon as it runs inside it — a command, or an agent's hook. You can also add it by hand: `"hermes/express" = "~/code/express"`.

## From the command line

```sh
ariane show hermes/express#D001       # prints each pointer with the repository it leads to
ariane show hermes/express#D001 --json # the same in `pointers`, with their resolution
ariane doctor                          # warns on a pointer found nowhere, or in several repositories
```

## See also

- [Ressources](ressources.md) — a ressource that moved into the host repository keeps a pointer to it.
- [Health](health.md) — broken and ambiguous pointers.
- [Repository](repository.md) — the content repository's own git state, which this page does not touch.
