# ADR-0043 — Keep releases in their declared order in the forecast

- **Status:** Accepted, amended by [ADR-0044](0044-forecast-work-held-by-others-beside-the-owners-sequence.md)
- **Date:** 2026-12-25
- **Concerns:** SPEC §1.3, §1.5, §3.2, §3.3, §3.4, §3.7; task `slashome/ariane#T207`; amends [ADR-0028](0028-compute-the-forecast-in-one-place.md) and [ADR-0030](0030-let-a-release-depend-on-releases-of-other-nodes.md)

## Context

[ADR-0023](0023-plan-by-releases-declared-in-order-per-node.md) declares the releases of a node in order: the place of an entry in its list is its delivery order. The forecast of [ADR-0028](0028-compute-the-forecast-in-one-place.md) read that order as a preference only, and two of its rules let a later release start before an earlier one ends:

- **Started work first** (the amendment of T132): work in progress, or in testing, was scheduled before everything else, whatever its release, and its release's span started with it. One task of `hermes/express/courier-app 1.5` left in progress put `1.5` ahead of `1.4`.
- **Gap filling**: when the next piece of work of `1.4` waited on a dependency, the scheduler passed it over for the next ready piece in the whole order, which was often work of `1.5`. `1.4` then waited for its dependency while `1.5` consumed the owner's hours.

Read on the owner's trees, the result was the rule rather than the exception: in most nodes with more than one open release, a later release started before the previous one ended, through one rule or the other, and none of them had declared a release `depends_on`. The owner's view is plain: releases follow each other; nobody works on `1.5` before `1.4` is out; the order is written by dependencies, not dates.

[ADR-0030](0030-let-a-release-depend-on-releases-of-other-nodes.md) already gives the means: `depends_on = ["@1.4"]` on `1.5` holds all of `1.5` until `1.4` is delivered. Writing that chain in every `node.toml` was tried by hand in a simulation; the later release moved to the end of the earlier one, and the earlier release was forecast to end weeks sooner, its hours no longer shared. But the chain is fragile: the next release added without its `depends_on` brings the problem back, silently, and the list already states the order the chain would repeat.

## Decision

> **A release waits for every release of its own list placed before it: no work of it starts before they are delivered. Started work goes first only within its release, a gap is filled only within the release, and the forecast warns about work started out of order. `depends_on` stays for the order across lists.**

1. **Strict order per list.** In the forecast, each release waits for every release of the same list placed before it in the delivery order, as if its `depends_on` named them all, and none of its work starts before they are **delivered** in the sense of [ADR-0030](0030-let-a-release-depend-on-releases-of-other-nodes.md) §2: closed, or with all its scheduled work delivered, validation by others included. A closed release, or one whose work is all finished, holds nothing back. Parking releases are out of the forecast and out of the chain. Work without release stays unscheduled, as before.
2. **The order these waits follow.** The delivery order is the one ADR-0030 §3 rebuilds: place in the list, lists of different nodes interleaved by the path of the declaring node, then each release moved after the releases its `depends_on` names. The strict waits are added on that order, so they always point backwards and never close a cycle. Without `depends_on` the order of a list is its declared order; a `depends_on` naming a release above it in the same list is redundant and stays valid; one naming a release below it moves the release after that one first, as before, and the list is then strict in that order.
3. **Across lists.** When a carrier pools the lists of several nodes, strictness applies within each list only. Releases of different lists still interleave by place then path, and only an explicit `depends_on` makes one wait for another: ready work of one list may fill a gap left by another. The owner's hours are one, but the order of two products is not written anywhere a list can say it, and ADR-0030 already rejected a global position.
4. **Started work first, within its release.** Work of the `in_progress` category, `testing` stage included, is scheduled first among the work of its release; it is no longer pulled ahead of earlier releases. Work in progress in a release that waits for an undelivered one is scheduled in its release's place. Work handed to someone — `waiting`, or in testing by others — still takes none of the owner's hours and ignores its dependencies and its release's waits, as ADR-0030 §4 says.
5. **No gap filling across releases.** "A task that cannot start yet is passed over for the next ready one" applies within the release: the next ready piece of a release that waits for this one is not ready, by rule 1.
6. **Warning `started_out_of_order`.** The forecast flags each piece of open work of the `in_progress` category, `testing` stage included, whose release waits for a release not delivered yet — not closed, with open work — whether through the list's order or an explicit `depends_on`. The detail names the releases it started before. It is shown with the other warnings in `ariane roadmap`, in the JSON and in the interface's roadmap. It says the work was started against the plan, which only the owner can settle: finish the earlier release, move the work, or accept it.
7. **Warning `depends_on_later_release`.** Work that depends on work of a release that itself waits for the dependent's release — a task of `1.4` naming a task of `1.5` — would wait forever: `1.5` waits for `1.4`, which waits for that task. Rather than leave both releases unscheduled as a cycle, the forecast does not hold that dependency back by its release: it, and the work it needs in turn, is scheduled when the dependent needs it, ahead of its release, and the dependent is flagged `depends_on_later_release`. The dependency between items is the more precise statement; the warning asks the owner to move one of the two.
8. **Readiness is unchanged.** The rule *Ready* (SPEC §1.3) still counts only the releases a `depends_on` names: a task of a later release stays ready, and can be claimed, while an earlier release is not delivered. Strictness orders the forecast and `ariane next`'s order already follows releases; refusing to start such work would hide it rather than show it, which the warning does.

