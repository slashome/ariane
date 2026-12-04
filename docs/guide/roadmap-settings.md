# Roadmap settings

Your personal work calendar and the node's shared estimates — the two settings the forecast (Gantt, Releases) turns into hours, then into dates.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/roadmap-settings-dark.webp">
  <img alt="Roadmap settings of hermes/express: its week of work blocks, inherited from hermes, with focus and days off" src="../images/roadmap-settings-light.webp">
</picture>

## What it shows

- **Personal** (never committed, never shared): the path of your `calendar.toml`, the week grid of blocks that apply to the node chosen in the header, its `focus` and the line that turns the two into a weekly number (`24 h of blocks × 0.7 = 16.8 h of focused work per week`), its days off, own and global, and the busy slots of every node.
- When the node has no blocks of its own, a notice names the **carrier** node above it whose hours it shares, with a link to open it and a button to give the node its own blocks instead.
- **Shared with the team** (`node.toml`, inherited by sub-nodes): the `[estimates]` table — the sizes `1`, `2`, `3`, `5`, `8`, `13` in hours, the `default` size, the `test_ratio` and the `tester` — each value tagged with where it comes from (`own`, `from <node>`, or `default`), and a summary of the node's releases in delivery order, linking to the Releases board.
- Any problem already in `calendar.toml` (an overlap, a bad value) is listed at the top, so it can be fixed before it is read as an error again.

## What you can do

- Draw a block by dragging on an empty part of the week grid; drag an existing block to move it, its top or bottom edge to resize it; arrow keys move a focused block, `Shift` + arrow resizes it, `Delete` removes it. Times snap to 30 minutes.
- Set `focus` with the slider or the number field, from just above 0 to 1.
- Give the node its own blocks, detaching it from its carrier, or drop them to share the carrier's hours again.
- Add or remove days off, a single date or a range, global to every node or scoped to this one.
- Add, edit or remove **busy slots**: evenings or hours taken every week, or one week in several from a start date (boxing on Tuesday and Thursday, a class one Friday in two). They apply to every node; the forecast works around them on the dates they fall on, and the weekly line takes them off on average (`9 h of blocks − 1.5 h busy on average × 1 = 7.5 h of focused work per week`). A slot repeating less than weekly needs its start date before **Save** is allowed.
- Change the time zone every block is written in.
- A save bar appears once something changes: **Save** is blocked, with the reason, while two blocks of different nodes still share time, until the overlap is gone; **Discard** drops the draft.
- Edit any estimates value inline — a size's hours, the `default` size, `test_ratio`, `tester` — written at once to this node's own table; the ↺ button next to a value you set removes it so the node inherits it again.

## How hours become dates

Every task weighs **hours**: its own `size` priced by the node's `[estimates]`, or the `default` size when it has none. On the demo, the root of the tree prices `1=2, 2=4, 3=12, 5=24, 8=48, 13=80` with `default = "3"` and `test_ratio = 0.25`, so an unsized task counts as 12 h of work plus 12 × 0.25 = 3 h of testing, 15 h in all — exactly the `15 h` shown on several unsized tasks of `hermes/express` in the Gantt, which also flags them under the `Unsized` warning. A story or an epic not yet split into tasks weighs its own provisional size the same way, hatched in the Gantt to show it is a guess.

Testing is added after the work, and who does it changes how it counts: with `tester = owner` (the demo's default) the testing takes the same person's hours, right after the work, so a 24 h task with `test_ratio = 0.25` reserves 30 h of that person's time in a row; with `tester = others`, the testing instead runs as a **validation** that only elapses in the background — it never takes the owner's hours, but the release still cannot be delivered until it finishes.

The calendar turns those hours into moments. A node works the weekly blocks of the nearest node above it (itself included) that declares some — its **carrier** — shared with every node below that carrier. `hermes/express` declares no blocks of its own, so it shares `hermes`'s: three blocks of Monday to Wednesday, 09:00–17:00, 24 h a week, at `focus = 0.7`, which is 16.8 **focused** hours a week — the number shown on this page. The scheduler then lays out one person's work in sequence, from now, release by release in their declared order (work already in progress goes first, whatever its release), skipping the global and the node's own days off. On the demo, the Gantt shows `hermes/express`'s release `2.4` needing 72.5 h of focused work, its `target` set to 2026-12-18; at 16.8 h a week, and with the global days off `2026-12-24..2027-01-02` eating a week and a half out of the run, the forecast only lands on **2027-01-04** — later than the target, hence the `Missed target` warning on the Gantt. A `target` only ever checks the forecast this way: it never reorders anything.

Releases themselves set the order the scheduler respects: the declared order of a node's `[[release]]` list, unless a release's `depends_on` pushes it after another — including a release of a different node, on its own carrier. `hermes/express`'s `3.0` depends on `hermes/express/courier-app`'s `1.4`: no hour of `3.0`'s work is scheduled until `1.4` is delivered, even though `courier-app` runs on its own part of the sequence. A **parking** release (`plus-tard` on `daedalus/icarus-wings`) is never scheduled and never closed: its work sits in the Gantt's unscheduled strip, reason `parking`. A **closed** release (`2.3`, closed `2026-11-06`) keeps its place and its `closed_on` date, its finished work shown, nothing new scheduled in it.

## From the command line

```sh
ariane calendar hermes/express
ariane calendar edit
ariane calendar set hermes --blocks "mon-wed 09:00-17:00; sat 10:00-13:00" --focus 0.7
ariane calendar set --days-off "2026-12-24..2027-01-02"
ariane calendar set --busy "tue,thu 19:00-22:00 Boxing; fri 19:00-22:00 every 2 since 2026-12-11 Choirsophy"
ariane estimates hermes/express
ariane estimates set daedalus/icarus-wings L 30
ariane estimates unset daedalus/icarus-wings L
```

`calendar` and `estimates` without a subcommand print what applies to a node and where each value comes from; `set`/`unset` write one node or one key at a time, at once, never committing.

## See also

- [Gantt](gantt.md) — the forecast these settings produce, on a timeline.
- [Releases](releases.md) — order, parking, target, closed and `depends_on`, planned on a board.
- [`SPEC.md` §2](../../SPEC.md#2-work-calendar) (calendar) and [§3](../../SPEC.md#3-forecast) (forecast); §1.5 for estimates and releases.
- [ADR-0023](../adr/0023-plan-by-releases-declared-in-order-per-node.md), [ADR-0025](../adr/0025-estimate-in-hours-of-focused-work-per-node.md), [ADR-0026](../adr/0026-keep-the-work-calendar-personal.md), [ADR-0028](../adr/0028-compute-the-forecast-in-one-place.md), [ADR-0029](../adr/0029-close-a-release-in-node-toml-and-give-its-changelog.md), [ADR-0030](../adr/0030-let-a-release-depend-on-releases-of-other-nodes.md), [ADR-0034](../adr/0034-take-recurring-busy-slots-out-of-the-work-calendar.md).
