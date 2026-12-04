# Size × impact

A matrix of a node's tasks by size and impact, to see what is cheap and worth it.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/size-impact-dark.webp">
  <img alt="The size × impact matrix of daedalus/talos" src="../images/size-impact-light.webp">
</picture>

## What it shows

- Columns `XS` to `XL`, each with its hours when the scoped tasks share one node's pricing; rows `high`, `medium`, `low` impact.
- One card per task placed in its size × impact cell. The cells for small, high-impact work (quick wins) are highlighted.
- An **Unestimated** tray below, for tasks still missing a size or an impact.
- An **Include done and dropped** toggle, off by default, and the search field with its count.

## What you can do

- Drag a task from the Unestimated tray, or from one cell, into another cell to set its size and impact at once.
- Toggle **Include done and dropped** to see finished and abandoned work placed too.
- Search the same way as the task list, and scope the matrix to one node from the node picker.

## From the command line

What a size costs on a node — the hours the column headers show — is read and set with `ariane estimates`:

```sh
ariane demo
# ariane demo: the workshop of Daedalus, written to <path>; it is removed when the demo stops
ariane estimates --repo <path> daedalus/talos
#   daedalus/talos  [estimates]
#     1           2 h      from the home node
#     2           4 h      from the home node
#     3           12 h     from the home node
#     5           24 h     from the home node
#     8           48 h     from the home node
#     13          80 h     from the home node
#     default     3        from the home node
#     test_ratio  0.5      own
#     tester      others   own
ariane estimates set --repo <path> daedalus/talos 1 3
```

Placing a task in a cell — its own `size` and `impact` — has no dedicated command: edit the task's header, by hand or through the interface; `ariane tasks --json` reads the result back.

## See also

- [Task list](task-list.md), [Kanban](kanban.md), [Backlog](backlog.md) — the other views of the same tasks.
- [Roadmap settings](roadmap-settings.md) — the work calendar and the sizes this matrix prices in hours.
- [SPEC.md §1.3](../../SPEC.md) — the `size` and `impact` keys.
- [ADR-0025](../adr/0025-estimate-in-hours-of-focused-work-per-node.md) — estimating in hours of focused work per node.
