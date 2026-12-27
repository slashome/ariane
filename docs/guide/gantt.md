# Gantt

The forecast of a node laid out on a timeline: every release, epic, story and task at the dates (or hours) the calendar produces for it.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/gantt-dark.webp">
  <img alt="Gantt of hermes/express, releases 2.3 to 2.4 with their epics, stories and tasks on a timeline" src="../images/gantt-light.webp">
</picture>

## What it shows

- The forecast of the node chosen in the header, grouped by release, then by epic, then by story, in delivery order; work without epic or without story gets its own group.
- The header line under the title names the node whose calendar gives the dates (`hermes/express — dates from the calendar of hermes`), or says there is none and the bars are relative focused hours from now, not dates.
- A warnings banner, one chip per kind found (`Missed target`, `No release`, `No story`, `Unsized`, `Dependency cycle`…) with its count; a chip whose warning touches more than half the scheduled work is shown muted, because it then says little about any one item.
- A `now` marker on the axis, and the axis switches from dates to `+N h` once it runs past ten years or the node has no calendar.
- A summary bar per release, epic and story: grey, with its done portion in green and a hatched part where the size behind it is only a default or a provisional guess.
- A bar per task, coloured by its stage — blue for open (todo/backlog/blocked), amber for in progress or in testing, violet for work handed to someone else (waiting, or tested by others), green for done. The lighter, inset part of a bar is its testing; a dashed outline means the date is approximated from git, not from a `closed` key.
- A task someone else holds — an agent or a colleague — is drawn like any other task in progress, near `now`: only its tooltip says who holds it (see [Work held by someone else](#work-held-by-someone-else)).
- A closed release shows `closed <date>` instead of bars; its finished work still lists underneath.
- The right-hand strip holds the unscheduled work: one column per parking release, plus an `Unplanned` column for the rest (no release, undeclared release, left in a closed release, caught in a dependency cycle…), each item showing its own reason; folded to a narrow tab until opened.

## Work held by someone else

A task in progress whose `claimed_by` names anyone but you — an agent, `agent:<session>`, or a colleague's handle — is **held by someone else**; you are the `owner` of your `config.toml`, and without one every claim counts as someone else's. The forecast does not charge you its work, only its testing:

- **Half a working day, from now.** The holder's part starts now, before anything else, and lasts half a working day of the carrier, whatever the task's size and whoever holds it. On the demo, `hermes`'s blocks give 16.8 focused hours over three days a week, so the holder's part is 2.8 focused hours, four hours of the Monday's 09:00–17:00 block: `courier-app#T002`, held by an agent, shows `2.8 h of work` from the next block. It is a plain guess, the same for every task, until velocity is measured.
- **Only the testing is yours.** Its testing hours are priced on its size as for any task. With `tester = "owner"`, they enter your sequence when the holder's part ends, first among the work of its release; with `tester = "others"`, they are a validation; with `test_ratio = 0`, the task is delivered when the holder's part ends. On the demo, `T001`, held by `hermes`, counts `2.8 h + 3 h`: half a day for Hermes, the testing of a size-3 task for you.
- **Concurrent work never overlaps.** Work that touches the same zone as held work, or excludes it, starts only once the held task is delivered, review included, since a claim lasts until its pull request is merged. On the demo, `T002 ETA on the tracking page` touches `apps/web/tracking/`, which holds `T001`'s `apps/web/tracking/map/`: its bar starts where `T001`'s testing ends.
- **Parallelism stops at the current release.** Releases follow each other ([ADR-0043](../adr/0043-keep-releases-in-their-declared-order.md)), and the forecast never plans workers nobody launched: only claimed tasks run beside you. A task of a later release that someone holds still runs now, warned `Started out of order`; unclaimed work stays yours, in sequence, so dates only get shorter once others claim tasks.

Hover a held bar to see who holds it: its tooltip ends with `Held by agent 5d2e7b10` for an agent — the session key shortened to eight characters, as on the cards, the whole key on hover — or `Held by Hermes` for a person named in the node's directory. Nothing else marks it: there is no lane per worker and no label on the bar.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/gantt-held-dark.webp">
  <img alt="Gantt of hermes/express, the tooltip of courier-app#T002 ending with Held by agent 5d2e7b10" src="../images/gantt-held-light.webp">
</picture>

## What you can do

- Choose the node in the header, and fold the tree to just that node or include its sub-nodes.
- Filter rows to the warning you clicked: the chip toggles, and only the rows it flags stay.
- Toggle the **R E S T** levels (releases, epics, stories, tasks) to hide a level of the hierarchy.
- Navigate the timeline: `Today`, step earlier or later, zoom in and out.
- Click a task's, story's or epic's row to open it in the item preview.
- Drag the grip on the left of a row's label to reorder it among its siblings (same parent, same release); `Alt+↑` / `Alt+↓` do the same from the keyboard. Dropping it elsewhere is refused with a reason when it would change kind, release or parent.
- Stretch the right edge of a task's bar to change its size: it snaps to the next size of the node's `[estimates]` and shows the hours that size prices before you let go; `+` / `-` on a focused bar step it by one size. Refused when the task is done or has no size to change.
- Click the arrow at either end of an out-of-view bar to scroll the timeline to it.
- Unfold a column of unscheduled work to see its items and open one; fold it back to a tab.

## From the command line

```sh
ariane roadmap hermes/express
ariane roadmap hermes/express --release 2.4
ariane roadmap hermes/express --json
```

Prints the same forecast as text: the carrier node, each release with its epics, stories and tasks indented, their hours left, span and `MISSED` flag, then the unscheduled work and the warnings by kind. The text does not name who holds a task; `--json` gives every piece of work its `worker`, `owner` or the `claimed_by` of work held by someone else.

## See also

- [Releases](releases.md) — declare, order and close the releases shown here.
- [Calendar](calendar.md) — the calendar this page turns into dates; the banner shown when no calendar covers the node links there.
- [Node settings](node-settings.md) — the sizes this page turns into bar widths.
- [Epics](epics.md), [Stories](stories.md) — the items grouping the tasks shown here.
- [`SPEC.md` §3](../../SPEC.md#3-forecast) — how the forecast is computed.
- [Kanban](kanban.md) — claiming a task, and the zones that make two tasks concurrent.
- [ADR-0025](../adr/0025-estimate-in-hours-of-focused-work-per-node.md), [ADR-0026](../adr/0026-keep-the-work-calendar-personal.md), [ADR-0028](../adr/0028-compute-the-forecast-in-one-place.md), [ADR-0042](../adr/0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md), [ADR-0043](../adr/0043-keep-releases-in-their-declared-order.md), [ADR-0044](../adr/0044-forecast-work-held-by-others-beside-the-owners-sequence.md).
