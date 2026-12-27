# ADR-0044 — Forecast work held by agents beside the owner's sequence

- **Status:** Accepted
- **Date:** 2026-12-27
- **Concerns:** SPEC §2.3, §3.1–§3.5; question `slashome/ariane#Q12` (answered `parallel-workers`); epic `slashome/ariane#E012`, story `slashome/ariane#S050`, task `slashome/ariane#T194`; amends [ADR-0025](0025-estimate-in-hours-of-focused-work-per-node.md), [ADR-0026](0026-keep-the-work-calendar-personal.md), [ADR-0028](0028-compute-the-forecast-in-one-place.md) (§3 superseded in part), [ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md), [ADR-0043](0043-keep-releases-in-their-declared-order.md)
- **Depends on:** [ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md) (`claimed_by`, held, concurrent), [ADR-0043](0043-keep-releases-in-their-declared-order.md) (releases follow each other), [ADR-0030](0030-let-a-release-depend-on-releases-of-other-nodes.md) (delivered)

## Context

[ADR-0028](0028-compute-the-forecast-in-one-place.md) §3 schedules "one person, sequential": every open piece of work takes the owner's hours, one after the other, on the carrier's blocks ([ADR-0026](0026-keep-the-work-calendar-personal.md)). [ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md) lets agents claim tasks — `claimed_by: agent:<session>[/<agent>]` — and run them at the same time as the owner, on any machine. The forecast does not know it: a task an agent holds is put at the head of the owner's sequence and charged all its hours (`src/forecast/schedule.rs`, `sequence_key`), so the more agents work, the more wrong the dates are. `slashome/ariane#Q12` was answered `parallel-workers`: the forecast must model work running in parallel.

What the forecast can know, and what it cannot:

- **Who works on what is written only for claimed tasks.** An agent claims a task when it takes it (`ariane next --claim`, `ariane claim`); nothing in the tree says how many agents the owner will launch next week, nor which future task each one will take. Agents are launched by the owner, when the owner works.
- **Agents have no calendar.** The calendar is personal to the owner and never shared ([ADR-0026](0026-keep-the-work-calendar-personal.md)); an agent session has no hours of its own.
- **Sizes are hours of the owner's focused work** ([ADR-0025](0025-estimate-in-hours-of-focused-work-per-node.md), [ADR-0033](0033-size-in-fibonacci-points-and-place-epics-on-the-matrix.md)). An agent's duration on a task bears no measured relation to them yet. The dated history of status changes (`slashome/ariane#T072`, `#T073`, `#T208`) will make it measurable; the reflection `slashome/ariane#R021` tracks that.
- **The owner's part of an agent's task is the review.** The owner reviews agents' work where they review at all; on nodes where they do not, they already set `test_ratio = 0` in `[estimates]` ([ADR-0025](0025-estimate-in-hours-of-focused-work-per-node.md) §5). No new notion is needed to say how much of an agent's task falls on the owner.
- **Concurrent tasks must not run together**, and a claim lasts through review, since the pull request is not merged until then ([ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md) §2, §4).
- **Releases follow each other** ([ADR-0043](0043-keep-releases-in-their-declared-order.md)): no work of a release starts before the releases above it in its list are delivered.

## Decision

> **A task claimed by an agent is the agent's work: it starts now, beside the owner's sequence, lasts half a working day of the carrier, and leaves the owner only its testing. Every other piece of work is the owner's, in sequence, as before. Concurrent work never overlaps in time, review included. Without an agent claim and without concurrency keys, the forecast is exactly the one of ADR-0028.**

