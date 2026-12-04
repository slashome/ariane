# Epics

The epics of the tree, each with the progress of its own stories and, through them, of their tasks — a large piece of work that groups stories, never named by a task directly (SPEC.md §1.1, ADR-0019).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/epics-dark.webp">
  <img alt="Epics across the tree: Altitude safety, Feather assembly, Guard the coast, Tell friend from foe, Keep the ichor in, Live tracking, Proof of delivery, Faster routes and A maze that nobody leaves, each with the progress of its stories and tasks" src="../images/epics-light.webp">
</picture>

## What it shows

- One row per epic in scope: its id, title, node (when out of the chosen scope), and status from the node's workflow.
- A **Stories** progress bar and count (`0% · 0/2`) built from the stories whose `parent` is the epic, dropped ones aside.
- A **Tasks of its stories** progress bar and count, built from every task of those stories — two levels down from the epic itself.
- The header line: "N epics — progress counts the stories whose parent is the epic, then their tasks, dropped ones aside".
- A search field with status queries (`size:<=3`, …) and the matching count beside the total in scope.
- The empty state, when a scope holds none: "An epic is a Markdown file under `epics/`; its stories point to it with `parent`."

## What you can do

- Sort any column — id, title, status, stories, tasks — by clicking its header.
- Search across epics, or scope to a node and its descendants from the node picker.
- Drag a row's grip to reorder it among the epics of its node, writing its `rank`.
- Click a row to open the epic: a page listing its stories, each with its own task progress, filterable and searchable the same way, with an "archived stories and tasks hidden" notice when some are.

## The file behind it

```
---
ariane: 3
node: hermes/express
id: E001
title: Live tracking
status: in_progress
size: 8
impact: high
release: '2.4'
created: 2026-10-01
external:
- 'monday:7300001001'
---

# E001 — Live tracking

A sender always knows where the parcel is.
```

Epics live under a node's `epics/` directory, archived under `archives/epics/`. Nothing in the header records its progress: `ariane show` and the interface compute it from the stories that name this epic in `parent`.

## From the command line

```sh
ariane tasks --repo examples/demo --kind epic --all
ariane show --repo examples/demo hermes/express#E001
```

`tasks --kind epic` lists every epic with its node, title and status; `show` adds its `progress` (stories: total, done, dropped) and the stories that name it.

## See also

- [Stories](stories.md) — the stories an epic groups, each with its own tasks.
- [Gantt](gantt.md) — the same epics on a timeline, grouped with their releases.
- [Releases](releases.md) — the release an epic is forecast or delivered in.
- [`SPEC.md` §1.1](../../SPEC.md#11-scope) (epics and stories) and [§1.3](../../SPEC.md#13-core-keys) (`parent`, `size`, `release`).
- [ADR-0019](../adr/0019-group-stories-into-epics.md).