> **Amended 2026-12-27: started work held by another** ([ADR-0044](0044-forecast-work-held-by-others-beside-the-owners-sequence.md)). Rule 4 reads "the owner is on it" for started work; a task in progress claimed by anyone but the owner — an agent or another person — is its holder's: it starts now, beside the owner's sequence, whatever its release's waits, and is still warned `started_out_of_order` when its release waits for an undelivered one. Its testing, the owner's part, follows rule 4. The strict order is unchanged, and it caps the parallel work the forecast shows: others run beside the owner only on work of the current release, or of another node's list pooled on the carrier.

## Consequences

- A node with several open releases sees them follow each other, each starting when the previous one is delivered, without writing a line in `node.toml`. A release added at the end of a list is strict at once.
- Work left in progress in a later release no longer drags its release forward; its dates move to after the earlier releases, and the warning names it. A forecast that used to show a later release starting now may show it starting months away.
- The owner may sit idle in the forecast while the last work of a release is validated by others: the next release waits for that validation, as an explicit `depends_on` already did. With another list in the carrier, that list fills the time.
- `depends_on` within one list becomes redundant. Existing ones keep their effect, a backward one included, and nothing has to be removed.
- A forward item dependency across releases is no longer a silent gap filler: it shows as a warning and as work drawn ahead of its release in the Gantt.
- *Ready* and the forecast now differ on purpose: the CLI may call a task ready that the forecast places later. The warning is the bridge.

## Alternatives considered

### Keep the order a preference and write `depends_on` chains

No change to the engine. Rejected: the chain repeats what the list says, and the first release added without it brings back the problem it was written to fix, with nothing to notice it by.

### A per-node switch, strict or not

`strict_releases = true` in `node.toml`. Rejected for now: no node was found that wants its releases to overlap, and a switch doubles the rules the engine, the specification and the agents must state. It can be added if such a node appears.

### Strict order across lists too

One order for every release of a carrier, by place then path. Rejected: the interleaving by place and path is an accident of numbering and spelling (ADR-0030 §Context), and making it a constraint would hold a product's `2.0` behind another product's `1.0` for no reason the owner wrote.

### Make the list order part of *Ready*

Then `ariane next` and claims would refuse work of a later release. Rejected: it hides work the owner may legitimately start — a hotfix, a quick piece while waiting on a reviewer — instead of showing it; the forecast places it and warns, and the owner decides.

### Leave a dependency on a later release as a cycle

Consistent with how ADR-0030 treated it. Rejected: one such dependency would unschedule the earlier release's dependent work and every later release of the list, a plan with holes where one warning suffices.

## Revisit if

- A node genuinely wants releases that overlap — two release trains in one list — often enough that a per-node or per-release opt-out is worth its rules.
- Several people plan the same carrier in parallel, so that "after" no longer means "later in one sequence" (`slashome/ariane#E012`).
- Owners routinely want the list order enforced at claim time, which would move it into *Ready*.
