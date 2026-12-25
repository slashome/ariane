# Ariane

> [!IMPORTANT]
> **Ariane is looking for contributors.** It is meant to become a community project, not a personal one: anyone is welcome to use it, question it and improve it.
>
> - **Start with an issue** — a bug, a question, an idea, or a decision you disagree with.
> - **Then a pull request.** `make check` runs what the CI runs.
> - **What frames a contribution today:** the [specification](SPEC.md) and the [design decisions](docs/adr/) (ADRs). A change to a decision goes through a new ADR, `Proposed` first.
>
> The license, a contribution guide and a short statement of the project's principles are still being chosen. Until they exist, the code carries no license: open an issue before investing in a large change.

> Ariadne's thread through your projects.

**Ariane** is a file-based, hierarchical project management method, built to be read and operated by AI agents as much as by humans.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/hero-dark.webp">
  <img alt="The Kanban of a node in front of its Gantt, in the Ariane interface" src="docs/images/hero-light.webp">
</picture>

Your plans, stories, tasks and decisions are Markdown files in **one private git repository** — your content repository — organized as a tree that mirrors your projects: home, then projects, then repositories, as deep as you need. Each item carries a small versioned header (status, size, impact, parent…) that tools can read. The `ariane` binary validates that tree, serves an interface over it, and keeps it in step with an external tracker.

## Getting started

Ariane runs on macOS and Linux.

### 1. Install

