# Kanban

The tasks of a node moving across its workflow, one column per status.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/kanban-dark.webp">
  <img alt="The Kanban of hermes/express, its tasks across the workflow" src="../images/kanban-light.webp">
</picture>

## What it shows

- One column per status of the scoped node's workflow, in the order declared in its `node.toml`, each with its own label and a count. With no node scoped ("All nodes"), the columns are the generic categories instead (Backlog, To do, In progress, Waiting, Blocked, Done, Dropped).
- Cards, showing the task's id, size with its hours, impact, priority and any external link (`monday:7300001101`). A card waiting on someone shows who and for how long (`Hermes · 3 d`). A claimed card shows who holds it (`claimed_by`): a person by name, an agent as `agent` and the start of its session (`agent 3f2a9c1e…`), the whole key in its tooltip. A card concurrent with a held task says which one (`Concurrent with T004`).
- Done and dropped columns start collapsed, to a thin strip with just their count.

## What you can do

- Click a column's header to collapse or expand it.
- Drag a card to reorder it within a column, or to another column to change its status — to the status the target column names, or the node workflow's first status of that column's category when the column spans several nodes. A move with no matching status in the task's own workflow is refused, with the reason named.
- Drag a card into a **Waiting** column to be asked who it waits for and why, before the move is recorded.
- Drag a card into a **Dropped** column while other items depend on it to be asked, for each of them or for all at once, what becomes of it: **Remove the dependency**, **Drop it too** (its own dependents are asked next), or **Keep it waiting**. Nothing is written before every one has an answer; **Cancel** leaves the card where it was.
- Dragging a card into an **In progress** column changes its status and claims nothing: claiming is for `ariane claim`. Dragging a held card into a backlog, to do, done or dropped column ends its claim, as `ariane status` does, uncommitted like any edit.
- Click a card to open its details: edit its status, priority, size and impact, see who holds it and whether it can be taken, **Unclaim** it, step to the previous or next visible card, open its full page, or sync it.
- Search the same way as the task list, and scope the board to one node from the node picker.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/item-drop-dark.webp">
  <img alt="The question a drop asks: for each dependent, remove the dependency, drop it too, or keep it waiting" src="../images/item-drop-light.webp">
</picture>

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

Moving a card writes its `status` through the same code, the question about dependents included, and places it the way `ariane rank` does: the interface and the CLI agree on the result.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/item-dark.webp">
  <img alt="The page of a held task: who holds it, its zones, and the tasks concurrent with it" src="../images/item-light.webp">
</picture>

A task's page shows who holds it (**Held by**), whether it can be taken (**Availability**), its zones (**Touches**) and its **Excludes**, and lists the open tasks **Concurrent with** it, each with why — the same zone or an excluded pair — and who holds it.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/item-unclaim-dark.webp">
  <img alt="The confirmation of Unclaim, naming the holder" src="../images/item-unclaim-light.webp">
</picture>

**Unclaim**, on a held task's details or page, is `ariane unclaim <ref> --force`: after a confirmation that names the holder and warns that an agent may still be working on it, it removes `claimed_by`, moves a task in progress back to the first status of the `todo` category, and commits and pushes that one file, as the command does. It is refused while the task's file has uncommitted changes, and when someone else took or released the task in the meantime.

```sh
ariane unclaim hermes/express#T001 --force
#   unclaimed hermes/express#T001  Live courier map  (held by hermes, now todo)
```

## See also

- [Task list](task-list.md), [Size × impact](size-impact.md), [Backlog](backlog.md) — the other views of the same tasks.
- [People](people.md) — who a waiting card can name, and why.
- [SPEC.md §1.5](../../SPEC.md) — a node's `[[workflow]]`, its statuses and categories.
- [ADR-0015](../adr/0015-name-whom-an-item-waits-for.md) — naming who an item waits for.
- [ADR-0022](../adr/0022-order-items-by-a-sparse-rank-in-their-header.md) — the manual order a dragged card writes within a column.
- [ADR-0042](../adr/0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md) — claims, concurrency, and what dropping asks of the dependents.
