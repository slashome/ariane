# Size × impact

A matrix of a node's epics, and of the work outside any epic, by hours and impact, to see what is cheap and worth it.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/size-impact-dark.webp">
  <img alt="The size × impact matrix of daedalus/talos" src="../images/size-impact-light.webp">
</picture>

## What it shows

- One card per **unit**: every epic, every story without epic, every task without story. A task under a story counts through its story, a story under an epic through its epic; their own impact is not read here.
- Columns by the hours left of each unit's estimate — the sum of its stories for an epic, of its tasks for a story — in weeks of the node's work calendar: `≤ 1 week`, `≤ 2 weeks`, `≤ 1 month`, `≤ 1 quarter`, `more`. A week is the focused hours per week of the node's calendar blocks, or 40 h without a calendar; each header shows its bound in hours when the units shown share one calendar.
- Rows `high`, `medium`, `low` impact. The cells of high impact in the two smallest columns (quick wins) are highlighted.
- A **Without impact** tray below, for the units that have no impact yet.
- An **Include done and dropped** toggle, off by default, which also places each unit by all its hours rather than the hours left; and the search field with its count.

On the demo, `daedalus/talos` works on the calendar of `daedalus`, 6.75 focused hours a week, and its three epics spread across the columns: E003 *Keep the ichor in* (high, 14 h) in the highlighted quick-win cell, E002 *Tell friend from foe* (medium, 12 h) in `≤ 2 weeks`, and E001 *Guard the coast* (high, 40 h) in `≤ 1 quarter`.

## What you can do

- Drag a unit from the tray, or from one cell, into another row to set its impact. The column follows the estimate: to move a unit across, change its size (the item's editors, the [Backlog](backlog.md), the [Gantt](gantt.md)) or split it.
- Toggle **Include done and dropped** to see finished and abandoned units placed too.
- Search the same way as the task list, and scope the matrix to one node from the node picker.

## From the command line

What a size costs on a node — the hours an estimate adds up — is read and set with `ariane estimates`, and the week a column counts in comes from `ariane calendar <node>` (its focused hours per week):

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

Setting a unit's `impact`, or a `size`, has no dedicated command: edit the item's header, by hand or through the interface; `ariane tasks --json` reads the result back, with each item's computed `estimate`.

## See also

- [Task list](task-list.md), [Kanban](kanban.md), [Backlog](backlog.md), [Epics](epics.md) — the other views of the same work.
- [Calendar](calendar.md) — the work calendar that sets a week.
- [Node settings](node-settings.md) — what each size costs in hours, in its Sizes tab.
- [SPEC.md §1.3, §4](../../SPEC.md) — the `size` and `impact` keys, and the rule of this matrix.
- [ADR-0025](../adr/0025-estimate-in-hours-of-focused-work-per-node.md) — estimating in hours of focused work per node.
- [ADR-0033](../adr/0033-size-in-fibonacci-points-and-place-epics-on-the-matrix.md) — sizes in Fibonacci points, and this matrix of epics and loose work.
