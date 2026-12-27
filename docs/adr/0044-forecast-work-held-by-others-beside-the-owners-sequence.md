# ADR-0044 — Forecast work held by others beside the owner's sequence

- **Status:** Accepted
- **Date:** 2026-12-27
- **Concerns:** SPEC §2.3, §3.1–§3.6; question `slashome/ariane#Q12` (answered `parallel-workers`); epic `slashome/ariane#E012`, story `slashome/ariane#S050`, task `slashome/ariane#T194`; amends [ADR-0025](0025-estimate-in-hours-of-focused-work-per-node.md), [ADR-0026](0026-keep-the-work-calendar-personal.md), [ADR-0028](0028-compute-the-forecast-in-one-place.md) (§3 superseded in part), [ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md), [ADR-0043](0043-keep-releases-in-their-declared-order.md)
- **Depends on:** [ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md) (`claimed_by`, held, concurrent), [ADR-0043](0043-keep-releases-in-their-declared-order.md) (releases follow each other), [ADR-0030](0030-let-a-release-depend-on-releases-of-other-nodes.md) (delivered), [ADR-0013](0013-define-the-configuration-schema-in-code.md) (the `owner` of `config.toml`)

## Context

[ADR-0028](0028-compute-the-forecast-in-one-place.md) §3 schedules "one person, sequential": every open piece of work takes the owner's hours, one after the other, on the carrier's blocks ([ADR-0026](0026-keep-the-work-calendar-personal.md)). [ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md) lets anyone claim a task — an agent as `agent:<session>[/<agent>]`, a person by their handle, such as a colleague `daedalus` — and work on it at the same time as the owner, on any machine. The forecast does not know it: a held task is put at the head of the owner's sequence and charged all its hours (`src/forecast/schedule.rs`, `sequence_key`), so the more others work, the more wrong the dates are. `slashome/ariane#Q12` was answered `parallel-workers`: the forecast must model work running in parallel.

What the forecast can know, and what it cannot:

- **Who works on what is written only for claimed tasks.** Agents claim a task when they take it (`ariane next --claim`, `ariane claim`), and so do people. Nothing in the tree says how many agents the owner will launch next week, nor which future task a colleague will take. Agents are launched by the owner, when the owner works.
- **Only the owner has a calendar.** The calendar is personal and never shared ([ADR-0026](0026-keep-the-work-calendar-personal.md)): an agent session has no hours of its own, and a colleague's hours are not in the owner's file.
- **Sizes are hours of the owner's focused work** ([ADR-0025](0025-estimate-in-hours-of-focused-work-per-node.md), [ADR-0033](0033-size-in-fibonacci-points-and-place-epics-on-the-matrix.md)). How long an agent or a colleague takes on a task bears no measured relation to them yet. The dated history of status changes (`slashome/ariane#T072`, `#T073`, `#T208`) will make it measurable; the reflection `slashome/ariane#R022` tracks that.
- **The owner's part of someone else's task is the review.** The owner reviews others' work where they review at all; on nodes where they do not, they already set `test_ratio = 0` in `[estimates]` ([ADR-0025](0025-estimate-in-hours-of-focused-work-per-node.md) §5). No new notion is needed to say how much of another's task falls on the owner.
- **Concurrent tasks must not run together**, and a claim lasts through review, since the pull request is not merged until then ([ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md) §2, §4).
- **Releases follow each other** ([ADR-0043](0043-keep-releases-in-their-declared-order.md)): no work of a release starts before the releases above it in its list are delivered.

## Decision

> **A task claimed by anyone but the owner is held work: it starts now, beside the owner's sequence, lasts half a working day of the carrier, and leaves the owner only its testing. Every other piece of work is the owner's, in sequence, as before. Concurrent work never overlaps in time, review included. Without such a claim and without concurrency keys, the forecast is exactly the one of ADR-0028.**

