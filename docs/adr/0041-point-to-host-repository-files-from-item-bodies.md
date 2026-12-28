# ADR-0041 — Point to host repository files from item bodies

- **Status:** Accepted
- **Date:** 2026-12-23
- **Concerns:** SPEC §1.5, §1.6, §5; reflexion `slashome/ariane#R019`; tasks `slashome/ariane#T058` (the `repository` key, here `repositories`) of story `slashome/ariane#S017`; amends [ADR-0012](0012-serve-the-interface-from-the-binary.md); builds on [ADR-0013](0013-define-the-configuration-schema-in-code.md), [ADR-0004](0004-write-or-judge.md) and [ADR-0021](0021-share-content-through-team-repositories.md)

## Context

A study, a specification or a market review often starts as an item of the content tree and then moves into the host repository, where it is versioned with the code and read by the people who write the code. The item is left behind as a copy that drifts, or as a link nobody can follow from Ariane.

Two things existed and neither answered it. `refs` is a free list of strings: some are URLs pinned to a commit, which stay readable but go stale silently when the document moves; some are paths whose repository nobody records. Nothing reads `refs`, `ariane show` does not print it, and the interface only lists the URLs it finds in a body. And Ariane did not know where a node's code lives: the node's `description` says it in prose, and the only machine link is the content link a clone holds, which points from the clone to the node, never back.

Three constraints shape the answer:

- **Content is shared, paths are not.** A content repository is read on several machines and by several people (ADR-0021). A path such as `~/code/express` is true on one machine only.
- **`doctor` observes** (ADR-0004): it may read a clone, never write to it nor to the configuration, and every finding names its resolutions.
- **The server reads the content repository only** (ADR-0012). Showing a host document means reading outside it, on a server bound to loopback without authentication.

## Decision

> **An item's body points to a document of its node's host repository with an ordinary relative link. The node names its repositories in `node.toml`; each machine names its clones in `config.toml`. Ariane reads the clones through git, on their default branch, read-only.**

1. **The pointer is a link of the body, not a header key.** Either a Markdown link, `[Delivery routes](docs/delivery/routes.md)`, or a shortcut reference without definition, `[docs/delivery/]`, whose label is the path. Any item may hold pointers. The path is relative to the root of the host repository. A target is a pointer only when it is none of the links a body already holds (SPEC §5.3): no URL scheme, no `#`, `/`, `~`, `./` or `../` at its start, at least one `/`, no empty, `.` or `..` segment, a first segment that is not an item directory, and no existing path of the content repository behind it. Code blocks and code spans are never read.
2. **A node names its host repositories** in a top-level `repositories = ["<owner>/<repo>", …]` of its `node.toml`, inherited as a whole from the nearest ancestor that has one. This is the `repository` key that story `S017` planned for finding a node from a clone's remote, written as a list because a node may span several repositories; the sub-path of a node inside a monorepo stays with `S017`.
3. **A machine names its clones** in a `[clones]` table of `config.toml`, `"<owner>/<repo>" = "<path>"`. Every command but `doctor`, and the agent harness's hook, record the clone they run in when its main working tree holds a content link or its `origin` remote is a declared repository, unless a path that exists is already recorded. The table stays editable by hand. Nothing machine-specific enters the content.
4. **Resolution reads the default branch as last fetched**, through git only: `origin/HEAD`, else `origin/main`, `origin/master`, else `HEAD`. A pointer is found (in one repository), ambiguous (in several), missing (in none, every repository being cloned here), or unknown (some repository has no clone here). Ariane never fetches.
5. **`doctor` warns** on a missing pointer and on an ambiguous one, with their resolutions, and says nothing when it cannot know: a repository without a clone here, a node without repositories. A malformed or repeated `repositories` entry is an error. `ariane show` prints and `ariane show --json` gives every pointer with its resolution.
6. **The interface gets a Files page**: a read-only explorer of the node's repositories — the tree, a directory's entries and readme, a Markdown file rendered by the renderer of item bodies, other text in a monospace font, a message for binary files, files over 1 MiB, symbolic links and submodules. A pointer of a body opens the page on its path. No search, no syntax highlighting, no branch picker.
7. **The server reads only what it may**: a repository that a `node.toml` declares and `[clones]` locates, a path with no absolute start and no empty, `.` or `..` segment, and only objects of the default branch, through `git ls-tree` and `git cat-file`. A symbolic link is shown as one and never followed.

