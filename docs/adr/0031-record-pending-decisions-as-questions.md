# ADR-0031 — Record pending decisions as questions

- **Status:** Accepted, amended by [ADR-0037](0037-surface-waiting-questions-as-dashboard-badges.md)
- **Date:** 2026-11-26
- **Concerns:** SPEC §1.1, §1.3, §1.4, §1.6, §1.7, §3.2, §3.3; epic `slashome/ariane#E010`, story `slashome/ariane#S044`; [ADR-0008](0008-give-every-item-a-versioned-front-matter.md), [ADR-0015](0015-name-whom-an-item-waits-for.md), [ADR-0019](0019-group-stories-into-epics.md), [ADR-0028](0028-compute-the-forecast-in-one-place.md)

## Context

A decision the owner has to make is recorded today as a task with a custom `type: decision`. A large plan accumulates dozens of them outside `archives/`, often on one node (`grep -rlE "^type: '?decision" --include='*.md' tree | grep -v archives | wc -l` counts them), and restructuring such a plan is only worth it once its open decisions can be born as something better than tasks.

A task is the wrong shape for a decision:

- **It weighs hours.** The forecast (ADR-0028) prices a task at its `size`, else the node's `default` (`M`, 12 hours): decision tasks rarely carry a `size`, so under the default table each adds 12 hours of invented work to the roadmaps, hundreds across a large plan, and nothing tells the forecast that the work after a decision cannot start before it.
- **Its options are prose.** The choices, the recommended one and why live in the body, in a different layout per node; nothing can list them, offer them in a form, or check that the answer is one of them.
- **Its answer is a status.** `done` says the decision was taken, not what was decided, when, nor what it produced — an ADR, a reflexion, tasks.
- **Nothing asks.** `type` is a custom key ([SPEC §1.3](../../SPEC.md)); the tool cannot tell a decision from code work, so no view can say "these wait for your answer".

The `waiting` category (ADR-0015) names whom an item waits for, but on the item that waits, not on the decision itself: ten tasks held by one decision would carry ten copies of the same wait, and none of them carries the options.

## Decision

> **A question is a sixth kind of item, in `questions/`, with the id prefix `Q`. It holds one decision: whom it is asked to, its options and the recommended one, then its answer, when it was given and what it produced. It weighs no hours, work that depends on an open question is not scheduled, and answering it offers to plan the tasks it leads to.**