1. **Held work.** A piece of work is **held by another** when it is a task whose `claimed_by` names anyone but the owner — an agent, `agent:<session>` or `agent:<session>/<agent>`, or a person's handle other than the owner's — and whose status is in the `in_progress` category outside the `testing` stage. The owner is the `owner` of `config.toml` ([ADR-0013](0013-define-the-configuration-schema-in-code.md)), the identity the CLI writes for a person's claim; when it is not set, every claim is another's. Nothing else is held work: there is no number of workers, no `workers` setting and no option to simulate them. Unclaimed work, and work the owner claimed, is the owner's, as before. A task held by another that is in the `testing` stage, `waiting` or `blocked` keeps today's rules for that state: the holder's part is over or suspended, and what is left is testing or a validation.
2. **Its duration.** The holder's part of the task lasts a fixed **half working day of the carrier**, whatever the task's size and whoever holds it: half of the carrier's focused hours per working day, a working day being a weekday on which the carrier has at least one block, and the hours per week those of SPEC §2.3 (busy slots taken out on average) times `focus`. Laid on the blocks, that many focused hours cover half of an average day of blocks, in wall-clock time within the blocks: four hours on `hermes`'s `mon-wed 09:00-17:00`, ninety minutes on a node whose blocks are three-hour evenings. It is read in the carrier's blocks because agents run when the owner launches them, during the owner's work, and the owner has no calendar for a colleague; it is measured, like a validation by others, in the carrier's focused hours without taking any of the owner's. Without a carrier the forecast has no days: the holder's part lasts **4 hours** (half of an eight-hour day), in the same relative hours as the rest. This default stands until velocity is measured per kind of worker (`slashome/ariane#R022`).
3. **Its start, and what it ignores.** Held work starts **now** and comes first: its holder is on it. Like work handed to someone, it ignores its dependencies and its release's waits ([ADR-0030](0030-let-a-release-depend-on-releases-of-other-nodes.md) §4, [ADR-0043](0043-keep-releases-in-their-declared-order.md) §4): it was available when it was claimed, and the forecast does not move work that is running. Started in a release that waits for an undelivered one, it is still warned `started_out_of_order`.
4. **The owner's share is the testing.** The task's testing hours are those of its node's `[estimates]`, priced on the task's size as for any task ([ADR-0025](0025-estimate-in-hours-of-focused-work-per-node.md) §5); its own hours of work are **not** charged to the owner. With `tester = "owner"`, the testing enters the owner's sequence when the holder's part ends, first among the work of its release, like work at the `testing` stage ([ADR-0043](0043-keep-releases-in-their-declared-order.md) §4). With `tester = "others"`, it is a validation from the end of the holder's part. With `test_ratio = 0` the task is delivered when the holder's part ends. Its delivery, the end of its testing or validation, is what its dependents, its release and its concurrent work wait for.
5. **Concurrent work never overlaps.** Two pieces of work concurrent by zone or by pair ([ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md) §2) are never in progress at the same time in the forecast: a piece of work does not start before every concurrent piece placed earlier is **delivered** — its testing and its validation by others included, since a claim and its zones last through review. Held work is placed first, so the owner's work concurrent with a task held by another, or with a task in the `waiting` category, waits for its delivery. Two held tasks concurrent with each other — written by hand, which `doctor` warns as `concurrent_claims` — are both running: neither is moved.
6. **Each piece of work names its worker.** The forecast's result gives every piece of work a `worker`: `owner`, or the `claimed_by` of work held by another. For held work, its work segment is the holder's and its testing segment, with `tester = "owner"`, the owner's; `sequence`, the place in the owner's sequence, is that of its testing, `null` when the owner has no part in it. How the interface draws workers is left to `slashome/ariane#T196`. (Amended below: the tooltip only.)

   > **Amended 2026-12-27: the Gantt names a holder in its bar's tooltip only** (`slashome/ariane#T198`, which absorbs the dropped `#T196`, by the owner's decision). The bar of work held by another keeps its place and its colours; its tooltip adds `Held by <holder>` — an agent by its shortened key, as on the cards, its whole key on hover, a person by their name in the node's directory. No lane per worker, no label on the bar, no new view, and the text of `ariane roadmap` does not name workers: its `--json` carries `worker`. The owner chose the smallest drawing over a lane per worker or a view per worker: held work is half a day beside one sequence, and who holds it is a detail of the bar, read on demand.
7. **The single-owner forecast is the base case.** In a tree where no task in the `in_progress` category is claimed by anyone but the owner and no task carries `touches` or `excludes`, the forecast is exactly that of [ADR-0028](0028-compute-the-forecast-in-one-place.md) as amended: same order, same moments, same warnings. Dates get shorter as others claim tasks, and only then.
8. **The work-held-by-another fix is part of this.** What `slashome/ariane#T197` was to do as a stopgap — a task held by another is not the owner's, the owner's concurrent work waits for it — is rules 1 to 5, implemented by `slashome/ariane#T195`; T197 is merged into it.

