# Releases

A board of the node's releases, in delivery order, to plan epics, stories and tasks into them and close the ones that are delivered.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/releases-dark.webp">
  <img alt="Releases board of hermes/express: backlog, 2.3 closed, 2.4 and 3.0 with target dates" src="../images/releases-light.webp">
</picture>

## What it shows

- One column per release of the node, in delivery order, plus a **Backlog** column of open items not planned in any release; a parking release (never scheduled, never closed) sits after the scheduled ones, with a dashed border.
- Each card: the item's id, title, its E/S/T kind marker, its size and hours, impact and priority, and any tracker reference (`monday:…`).
- Each open column's header: its `target` date (editable), the hours left and when the forecast ends it, and its done/open counts.
- A closed column shows `Closed <date>` and its done count instead.
- When the node inherits its release list from an ancestor, a notice says so and links to that ancestor, whose list is the one that actually changes.

## What you can do

- Drag a card from the backlog into a release column, between columns, or back to the backlog: it writes the item's `release`, or clears it.
- Filter the backlog: **Unplanned** (no effective release) or **All open**, by kind (epic/story/task), by `type`, or by text.
- **New release**: name it, place it (first, last, or after a given release), and give it an optional target date.
- Edit a release's target date inline in its column header.
- Open a release's menu (`⋯`) to: **Rename…** (rewrites every item that names it), **Move left** / **Move right** in the delivery order, mark it **parking** or schedule it again, **Close release…**, or **Remove** it (refused while an item still names it).
- **Close release…** opens a preview: the open work still in it (blocked unless you turn on **Carry it over to** the next release), what will move under `archives/` with its rewritten links, what stays outside archives and why, and the raw changelog entry, with a button to copy it.
- Click a card to open the item in the preview pane.

## From the command line

```sh
ariane release add hermes/express 2.5 --target 2027-03-15
ariane release move hermes/express 2.4 --after 2.3
ariane release assign hermes/express#T020 2.4
ariane release set daedalus/icarus-wings plus-tard --parking
ariane release set hermes/express 3.0 --depends-on hermes/express/courier-app@1.4
ariane release close hermes/express 2.3 --dry-run
ariane release changelog hermes/express 2.3
```

`hermes/express` plans `2.3` (closed), `2.4` (target missed) and `3.0`, which waits on `courier-app`'s `1.4` before any of its own work starts. `daedalus/icarus-wings` plans `0.8` (closed), `0.9`, `1.0` and the parking `plus-tard`, which never schedules and never closes.

## See also

- [Gantt](gantt.md) — the same releases on a timeline, with their forecast dates.
- [Calendar](calendar.md), [Node settings](node-settings.md) — the calendar and the sizes behind the hours shown here; the Releases tab of Settings › Node sums up a node's releases and links here.
- [Backlog](backlog.md) — the open work not planned yet, listed rather than boarded.
- [`SPEC.md` §1.5](../../SPEC.md#15-nodetoml) ("Releases", "Changing releases", "Closing a release", "Changelog entry").
- [ADR-0023](../adr/0023-plan-by-releases-declared-in-order-per-node.md), [ADR-0029](../adr/0029-close-a-release-in-node-toml-and-give-its-changelog.md), [ADR-0030](../adr/0030-let-a-release-depend-on-releases-of-other-nodes.md).
