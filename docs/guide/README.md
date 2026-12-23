# Guide

Every screen of the Ariane interface, what it shows and what you can do on it. The screenshots are taken on the demo — the workshop of Daedalus, an independent developer — which `ariane demo` serves from a temporary directory, so every example here can be tried without content of your own.

```sh
ariane demo --open
```

## The node picker

The node in the header scopes every screen (`?node=`). Its picker draws the nodes as a tree, each with its count of items: click a name to choose it, click the chevron in front of a node to fold or unfold its sub-nodes. With the keyboard, Up and Down move, Right unfolds then steps into the sub-nodes, Left folds then steps back to the parent, Enter chooses, and typing the start of a name jumps to it, unfolding what hides it. The folded levels are remembered in this browser; the branch of the chosen node always opens unfolded. The same picker chooses a node in [Settings › Node](node-settings.md), when pinning a node on the [Dashboard](dashboard.md) and when adding a route in [Proxy](proxy.md).

## Home

- [Dashboard](dashboard.md) — the pinned nodes: their progress, quick wins and blockers, and how many questions wait for your answer.

## Tasks

- [List](task-list.md) — every task of a node, sortable and searchable.
- [Kanban](kanban.md) — the tasks across the node's workflow.
- [Size × impact](size-impact.md) — what is cheap and worth it.
- [Backlog](backlog.md) — the work not planned yet.

## Roadmap

- [Gantt](gantt.md) — releases, epics, stories and tasks on the dates of the forecast.
- [Releases](releases.md) — declare, order and close releases.

## Items

- [Epics](epics.md) — large pieces of work that group stories.
- [Stories](stories.md) — what a persona gets, grouping tasks.
  - [Roles and personas](roles.md) — the roles, rights and personas stories are written for, where a node turns them on.
- [Questions](questions.md) — decisions put to someone, with their options.
- [Reflexions](reflexions.md) — the reasoning behind a choice, open, on trial or settled.
- [Ressources](ressources.md) — the durable rules and references of a node.

## The repository and the machine

- [Health](health.md) — what breaks the specification, and how to repair it.
- [Repository](repository.md) — the content repository's git state.
- [Files](files.md) — the node's host repositories, read-only, where pointers of items lead.
- [Proxy](proxy.md) — local names for the interface and the dev servers.
- [People](people.md) — the people items wait for and questions are asked to.

## Settings

- [Display](settings.md) — the theme color and the dashboard pins, versioned with the content.
- [Calendar](calendar.md) — your personal work calendar, which turns hours into dates.
- [Node](node-settings.md) — a node's description, the kinds of items it uses, its sizes, and what it declares and inherits.

The rules behind each screen are in the [specification](../../SPEC.md) and the [design decisions](../adr/).
