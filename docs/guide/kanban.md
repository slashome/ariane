# Kanban

The tasks of a node moving across its workflow, one column per status.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/kanban-dark.webp">
  <img alt="The Kanban of hermes/express, its tasks across the workflow" src="../images/kanban-light.webp">
</picture>

## What it shows

- One column per status of the scoped node's workflow, in the order declared in its `node.toml`, each with its own label and a count. With no node scoped ("All nodes"), the columns are the generic categories instead (Backlog, To do, In progress, Waiting, Blocked, Done, Dropped).
- Cards, showing the task's id, size with its hours, impact, priority and any external link (`monday:7300001101`). A card waiting on someone shows who and for how long (`Hermes · 3 d`).
- Done and dropped columns start collapsed, to a thin strip with just their count.

## What you can do

- Click a column's header to collapse or expand it.
- Drag a card to reorder it within a column, or to another column to change its status — to the status the target column names, or the node workflow's first status of that column's category when the column spans several nodes. A move with no matching status in the task's own workflow is refused, with the reason named.
- Drag a card into a **Waiting** column to be asked who it waits for and why, before the move is recorded.
- Click a card to open its details: edit its status, priority, size and impact, step to the previous or next visible card, open its full page, or sync it.
- Search the same way as the task list, and scope the board to one node from the node picker.

## From the command line

Ariane has no dedicated board command: the columns are the node's `[[workflow]]` entries, and `ariane tasks` lists the same tasks with the status each card shows. `ariane status` moves a card from the command line, with the same rules as a drag.

```sh
ariane demo
# ariane demo: the workshop of Daedalus, written to <path>; it is removed when the demo stops
ariane tasks --repo <path> --node hermes/express --kind task
#   hermes/express  T001  in_progress  Live courier map
#   hermes/express  T004  waiting      Position updates every ten seconds
#   hermes/express  T006  blocked      Offline queue for positions
#   ...
```

```sh
ariane status hermes/express#T002 in_progress
#   hermes/express#T002  todo → in_progress
ariane status hermes/express#T002 waiting --for hermes --on review
#   hermes/express#T002  in_progress → waiting
ariane status hermes/express#T001 dropped
#   ariane: refused: dropping leaves one dependent without an answer: ...
#     hermes/express#T002  ETA on the tracking page  (waiting) depends on hermes/express#T001
ariane status hermes/express#T001 dropped --dependent hermes/express#T002=remove
#   hermes/express#T001  in_progress → dropped
#   hermes/express#T002  no longer depends on hermes/express#T001
```

`ariane status <node>#<id> <status>` changes a status in one gesture: it writes `closed` entering a `done` status and removes it leaving one, removes `claimed_by` entering a `backlog`, `todo`, `done` or `dropped` status, writes `waiting_for`, `waiting_on` and `waiting_since` from `--for` and `--on` entering a `waiting` status and removes them leaving it, then sends the new status to the item's monday ticket (`--no-sync` to skip). Dropping work others depend on asks what becomes of each dependent — `remove` the dependency, `drop` it too, `keep` it waiting — and writes nothing until each has an answer, `--dependents` for all and `--dependent <ref>=<answer>` for one. It writes at once and never commits.

Moving a card writes its `status` through the same code, and places it the way `ariane rank` does: the interface and the CLI agree on the result.

## See also

- [Task list](task-list.md), [Size × impact](size-impact.md), [Backlog](backlog.md) — the other views of the same tasks.
- [People](people.md) — who a waiting card can name, and why.
- [SPEC.md §1.5](../../SPEC.md) — a node's `[[workflow]]`, its statuses and categories.
- [ADR-0015](../adr/0015-name-whom-an-item-waits-for.md) — naming who an item waits for.
- [ADR-0022](../adr/0022-order-items-by-a-sparse-rank-in-their-header.md) — the manual order a dragged card writes within a column.
