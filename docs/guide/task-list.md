# Task list

Every task of a node, in one sortable, searchable table — the flat view behind the Kanban and the Backlog.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/task-list-dark.webp">
  <img alt="The task list of hermes/express, sortable and searchable" src="../images/task-list-light.webp">
</picture>

## What it shows

- The node picker and the "Sub-nodes" toggle at the top: scoped to one node by default, its descendants included only when the toggle is on.
- A count ("16 of 72 tasks"), a **Status** filter and the search field, which also counts what it matches.
- One row per task: a manual **Order** within its node, the **Node**, **Id**, **Title**, **Kind**, **Status** (colored by category), **Held by** (who holds it, else `available` when anyone may take it, or `concurrent` when a held task stops it), **Priority**, **Size** (with its hours when the node prices sizes), **Impact** and **Created** date.

## What you can do

- Filter by **Status**: pick one or several categories (backlog, to do, in progress, waiting, blocked, done, dropped).
- Search, or type a filter: `status:`, `size:`, `impact:`, `priority:`, `epic:`, `is:open`/`is:closed`, `is:available` (anyone may take it) and `is:claimed`, `@handle` for who an item waits for or who holds it, `"quoted text"`, a leading `-` to negate, and comparators on size, impact and priority (`size:<=3`, sizes compared as numbers). Suggestions and a vocabulary list open as you type.
- Click a column header to sort by it, ascending then descending then back to unsorted.
- Drag a row by its handle to reorder it manually — only while the table is sorted by **Order**, ascending or unsorted.
- Click a row to open its details: edit its status, priority, size and impact, open its full page, or sync it to its tracker.

## From the command line

```sh
ariane demo
# ariane demo: the workshop of Daedalus, written to <path>; it is removed when the demo stops
ariane tasks --repo <path> --node hermes/express --kind task
#   hermes/express/courier-app  T001  todo         Local storage for offline positions
#   hermes/express/courier-app  T002  in_progress  Background location permission screen
#   hermes/express              T005  todo         Winged-sandal battery saver
#   hermes/express              T001  in_progress  Live courier map
#   ...
```

Add `--archived` for archived tasks, `--dates` for `updated` and `closed_approx`, `--body` for the Markdown body, and `--json` for scripting. `ariane rank <node>#<id> --before/--after/--top/--bottom` moves a task in its manual order from a script or an agent, the same order this screen's drag reorders. `ariane search <words>` finds tasks by id, reference, title or body across the tree.

## See also

- [Kanban](kanban.md), [Size × impact](size-impact.md), [Backlog](backlog.md) — the other views of the same tasks.
- [Dashboard](dashboard.md) — where a node's quick wins and blockers are summarised.
- [People](people.md) — the handles a `@person` search term matches.
- [SPEC.md §1.3](../../SPEC.md) — the `size`, `impact`, `priority` and `rank` keys.
- [ADR-0022](../adr/0022-order-items-by-a-sparse-rank-in-their-header.md) — the manual order a dragged row writes.