> **Amended 2026-12-23: the branch read is chosen per node** (`slashome/ariane#Q11`). Some repositories integrate on `develop` and reach their default branch only at release: a document merged there stayed "missing" for weeks. A node may now name, per repository, the branch to read, in a top-level `[read_branches]` table of its `node.toml`, keyed by `<owner>/<repo>`: `[read_branches]` then `"hermes/express" = "develop"`. Like `repositories`, the nearest declaration replaces the inherited one as a whole. Ariane reads `origin/<branch>` as last fetched and still never fetches; a repository the table does not name is read on its default branch as before. When the clone has no `origin/<branch>`, the default branch is read instead, and `ariane show`, the Files page and `GET /api/files/…` (`missing_branch`) say so; `doctor` warns (`missing_read_branch`). A key that is not `<owner>/<repo>` or a value that is not a branch name is an error, a repository that is not among the node's `repositories` a warning (`invalid_read_branch`). The file endpoints take the `node` whose branch they read.
>
> The shape is a separate table rather than a richer entry of `repositories` (`{ name = "…", branch = "…" }`): `repositories` stays a plain list of names, as `branches` and `pull_requests` are lists of strings, and the common case — no branch to choose — writes nothing more. A table keyed by repository is the form `node.toml` already uses for `[people]`, `[roles]` and `[rights]`. Its cost: a key that names no repository of the node is possible, which `doctor` reports.

> **Amended 2026-12-28: Ariane recommends where product documents live** ([ADR-0046](0046-name-a-nodes-vision-and-where-its-product-documents-live.md), [ADR-0021](0021-share-content-through-team-repositories.md) as amended). A node's product requirements and architecture documents live in its host repository, at `docs/prd.md` and `docs/architecture.md` unless a `[documents]` table of its `node.toml` names other paths (`prd`, `architecture`), accumulated key by key from its ancestors. They are never at the root of the repository, where a pointer cannot reach them. A node's `vision` key may point to its PRD with the same pointer syntax, resolved as above. Not implemented yet.

## Consequences

- An item can hand a document over to the host repository and keep a one-line pointer to it; the copy and its drift disappear, and `doctor` says when the document moves or is deleted.
- `repositories` is the first machine-readable link from a node to its code. `S017` builds the remote-based node discovery on it instead of a key of its own.
- Reading through git, not the file system, confines the server by construction: `git cat-file -t origin/main:docs/../../x` fails because a tree path has no `..` entry, and `git cat-file blob origin/main:escape` gives a link's target text, never the file it names. The cost is that an uncommitted or unmerged document is not found: the pointer of a study still on its branch is reported missing until the branch is merged and the clone fetched.
- The default branch is the one **last fetched**. A clone not fetched for a while hides a document merged since; one of the resolutions of the finding is to fetch.
- `doctor` now runs git in each clone for each pointer: a tree with many pointers costs one `git ls-tree` per pointer and repository. The interface's Health page calls it too.
- A pointer to a file at the root of a repository, `README.md`, is impossible: a target without `/` cannot be told from a link to a sibling item file of the content repository. A directory containing it can be pointed to, and its readme is shown.
- The same text means two things depending on the disk: a target that happens to exist in the content repository is an ordinary link. Content links written with `./` or `../`, as Ariane writes them, never collide.
- Every command except `doctor` may now write `config.toml`. It writes only the `[clones]` table, through `toml_edit`, keeping the rest of the file as it is.
- The server reads outside the content repository for the first time (see the amendment of ADR-0012). It stays read-only there.

## Alternatives considered

### A header key, `source: hermes/express:docs/delivery/`

It gives the tools one unambiguous place to look, and was the first recommendation. It fails the owner's use: a document is referred to in the middle of a sentence, several per item, as any Markdown link is; a header key holds one or a list detached from the text that explains it, and the body then repeats the path to say why it matters, which SPEC §1.3 forbids.

### URLs pinned to a commit, the current use of `refs`

They never break and need no clone. They also never follow the document: a study moved after the commit is still shown in its old place, without a warning, which is exactly the silent staleness this decision removes. Nothing can check them without the network.

### Paths prefixed with their repository, `hermes/express:docs/delivery/`

They make each pointer self-sufficient, even in a node spanning several repositories. They are not links a Markdown renderer or an editor follows, and they repeat in every item what the node already says once. Ambiguity is rare and reported; the item that needs to name its repository moves into that repository's node.

### Machine paths in `node.toml`

One table to edit instead of two. It writes a path of one machine into shared content, which breaks on every other machine and leaks the owner's directory layout (ADR-0021).

### Reading the working tree of the clone

It would show uncommitted drafts and need no fetch. It turns the server into a file reader confined only by path checks — `..`, symbolic links, hard links, races between check and open — on a port without authentication, and it makes `doctor`'s verdict depend on whatever branch is checked out at the moment.

### A full repository browser: search, highlighting, branches

The owner wants to read what a pointer names, not to work on the code from Ariane. Each of them is a feature of the code host already; they can come later without changing this decision.

## Revisit if

- Documents that items point to are routinely at the root of their repository, and the `/` rule gets in the way.
- Pointers must work on machines without clones — a shared server, a phone — and need the code host's API instead of git.
- A node's documents live on several branches at once, so that one branch per repository and node is not enough.
- `doctor` becomes slow on trees with many pointers, and the resolution needs a cache.
