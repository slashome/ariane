# ADR-0036 — Gather a node's settings in a Settings section, and personas under Stories

- **Status:** Accepted
- **Date:** 2026-12-04
- **Concerns:** SPEC §1.5, §2; [ADR-0012](0012-serve-the-interface-from-the-binary.md), [ADR-0015](0015-name-whom-an-item-waits-for.md), [ADR-0018](0018-name-the-personas-a-story-is-written-for.md), [ADR-0025](0025-estimate-in-hours-of-focused-work-per-node.md), [ADR-0026](0026-keep-the-work-calendar-personal.md), [ADR-0035](0035-switch-features-on-per-node.md)

## Context

What a node declares in its `node.toml` was edited in four places, or none: what sizes cost under *Roadmap › Settings*, next to the personal work calendar; the releases under *Roadmap › Releases*; the people and the personas in two tabs of *People*; the routes under *Proxy*. The description, the workflow, the fields, the changelog and the tracker had no screen. Features ([ADR-0035](0035-switch-features-on-per-node.md)) needed one more place.

Setting a node is rare: once when it is created, then now and then. Working with personas is not: they are what stories are written for. Two questions settled where each goes: slashome/ariane#Q8 (answered `settings-section`) for the node, slashome/ariane#Q7 (answered `stories-section`) for the personas.

## Decision

> **Settings becomes a section of three pages — Display, Calendar, Node — and Stories a section of two — List, Personas.**

1. **Settings › Display** is the former *Settings* page: the theme and the dashboard pins of `settings.toml`.
2. **Settings › Calendar** is the whole personal work calendar, busy slots included, moved out of *Roadmap › Settings* ([ADR-0026](0026-keep-the-work-calendar-personal.md)). The node chosen in the header still decides whose blocks are drawn as one's own.
3. **Settings › Node** sets one node, chosen with a picker bound to the header's node, the same `?node=` that scopes every page. Its tabs:
   - **General:** the description, in Markdown, and the features, each `on`, `off` or `inherit` with the resulting value and where it comes from; then what the node inherits, and from where.
   - **Sizes:** the `[estimates]` editor, moved from *Roadmap › Settings* ([ADR-0025](0025-estimate-in-hours-of-focused-work-per-node.md)).
   - **Releases:** the list in delivery order and where it is declared, with a link to *Roadmap › Releases*, which stays where releases are planned.
   - **People:** who the node's items may wait for, with where each is declared; edited in *People* ([ADR-0015](0015-name-whom-an-item-waits-for.md)), which keeps its page.
   - **Personas,** only where `stories.personas` is on: the same editor as *Stories › Personas*.
   - **Routes:** the node's local names, with links to open them; edited in *Proxy*.
   - **Workflow, Tracker, Fields, Changelog:** shown, not edited yet.
   
   The gear of each node card of the dashboard opens this page on that node. Writes go through `PATCH /api/nodes` for the description and features, and through the existing endpoints for the rest; each writes the node's own `node.toml` at once and never commits.
4. **Stories › Personas** lists the personas that apply to the chosen node, its own and those it inherits, each with the stories written for it; a persona is added, renamed — the stories rewritten — or removed there, and an inherited one is edited in the node that declares it. With every node shown, it lists the personas of each node where they are on. The entry is hidden where `stories.personas` is off, and the page offers to switch it on. The *Personas* tab of *People* is gone.
5. **Old addresses redirect:** `/roadmap/settings` to `/settings/calendar`, `/settings` to `/settings/display`, `/people?tab=personas` to `/stories/personas`, keeping the node scope.

> **Amended 2026-12-28: the menu is grouped under fixed titles** ([ADR-0047](0047-group-the-menu-under-fixed-titles-ordered-by-use.md)). The sections no longer fold: the main menu is Home, then EXECUTION (Tasks, Roadmap, Epics, Stories › List, Roles), DESIGN (Questions, Reflexions), VISION (Vision) and REFERENCES (Ressources, Files), titles that link nowhere, two levels at most. The system part, Settings › Display, Calendar and Node included, is unchanged. Not implemented yet.

> **Amends ADR-0018** (its amendment of 2026-10-26: the *Personas* tab of *People* becomes *Stories › Personas*), **ADR-0025** (what sizes cost is set in *Settings › Node › Sizes*) and **ADR-0026** (the calendar's view is *Settings › Calendar*).

## Consequences

- A node's configuration reads in one page, inherited values marked, and the description is no longer edited by hand only.
- *Roadmap* is about the plan again: the Gantt and the releases; the calendar, personal, sits with the other personal settings.
- Some editors live in two places — personas in *Stories* and in the node's tab, people in *People* and summarised in the node's tab — through one shared component, so the behaviour cannot drift; people and routes are summarised, not duplicated.
- Read-only tabs set an expectation the interface does not meet yet: the workflow, the tracker, the fields and the changelog are still edited in `node.toml`.
- Personas are one click deeper for a node that uses them, and gone from the menu of one that does not.

## Alternatives considered

### A *Node* page of its own in the System zone

Every tab above, under an entry *Node* beside *Settings*. Rejected by the owner: setting a node is rare, and a menu entry for something rare competes with the screens used daily; with *Settings* a section, the node's page sits with the other settings.

### A long page without a menu entry, opened from a dashboard card

Light menu, but hard to find without a pinned card, and the page grows with every table.

### A minimal page with links to the existing screens

Little work, nothing moves; the scattering stays, and the page is a list of links.

### Personas as a plain entry under Stories, or a tab of People kept

A flat entry beside *Stories* keeps one click less, but adds an entry at the top level that disappears and reappears with the node; the tab of *People* sits in the technical zone, whose picker only offers the nodes with a tracker, while a persona serves to write stories, not to wait for someone.

## Revisit if

- The read-only tabs become editors, at which point their writers follow the pattern of `[estimates]` and features: one command, one endpoint, the node's own file.
- People are routinely edited per node rather than per tracker, which would move their editor into the node's tab as personas moved.
- The menu grows a third section that disappears with features, making the hidden entries confusing rather than restful.