1. **Kind.** `questions/`, archived under `archives/questions/`, prefix `Q` (`Q001`), allocated per node like every other prefix. A question lives in the node whose work it decides. One question per item: a shard with five open points gives five questions.
2. **Parent.** A question MAY name a story or an epic in `parent`, so the questions of a piece of work show with it. No item names a question as its `parent`. The parent's progress and estimate ignore its questions.
3. **Status.** A fixed vocabulary, like reflexions, never the node's workflow: `open`, `answered`, `dropped`. Tools that group by category read `open` as `waiting`, `answered` as `done` and `dropped` as `dropped`. Only `answered` and `dropped` questions may be archived.
4. **Who.** `asked_to` (required) lists the handles of the people who must answer, declared under `[people]` (§1.5) like `waiting_for`. `asked_by` (optional) is the handle of the person who needs the answer, or the reserved value `agent` when an agent raised it.
5. **Options.** `options` (optional) is a list of `{id, label, summary}`: `id` matches `^[a-z][a-z0-9-]*$` and is unique in the list, `label` is required, `summary` free. `recommended` (optional) is one of the ids. A question without options is open-ended.
6. **Answer.** Once `answered`, `answer` and `answered` (a date, written by the tool that changes the status) are required. When the question has options, `answer` is one of their ids; an answer outside them is first added as an option, so the answer always names a choice the question records. Without options, `answer` is free text. The reasoning of the answer goes into a `## Réponse` section of the body (in the content's language), never into the header.
7. **Outcome, and planning from the answer.** `outcome` (optional) lists the items the answer produced — reflexions, tasks, stories — as item references (§1.4). Pointers to ADRs and pull requests go into `refs`, as on every item. Recording an answer **offers to plan the tasks it leads to**: `ariane answer` asks « Créer des tâches à partir de cette réponse ? » when interactive, takes `--task "<title>"` (repeated) otherwise, and `--no-tasks` skips the offer; the interface shows an optional field under the answer, and an agent asks it through the user's interactive questionnaire. Each task is created in the question's node, under the question's `parent` story when it has one, with the question in its `refs`, and is listed in the question's `outcome`. Nothing is created without the user's confirmation or an explicit `--task`.
8. **Blocking.** An item that cannot proceed before the answer names the question in its own `depends_on`, the key that already carries dependencies and that the forecast already honours. A question has no `blocks` key: `ariane show` lists its dependents, which are what it blocks. In the forecast a question is never a piece of work and weighs nothing; a dependency on an `answered` or `dropped` question is met; work that depends on an `open` question — directly or through its story or epic — is unscheduled with the reason `open_question`.
9. **Keys a question does not take.** `size`, `release`, `target`, `closed`, `personas`, the `waiting_*` keys, `branches` and `pull_requests` describe work or a wait on work; on a question `doctor` warns about them. The question keys on another kind are warned about too.
10. **Schema version.** The kind and its keys are additive: no existing file changes meaning, so the version stays `2` and no migration runs. The conversion of existing `type: decision` tasks is done node by node by the agent with the owner's agreement, since extracting options from prose is judgment, not a rewrite.
11. **Tools.** `ariane questions` lists them, `ariane ask` creates one (`--blocks <ref>` writes the question into each blocked item's `depends_on`), `ariane answer` records the answer, its date and its reasoning, then offers to plan tasks. The interface calls the same code.

## Consequences

- The roadmaps lose the hours invented for decisions, and gain an `open_question` list of unscheduled work, which says exactly which answer holds which part of the plan.
- One place answers "what waits for me": `ariane questions --asked-to <handle>` and the dashboard panel, across every node.

> **Amended 2026-12-05: the dashboard summarises, the Questions page lists** ([ADR-0037](0037-surface-waiting-questions-as-dashboard-badges.md)). The dashboard panel listed every open question asked to the owner, and once they numbered a few dozen it buried the pinned cards. It gives way to a one-line banner — how many questions wait for the owner across the tree, how many block an item, how many sit outside the pinned nodes — and to a badge on each pinned card counting the node's own, sub-nodes included. Both link to the Questions page, filtered on the owner's open questions, which remains the place to read and answer them.
- The owner must be declared under `[people]` wherever questions are asked to them; their handle is declared once at the root of the tree, so that every node can ask them.
- An answer turns into planned work in one step, but only on confirmation: the tool never guesses tasks from an answer.
- A sixth kind touches every list, filter, count and route that enumerates kinds, and `ariane schema --json` grows a kind, a prefix, a status vocabulary and five keys.
- `depends_on` now points from work to a non-work item whose state is a fixed vocabulary; the forecast learns one more reason to leave work unscheduled.
- Until the conversion reaches a node, its decisions stay tasks and keep their hours.

## Alternatives considered

### A view over decision tasks

No new kind: the interface filters tasks by `type: decision` into a "pending decisions" page. Attractive because it costs no schema change and the decision tasks are already there. It fails on every point of the context: `type` is a custom key, free per node, so `decision` is a convention the tool cannot rely on (a node may spell it `décision`, or declare no `type` at all); the forecast would still price each decision at the default size; and the options, the recommendation and the answer would stay prose, so the view could list decisions but neither offer their options nor record which one was chosen.

### Question keys on decision tasks

`options`, `recommended`, `answer` and `answered` added to tasks whose `type` is `decision`. It keeps one kind and gives the answer a place. Rejected: a core key's validity would depend on the value of a custom key, which SPEC §1.3 never does; a task's status comes from the node's workflow, so "answered" would be `done` in one node and `valide` in another, and `doctor` could not require `answer` on a status it cannot name; and the forecast would still schedule a decision as work, unless it special-cased one custom value. The kind is the directory (§1.1); a decision is a different thing, so it is a different kind, as ADR-0019 did for epics.

### A `blocks` key on the question

The question names what it blocks, so creating it is one write. Rejected: the same edge would be stored on both sides — `blocks` on the question, `depends_on` already meaningful on the item — and the two can disagree; the forecast, `ariane show` and `doctor` already read `depends_on`. `ariane ask --blocks` keeps the one-write ergonomics by writing the blocked items' `depends_on`.

### Answering records the outcome only

`ariane answer` writes the answer; the tasks are created separately, then listed in `outcome`. Simpler and never surprising. Rejected: the moment of the answer is when the next steps are clearest, and a separate step is the one that gets skipped, leaving an answered question whose work exists nowhere. Offering — never creating unasked — keeps the step without the surprise.

### A reflexion with options

Reflexions already have their own statuses. Rejected: a reflexion is reasoning in progress, open-ended by nature, and `settled` says the thinking ended, not which choice was made. A question is a closed choice put to someone; it often ends in a reflexion or an ADR, which `outcome` and `refs` record.

## Revisit if

- Questions are routinely asked to people outside the tree's `[people]`, so that handles become a burden rather than a link.
- A decision regularly needs several answers (a vote, a sign-off by two people), which one `answer` cannot carry.
- The tasks planned from answers keep needing the same edits after creation (a story, a size, a release), which would argue for the offer asking more than a title.
