# ADR-0034 — Take recurring busy slots out of the work calendar

- **Status:** Accepted
- **Date:** 2026-12-04
- **Concerns:** SPEC §2, §3.4, §4; question `slashome/ariane#Q5`; task `slashome/ariane#T166`; extends [ADR-0026](0026-keep-the-work-calendar-personal.md) and the timeline of [ADR-0028](0028-compute-the-forecast-in-one-place.md); versioning under [ADR-0009](0009-migrate-content-with-versioned-migrations.md)

## Context

The calendar of ADR-0026 only knows weekly blocks of work per node. The owner's evenings are not free every week: boxing on Tuesday and Thursday 19:00–22:00, philosophy one Friday in two, 19:00–22:00, from 2026-12-11. These commitments are about the person, not a project: every node's evening blocks lose them. Writing them as holes in each node's blocks is wrong twice: a block is weekly, so a slot one week in two cannot be expressed at all, and the same evening would have to be repeated in every node that works evenings. `slashome/ariane#Q5` settled the shape: one global list in `calendar.toml`, with a recurrence and an anchor date, and a block that overlaps it is cut, not refused.

## Decision

**`calendar.toml` gains a root list `busy` of recurring slots that every node's blocks lose.**

1. **Form.** Each entry is `{ days, from, to, label?, every?, since? }`. `days`, `from` and `to` follow the rules of a block: days `mon` to `sun`, `HH:MM`, `to` after `from`, never across midnight. `label` is free text. `every` is a whole number of weeks, `1` or more, `1` by default. `since` is a date `YYYY-MM-DD`; it is required when `every` is above `1` and optional otherwise.
2. **When a slot applies.** On its days, on dates not before `since`, in the weeks whose distance to the week of `since` is a multiple of `every`. Weeks start on Monday and are counted on the calendar's civil dates, so a change of offset (summer time) never shifts them.
3. **Effect on the forecast.** The timeline lays out each day's blocks without the time any slot applying on that date takes; the rest of a block is worked as before, at its `focus`. A slot is global: it applies to every carrier.
4. **Effect on weekly hours.** A week has no single answer when a slot repeats every two weeks, so the weekly figures — `ariane calendar`'s hours per week, the focused hours the size × impact matrix uses for a week (ADR-0033), the interface's summary — take the slots out **on average over their recurrence**: a slot every two weeks that covers three hours of blocks takes 1.5 h a week. Slots that overlap each other count each minute once. The forecast itself never averages: it works on the actual dates.
5. **Validation.** A slot out of its format, an `every` below `1`, an `every` above `1` without `since`, and a `since` that is not a date are errors. A slot that overlaps a block is not a finding: cutting blocks is its purpose. Two slots that overlap each other are not one either.
6. **Writing.** `ariane calendar set --busy "<days> <HH:MM>-<HH:MM> [every <weeks>] [since <date>] [label]; …"` replaces the list (empty clears it); it is global, refused with a node. `PATCH /api/calendar` takes `busy`, a list of `{days, from, to, label?, every?, since?}`, without `node`.
7. **No new version.** The key is optional and every existing version-1 file stays valid and means the same, so no content has to be migrated and `version` stays `1` (ADR-0009 versions what needs a migration). An older binary refuses a file that uses `busy` as an unknown key, explicitly, rather than misreading it.

## Consequences

- The real week is expressed once, for every project, including commitments that are not weekly.
- A block and a slot may now overlap on purpose, so a block's nominal hours are no longer what it delivers; `ariane calendar` prints both (`12 h of blocks − 1.5 h busy on average × focus 1 = 10.5 h`) so that the difference is never hidden.
- The weekly average is an approximation for planning in weeks; dates come from the timeline, which is exact. The two can disagree on a given week, by design.
- The average is computed over the least common multiple of the slots' `every`, capped at ten years of weeks; slots with large, coprime recurrences are averaged over that cap.
- A binary older than this change reports a calendar with `busy` as invalid until it is updated. Accepted: the calendar is personal, and the owner updates the CLI on each machine.

## Alternatives considered

### Busy slots per node

A `busy` list in each `[node."<path>"]` table. It would let a commitment cut only some projects, but the commitments of `slashome/ariane#Q5` are the person's: they would be repeated in every node that works evenings, and forgotten in the next one. Per-node exceptions remain possible later as a separate key.

### Refuse a block that overlaps a slot, as two blocks are refused

Consistent with the overlap rule of ADR-0026, and it keeps a block's hours true. It kills the point: a slot one week in two can never be avoided by weekly blocks, so the owner would have to drop the Friday evening from the blocks entirely and lose it the other week too.

### Dated exceptions instead of a recurrence

Listing each busy evening as a dated entry, like `days_off` with hours. Exact, but a commitment that runs for a year becomes 26 hand-written lines, to be extended by hand before it silently stops. `every` with `since` says the rule once.

### A new calendar version

Bumping `version` to `2` would make the change explicit for older binaries. Nothing in an existing file changes meaning, so a migration would rewrite only the version number; ADR-0009 keeps versions for changes that need one.

## Revisit if

- A commitment needs an end date, or holidays that suspend it: `until`, or exceptions, would join `since`.
- A slot must cut only some nodes: a per-node list, or a `nodes` filter on the slot.
- The weekly average misleads planning, such as a matrix column that a biweekly slot makes visibly wrong in the week that matters: weekly figures would then need the actual next weeks rather than an average.
