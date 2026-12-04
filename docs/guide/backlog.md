# Backlog

The tasks of a node not planned yet, triaged by priority, impact and size, and ready to move to "to do".

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/backlog-dark.webp">
  <img alt="The backlog of hermes/express, triaged by priority, impact and size" src="../images/backlog-light.webp">
</picture>

## What it shows

- A count of backlog tasks and how many still need a priority, an impact or a size, a keyboard shortcut reminder, the search field and an **Order** choice: **Triage** (by priority, then impact, then size) or **Manual**.
- One row per task: its **Id**, its **Task** title — flagging which fields it still needs to estimate — **Priority**, **Impact** and **Size** as three-way pickers, its **Created** date, and a **Plan** button.

## What you can do

- Click a value in the Priority, Impact or Size picker to set it; click the active one again to clear it.
- Switch **Order** to **Manual** to drag rows into your own order, the same reorder as the task list.
- With a row focused: `j`/`k` to move, `p`/`i`/`s` to cycle its priority, impact or size through the node's values, `a` to **Plan** it — move it to the first "to do" status of its node's workflow — and `Enter` to open its full page.
- Search the same way as the task list.

## From the command line

A backlog task is simply a task whose status belongs to the `backlog` category; there is no dedicated command, but `ariane tasks --json` carries the `category` each row is triaged under:

```sh
ariane demo
# ariane demo: the workshop of Daedalus, written to <path>; it is removed when the demo stops
ariane tasks --repo <path> --node hermes/express --kind task --json \
  | jq '[.[] | select(.category == "backlog") | {id, title, priority, impact, size}]'
#   [
#     { "id": "T008", "title": "Signature on glass", "priority": null, "impact": "low", "size": "S" },
#     { "id": "T009", "title": "Route around Mount Olympus traffic", "priority": null, "impact": "high", "size": "L" },
#     ...
```

`ariane rank <node>#<id> --before/--after/--top/--bottom` writes the manual order this screen's drag also writes. Setting a task's priority, impact or size, and moving it to "to do", has no dedicated command: edit its header, by hand or through the interface.

## See also

- [Task list](task-list.md), [Kanban](kanban.md), [Size × impact](size-impact.md) — the other views of the same tasks.
- [Dashboard](dashboard.md) — where a node's open backlog work is summarised.
- [SPEC.md §1.1](../../SPEC.md) — a backlog item is a task, not a kind of its own.
- [ADR-0022](../adr/0022-order-items-by-a-sparse-rank-in-their-header.md) — the manual order this screen's drag writes.