1. **Agent work.** A piece of work is **agent work** when it is a task whose `claimed_by` is `agent:<session>` or `agent:<session>/<agent>` and whose status is in the `in_progress` category outside the `testing` stage. Nothing else is: there is no number of agents, no `workers` setting and no option to simulate them. Unclaimed work, and work claimed by a person — the owner or anyone else —, is the owner's, as before. A task claimed by an agent that is in the `testing` stage, `waiting` or `blocked` keeps today's rules for that state: its agent part is over or suspended, and what is left is testing or a validation.
2. **Its duration.** The agent's part of the task lasts a fixed **half working day of the carrier**, whatever the task's size: half of the carrier's focused hours per working day, a working day being a weekday on which the carrier has at least one block, and the hours per week those of SPEC §2.3 (busy slots taken out on average) times `focus`. Laid on the blocks, that many focused hours cover half of an average day of blocks, in wall-clock time within the blocks: four hours on `hermes`'s `mon-wed 09:00-17:00`, ninety minutes on a node whose blocks are three-hour evenings. It is read in the carrier's blocks because agents run when the owner launches them, during the owner's work; it is measured, like a validation by others, in the carrier's focused hours without taking any of the owner's. Without a carrier the forecast has no days: the agent's part lasts **4 hours** (half of an eight-hour day), in the same relative hours as the rest. This default stands until velocity is measured per kind of worker (`slashome/ariane#R021`).
3. **Its start, and what it ignores.** Agent work starts **now** and comes first: the agent is on it. Like work handed to someone, it ignores its dependencies and its release's waits ([ADR-0030](0030-let-a-release-depend-on-releases-of-other-nodes.md) §4, [ADR-0043](0043-keep-releases-in-their-declared-order.md) §4): it was available when it was claimed, and the forecast does not move work that is running. Started in a release that waits for an undelivered one, it is still warned `started_out_of_order`.
4. **The owner's share is the testing.** The task's testing hours are those of its node's `[estimates]`, priced on the task's size as for any task ([ADR-0025](0025-estimate-in-hours-of-focused-work-per-node.md) §5); its own hours of work are **not** charged to the owner. With `tester = "owner"`, the testing enters the owner's sequence when the agent's part ends, first among the work of its release, like work at the `testing` stage ([ADR-0043](0043-keep-releases-in-their-declared-order.md) §4). With `tester = "others"`, it is a validation from the end of the agent's part. With `test_ratio = 0` the task is delivered when the agent's part ends. Its delivery, the end of its testing or validation, is what its dependents, its release and its concurrent work wait for.
5. **Concurrent work never overlaps.** Two pieces of work concurrent by zone or by pair ([ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md) §2) are never in progress at the same time in the forecast: a piece of work does not start before every concurrent piece placed earlier is **delivered** — its testing and its validation by others included, since a claim and its zones last through review. Held work is placed first, so the owner's work concurrent with an agent's task, or with a task in the `waiting` category, waits for its delivery. Two held tasks concurrent with each other — written by hand, which `doctor` warns as `concurrent_claims` — are both running: neither is moved.
6. **Each piece of work names its worker.** The forecast's result gives every piece of work a `worker`: `owner`, or the `claimed_by` of agent work. For agent work, its work segment is the agent's and its testing segment, with `tester = "owner"`, the owner's; `sequence`, the place in the owner's sequence, is that of its testing, `null` when the owner has no part in it. How the interface draws workers is left to `slashome/ariane#T196`.
7. **The single-owner forecast is the base case.** In a tree where no task is claimed by an agent in the `in_progress` category and no task carries `touches` or `excludes`, the forecast is exactly that of [ADR-0028](0028-compute-the-forecast-in-one-place.md) as amended: same order, same moments, same warnings. Dates get shorter as agents claim tasks, and only then.
8. **The work-held-by-another fix is part of this.** What `slashome/ariane#T197` was to do as a stopgap — an agent's task is not the owner's, the owner's concurrent work waits for it — is rules 1 to 5, implemented by `slashome/ariane#T195`; T197 is merged into it.

Implemented by `slashome/ariane#T195` (engine and JSON), `#T196` (the roadmap and the Gantt) and `#T198` (tests, screenshots, guides).

## Consequences

