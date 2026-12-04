# ADR-0033 — Size in Fibonacci points, and place epics and loose work on the matrix

- **Status:** Accepted
- **Date:** 2026-12-04
- **Concerns:** SPEC §1.3, §1.5, §1.6, §4; questions `slashome/ariane#Q1`, `slashome/ariane#Q2`, `slashome/ariane#Q3`, `slashome/ariane#Q4`; tasks `slashome/ariane#T164`, `slashome/ariane#T165`, `slashome/ariane#T031`; amends [ADR-0025](0025-estimate-in-hours-of-focused-work-per-node.md) and the matrix of [ADR-0012](0012-serve-the-interface-from-the-binary.md); migration under [ADR-0009](0009-migrate-content-with-versioned-migrations.md)

## Context

Two things in the size × impact view stopped matching how the owner plans.

**The sizes are a T-shirt scale with no room above `XL`.** ADR-0025 priced `XS` to `XL` in hours of focused work (2, 4, 12, 24, 48 by default) and fixed the scale at five. A size is an order of magnitude, and the scale people already use for one is the Fibonacci sequence: its growing gaps say that a larger estimate is a rougher one. `slashome/ariane#Q3` settled it: sizes `1`, `2`, `3`, `5`, `8`, `13`, each priced in hours by `[estimates]`, `XS`→`1` … `XL`→`8`, the hours kept so that no roadmap moves, `13` at 80 h by default. The same question settled that a task needs no impact to enter `todo`, only a size; that rule stays the subject of `slashome/ariane#T031`.

**The matrix placed tasks, where the decisions are about epics.** The matrix set a task's size and impact by dropping it in a cell. But what is cheap and worth it is chosen at the level of an epic, and an epic weighs the sum of its stories (ADR-0025, amended 2026-11-13), far beyond the largest size: a column per size cannot hold it (`slashome/ariane#Q2`). At the same time a small ticket outside any epic can matter a lot, so `impact` stays allowed on every kind of work (`slashome/ariane#Q1`). And the impact of an epic is a judgment on the epic, not an aggregate of its children's (`slashome/ariane#Q4`).

## Decision

> **A size is a Fibonacci point priced in hours per node. The matrix places epics and the work outside any epic by their hours, in weeks of the node's calendar, and dragging sets the impact only.**

1. **Sizes.** `size` is `1`, `2`, `3`, `5`, `8` or `13`, an unquoted YAML integer (`size: 5`), on every kind that carries one. The `[estimates]` table keys its hours by the same points (`5 = 24`, bare or quoted in TOML), and `default` names one of them as text (`default = "3"`). The defaults keep ADR-0025's hours: `1`→2 h, `2`→4 h, `3`→12 h, `5`→24 h, `8`→48 h, and `13`→80 h; `default = "3"`.
2. **Schema version 3.** `ariane migrate` (dry run, then `--apply`) takes every item from version 2 to 3, rewriting `size: XS`…`XL` into `1`…`8` line by line, and renames the `XS`…`XL` keys of every `node.toml`'s `[estimates]`, `default` included, hours kept to the byte. A `node.toml` has no version: it is rewritten whenever its table still uses an old key.
3. **Old values are read, and reported.** Until migrated, a size or a key of version 2 reads as the size at its place, so that a tree half migrated forecasts the same hours. `doctor` reports an outdated item (`outdated_schema`), an `[estimates]` table with old keys (`legacy_estimates`), both with the remedy `ariane migrate`, and a `size` written as text or as a letter in a version 3 file, with the integer to write.
4. **What the matrix places.** Epics; stories without epic; tasks without story. A task under a story is represented by its story, a story under an epic by its epic. The impact of an item under an epic stays allowed and is ignored by the matrix. Nothing propagates the impact of children to their epic.
5. **The size axis is hours, in weeks of the calendar.** A unit is placed by its computed `estimate` (ADR-0025): its remaining hours, or all its hours when done work is shown. The columns hold at most 1 week, 2 weeks, a month (4 weeks), a quarter (13 weeks), then more, a week being the focused hours per week of the node's carrier (SPEC §2.3), else 40 hours. The backend computes the columns, where the calendar is known, and `GET /api/nodes` gives them to the interface as `matrix`.
6. **Dragging sets the impact only.** The column follows the estimate: moving a unit across means changing its size or splitting it. The tray holds the units without impact.
7. **Quick wins** are the open units of high impact in the two smallest columns, on the matrix and on the dashboard alike, decided by one function of the interface.

## Consequences

- No roadmap moves: every size keeps its hours through the migration, and a node that priced `M` at 10 h prices `3` at 10 h.
- Larger work gets a size of its own (`13`), and the gaps between points say how rough a big estimate is.
- The matrix answers the question asked of it — which epic first — and keeps room for the small high-impact ticket outside any epic. It no longer sets a size: sizing happens in the item editors, the backlog triage and the Gantt.
- The columns depend on the personal calendar, so the same epic sits in a different column for two people with different blocks. That is intended: "two weeks" is two weeks of the reader's time.
- Every reader of a size — the forecast, the filters (`size:>3` compares numbers), the editors, the JSON — changes type, from text to integer. Agents reading `ariane tasks --json` see numbers.
- One more migration to keep forever (ADR-0009), and one more legacy reading in `[estimates]` until the floor is raised.

## Alternatives considered

### Keep `XS`–`XL` and add `XXL`

The smallest change. But a T-shirt scale has no natural next step, and it keeps a vocabulary that says nothing about the ratio between sizes; Fibonacci points are already the planning poker scale the owner thinks in (`slashome/ariane#Q3`).

### Put the epic's own provisional size on the size axis

The column would be a size, as before. But an epic split into stories ignores its own size (ADR-0025), so the matrix would place it by a number nothing else reads, and one that drifts from the sum of its stories as they are written (`slashome/ariane#Q2`).

### Fixed hour columns everywhere

Simpler, and independent of the calendar. But "40 hours" means a week for one person and a month for another; reading weeks of the node's own calendar makes the column say what it is for. The fixed hours stay as the fallback without a calendar.

### Derive an epic's impact from its children

It would fill the matrix at once. Rejected by `slashome/ariane#Q4`: the impact of an epic is decided by thinking about the epic, and a mechanical maximum or average would hide that the decision was never taken.

## Revisit if

- A measured velocity exists: the hours of each point would then come from it, and the columns from the velocity rather than from the calendar.
- Sizes above `13` are asked for often: work that large is an epic to split, and the scale should say so rather than grow.
- The matrix is used to size work again rather than to choose it: dragging would then need to write a size, and the columns to be sizes.