There is no published release yet, so Ariane is installed from a checkout. You need [Rust](https://rustup.rs/) (stable), [Node.js](https://nodejs.org/) with [pnpm](https://pnpm.io/), and git.

```sh
git clone https://github.com/slashome/ariane.git
cd ariane
make install        # builds the interface, then installs `ariane` into ~/.cargo/bin
ariane --version
```

`make` alone lists every target.

### 2. Try the demo

```sh
ariane demo --open    # http://127.0.0.1:27318
```

It serves a fictional content repository — the workshop of Daedalus, an independent developer, with his own projects, three clients and contributions to public tools — from a temporary directory that is removed when you stop it with Ctrl-C. Click around, drag cards, answer questions: nothing you change survives, and nothing of your machine is touched. The [guide](docs/guide/README.md) walks through every screen on it.

### 3. Create your content repository

A content repository is a git repository with a `tree/` directory at its root. `tree/` is your home node; every directory below it is a node.

```sh
mkdir -p ~/ariane-content/tree/perso/tasks
cd ~/ariane-content && git init
```

Tell Ariane where it lives, so that every command finds it from any directory:

```sh
ariane config init --repo ~/ariane-content
ariane config set owner me   # the handle the questions asked to you name
```

### 4. Write a first item

An item is a Markdown file whose name starts with its id. Its kind comes from its directory (`tasks/`, `stories/`, `epics/`, `reflexions/`, `ressources/`):

```markdown
<!-- ~/ariane-content/tree/perso/tasks/T001-try-ariane.md -->
---
ariane: 3
node: perso
id: T001
title: Try Ariane
status: todo
---

Follow the README up to the interface.
```

```sh
ariane tasks          # perso  T001  todo  Try Ariane
ariane doctor         # doctor: healthy
cd ~/ariane-content && git add -A && git commit -m "First item"
```

`ariane schema` prints every header key; [SPEC.md](SPEC.md) defines them, and what a `node.toml` adds to a node (a description, its host repositories, a status workflow, people, the roles, rights and personas stories are written for).

### 5. Open the interface

```sh
ariane serve --open   # http://127.0.0.1:27317
```

To keep it running in the background, at login and after a crash: `ariane service install`.

### 6. Work from your repositories (optional)

A node is **materialized** in the repository it describes by a symlink named `ariane-content` (or the name `dir_name` gives in `config.toml`). Ignore that name once, in your global git excludes, so that it never shows up in a team's repository:

```sh
# ~/.config/git/ignore is git's default; use the file core.excludesFile names, if you set one.
mkdir -p ~/.config/git && echo ariane-content >> ~/.config/git/ignore
ln -s ~/ariane-content/tree/perso/my-app ~/code/my-app/ariane-content
```

From `~/code/my-app`, every command is then scoped to that node.

## What you get

- **A tree of projects.** Any node holds its own items, and inherits its parents' workflow, people, roles, rights and personas. Each node switches the kinds of items it uses on or off — epics, stories, the roles and personas of stories, questions, reflexions, ressources — and Settings › Node shows what it declares and inherits. Nothing is deleted: finished work moves to `archives/`.
- **A dashboard and boards.** The interface shows each node's tasks, stories and epics, a kanban that moves them across the workflow, a backlog, an epic's progress, a Gantt of each node's roadmap, its releases, epics, stories and tasks on the time of the forecast, where dragging a row reorders it and stretching a bar resizes it, and a Releases board to declare and order releases, drag work into them and close a delivered one after a preview of what moves and of its changelog entry.
- **Size × impact.** Items carry a size in Fibonacci points (`1`, `2`, `3`, `5`, `8`, `13`, each priced in hours per node) and an impact; a matrix places the epics and the work outside any epic by their hours and impact to show what is cheap and worth it.
- **Waiting on people.** An item that waits for a review or an answer names whom, why and since when, so the interface can list what is stuck on someone.
- **Questions.** A decision put to someone is a question, not a task: the Questions page lists them with their options, who must answer and what they block, the dashboard counts the owner's open ones in a banner and on each pinned card, and answering plans the tasks it leads to — the interface and `ariane answer` run the same code.
- **A health check.** `ariane doctor` reports what breaks the specification, and `ariane migrate` and `ariane fix` repair it — dry runs unless `--apply`.
- **Sync with monday.** A node bound to a monday board sends its items' statuses there, and refuses to guess when both sides changed.
- **Branches and pull requests on their item.** With the Claude Code hook, the branches and pull requests created while working on an item are recorded in it.
- **Many agents on one project**. A task names who holds it, and an agent takes only an available one: ready, held by no one, and not concurrent with a held task — the same files (`touches`) or a pair that must never run together (`excludes`). The claim is pushed to the content repository, so it holds across machines without a server ([ADR-0042](docs/adr/0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md)).
- **Local names for your dev servers.** `ariane proxy` serves the interface at `http://ariane.local`, and each node's dev server at its own name — several names when a node runs several servers (`[[proxy]]`).
- **An agent.** [Ariane](agents/ariane/AGENT.md), the guide, answers "where are we, what's next" from the tree and operates the lifecycle. Its Claude Code adapter is in [`adapters/claude/`](adapters/claude/).

<details>
<summary><strong>See the interface</strong></summary>

<table>
<tr>
<td width="50%">

**[Dashboard](docs/guide/dashboard.md)**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/dashboard-dark.webp">
  <img alt="The dashboard: pinned nodes with their progress, quick wins and blockers" src="docs/images/dashboard-light.webp">
</picture>

</td>
<td width="50%">

**[Gantt](docs/guide/gantt.md)**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/gantt-dark.webp">
  <img alt="The Gantt of a node: releases, epics, stories and tasks on the dates of the forecast" src="docs/images/gantt-light.webp">
</picture>

</td>
</tr>
<tr>
<td width="50%">

**[Questions](docs/guide/questions.md)**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/questions-dark.webp">
  <img alt="The questions waiting for an answer, with their options and what they block" src="docs/images/questions-light.webp">
</picture>

</td>
<td width="50%">

**[Size × impact](docs/guide/size-impact.md)**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/size-impact-dark.webp">
  <img alt="The size × impact matrix of a node" src="docs/images/size-impact-light.webp">
</picture>

</td>
</tr>
</table>

Every screen, with what it shows and what you can do on it: [the guide](docs/guide/README.md).

</details>

## Commands

Each command describes itself with `ariane <command> --help`; `ariane --help` lists them all.

| Command | What it does |
|---|---|
| `demo` | Try Ariane on a fictional content repository, in a temporary directory removed on exit |
| `tasks`, `search`, `show` | List, find and read items |
| `questions`, `ask`, `answer` | List the questions waiting for an answer, ask one, record its answer and plan the tasks it leads to |
| `rank` | Place an item in the manual order of its node and kind |
| `status` | Change an item's status in one gesture — closing date, holder, waiting keys, the dependents of a drop, its tracker ticket — or rename or remove a status of a node's workflow |
| `doctor`, `migrate`, `fix` | Check the tree against the specification, and repair it |
| `schema` | Print the item header schema |
| `serve`, `service` | Serve the interface, in the foreground or as a background service |
| `config`, `settings` | The machine's configuration, and the settings versioned with the content |
| `calendar` | The personal work calendar: the hours each node works on; edit it, or set and unset a node's blocks, focus and days off |
| `roadmap` | When each release should be delivered: the forecast of a node, with its warnings |
| `release` | Declare, order, rename, mark and remove a node's releases, plan items in them, close a delivered one (its finished work archived) and print its changelog entry |
| `estimates` | What sizes cost on a node and where each value comes from; set or unset a key of its own `[estimates]` |
| `node` | A node's description, its features and where it inherits each setting from; set its description or switch a feature on, off or back to inherit |
| `pull` | Fast-forward the content repository to its upstream |
| `people` | Declare the people items wait for |
| `connect`, `sync` | Store a tracker's token, and send the items' statuses to it |
| `focus`, `hook`, `links` | Tie an agent session's branches and pull requests to an item |
| `claim`, `next`, `unclaim` | Take an available task, or the next one, and give it back; the only commands that commit and push |
| `proxy` | Reach the interface and the dev servers by name |

## How it works

One Rust codebase. The command line and the HTTP API that `ariane serve` exposes are two interfaces over the same code; the web interface, written in React and embedded in the binary, is a client of that API. The content repository is the only storage, and monday is an external tracker.

```mermaid
flowchart LR
  user([You]) --> cli[ariane CLI]
  agent([AI agent]) --> cli
  user --> web[Web interface<br/>React]
  web -->|HTTP, 127.0.0.1| api[API<br/>ariane serve]
  subgraph bin[ariane binary — Rust]
    cli --> core[Core: tree, items,<br/>doctor, sync]
    api --> core
  end
  core <-->|Markdown + git| content[(Content repository<br/>ariane-content/tree)]
  core <-->|statuses| monday[(monday)]
```

## Learn more

- [docs/guide/](docs/guide/README.md) — every screen of the interface, on the demo.
- [SPEC.md](SPEC.md) — the item header and `node.toml`, normatively.
- [docs/adr/](docs/adr/) — every design decision, with the alternatives rejected and why.
- [PLAN.md](PLAN.md) — the founding plan; the ADRs supersede parts of it.

## Develop

`make check` runs every check the CI runs: format, clippy and tests on the Rust side; typecheck, lint, Feature-Sliced Design and tests on the front. Both `develop` and `main` are protected: every change goes through a pull request with green CI. `make release x.y.z` moves a release one step further each time it runs, describing where it stands and asking before acting: it refuses a version that is not the next patch, minor or major step after the last tag, opens the version bump as a pull request into `develop` with its `CHANGELOG.md` section (drafted by Claude from the Ariane release and the merged pull requests, if you accept), merges it once green, then tags it, and the CI builds and publishes to the Homebrew tap.

The screenshots in `docs/images/` are taken on the demo, in dark and light: `pnpm -C docs/screenshots install`, then `pnpm -C docs/screenshots capture` after `cargo build`.

## License

Not chosen yet — see the note at the top.