- Dates follow what agents actually hold: a release whose tasks are claimed by agents ends sooner, by the owner's hours they no longer take, as soon as the claims are pushed. Nothing has to be declared about agents, and a tree without agents forecasts exactly as before.
- **The forecast does not anticipate agents.** Work no agent has claimed yet is the owner's, in sequence, so a release the owner means to hand to five agents tomorrow shows the owner's dates today. The forecast is pessimistic by design until claims exist.
- **Parallelism stays capped by the release order.** [ADR-0043](0043-keep-releases-in-their-declared-order.md) holds: agents work beside the owner only on work that is ready in the current release, or in another node's list pooled on the same carrier. An agent can be running a task of a later release only because it was claimed — the forecast places it now and warns `started_out_of_order` —; it never plans agents ahead into a release that waits.
- **Half a day is a guess, and the same for every task.** A size-13 task claimed by an agent forecasts like a size-1 task. Until velocity is measured, an agent's long task is forecast too short; its dependents, its release and its concurrent work inherit the error. The owner's testing, priced on the size, keeps the owner's part proportionate.
- **Review becomes the owner's bottleneck where they review.** With `tester = "owner"` every agent's task brings its testing into the owner's sequence, first in its release: many agents mean an owner's sequence made of reviews. That is the real cost on such a node; `test_ratio = 0` on nodes the owner does not review removes it.
- **Concurrency now moves dates.** A tree that uses `touches` or `excludes` sees the owner's work wait for the delivery of concurrent work, validation by others included, even without any agent: correct by ADR-0042, but a change for trees that already wrote those keys.
- A task claimed by a person other than the owner is still forecast as the owner's work. The owner's calendar says nothing about that person's hours; a team forecast is out of scope here.
- `WorkPlan` gains `worker`, and `sequence` no longer numbers every piece of work: readers that assumed it did must read `worker`.

## Alternatives considered

### A declared number of agents per carrier (`agents = 3` in `calendar.toml`)

N lanes, filled from the forecast's order, so dates shorten before any claim. Rejected by the owner: the number is a guess that changes from one day to the next, the forecast would assign work to agents nobody launched, and its dates would read as a plan the owner never made. Claims are the only fact.

### A number of workers in `node.toml`, or a `--workers` option on `ariane roadmap`

Shared with the team, or never recorded. The first repeats the capacity in `node.toml` that [ADR-0026](0026-keep-the-work-calendar-personal.md) rejected; the second gives the interface no stable value, and both still invent assignments.

### Agents working around the clock

Agent work in wall-clock hours, nights and weekends included. Rejected: agents run when the owner launches them, and their work is not delivered until the owner, at work, has reviewed it. A task claimed on Friday evening would be forecast done on Saturday morning.

### Agent work at the task's size, or at the size times a speed factor

Proportionate, with a knob. Rejected for now: sizes are hours of the owner's focused work, and no measurement says how an agent's time relates to them; a factor is a second guess on top of the first. A fixed half day is one plain guess, stated as such, until `slashome/ariane#R021` measures it.

### Treating an agent's task as handed over (the stopgap of T197)

Reuse the `waiting` path: none of the owner's hours, delivered after its testing from now. Rejected: the agent's part would last nothing, so the task's dependents and release would be forecast as if the agent had already finished; and a stopgap would be rewritten by T195 at once.

### Overlap allowed during review

Concurrent work blocked only during the work itself, the next one starting while the first is in review. Rejected: a claim, and the zones it protects, last through review ([ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md) §4); the forecast would show in parallel what `ariane claim` refuses.

### Ignoring concurrency in the forecast

Simpler engine. Rejected: the Gantt would draw together two tasks the CLI will never let run together, and the owner's dates would be early by exactly the waits claims impose.

### What replaces ADR-0028's "one person, sequential"

ADR-0028 §3 is superseded in part: one person is still sequential, and stays the whole forecast when no agent holds work; agent work is placed beside that sequence by the rules above. ADR-0028's own *Alternatives considered* — computing in the interface, writing dates into items, letting targets reorder, reporting gaps in `doctor` — are untouched: nothing here writes a date, and agent work is computed by the same engine.

## Revisit if

- Velocity is measured from the dated history (`slashome/ariane#R021`): the half day and the declared hours of [ADR-0025](0025-estimate-in-hours-of-focused-work-per-node.md) are replaced by measured durations per kind of worker.
- The owner wants the forecast to anticipate agents before they claim — a planning horizon where unclaimed work is assumed parallel — which brings back a declared capacity.
- A team forecast is needed, with other people's claims and hours modelled, not just agents beside one owner.
- Releases are allowed to overlap ([ADR-0043](0043-keep-releases-in-their-declared-order.md) revisited), which would let agent work spread over several releases at once.
