# Calendar

Settings › Calendar: your personal work calendar — when you work on each node, and what takes time out of it — which the forecast (Gantt, Releases) uses to turn hours into dates.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/calendar-dark.webp">
  <img alt="Calendar seen from hermes/express: its week of work blocks, inherited from hermes, with focus, days off and busy slots" src="../images/calendar-light.webp">
</picture>

## What it shows

- **Personal** (never committed, never shared): the path of your `calendar.toml`, the week grid of blocks that apply to the node chosen in the header, its `focus` and the line that turns the two into a weekly number (`24 h of blocks × 0.7 = 16.8 h of focused work per week`), its days off, own and global, and the busy slots of every node.
- When the node has no blocks of its own, a notice names the **carrier** node above it whose hours it shares, with a link to open it and a button to give the node its own blocks instead.
- Any problem already in `calendar.toml` (an overlap, a bad value) is listed at the top, so it can be fixed before it is read as an error again.

What each size costs in hours is not personal: it is the node's `[estimates]`, shared with the team, set in [Settings › Node › Sizes](node-settings.md).

## What you can do

- Draw a block by dragging on an empty part of the week grid; drag an existing block to move it, its top or bottom edge to resize it; arrow keys move a focused block, `Shift` + arrow resizes it, `Delete` removes it. Times snap to 30 minutes.
- Set `focus` with the slider or the number field, from just above 0 to 1.
- Give the node its own blocks, detaching it from its carrier, or drop them to share the carrier's hours again.
- Add or remove days off, a single date or a range, global to every node or scoped to this one.
- Add, edit or remove **busy slots**: evenings or hours taken every week, or one week in several from a start date (the market on Saturday at noon, a choir one Thursday in two). They apply to every node; the forecast works around them on the dates they fall on, and the weekly line takes them off on average (`9 h of blocks − 1.5 h busy on average × 1 = 7.5 h of focused work per week`). A slot repeating less than weekly needs its start date before **Save** is allowed.
- Change the time zone every block is written in.
- A save bar appears once something changes: **Save** is blocked, with the reason, while two blocks of different nodes still share time, until the overlap is gone; **Discard** drops the draft.

The Gantt's banner, when no calendar covers its node, links here.

## How hours become dates

Every task weighs **hours**, priced by its node's sizes ([Settings › Node › Sizes](node-settings.md#how-sizes-become-hours)). The calendar turns those hours into moments. A node works the weekly blocks of the nearest node above it (itself included) that declares some — its **carrier** — shared with every node below that carrier. `hermes/express` declares no blocks of its own, so it shares `hermes`'s: three blocks of Monday to Wednesday, 09:00–17:00, 24 h a week, at `focus = 0.7`, which is 16.8 **focused** hours a week — the number shown on this page. The scheduler then lays out your work in sequence, from now, release by release in their declared order (work already in progress goes first, whatever its release), skipping the global and the node's own days off. A task someone else holds — an agent or a colleague — leaves that sequence: it runs beside it for half a working day of the carrier, and only its testing is yours ([Gantt › Work held by someone else](gantt.md#work-held-by-someone-else)). On the demo, the Gantt shows `hermes/express`'s release `2.4` needing 72.5 h of focused work, its `target` set to 2026-12-18; at 16.8 h a week, and with the global days off `2026-12-24..2027-01-02` eating a week and a half out of the run, the forecast only lands on **2027-01-04** — later than the target, hence the `Missed target` warning on the Gantt. A `target` only ever checks the forecast this way: it never reorders anything.

Releases themselves set the order the scheduler respects: the declared order of a node's `[[release]]` list, unless a release's `depends_on` pushes it after another — including a release of a different node, on its own carrier. `hermes/express`'s `3.0` depends on `hermes/express/courier-app`'s `1.4`: no hour of `3.0`'s work is scheduled until `1.4` is delivered, even though `courier-app` runs on its own part of the sequence. A **parking** release (`plus-tard` on `daedalus/icarus-wings`) is never scheduled and never closed: its work sits in the Gantt's unscheduled strip, reason `parking`. A **closed** release (`2.3`, closed `2026-11-06`) keeps its place and its `closed_on` date, its finished work shown, nothing new scheduled in it.

## From the command line

```sh
ariane calendar hermes/express
ariane calendar edit
ariane calendar set hermes --blocks "mon-wed 09:00-17:00; sat 10:00-13:00" --focus 0.7
ariane calendar set --days-off "2026-12-24..2027-01-02"
ariane calendar set --busy "sat 12:00-13:00 Market; thu 20:00-23:00 every 2 since 2026-11-05 Choir"
```

`calendar` without a subcommand prints what applies to a node and where each value comes from; `set` writes one node or one key at a time, at once, never committing; `edit` opens `calendar.toml` in `$VISUAL` or `$EDITOR`, and saves it only once it is valid.

## See also

- [Gantt](gantt.md) — the forecast these settings produce, on a timeline.
- [Releases](releases.md) — order, parking, target, closed and `depends_on`, planned on a board.
- [Node settings](node-settings.md) — the sizes, in hours, that the calendar spreads over its weeks.
- [`SPEC.md` §2](../../SPEC.md#2-work-calendar) (calendar) and [§3](../../SPEC.md#3-forecast) (forecast); §1.5 for estimates and releases.
- [ADR-0023](../adr/0023-plan-by-releases-declared-in-order-per-node.md), [ADR-0025](../adr/0025-estimate-in-hours-of-focused-work-per-node.md), [ADR-0026](../adr/0026-keep-the-work-calendar-personal.md), [ADR-0028](../adr/0028-compute-the-forecast-in-one-place.md), [ADR-0029](../adr/0029-close-a-release-in-node-toml-and-give-its-changelog.md), [ADR-0030](../adr/0030-let-a-release-depend-on-releases-of-other-nodes.md), [ADR-0034](../adr/0034-take-recurring-busy-slots-out-of-the-work-calendar.md).
