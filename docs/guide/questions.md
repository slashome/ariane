# Questions

A question is a decision put to someone — whom it's asked to, its options and the recommended one, then its answer — never work: it weighs no hours, and anything that cannot proceed before the answer names the question in its own `depends_on` (SPEC.md §1.1, ADR-0031).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/questions-dark.webp">
  <img alt="Questions across the tree, grouped by node: open ones with who must answer and what they block, one answered, one dropped" src="../images/questions-light.webp">
</picture>

## What it shows

- Questions grouped by node, open ones first within each group; a header line "N open, M in scope".
- A segmented filter — **open / answered / dropped** — and a **Mine** switch that keeps only the questions asked to you — the `owner` of the machine's configuration, `ariane config set owner <handle>`; the switch is disabled until it is declared.
- Per row: the title (linking to its detail page), a status badge, the node (when out of scope), "Part of <story/epic>" when it names one in `parent`, "Asked to <names>", its age in days since `created`, a red **blocks N item(s)** badge when something depends on it, and — for an open question — "Recommends: <label>"; for an answered one, "Answered: <label>".
- The empty state: "A question is a decision put to someone, created with `ariane ask` or an agent's questionnaire" — the interface never creates a question, only answers or drops one.
- The dashboard counts the same data for one person: a banner gives the open questions asked to you across every node and how many block an item, and each pinned card a badge for its node; both open this page filtered on them.

## What you can do

- Filter by status, toggle **Mine**, scope to a node; click a row to open the question. The address keeps them: `?status=open&mine=1&node=<path>`, and `descendants=1` includes the node's sub-nodes whatever the switch says, as the dashboard's badges do.
- On an open question: choose one of its options (the recommended one pre-selected and tagged **Recommended**), or **Other** to add a new option's id and label on the spot, or — without options — type a free-text answer; add the **Reasoning**, written into the body's `## Réponse` section; optionally list **Tasks to create from this answer**, one title per line; then **Answer**.
- On an answered or dropped question: see "Answered: <label> on <date>" or "Dropped", and a **Created** list linking every item its `outcome` names, including the tasks planned from the answer.
- Follow a **blocks N item(s)** badge, or a question's `parent`, to the work it holds up: until the question is answered or dropped, that work — and anything waiting on it in turn, through its story or epic — is left unscheduled, reason `open_question`, in the Gantt's unscheduled strip rather than on the timeline.

## The file behind it

```
---
ariane: 3
node: minos/labyrinth
id: Q004
title: Seven or nine levels for the first release?
status: answered
parent: E001
created: 2026-11-12
asked_to:
- minos
asked_by: daedalus
options:
  - id: seven
    label: Seven levels
    summary: Ready for the release target.
  - id: nine
    label: Nine levels
    summary: A month later.
recommended: seven
answer: seven
answered: 2026-11-20
outcome:
- T007
---

# Q004 — Seven or nine levels for the first release?

## Réponse

Seven: nine levels would push the release past the next tribute from Athens.
```

Questions live under a node's `questions/` directory, archived under `archives/questions/`. `T007`, "Build levels one to seven", carries `refs: [Q004]` — it is the task this answer planned.

## From the command line

```sh
ariane questions --repo examples/demo minos/labyrinth
ariane ask --repo examples/demo minos/labyrinth "Seven or nine levels for the first release?" \
  --to minos --by daedalus --parent E001 \
  --option seven="Seven levels":"Ready for the release target." \
  --option nine="Nine levels":"A month later." --recommend seven
ariane answer --repo examples/demo minos/labyrinth#Q004 seven \
  --reason "Nine levels would push the release past the next tribute from Athens." \
  --task "Build levels one to seven"
```

`questions` lists a node's questions, open first, with who they're asked to and what they block; `ask` creates one, `--blocks <ref>` adding it to each blocked item's `depends_on`; `answer` records the choice, writes the `## Réponse` section from `--reason`, and plans the tasks given in `--task` — or asks interactively, or skips with `--no-tasks`.

## See also

- [Dashboard](dashboard.md) — the banner and the badges that count your open questions.
- [Gantt](gantt.md) — where work held by an open question shows as unscheduled.
- [Epics](epics.md), [Stories](stories.md) — the `parent` a question can show with.
- [`SPEC.md` §1.1](../../SPEC.md#11-scope), [§1.3](../../SPEC.md#13-core-keys) ("Questions"), [§3.2](../../SPEC.md#32-work).
- [ADR-0031](../adr/0031-record-pending-decisions-as-questions.md), [ADR-0015](../adr/0015-name-whom-an-item-waits-for.md).