Implemented by `slashome/ariane#T195` (engine and JSON) and `#T198` (the Gantt's tooltip, tests, screenshots, guides; `#T196` was dropped into it).

## Consequences

- Dates follow what others actually hold: a release whose tasks are claimed by agents or colleagues ends sooner, by the owner's hours they no longer take, as soon as the claims are pushed. Nothing has to be declared about workers, and a tree without such claims forecasts exactly as before.
- **The forecast does not anticipate workers.** Work nobody else has claimed yet is the owner's, in sequence, so a release the owner means to hand to five agents tomorrow shows the owner's dates today. The forecast is pessimistic by design until claims exist.
- **Parallelism stays capped by the release order.** [ADR-0043](0043-keep-releases-in-their-declared-order.md) holds: others work beside the owner only on work that is ready in the current release, or in another node's list pooled on the same carrier. A task of a later release can be running beside the owner only because someone claimed it — the forecast places it now and warns `started_out_of_order` —; it never plans workers ahead into a release that waits.
- **Half a day is a guess, the same for every task and every holder.** A size-13 task held by an agent forecasts like a size-1 task, and a colleague's week-long task like an afternoon. Until velocity is measured, long held tasks are forecast too short; their dependents, their release and their concurrent work inherit the error. The owner's testing, priced on the size, keeps the owner's part proportionate.
- **A colleague is forecast on the owner's calendar.** Their half day is half of the owner's working day on the carrier, laid on the owner's blocks: a colleague working other hours, or part time, is forecast as if they kept the owner's. The owner's calendar is the only one the forecast reads.
- **Review becomes the owner's bottleneck where they review.** With `tester = "owner"` every task held by another brings its testing into the owner's sequence, first in its release: many agents mean an owner's sequence made of reviews. That is the real cost on such a node; `test_ratio = 0` on nodes the owner does not review removes it.
- **Without `owner` in `config.toml`, the owner's own claims leave the sequence too.** The forecast cannot tell them from a colleague's, and treats them as another's. Setting `owner`, which a person's claim already requires ([ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md) §1), fixes it.
- **Concurrency now moves dates.** A tree that uses `touches` or `excludes` sees the owner's work wait for the delivery of concurrent work, validation by others included, even without any claim: correct by ADR-0042, but a change for trees that already wrote those keys.
- `WorkPlan` gains `worker`, and `sequence` no longer numbers every piece of work: readers that assumed it did must read `worker`.

## Alternatives considered

### A declared number of agents per carrier (`agents = 3` in `calendar.toml`)

N lanes, filled from the forecast's order, so dates shorten before any claim. Rejected by the owner: the number is a guess that changes from one day to the next, the forecast would assign work to agents nobody launched, and its dates would read as a plan the owner never made. Claims are the only fact.

### A number of workers in `node.toml`, or a `--workers` option on `ariane roadmap`

Shared with the team, or never recorded. The first repeats the capacity in `node.toml` that [ADR-0026](0026-keep-the-work-calendar-personal.md) rejected; the second gives the interface no stable value, and both still invent assignments.

### Only agents' claims leave the owner's sequence

Agents beside the owner, colleagues' claims still counted as the owner's work. Rejected by the owner: a task a colleague holds takes none of the owner's hours either, and charging them to the owner makes the dates as wrong as they were before claims existed. The owner has no calendar for the colleague, which is no reason to count the colleague's work twice; the same half-day default is the honest guess for both.

### Colleagues' calendars pooled with the owner's

Each person's own blocks, so a colleague's task follows their week. Rejected: the calendar is personal and never shared ([ADR-0026](0026-keep-the-work-calendar-personal.md)), and the owner's file cannot hold a colleague's hours without becoming a team file. A team forecast is its own decision.

### Held work around the clock

The holder's part in wall-clock hours, nights and weekends included. Rejected: agents run when the owner launches them, and held work is not delivered until the owner, at work, has reviewed it. A task claimed on Friday evening would be forecast done on Saturday morning.

### The holder's part at the task's size, or at the size times a speed factor

Proportionate, with a knob. Rejected for now: sizes are hours of the owner's focused work, and no measurement says how an agent's or a colleague's time relates to them; a factor is a second guess on top of the first. A fixed half day is one plain guess, stated as such, until `slashome/ariane#R022` measures it.

### Treating held work as handed over (the stopgap of T197)

Reuse the `waiting` path: none of the owner's hours, delivered after its testing from now. Rejected: the holder's part would last nothing, so the task's dependents and release would be forecast as if the holder had already finished; and a stopgap would be rewritten by T195 at once.

### Overlap allowed during review

Concurrent work blocked only during the work itself, the next one starting while the first is in review. Rejected: a claim, and the zones it protects, last through review ([ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md) §4); the forecast would show in parallel what `ariane claim` refuses.

### Ignoring concurrency in the forecast

Simpler engine. Rejected: the Gantt would draw together two tasks the CLI will never let run together, and the owner's dates would be early by exactly the waits claims impose.

### What replaces ADR-0028's "one person, sequential"

ADR-0028 §3 is superseded in part: one person is still sequential, and stays the whole forecast when no one else holds work; held work is placed beside that sequence by the rules above. ADR-0028's own *Alternatives considered* — computing in the interface, writing dates into items, letting targets reorder, reporting gaps in `doctor` — are untouched: nothing here writes a date, and held work is computed by the same engine.

## Revisit if

- Velocity is measured from the dated history (`slashome/ariane#R022`): the half day and the declared hours of [ADR-0025](0025-estimate-in-hours-of-focused-work-per-node.md) are replaced by measured durations per kind of worker.
- The owner wants the forecast to anticipate workers before they claim — a planning horizon where unclaimed work is assumed parallel — which brings back a declared capacity.
- A team forecast is needed, with colleagues' own hours modelled rather than a half day on the owner's calendar.
- Releases are allowed to overlap ([ADR-0043](0043-keep-releases-in-their-declared-order.md) revisited), which would let held work spread over several releases at once.
