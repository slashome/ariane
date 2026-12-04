# Stories

The stories of the tree, grouped by release, epic, node or status, each with the progress of its tasks — what a persona gets, naming its epic in `parent` (SPEC.md §1.1, §1.3, ADR-0018).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/stories-dark.webp">
  <img alt="Stories grouped by release — 0.9, 2.4, 1.0 and 3.0 — each group with its tasks' progress" src="../images/stories-light.webp">
</picture>

## What it shows

- Stories grouped by the chosen key — **Release** (default), **Epic**, **Node** or **Status** — each group with a progress bar summing every story's tasks.
- Per row: id, title, node (when out of scope) or release (when the grouping isn't by release), its task count, status, and a Tasks progress bar/count.
- The header line "N stories — progress counts the tasks whose parent is the story, dropped ones aside".
- A search field with the same status queries as everywhere else, and the matching count beside the total in scope.
- The empty state: "A story is a Markdown file under `stories/`; its tasks point to it with `parent`."

## What you can do

- Switch the **Group by** selector between Release, Epic, Node and Status.
- Sort any column, search, scope to a node.
- Drag a row's grip to reorder it among the stories of its node, writing its `rank`.
- Click a row to open the story: its epic ("Part of …"), the personas it's written for as pills ("Written for"), a Progress panel with how many tasks are ready to start versus blocked, and a searchable table of its tasks.

## The file behind it

```
---
ariane: 3
node: hermes/express
id: S003
title: Photo proof at the door
status: todo
personas:
- 'hermes:courier'
- 'hermes:sender'
parent: E002
created: 2026-10-04
---

# S003 — Photo proof at the door
```

Stories live under a node's `stories/` directory, archived under `archives/stories/`. `personas` names ids declared in the node's `node.toml` (`[personas."hermes:courier"]`); `parent` names the epic the story belongs to — no other kind points to a story this way.

## From the command line

```sh
ariane tasks --repo examples/demo --kind story --node hermes/express
ariane show --repo examples/demo hermes/express#S003
```

`tasks --kind story` lists a node's stories; `show` adds the epic, the personas and the tasks that name this story in `parent`.

## See also

- [Epics](epics.md) — the epic a story belongs to.
- [Kanban](kanban.md), [List](task-list.md) — the tasks a story groups, worked one by one.
- [Gantt](gantt.md) — stories on a timeline, grouped by release then epic.
- [`SPEC.md` §1.3](../../SPEC.md#13-core-keys) (`personas`, `parent`).
- [ADR-0018](../adr/0018-name-the-personas-a-story-is-written-for.md), [ADR-0019](../adr/0019-group-stories-into-epics.md).
