# Dashboard

The home screen: the nodes you pinned, each with its progress, quick wins and blockers, and how many questions wait for your answer.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/dashboard-dark.webp">
  <img alt="The dashboard: pinned nodes with their progress, quick wins and blockers" src="../images/dashboard-light.webp">
</picture>

## What it shows

- A one-line **banner** above the cards, when at least one open question is asked to you: « N questions waiting for you · B blocking — O outside pinned nodes ». B, in red, counts those that block an item; O those under no pinned node that shows a questions badge. It does not show when there is none. *You* are the `owner` of the machine's configuration (`ariane config set owner <handle>`); until it is declared, while some question is open, a one-line note says how to declare it. The demo declares `daedalus`.
- One card per pinned node: its path (`daedalus/talos`), its live item count, how many tasks are held and how many anyone may take, and the date of its last movement, a **questions badge** next to the path — « ? n · b blocking », the open questions asked to you in the node and its sub-nodes, violet, red when one of them blocks an item, absent when there is none or when the node switches questions off — a collapsible **About** with the node's description, a bar of its items by status category, and two short lists — **Quick wins** (an epic, or work outside any epic, of high impact and at most two weeks of the node's calendar left, not closed — the highlighted cells of the [size × impact matrix](size-impact.md)) and **Blockers** (category blocked) — three each, a held one showing its holder.
- A placeholder, instead of cards, when nothing is pinned yet.

## What you can do

- Click the banner to open the [Questions](questions.md) page on your open questions, across every node.
- Click a card's questions badge to open the same list scoped to that node and its sub-nodes.
- Click a card's node path to open that node's task list.
- Click a card's gear to open [Settings › Node](node-settings.md) on that node: its description, its features and what it declares in its `node.toml`.
- Open **About** to read the node's description.
- Click **Edit** to drag cards into a new order, pick a node from "Pin a node…" and **Pin** it, remove a pinned card from its toolbar, then **Save** or **Cancel**.

## From the command line

The pinned nodes live in the content's own settings:

```sh
ariane demo
# ariane demo: the workshop of Daedalus, written to <path>; it is removed when the demo stops
ariane settings --repo <path>
#   dashboard.pinned  hermes/express, daedalus/icarus-wings, minos/labyrinth, delphi/oracle-api, daedalus/talos
ariane settings --repo <path> set dashboard.pinned hermes/express,daedalus/talos
```

The questions the banner counts are `ariane questions --all --asked-to <handle> --status open`. On the demo, `ariane questions --all --asked-to daedalus --status open` gives the question Minos asks about the labyrinth's floor.

## See also

- [Task list](task-list.md), [Kanban](kanban.md), [Size × impact](size-impact.md), [Backlog](backlog.md) — the screens a card's node path opens.
- [Questions](questions.md) — the full list the banner and the badges count.
- [Display settings](settings.md) — the theme, saved with the pins in `settings.toml`.
- [Node settings](node-settings.md) — what a card's gear opens.
- [SPEC.md §1.3](../../SPEC.md) — `size`, `impact` and the quick-win rule.
- [ADR-0031](../adr/0031-record-pending-decisions-as-questions.md) — why a pending decision is a question, not a task.
- [ADR-0037](../adr/0037-surface-waiting-questions-as-dashboard-badges.md) — why the dashboard counts the questions instead of listing them.
