# ADR-0047 — Group the menu under fixed titles ordered by use

- **Status:** Accepted
- **Date:** 2026-12-28
- **Concerns:** SPEC §1.5; amends [ADR-0036](0036-gather-node-settings-in-a-settings-section.md); builds on [ADR-0035](0035-switch-features-on-per-node.md) and [ADR-0046](0046-name-a-nodes-vision-and-where-its-product-documents-live.md)

## Context

The left menu of the interface (`web/src/widgets/sidebar/ui/sidebar.tsx`) lists its entries in the order they were built: Home, Tasks, Roadmap, Epics, Stories, Reflexions, Questions, Ressources, Files, then the system part. Each section folds, and the folded state is remembered per browser. Three things went wrong with it:

- **The order says nothing.** What is used every day (tasks, the roadmap) sits beside what is opened once a week (ressources, files), with no line between execution, thinking and reference. Questions, a decision to make, comes after Reflexions, the reasoning that leads to one.
- **Folding hides what one looks for.** A section folded weeks ago is still folded; its entries are found by unfolding sections one by one.
- **The vision has no entry.** [ADR-0046](0046-name-a-nodes-vision-and-where-its-product-documents-live.md) gives a node a vision; the menu has nowhere to put it that would not be one more flat entry.

The menu already adapts in one way: an entry whose kind a node switches off disappears ([ADR-0035](0035-switch-features-on-per-node.md)). That is the only adaptation the owner wants to keep: a menu that rearranges itself breaks the memory of the gesture, the hand that goes to the same place without reading.

## Decision

> **The main menu is a fixed list under group titles that do not fold, ordered by how often they are used, two levels at most. Only the feature switches hide entries; a group whose entries are all hidden disappears with its title.**

1. **The groups, in this order**, their titles in English like the rest of the interface:
   - **Home** — Dashboard, then the pinned nodes;
   - **EXECUTION** — Tasks › List, Kanban, Size × impact, Backlog; Roadmap › Gantt, Releases; Epics; Stories › List, Roles;
   - **DESIGN** — Questions; Reflexions › Board, Journal;
   - **VISION** — Vision;
   - **REFERENCES** — Ressources; Files;
   - then the **system part**, unchanged: Health, Repository, Proxy, People, Settings › Display, Calendar, Node.
2. **Titles are labels, not buttons.** A group title does not fold, carries no count and links nowhere. Within a group an entry may hold sub-entries (Tasks › List), never a third level. The folded state of the current menu, and its key in the browser's storage, go away.
3. **Vision** opens the vision of the node in the header (ADR-0046): a ressource opens as its item, previewed on the Ressources page; a document opens in Files on its path. The entry is hidden when the node has no `vision`, and when every node is shown, since no single vision applies.
4. **What hides an entry:** a feature switched off (ADR-0035), and for Vision, the absence of a vision. Nothing else: no pins, no entries promoted by use, no order learnt from clicks. A group whose every entry is hidden disappears with its title, so a node with tasks only shows Home, EXECUTION with Tasks and Roadmap, REFERENCES with Files, and the system part.

> **Amends ADR-0036**: the Settings section keeps its three pages in the system part, and the Stories section its two entries, now under EXECUTION.

All of the above is **not implemented yet**: until it is, the menu keeps its present order and folding.

## Consequences

- The menu reads as the work does: doing, deciding, the reason for it all, what to refer to. An entry is always in the same place for a given node, so the hand finds it.
- Every entry is visible at once: nothing to unfold. The cost is height — the menu is longer than with folded sections, and on a small screen it scrolls.
- The owner loses the choice to fold a section never used; the feature switches are the way to remove it, per node, for everyone reading that node.
- Titles in capitals inside the main zone are a new visual element, to be styled with the theme's tokens like the rest; the Home title keeps its case, being a place rather than a category.
- The VISION group holds one entry. It is a group for what it says, not for its size, and grows when other product documents get an entry.

## Alternatives considered

### Pinned entries at the top

The owner pins the screens they use most. It moves entries from one place to another as pins change, so the hand learns two places for one screen; the dashboard already pins nodes, and a second kind of pin in the same menu is one more thing to explain.

### An adaptive menu, ordered by use

Entries move up as they are used. It breaks the memory of the gesture by design: the entry clicked yesterday is not where it was last week, and two machines with different histories show two menus.

### Keep folding sections

Familiar, and shorter. It is the second failure of the current menu: a section folded long ago hides what is looked for, and the folded state, kept per browser, differs between machines.

### A third level (EXECUTION › Tasks › Kanban as a nested group)

Lets every group fold into its sections. Each level adds a click or an indent; three levels in a 15-rem column leave the labels truncated, and nothing in the current menu needs it.

## Revisit if

- A group grows so long that the menu scrolls on an ordinary laptop screen, and folding becomes cheaper than scrolling.
- A group stays empty for most nodes, so that its title is noise more often than a landmark.
- Another kind of adaptation becomes necessary — a role that sees fewer screens — which would be a rule of the reader, not of use, and could stay predictable.
