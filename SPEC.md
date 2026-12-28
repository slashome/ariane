# Ariane — Specification

> This document states what the method **requires**. It progressively supersedes [`PLAN.md`](PLAN.md), one concept at a time, starting with the item header. Where the two disagree on a concept specified here, this document is authoritative. The reasons behind each rule live in [`docs/adr/`](docs/adr/).

The core keys of this section, and the keys of a `[[release]]` entry and of the `[estimates]` table of `node.toml` with their inheritance and defaults, are also published by `ariane schema --json`, generated from the same tables the CLI validates against, and so are the keys of the work calendar (§2).

A rule marked **Not implemented yet** is decided, and names the task that builds it once that task is created: until it ships, the CLI neither checks nor writes what the rule describes, and an agent does not run the commands it names.

The key words **MUST**, **MUST NOT**, **SHOULD**, **SHOULD NOT** and **MAY** are to be interpreted as described in [RFC 2119](https://www.rfc-editor.org/rfc/rfc2119).

## 1. Item header

Decided in [ADR-0008](docs/adr/0008-give-every-item-a-versioned-front-matter.md). Migration between versions is governed by ADR-0009.

### 1.1 Scope

A **node** is a directory under `tree/` that has a `node.toml` (§1.5) or holds items; `tree/` itself is the home node. A node has no index file: its judgment — its role, the reasons for its priorities, its rules — lives in its items, in the item it concerns or in a ressource of the node ([ADR-0017](docs/adr/0017-keep-a-nodes-judgment-in-its-items.md)).

An **item** is a Markdown file inside one of a node's item directories (`tasks/`, `epics/`, `stories/`, `questions/`, `reflexions/`, `ressources/`, `archives/` and their subdirectories). `HANDOFF.md` and `README.md` are not items, and neither is a leftover `INDEX.md`, which `doctor` reports (§1.6).

The **kind** of an item is given by its directory. The header MUST NOT carry it.

An **epic** (`epics/`) is a large piece of work that groups stories; a story groups tasks ([ADR-0019](docs/adr/0019-group-stories-into-epics.md)). A story names its epic in `parent`, and a task keeps its story for `parent`, never the epic.

A **question** (`questions/`) is a decision put to someone: whom it is asked to, its options and the recommended one, then its answer ([ADR-0031](docs/adr/0031-record-pending-decisions-as-questions.md)). It is not work: it weighs no hours, and work that cannot proceed before its answer names it in `depends_on` (§3.3). A question holds one decision and lives in the node whose work it decides.

A **task** may be **claimed**: its header then names who holds it, and no one else takes it, nor a task that must not run at the same time (§1.3 *Claims and concurrency*, [ADR-0042](docs/adr/0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md)). Only tasks are claimed; an `excludes` may name a task, a story or an epic.

A backlog item is a task whose status belongs to the `backlog` category (§1.5), not a kind of its own. `backlog/` is a former item directory: an item found there MUST be moved into `tasks/` (`archives/backlog/` into `archives/tasks/`). Until it is, tools read it as a task.

### 1.2 Form

An item MUST begin with a YAML front-matter block delimited by lines containing exactly `---`. The block MUST be a mapping.

Keys MUST be written in English, in lower case, with `_` as the word separator. Values that belong to a vocabulary defined by this specification MUST use that vocabulary verbatim. Free-text values (`title`, workflow labels) MAY be written in any language.

### 1.3 Core keys

| Key | Type | Required | Values |
|---|---|---|---|
| `ariane` | integer | **MUST** | The schema version of this file. This specification defines version `3`; version `1` also carried `milestone`, which `ariane migrate` turns into `release` ([ADR-0024](docs/adr/0024-remove-milestone-from-the-header.md)), and version `2` wrote sizes `XS` to `XL`, which `ariane migrate` turns into `1` to `8` ([ADR-0033](docs/adr/0033-size-in-fibonacci-points-and-place-epics-on-the-matrix.md)). |
| `node` | string | **MUST** | The logical path of the node holding the file, e.g. `hermes/express`. MUST equal the file's location under `tree/`; for an item of the home node, directly under `tree/`, it is the empty string `''`. |
| `id` | string | **MUST** | Matches `^[A-Za-z][A-Za-z0-9-]*$`. Unique within the node. |
| `title` | string | **MUST** | Non-empty. |
| `status` | string | MUST for tasks, epics and stories; MUST for reflexions and questions; MUST NOT for ressources | A status id from the node's workflow (§1.5). Reflexions use `open`, `trial` (a decision applied on trial, not yet confirmed) or `settled`. Questions use `open`, `answered` or `dropped`. Claiming a task writes a status of the `in_progress` category (§1.3 *Claims and concurrency*). |
| `type` | string | MAY | A classification declared by the node (`[fields.type]` in `node.toml`); free when undeclared. The changelog entry reads three values: `bug` and `fix` go to `Fixed`, `removal` to `Removed` (§1.5). |
| `roles` | list of strings | MAY for stories; SHOULD NOT otherwise | The roles the story is written for, each an id declared under `[roles]` (§1.5), e.g. `member` or `user:rh`. The role of each persona in `personas` MUST be among them ([ADR-0038](docs/adr/0038-give-stories-roles-and-rights-beside-personas.md)). |
| `personas` | list of strings | MAY for stories; SHOULD NOT otherwise | The personas the story is written for, each an id declared under `[personas]` (§1.5), e.g. `penelope` or `hermes:sender`; the role each holds is named in `roles`. |
| `parent` | reference | MAY; MUST NOT for epics | One item reference (§1.4). Only a story or a question may name an epic; a question names a story or an epic, and no item names a question. |
| `depends_on` | list of references | MAY | Item references (§1.4). What it takes for them to be met is the rule *Ready* (§1.3 *Claims and concurrency*), shared by the forecast, the CLI and the interface. |
| `size` | integer | MAY | `1`, `2`, `3`, `5`, `8`, `13`, points of the Fibonacci sequence written unquoted (`size: 5`): hours of focused work, priced by the node's `[estimates]` (§1.5). On a story or an epic, a provisional estimate that yields to the sum of its tasks once it has some ([ADR-0025](docs/adr/0025-estimate-in-hours-of-focused-work-per-node.md), [ADR-0033](docs/adr/0033-size-in-fibonacci-points-and-place-epics-on-the-matrix.md)). A size of version `2` (`XS`, `S`, `M`, `L`, `XL`) is still read as the size at the same place (`1`, `2`, `3`, `5`, `8`) until `ariane migrate` rewrites it. |
| `impact` | string | MAY | `low`, `medium`, `high`. Allowed on every kind of work: a small task outside any epic can matter a lot. The size × impact matrix reads it only on the units it places (§4). |
| `priority` | string | MAY | `low`, `medium`, `high`. |
| `rank` | integer | MAY; SHOULD NOT for ressources | The item's place in the manual order of its node and kind, negative values included (ADR-0022). |
| `created` | date | SHOULD | ISO 8601 calendar date, `YYYY-MM-DD`. |
| `closed` | date | MAY for tasks, epics and stories; SHOULD NOT for reflexions; MUST NOT for ressources | When the item last entered a status of the `done` category, `YYYY-MM-DD` ([ADR-0027](docs/adr/0027-record-when-an-item-closes.md)). Written by the tool that changes the status, never by hand from memory. |
| `history` | list of strings | MAY for tasks, epics, stories, questions and reflexions; MUST NOT for ressources | Every change of the item's status or holder, oldest first, one line each: `<date> <status>[ <holder>][ ~]` (§1.3 *History*, [ADR-0045](docs/adr/0045-date-every-status-change-in-the-header.md)). Written by the tools that change a status or a holder, never by hand. |
| `release` | string | MAY | The release the item is delivered in, a `name` of the node's effective `[[release]]` list (§1.5); free when no list applies. On a task it is the decision; on a story or an epic, a provisional forecast for its tasks that carry none ([ADR-0023](docs/adr/0023-plan-by-releases-declared-in-order-per-node.md)). |
| `target` | date | MAY | The desired date of a task, a story or an epic, `YYYY-MM-DD`. The forecast checks it and never reorders for it (§3, [ADR-0028](docs/adr/0028-compute-the-forecast-in-one-place.md)). |
| `refs` | list of strings | MAY | Pointers to ADRs, pull requests, documents. |
| `external` | list of strings | MAY | Links to external trackers, each of the form `<connector>:<id>`, e.g. `monday:7300001101` (ADR-0011). |
| `branches` | list of strings | MAY | The git branches the item's work lives in, each of the form `<owner>/<repo>:<branch>`, e.g. `slashome/ariane:feat/web-node-select`; a task may span several repositories. |
| `pull_requests` | list of strings | MAY | The pull requests of the item's work, as `https://` URLs. |
| `waiting_for` | list of strings | MUST when the status is in the `waiting` category; MUST NOT otherwise | The people the item waits for, each a handle declared under `[people]` (§1.5). |
| `waiting_on` | string | MAY when waiting; MUST NOT otherwise | Why it waits: `review` (a review of its work), `validation` (of its result, by a product manager or a client), `answer` (a reply, a decision, an information) or `other`. |
| `waiting_since` | date | SHOULD when waiting; MUST NOT otherwise | When the wait began, `YYYY-MM-DD`. |
| `claimed_by` | string | MAY for tasks whose status is in the `in_progress`, `waiting` or `blocked` category; MUST NOT otherwise | Who holds the task: a handle declared under `[people]` (§1.5), or an agent, `agent:<session>` or `agent:<session>/<agent>` for a subagent, each part matching `^[A-Za-z0-9][A-Za-z0-9._-]*$` (§1.3 *Claims and concurrency*). Written by the claim commands, never by hand. |
| `touches` | list of strings | MAY for tasks; MUST NOT otherwise | The zones of the host repositories the task works in, each `<path>` or `<owner>/<repo>:<path>`: a path from the root of the repository, a file or a directory, that need not exist yet. A bare path belongs to the node's only repository (§1.5). |
| `excludes` | list of references | MAY for tasks, stories and epics; MUST NOT otherwise | Tasks, stories or epics this item must never run at the same time as (§1.4), written on one side only and read both ways. |
| `asked_to` | list of strings | MUST for questions; MUST NOT otherwise | The people who must answer, each a handle declared under `[people]` (§1.5). |
| `asked_by` | string | MAY for questions; MUST NOT otherwise | Who needs the answer: a handle declared under `[people]`, or `agent` when an agent raised the question. |
| `options` | list of mappings | MAY for questions; MUST NOT otherwise | The choices offered, in the order shown. Each has `id` (MUST, matching `^[a-z][a-z0-9-]*$`, unique in the list), `label` (MUST, non-empty) and `summary` (MAY, free text). No other key. |
| `recommended` | string | MAY for questions with `options`; MUST NOT otherwise | The `id` of the recommended option. |
| `answer` | string | MUST when a question is `answered`; MUST NOT otherwise | The `id` of the option chosen when the question has `options`; free text otherwise. An answer outside the options is added to them first. |
| `answered` | date | MUST when a question is `answered`; MUST NOT otherwise | When it was answered, `YYYY-MM-DD`. Written by the tool that records the answer. |
| `outcome` | list of references | MAY for `answered` questions; MUST NOT otherwise | The items the answer produced — reflexions, tasks, stories — as references (§1.4), including the tasks planned when answering. ADRs and pull requests go into `refs`. |

**Order of items.** Items are ordered per node and per kind; the ranks of two nodes or two kinds are never compared. Within one node and kind, items carrying `rank` come first, by ascending `rank`; the others follow, by descending `priority` (`high`, `medium`, `low`, then none). Ties fall back to the ids in natural order (`T9` before `T10`). An item under `archives/` keeps its `rank` but the order ignores it. A tool that lists items across nodes keeps the nodes in tree order and applies this order within each. A tool that writes `rank` spaces ranks by 1000, takes the middle of the gap when an item is moved between two ranked items, re-spaces only the neighbours of the drop point when the gap is exhausted, and ranks every unranked item of the node and kind, in their displayed order, when an item is moved below one of them. A tool MUST NOT give an item a `rank` the user did not ask for.

**Closing date.** Every tool that changes the status of a task, an epic or a story — the CLI, the interface, a tracker connector, a host repository's script, an agent editing the header — MUST write `closed` with the current date when the new status is in the `done` category and the former one was not, MUST remove `closed` when the new status is in another category, and MUST keep it when both are in `done`. A reopened and re-closed item keeps only its last date. Nothing back-fills the key: for an item in `done` without `closed`, `ariane tasks --dates --json`, `ariane show --json` and the interface give `closed_approx`, the date of the commit where git last saw its status enter the `done` category, renames followed and the status read under the legacy key `statut` for the versions before the migration to version 1; it is an approximation, shown as such and never written to the file, and it is absent when git gives nothing.

**History.** Every change of an item's status or of a task's holder is dated in its `history`, one line appended per change, oldest first ([ADR-0045](docs/adr/0045-date-every-status-change-in-the-header.md)):

```yaml
status: done
closed: 2026-12-28
history:
- 2026-12-20T09:00+01:00 todo ~
- 2026-12-27T10:02+01:00 in_progress agent:3f2a/t072
- 2026-12-27T15:40+01:00 testing agent:3f2a/t072
- 2026-12-28T09:10+01:00 done
```

- A line is fields separated by one space: the **date**, ISO 8601 to the minute with the writer's UTC offset (`YYYY-MM-DDTHH:MM±HH:MM`); the **status** after the change; the **holder** after the change when the task is held, its full `claimed_by` (a `[people]` handle, `agent:<session>` or `agent:<session>/<agent>`), absent when nobody holds it and on every kind but a task; then ` ~` when the date is **deduced** rather than observed — recovered from a tracker or from git, or added by `ariane fix`. `~` means nothing else and is the only suffix.
- A line is written for a change of the status or of the holder, and for nothing else: an edit of another key, of the keys of waiting or of the body writes none. A claim, a resumption and a takeover write theirs; `ariane unclaim` writes one even when the status stays in the `waiting` or `blocked` category, without a holder. A command that creates an item — `ariane new`, `ariane ask`, the tasks `ariane answer` plans — writes its first line, observed.
- Every tool that changes a status or a holder MUST append the line, in the same write as the change: `ariane status` and the interface (*Changing a status*), the claim commands (*Claims and concurrency*), `ariane ask` and `ariane answer` (*Asking and answering*), `ariane status remove` (§1.5 *Changing a workflow*), `ariane fix` (§1.6), a tracker connector that writes a status, and a node's own script.
- `status` and `claimed_by` stay the source of truth for the present, `closed` for the closing date and `waiting_since` for the start of a wait; the last line names the current status and holder. The key is never truncated.
- The items that exist before the key get their history once, every line marked `~`, through `ariane fix` (§1.6 `missing_history`), which never touches an item that has a `history`:
  - from the **tracker's activity log** when the item names a ticket of a board its node is bound to (§1.5 *Tracker*; monday today): the label the ticket was created on, dated from its creation, then each change of its status column, each label read as the only status of the node's workflow in the category `[tracker.status]` gives it. A label that reads as no category, or as a category with several statuses in the workflow, is ambiguous, and the whole item falls back on git; so does a ticket whose log holds no change, and every ticket of an account without a token or whose log cannot be read, which `ariane fix` says. The tracker is only read;
  - from the **git history** of the content repository otherwise: each committed version whose status or holder differs from the one before, renames followed, the holder read from its `claimed_by` on a task;
  - a version whose status is not a status id is skipped, and a date earlier than the line above takes that line's date. When the last line does not name the header's status and holder, the line that does is appended, dated as `history_mismatch` dates it (§1.6); with nothing from either source, it is the only line, dated now.
- `ariane tasks --json`, `ariane show --json`, `GET /api/items` and `GET /api/show` give each item its `history`, as written.

**Holder.** Every tool that changes the status of a task MUST remove `claimed_by` when the new status is in the `backlog`, `todo`, `done` or `dropped` category, and MUST keep it otherwise. That change is written at once and never committed, unlike a claim. A change that leaves the status as it is — another key edited, the body — never touches `claimed_by`, even a stale one (§1.6 `stale_claim`).

**Dropping.** Every tool that moves a task, a story or an epic into the `dropped` category MUST first ask what becomes of its **dependents** — the items whose `depends_on` names it, and the tasks that inherit it from their story or epic — and MUST write nothing until each is answered, one by one or all at once: `remove` takes the dropped item out of that `depends_on`; `drop` drops the dependent too, which asks the same of its own dependents; `keep` leaves the dependency, which is then not met (*Ready*, below) and which `doctor` reports (§1.6). The interface asks in a dialog; an agent asks through the user's interactive questionnaire, as for the tasks an answer leads to; the CLI's status change takes `--dependents remove|drop|keep` for all and `--dependent <ref>=remove|drop|keep` for one, and without them refuses and lists the dependents. The question is asked of each item whose `depends_on` names the dropped work, not yet closed and not archived; a story or an epic answers for the tasks and stories under it that inherit the dependency, which the question lists beside it, and a dependent being dropped by the same change is not asked. A drop written by hand asks nothing: its dependents stay not ready until someone decides ([ADR-0042](docs/adr/0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md)).

**Changing a status.** `ariane status <node>#<id> <status>` changes the status of a task, a story, an epic or a reflexion in one gesture, and is how an agent changes one; the interface's edits run the same code. It writes at once and never commits:

- It refuses, writing nothing, a status outside the item's workflow (§1.5; the reflexions' vocabulary for a reflexion), the status the item already has, an archived item, a question (whose status `ariane answer` writes) and a ressource.
- It applies *Closing date*, *Holder* and *Dropping* above, and the keys of waiting: entering a status of the `waiting` category takes `--for <handle>` (repeated; handles of the node's `[people]`; required unless the item already names someone) and `--on review|validation|answer|other`, and writes `waiting_for`, `waiting_on` and, when the wait begins, `waiting_since` with today's date; `--for` and `--on` are refused with any other status; a status of another category removes the three keys.
- A dependent answered `drop` takes the first status of the `dropped` category of its own workflow, refused when there is none.
- It appends the line of *History* to every item it moved.
- It then sends every item it moved to its ticket, as `ariane sync monday --item <ref> --apply` does (§1.5 *Tracker*), a conflict reported and never forced; `--no-sync` skips it.
- `--json` gives `moved` (each `reference`, `from`, `to` and, for a dependent dropped with it, `dropped_with`), `removed` and `kept` (each `reference` and the `dependency` settled), and `synced`, the tracker's report or `null`. A refusal exits `1` and, with `--json`, gives `refused` and `dependents`, each with its `reference`, `title`, `status`, the `depends_on` it names and its `inherited_by`; a status written but a ticket left to settle exits `2`.

`PATCH /api/items` and the kanban's drop (`POST /api/items/rank`) write a status through the same rules. A drop with a dependent left without an answer is refused with `422` and `dependents`, as the CLI lists them; the request carries the answers in `dependents`, `{"all": "remove"|"drop"|"keep", "each": {"<node>#<id>": …}}`, the one per dependent winning, and the interface asks them in a dialog, one choice per dependent or one for all of them, then sends the change again, asking again about the dependents a `drop` brings.

**Branches and pull requests.** A tool that fills `branches` and `pull_requests` on its own, as the agent harness's hook does after `ariane focus <node>#<id>` (ADR-0014), MUST NOT record a link it cannot tie to the item ([ADR-0039](docs/adr/0039-tie-recorded-work-to-the-focused-item.md)). The focus belongs to one agent — a subagent has its own, though it shares its parent's session — and lapses 12 hours after it was set. A branch or a pull request is tied to the focused item when its text names the item's id as a word, case ignored (the branch's name; for a pull request, its branch and the command that opened it), unless it names another item of the same node instead; or, failing a name, when it was made in a repository whose content link hosts the item's node, the node's parent or one of its children, never the home node. A branch made in a repository or a worktree under a temporary directory is never recorded. What is not tied is left out, and the tool says so. `ariane claim` and `ariane next --claim` set the focus as `ariane focus` does, with the key they claim under (§1.3 *Claims and concurrency*).

**Effective release.** The release an item is planned in is its own `release`; for a task without one, its story's; for a task or a story still without one, the epic's. The nearest declaration wins: task, then story, then epic. Other kinds only have their own. `ariane tasks --json`, `ariane show --json` and the interface give each item its `effective_release`: the `name`, its `source` (`own`, `story` or `epic`), the item it comes `from` as `<node>#<id>`, its `position` in the delivery order of the item's node (from 0, `null` when the list lacks it or none applies) and whether it is `parking`; `null` when no header of the chain carries a release.

**Questions.** A question carries, besides its own keys above, only `ariane`, `node`, `id`, `title`, `status`, `created`, `parent` (a story or an epic, so the questions of a piece of work show with it), `priority`, `impact`, `rank`, `depends_on` (another question it waits for), `refs` and `external`; the other core keys describe work or a wait on work. A tool that groups items by category reads `open` as `waiting`, `answered` as `done` and `dropped` as `dropped`. Recording an answer — `ariane answer`, the interface, an agent editing the header — writes `status: answered`, `answer` and `answered` together, and the reasoning of the answer goes into a `## Réponse` section of the body, in the content's language. Recording an answer then **offers to plan the tasks it leads to**, and creates none without the user's confirmation: each task is created in the question's node, under the question's `parent` story when it has one, with the question in its `refs`, and is listed in the question's `outcome` ([ADR-0031](docs/adr/0031-record-pending-decisions-as-questions.md)). The interface offers it as an optional field under the answer; an agent asks it through the user's interactive questionnaire. A question with no `answer` to give is `dropped`, the reason in its body.

**Asking and answering.** The CLI and the interface run the same code, write at once and never commit:

- `ariane questions [node]` lists the questions of a node, `--all` of the tree, open first, each with whom it is asked to, since when (`created`), its recommendation and the items that depend on it; `--status <s>` and `--asked-to <handle>` filter; `--json` gives the same.
- `ariane ask <node> <title>` creates a question, its id the next `Q` of the node, with `--to <handle>` (repeated, at least one), `--by <handle|agent>`, `--option <id>=<label>[:<summary>]` (repeated), `--recommend <id>` and `--blocks <ref>` (repeated), which adds the question to each blocked item's `depends_on`. An undeclared handle, a duplicate option id or a `--recommend` naming no option is refused.
- `ariane answer <node>#<id> <option-id>`, or `--text <answer>` for a question without options, or `--other <id>=<label>` to add the option and choose it, with `--reason <text>` for the `## Réponse` section and `--outcome <ref>` (repeated); `--drop` sets `dropped` instead. It then asks « Créer des tâches à partir de cette réponse ? » when interactive; `--task "<title>"` (repeated) creates them without asking, `--no-tasks` skips the offer. An unknown option id, or a question that is not `open`, is refused.

**Creating an item.** `ariane new <node> <kind> <title>` creates a task, a story, an epic, a reflexion or a ressource, and is how an agent creates one; a question is created with `ariane ask`. It writes at once and never commits:

- `<node>` is the node's path, `.` for the home node, and MUST be an existing directory under `tree/`; `<kind>` is `task`, `story`, `epic`, `reflexion` or `ressource`. The item takes the next id of its kind in the node, archives included (§1.4), and the file `<id>-<slug of the title>.md` in the kind's directory, created when missing; a file already there is refused.
- It writes `ariane`, `node`, `id`, `title`, `created` (today) and the first line of `history` (*History*, above), observed, then what the options give: `--status <s>`, `--type <t>`, `--parent <ref>`, `--depends-on <ref>` (repeated), `--size <points>`, `--impact` and `--priority` (`low`, `medium`, `high`), `--release <name>` and `--refs <text>` (repeated), each a key of this section, written in the canonical order, then `--set <pair>` (repeated), any other key as *Changing a key* below reads it, applied after the options. A reference is written bare within the node and `<node>#<id>` across nodes (§1.4); `refs` are written as given.
- The status is `--status`, a status of the node's workflow (§1.5) for a task, a story or an epic, one of `open`, `trial` or `settled` for a reflexion; without it, the first status of the workflow in the `backlog` category, else in the `todo` category, else its first status, and `open` for a reflexion. A ressource has none, and no `history`. A status of the `done` category writes `closed` with today's date (*Closing date*, above).
- `--body <text>` writes the Markdown body after the header, `-` reading it from standard input.
- It refuses, writing nothing and saying why: an unknown node, a question or an unknown kind, an empty title, a status outside the kind's vocabulary, a status on a ressource, a size outside §1.3, a `--parent` or `--depends-on` naming no item, a `--release` that `ariane release assign` would refuse (§1.5 *Changing releases*), a `--set` pair that *Changing a key* refuses — `status`, `release` and `title` pointing to `--status`, `--release` and the title argument —, and every error `ariane doctor` would report on the item among the items of its node (§1.6) — a `parent` the kinds forbid, a status of the `waiting` category without `waiting_for`, a `type` outside its declared values — as well as a kind switched off in the node (`feature_off`) and `roles` or `personas` where they are not read (`roles_off`, `personas_off`). Its other warnings are printed and the item is written.
- It prints the new reference, `<node>#<id>`, and the file; `--json` gives `reference`, `id`, `path` (from the root of the content repository) and `warnings`. A refusal exits `1` and, with `--json`, gives `refused`.

**Changing a key.** `ariane set <node>#<id> <pair>…` changes keys of an item's header, and is how an agent changes a key that no other command owns ([ADR-0048](docs/adr/0048-change-header-keys-through-one-generic-setter.md)); a bare id names an item of the current directory's node. It writes at once and never commits:

- A pair is `<key>=<value>`, which replaces the value; `<key>=`, which removes the key; or `<key>+=<entry>` and `<key>-=<entry>`, which add an entry to a list, once, and take it out, a list left empty losing its key; taking out an entry that is not there changes nothing and warns, `` `docs/old.md` is not in `refs`, nothing removed ``, the other pairs applied. The pairs apply in order; a value is never split, so a list of several entries takes several pairs (`refs= refs+=a refs+=b`).
- A value is read as its key's type: for a core key, its type in this section — a size for `size`, a list for the list keys, a string otherwise; for a custom key declared under `[fields]` (§1.5), its declared type (`integer`, `number`, `boolean` as `true` or `false`, `list<string>`, `list<ref>`, a string otherwise); for an undeclared custom key, a string, or a list when it is one already or the pair adds or removes. A reference to an existing item is written bare within the node and `<node>#<id>` across nodes (§1.4), and `-=` takes out an entry written either way.
- It refuses the keys that a command owns, naming it: `status` (`ariane status`), `release` (`ariane release assign`), `rank` (`ariane rank`), `claimed_by` (`ariane claim`, `ariane unclaim`), `waiting_for`, `waiting_on` and `waiting_since` (`ariane status` into a status of the `waiting` category), `closed` and `history` (the commands that change a status or a holder), `answer` and `answered` (`ariane answer`), `options` (`ariane ask`, `ariane answer --other`), `ariane` (`ariane migrate`), and `id`, `node` and `created`, which never change.
- It refuses, writing nothing and saying why: an unknown or ambiguous item, an item without a versioned header, a pair without `=` or without a key, a value that does not read as its key's type, `+=` or `-=` on a key that is not a list, and every finding `ariane doctor` would report on the changed item among the items of its node (§1.6) that the item did not have before and that is an error, `feature_off`, `roles_off` or `personas_off`. An error the item already had does not refuse a change elsewhere. Its new warnings are printed and the item is written.
- Keys keep their place and a new key takes its place in the canonical order; custom keys and the body are kept. A header left unchanged writes nothing. A new `title` renames the file to `<id>-<slug of the title>.md` in the same write, every link to it rewritten as `ariane fix` rewrites them (§1.6); a name already taken is refused.
- It prints one line per changed key, `<node>#<id>  <key>: <value>` or `<node>#<id>  <key> removed`, `<node>#<id>  file: <path>` after a rename, and `nothing to change` when nothing did; `--json` gives `reference`, `path` (the new one after a rename), `changed` (each changed key to its new value, `null` when removed), `renamed` (`from`, `to`, `rewritten` — each file whose links were rewritten, with how many — and `mentioned`, or `null`) and `warnings`. A refusal exits `1` and, with `--json`, gives `refused`.

**Writing the body.** `ariane body <node>#<id>` writes an item's Markdown body, and is how an agent writes one ([ADR-0049](docs/adr/0049-write-item-bodies-through-the-cli.md)); a bare id names an item of the current directory's node. It takes one of three modes, and for each the text `-` reads it from standard input:

- `--append <text>` adds the text as a block at the end of the body, one blank line before it.
- `--section <heading> <text>` adds the text at the end of the first `## <heading>` section — before the next heading of level 1 or 2, a heading inside fenced code not counted —, or creates the section at the end of the body when it has none. The heading is given without its `##`, which is dropped if given.
- `--replace <text>` replaces the whole body. A leading heading of level 1 — the body's first line that is not blank, such as `# T038 — Chauffer la coque avant le contact` (§1.7) — is kept above the text; a text that opens on that same heading is not given it twice, one that opens on another level-1 heading is refused. A body without such a heading takes the text as it is; an empty text leaves only the heading, or no body.
- The text is trimmed of its surrounding blank lines and trailing spaces, and the body ends with one newline. It works on every kind, ressources and questions included; the header is never touched, its text kept as it is in the file.
- It refuses, writing nothing and saying why: an unknown or ambiguous item, a mode missing or given twice, an empty text to append or add, an empty heading or one spanning several lines, a replacing heading other than the kept one, and every finding `ariane doctor` would report on the item that it did not have before and that is an error, `feature_off`, `roles_off` or `personas_off`, as *Changing a key* refuses them. A body left unchanged writes nothing.
- It prints `<node>#<id>  body: <what changed>` — `block appended`, ``section `## <heading>` created``, ``block added to section `## <heading>` ``, `replaced`, `replaced, heading kept`, or `nothing to change`; `--json` gives `reference`, `path`, `mode` (`append`, `section` or `replace`), `section` (`heading` and `created`, or `null`), `heading_kept`, `changed` and `warnings`. A refusal exits `1` and, with `--json`, gives `refused`. It never commits.

**Claims and concurrency.** A task is taken by **claiming** it: its header names the holder in `claimed_by`, and the claim is committed and pushed so that every machine sees it ([ADR-0042](docs/adr/0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md)).

- **Concurrent.** Two distinct tasks are concurrent when a zone of one overlaps a zone of the other, or when a pair names them. Two zones overlap when they are in the same repository and the segments of one path are a prefix of the other's: `src/api` overlaps `src/api/x.rs` and `src/api/`, never `src/apix`. A zone's repository is the one it names, else the node's only repository (§1.5); a bare path is not allowed where the node has several, and where it has none, bare paths are compared only within the node. A pair is an `excludes` of one task, its story or its epic naming the other task, its story or its epic, either way round; a story or an epic stands for every task under it. Concurrency has no order: it keeps a task from starting while the other is held, never until the other is done.
- **Held.** A task is held when it carries `claimed_by`, or when its status is in the `in_progress` category without it.
- **Ready.** A task is ready when every item named in its own `depends_on`, its story's and its epic's is met, and every release its effective release waits for (§1.5) is delivered, closed or with all its work in `done` or `dropped`. A task, or a story or an epic not split yet, is met in the `done` category; a story or an epic that is split, when it is not dropped and its work that is not dropped is all done; a question when `answered` or `dropped`. A dependency on a task, a story or an epic of the `dropped` category is **not** met (§1.3 *Dropping*), nor one on a missing item, nor one on work caught in a cycle — a loop of work not finished, each waiting on the next; a loop through finished work holds nothing back. A dependency on the item itself, or on its own story or epic, is left out: that work contains it. The same applies to a story and an epic, with their own `depends_on` and their epic's. The order of a release list is not part of *Ready*: only the releases a `depends_on` names hold work back here, so work of a later release of the same list stays ready, and can be claimed, while an earlier one is undelivered; the forecast keeps the list's order and warns about such work once started (§3.3, `started_out_of_order`).
- **Available.** A task is available when its status is in the `backlog` or `todo` category, it is ready, it is not held, and it is concurrent with no held task. A task in the `waiting` or `blocked` category is not available, but `ariane claim` resumes it or takes it over (below).

`ariane tasks --json`, `ariane show --json`, `GET /api/items`, `GET /api/show` and the rows the interface's edits answer with give each task, story and epic `ready`, `true` or `false`, and `unmet`, what holds it back: each `reference`, `<node>#<id>` or `<node>@<release>`, with its `reason`, `not_done`, `dropped`, `open_question`, `missing`, `cycle` or `release_not_delivered` — its own dependencies first, then its story's, its epic's, then the releases. `ariane show` says it in words, on its `ready:` line. A row read in passing, such as a relation of `ariane show` or a hit of `ariane search`, carries neither.

A tool that reports availability — `ariane tasks --json`, `ariane show --json`, `ariane next --json`, `GET /api/items` and `GET /api/show` — gives each task `availability`, the first of these that applies: `closed` (`done` or `dropped`), `claimed` (with `claimed_by`), `in_progress` (held without a name), `not_open` (`waiting` or `blocked`), `not_ready` (with `unmet`, above), `concurrent` (with `concurrent_with`, each held task as `{"reference": "<node>#<id>", "reason": "zone"}` or `"pair"`), else `available`.

The commands:

- `ariane next [node]` prints the first available task of the `todo` category in the node and its descendants, by default the current directory's, in the forecast's order (§3.3) — releases in delivery order, then epic, story and the order of items, nodes by path —, the tasks the forecast does not schedule following in the order of items; `--all` for the tree, `--json` for the task and its `availability`. It writes nothing. With nothing available it says so and exits `2`.
- `ariane next [node] --claim` claims that task. When the claim loses a race, it takes the next available task, and exits `2` when none is left.
- `ariane claim <node>#<id>` claims a task of the `backlog` or `todo` category that is available, and is refused otherwise with its `availability` and what it names: who holds it, the tasks it is concurrent with and why, the dependencies not met. A task of the `waiting` or `blocked` category that is ready and concurrent with no other held task is claimed whoever holds it, without `--force`: held by the caller, the claim **resumes** it; held by someone else, it **takes it over**, rewriting `claimed_by` and saying whose claim it took; held by nobody, it takes it. A task of the `backlog`, `todo` or `in_progress` category held by someone else is refused: only `ariane unclaim --force` frees it.
- `ariane next [node] --claim` never resumes nor takes over a task of the `waiting` or `blocked` category: such a task waits for a person, and only a claim by name may decide that the wait is over.
- `ariane unclaim <node>#<id>` releases a claim the caller holds; `--force` releases anyone's and names the holder. It removes `claimed_by`; a task in the `in_progress` category gets the first status of the `todo` category of its workflow, and a task in `waiting` or `blocked` keeps its status.

Claiming — a takeover and a resumption included — writes `claimed_by` and the first status of the `in_progress` category in the node's workflow that has no `stage`, and removes the `waiting_*` keys; a workflow without one is refused. Claiming and `ariane unclaim` append the line of *History* (§1.3) in the same write, committed with `claimed_by`. The holder is the agent's key, `agent:<session>` or `agent:<session>/<agent>`, when the command runs in an agent session, else the `owner` of `config.toml`, which MUST be declared under the node's `[people]`. A claim never expires.

**Who is calling.** A command that names a holder takes it, in this order, from `--as <claimant>` (a global option), from the `ARIANE_CLAIMANT` environment variable, then from the `owner` of `config.toml`; a value that is neither an agent's key nor a handle is refused. In Claude Code, `ariane hook claude-code` runs as a `PreToolUse` hook on `Bash` as well, and appends `--as agent:<session>` (`agent:<session>/<agent>` in a subagent, from the hook's `agent_id`) to each `ariane claim`, `next`, `unclaim` and `whoami` of the command line that does not pass `--as` yet, through `updatedInput`, deciding no permission; a line holding a command substitution or a here-document is left unchanged. A command run by Claude Code (`CLAUDE_CODE_SESSION_ID` set) that finds no `--as` nor `ARIANE_CLAIMANT` MUST be refused rather than fall back to the session id, which a conversation shares with its subagents, or to the owner. `ariane whoami` prints the claimant and where it came from (`--json`: `claimant`, `kind` `agent` or `person`, `source` `as`, `variable` or `owner`), and exits `3` with the reason when there is none ([ADR-0042](docs/adr/0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md), amended).

These three commands, and only they, commit and push. Each one:

1. requires the content repository to be on its default branch — the branch `origin/HEAD` names, else `origin/main`, else `origin/master` — with an upstream, and is refused otherwise;
2. is refused when the item's file has uncommitted changes, staged or not, or when the branch has commits its upstream lacks;
3. fetches, fast-forwards the branch (refused when that would touch an uncommitted file), reads the tree again and checks availability;
4. writes the item's file and commits that file alone, with the message `Claim <node>#<id> for <holder>`, followed by ` (taken over from <former holder>)` for a takeover, or `Unclaim <node>#<id> (held by <holder>)`;
5. pushes. A push refused because the upstream moved undoes the local commit, every other file left as it was, and starts again at step 3, so that `claim` answers with the new `availability` — "already taken" when someone claimed it first — and `next --claim` moves on. Any other failure undoes the commit and reports the error, and nothing is claimed.

**One writer at a time in a clone.** Every git write Ariane makes in a content clone holds the **clone's lock**, an operating-system file lock on `ariane/clone.lock` under the repository's common git directory, which the system releases when the process ends, however it ends: `claim`, `next --claim` and `unclaim` from step 1 until their push is settled; `ariane serve` for each write of the interface — `PATCH /api/items` and every other writing endpoint, `POST /api/commit`, `/api/push`, `/api/pull` and `/api/discard` — and for the pull it makes as it starts; `ariane pull` for its pull. A commit of the interface therefore never takes a claim's file under the owner's message, and a discard never reverts a claim between its write and its commit. The CLI waits for the lock at most 30 seconds and `ariane serve` 10, or `ARIANE_LOCK_WAIT` seconds for either; past that, a claim command is refused (exit `1`) and `ariane pull` fails, both saying the clone is busy, and the interface answers `423` with the reason. Reads take no lock, and a directory that is not a git repository has none ([ADR-0042](docs/adr/0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md), amended).

`claim` and `next --claim` then set the focus of the agent on the task (§1.3 *Branches and pull requests*); a person has no focus. A refusal exits `1`, its reason on stderr. With `--json`, `claim` and `next --claim` print `{"claimed": <row>, "resumed": <bool>, "taken_over_from": <holder or null>}`, `unclaim` prints `{"unclaimed": <row>, "held_by": <holder>}`, a refusal prints `{"refused": <reason>, "task": <row or null>}`, and `next` with nothing available prints `null`; each row is the task's `ariane tasks --json` row after the change. The interface claims nothing: `PATCH /api/items` never writes `claimed_by`, and a card moved into the `in_progress` category is not claimed. `POST /api/items/unclaim`, with the item's `path` and `from`, the holder the interface showed, runs `ariane unclaim --force` within the write's hold of the clone's lock: `409` with the `current` holder when it is no longer `from`, `422` when the command refuses (the task's file has uncommitted changes, the clone is not on its pushed default branch), `502` when git fails, the push included, and otherwise `{"unclaimed": <row>, "held_by": <holder>, "items": [...]}`, `items` being every row of `GET /api/items` whose `availability` changed. `ariane show --json` and `GET /api/show` give a task's `relations.concurrent`: every open task concurrent with it, held or not, each its row with the `reason`, `zone` or `pair`; `ariane show` lists them on its `concurrent:` line. `ariane people --json` and `GET /api/people` give each person `holds`, the tasks whose `claimed_by` names them.

Any other key is a **custom key**. A custom key SHOULD be declared in the node's `node.toml` (§1.5). A tool that reads an item MUST preserve every key it does not know, unchanged, when it writes the item back.

The body of the item MUST NOT restate in prose a fact the header carries.

### 1.4 Identifiers and references

- An `id` identifies an item **within its node**.
- Inside the same node, an item is referenced by its bare id: `T022`.
- Across nodes, an item is referenced as `<node>#<id>`: `daedalus/talos#T022`.
- A relation that has no direction, such as `excludes`, is written on one of its two items only and read from both; writing it on both is allowed and never required.
- A file name MUST begin with the item's id followed by `-` and a slug: `T022-oil-the-ankle-valve.md`.
- An id SHOULD start with the prefix of its kind followed by a number: `T` for tasks, `E` for epics, `S` for stories, `Q` for questions, `R` for reflexions, `D` for ressources (`T038`, `E002`, `S004`, `Q003`, `R012`, `D002`). A new id takes the number after the highest of its prefix in the node, archives included, written in the node's style: padded with zeros to the widest padded id of that prefix (`T045` after `T044`), unpadded where none of them is (`Q14` after `Q13`), in the style of the node's other ids for the first id of its prefix, and with three digits in a node without ids. `ariane new`, `ariane ask` and `ariane answer` allocate ids this way; `ariane migrate` allocates them per node and per prefix with three digits.

### 1.5 `node.toml`

A node MAY carry a `node.toml` file at the root of its directory. It describes the node, names where its vision is and where its product documents live, says which kinds of items it uses, declares custom fields, the status workflow, the releases, what sizes cost, how a release's changelog is written, the people items wait for, and the rights, roles and personas stories are written for, and may name the node's development server.

**Description.** A top-level `description` key MAY describe the node: its role, its host repository, its stack, its sources of truth. It is a Markdown string, multi-line with TOML's `"""`, and it is **not inherited**: it describes the node whose `node.toml` holds it ([ADR-0017](docs/adr/0017-keep-a-nodes-judgment-in-its-items.md), amended). Durable rules and conventions of the node belong in its ressources, not here.

```toml
description = """
Same-day delivery for gods and mortals: tracking, couriers, proof of delivery. Hosted in `hermes/express`.

- Stack: TypeScript, Node, React.
- Tracker: the monday board of Hermes Express, which the statuses are sent to.
"""
```

**Vision.** **Not implemented yet.** A top-level `vision` key MAY name where the node's vision is — its purpose, its users, its core, its product requirements — in one of two forms ([ADR-0046](docs/adr/0046-name-a-nodes-vision-and-where-its-product-documents-live.md)):

- a **reference to a ressource**, its bare id in the node or `<node>#<id>` (§1.4), such as `vision = "D004"` or `vision = "hermes#D002"`; the item MUST be a ressource;
- a **pointer** to a document of the node's host repositories (§5.3), such as `vision = "docs/prd.md"`, resolved as every pointer is (§5.4).

A value that holds `#` or is an item id is a reference; any other is a pointer, and MUST satisfy rules 1 to 4 of §5.3. The key only points: the vision's text stays in the ressource or the document. It is **not inherited**: a node whose vision is its parent's names it, `vision = "hermes#D002"`. A node without `vision` has none, whatever its repositories hold.

**Documents.** **Not implemented yet.** A `[documents]` table MAY say where the node's product documents live in its host repository ([ADR-0046](docs/adr/0046-name-a-nodes-vision-and-where-its-product-documents-live.md)): `prd`, the product requirements, `docs/prd.md` by default, and `architecture`, `docs/architecture.md` by default. Each value is a pointer path satisfying rules 1 to 4 of §5.3, so never a file at the root of the repository. No other key is allowed. They are where a new product document is written; Ariane reads none of them as the vision unless `vision` names it.

```toml
vision = "docs/product/prd.md"

[documents]
prd = "docs/product/prd.md"
```

**Repositories.** A top-level `repositories` key MAY name the node's host repositories, a list of `<owner>/<repo>` as their git remote names them, such as `repositories = ["hermes/express"]`. A node without the key uses the list of its nearest ancestor that has one, as a whole. It is where the pointers of the node's items are looked up (§5, [ADR-0041](docs/adr/0041-point-to-host-repository-files-from-item-bodies.md)), and the repository of a `touches` path written without one, when the list has a single entry (§1.3).

**Read branches.** A top-level `[read_branches]` table MAY name, per repository, the branch read in it, keyed by `<owner>/<repo>`; a repository it does not name is read on its default branch (§5.4). A node without the table uses the table of its nearest ancestor that has one, as a whole.

```toml
repositories = ["hermes/express"]

[read_branches]
"hermes/express" = "develop"
```

**Features.** A `[features]` table says which kinds of items the node uses ([ADR-0035](docs/adr/0035-switch-features-on-per-node.md)). Every key is optional and inherited on its own (below):

- `epics`, `stories`, `questions`, `reflexions` and `ressources` are booleans, `true` when no node above declares them. Tasks are always used and have no key.
- `stories.roles` says whether stories are written for roles, which hold rights ([ADR-0038](docs/adr/0038-give-stories-roles-and-rights-beside-personas.md)); it is `false` when no node above declares it, and counts as on only where `stories` is on too.
- `stories.personas` says whether stories are written for personas, each holding a role; it is `false` when no node above declares it, and counts as on only where `stories.roles` is on too, and so `stories`.
- Both are written in a `[features.stories]` table, as `roles` and `personas`, whose `enabled` key is then the value of `stories`: `stories = false` and `[features.stories]` with `enabled = false` say the same.

No other key is allowed, in `[features]` or in `[features.stories]`.

```toml
[features]
reflexions = false

[features.stories]
roles = true
personas = true
```

Personas were read wherever they were declared before this table existed: `ariane migrate` writes `[features.stories] personas = true` in each node that declares `[personas]` and inherits the feature off, once per branch, so that they still are. Since a persona holds a role, it also writes `roles = true` beside it in each node that switches personas on, itself or by the same migration, while inheriting `stories.roles` off, once per branch. A persona without a `role`, where personas are read, makes its `node.toml` need a human: `ariane migrate` names each such persona and never invents a role; the owner declares the roles, sets `role` on each persona, names the roles in the stories, then runs `ariane migrate` again.

A feature switched off hides its kind from the interface's menu on the node. Nothing else hides an entry of the menu, but a node without `vision`, which hides *Vision*; a group of the menu whose entries are all hidden disappears with its title (**not implemented yet**, [ADR-0047](docs/adr/0047-group-the-menu-under-fixed-titles-ordered-by-use.md)). A feature switched off never deletes nor invalidates an item, and `doctor` warns about the items it hides (§1.6). `ariane schema --json` lists the keys under `node_toml.features`, each with its `default`, the `kind` it switches and the feature it belongs to (`parent`). It describes `[rights]`, `[roles]` and `[personas]` under `node_toml.rights`, `node_toml.roles` and `node_toml.personas`: the form of their ids, their keys, the feature that has them read, and their inheritance.

**Fields.** Each `[fields.<key>]` table declares one custom key:

- `type` MUST be one of `string`, `integer`, `number`, `boolean`, `date`, `ref`, `list<string>`, `list<ref>`, `enum`.
- When `type = "enum"`, `values` MUST list the allowed strings.
- `required` MAY be `true`; it defaults to `false`.

No other key is allowed.

**Workflow.** Each `[[workflow]]` entry declares one status:

- `id` MUST be unique within the workflow and match `^[a-z][a-z0-9-]*$`. It is the value written in items, and it is stable.
- `label` is free text shown to humans. Changing it MUST NOT require any change to items.
- `category` MUST be one of `backlog`, `todo`, `in_progress`, `waiting`, `blocked`, `done`, `dropped`. `waiting` is for an item that waits for someone — a review, an answer — named in `waiting_for`; `blocked`, for one that cannot move until something else happens.
- `stage` MAY say where the work of the status stands within its category, for the forecast (§3). Its one value is `testing`, which only a status of the `in_progress` category MAY declare: the work is done, only its testing is left.

No other key is allowed in an entry. The order of entries is the display order. Claiming a task writes the first status of the `in_progress` category without `stage`, and releasing it from that category the first status of the `todo` category (§1.3 *Claims and concurrency*).

```toml
[[workflow]]
id = "a-tester"
label = "À tester"
category = "in_progress"
stage = "testing"
```

**Releases.** Each `[[release]]` entry declares one release of the node, a delivered version of the product, even internal ([ADR-0023](docs/adr/0023-plan-by-releases-declared-in-order-per-node.md)):

- `name` MUST be given, non-blank and unique within the list; it is free (`1.8.0`, `0.3`, `mango`) and is the value items write in `release`.
- `parking` MAY be `true` to mark a release that is never scheduled and never closed, such as `plus-tard`; it defaults to `false`.
- `target` MAY give a desired date, `YYYY-MM-DD`, as a TOML date or a string. It only checks a forecast; it never changes the order.
- `closed` MAY give the day the release was closed, `YYYY-MM-DD`, as a TOML date or a string. `ariane release close` writes it (§1.5 "Closing a release"); a parking release MUST NOT carry it. A closed release takes no more work ([ADR-0029](docs/adr/0029-close-a-release-in-node-toml-and-give-its-changelog.md)).
- `depends_on` MAY list the releases that must be delivered before any work of this one starts ([ADR-0030](docs/adr/0030-let-a-release-depend-on-releases-of-other-nodes.md)), mostly releases of other nodes' lists, since a release already waits for the releases above it in its own list (§3.3), each written `<node>@<release>`: `<node>` is the path of a node and `<release>` a release of the list that node plans against, whichever node declares it, so `hermes/express/courier-app@1.4`. `@<release>`, the node left out, names a release of the same list. The text before the first `@` is the node, the rest the release, both trimmed; a reference without `@` or without a release is refused, so the `node.toml` does not parse.

No other key is allowed. The order of entries is the delivery order, and the forecast holds it strictly: no work of a release starts before the non-parking releases above it are delivered ([ADR-0043](docs/adr/0043-keep-releases-in-their-declared-order.md), §3.3). A `depends_on` naming a release above it in the same list is redundant and valid; one naming a release below it moves the release after that one.

```toml
[[release]]
name = "1.0"
target = 2027-03-01

[[release]]
name = "2.0"

[[release]]
name = "plus-tard"
parking = true
```

```toml
# tree/hermes/express/node.toml
[[release]]
name = "3.0"
depends_on = ["hermes/express/courier-app@1.4"]
```

**Estimates.** An `[estimates]` table says what each size costs in hours of focused work, and how testing is added ([ADR-0025](docs/adr/0025-estimate-in-hours-of-focused-work-per-node.md)). Every key is optional:

- `1`, `2`, `3`, `5`, `8`, `13` give the hours of that size, a number above zero. A key is a size, bare or quoted (`5 = 24` or `"5" = 24`); a table cannot add a seventh size.
- `default` is the size an item without `size` counts as, one of the six, written as text (`default = "3"`); its hours are an assumption.
- `test_ratio` is the hours of testing added after each hour of work, a number zero or above; `0` removes testing.
- `tester` is who tests: `owner`, whose hours the testing consumes, or `others`, whose testing only delays the release.

No other key is allowed. A node with no `[estimates]` anywhere above it uses:

```toml
[estimates]
1 = 2
2 = 4
3 = 12
5 = 24
8 = 48
13 = 80
default = "3"
test_ratio = 0.25
tester = "owner"
```

Until `ariane migrate` renames them, the keys of version `2`, `XS` to `XL`, are read as the sizes `1` to `8`, and a `default` naming one of them as its new size; `doctor` reports them.

The hours an item weighs are computed, never written: a task weighs the hours of its `size`, else those of `default`; a story with tasks weighs the sum of its tasks and an epic with stories the sum of its stories, their own `size` ignored; a story or an epic not split yet weighs its provisional `size`, else `default`. A question weighs nothing and counts in no sum. Dropped work counts in no sum, and a story or an epic whose children are all dropped weighs 0 hours. Finished work has nothing remaining; a task in a status of the `testing` stage has no hours of work remaining, and all its testing. Each piece of work adds `hours × test_ratio` of testing, priced by its own node. `ariane tasks --json`, `ariane show --json` and the interface give each task, story and epic its `estimate`: `hours` and `test_hours`, the `remaining_hours` and `remaining_test_hours` of the work neither done nor dropped, the `tester`, the `basis` (`size`, `provisional`, `default` or `tasks`), the `size` priced, and how many of the summed `parts` are `guessed` from a default or provisional size.

**Changing estimates.** A key of `[estimates]` is always written in the node's own `node.toml`, through `ariane estimates` or the interface (`PATCH /api/estimates`), which run the same code, write at once and never commit. Since the table is inherited key by key, setting a key on a node that inherits the others writes only that key there; nothing is copied down:

- `ariane estimates [node]` prints the nine values that apply to a node, by default the current directory's, each with where it comes from: the node itself (`own`), an ancestor, or the default above. `--json` gives `node`, `estimates` and `estimates_from`, which maps each key to the node that declares it, `null` for a default; `GET /api/nodes` gives `estimates_from` along with `estimates` for every node.
- `ariane estimates set <node> <key> <value>` writes one key: the hours of a size and `test_ratio` are numbers, `default` a size and `tester` a word (`ariane estimates set slashome/ariane 5 24`). A value the rules above refuse, or another key, is refused and nothing is written.
- `ariane estimates unset <node> <key>` removes it: the key is inherited again. Removing the last key removes the table.
- `PATCH /api/estimates` takes `node` and `estimates`, an object of keys whose value sets the key, or `null` to remove it; all of them are written or none. It answers as `--json`.

**Changelog.** A `[changelog]` table says how the changelog entry of a release is written ([ADR-0029](docs/adr/0029-close-a-release-in-node-toml-and-give-its-changelog.md)). Both keys are optional:

- `language` is the language of the headings: `en` (the default) writes `Added` and `Fixed`, `fr` writes `Nouveautés` and `Corrections`.
- `audience` names the reader the written changelog is for: `po`, `designer` or `user`. Only the skill that writes the changelog reads it; the raw entry of the CLI is the same for every reader.

No other key is allowed.

```toml
[changelog]
language = "fr"
audience = "po"
```

**People.** Each `[people.<handle>]` table declares one person an item may wait for, a question may be asked to or by, or who may hold a task (`claimed_by`): `name` MUST be given, free text; every other key is the person's id in a tracker, such as `monday = 81234567`. A handle matches `^[a-z][a-z0-9-]*$`. `ariane people rename <node> <old> <new>` (and `PATCH /api/people` with `rename_to`) rewrites the handle in `node.toml` and in the `waiting_for`, `asked_to`, `asked_by`, `claimed_by` and `history` holders of every item whose nearest declaration of the handle is that node; an agent (`agent`, `agent:<session>`) is never a handle and is left alone. `ariane people remove <node> <handle>` (and `DELETE /api/people`, `409` with `items`) is refused while an item waits for the person or a task is held by them, unless an ancestor declares the same handle, and lists those items: the owner takes them out of waiting, or releases them with `ariane unclaim <ref> --force`, first.

**Rights.** Each `[rights."<id>"]` table declares one right a role may hold: what the role may do ([ADR-0038](docs/adr/0038-give-stories-roles-and-rights-beside-personas.md)). `name` MUST be given, free text, the readable label; `description` MAY be given, Markdown, written between `"""` when it spans several lines; no other key is allowed. Only roles name rights: a story never does.

**Roles.** Each `[roles."<id>"]` table declares one role a story may be written for: an actor, holding a set of rights ([ADR-0038](docs/adr/0038-give-stories-roles-and-rights-beside-personas.md)). `name` MUST be given; `description` MAY be given, Markdown, who acts in this role; `rights` MAY be given, a list of ids each declared under an applicable `[rights]`; no other key is allowed. A role needs no persona. Rights and roles are read only where the feature `stories.roles` is on: elsewhere, a node has none, whatever its ancestors declare.

**Personas.** Each `[personas."<id>"]` table declares one persona a story may be written for: a typical user, holding a role ([ADR-0018](docs/adr/0018-name-the-personas-a-story-is-written-for.md), [ADR-0038](docs/adr/0038-give-stories-roles-and-rights-beside-personas.md)). `name` MUST be given, free text, the readable label; `role` MUST be given, the id of a role declared under an applicable `[roles]`; `description` MAY be given, Markdown saying who the persona is and what they want, written between `"""` when it spans several lines, like a node's; no other key is allowed. Personas are read only where the feature `stories.personas` is on, which counts only where `stories.roles` is: elsewhere, a node has none, whatever its ancestors declare ([ADR-0035](docs/adr/0035-switch-features-on-per-node.md)).

The id of a right, a role or a persona reads `[<group>:]<name>`, each part matching `^[a-z][a-z0-9-]*$`: `member`, `penelope`, or with a group where it means something, `hermes:admin`, `user:rh`, `public:visitor`. An id with a colon is a quoted TOML key.

```toml
[features.stories]
roles = true
personas = true

[rights."parcels:track"]
name = "Track a parcel"

[roles.sender]
name = "Sender"
description = "Has handed over at least one parcel."
rights = ["parcels:track"]

[personas.penelope]
name = "Penelope"
role = "sender"
description = """
Sends a parcel to Ithaca and wants to follow it **to the door**.
"""
```

**Inheritance.** A node inherits the `node.toml` of each of its ancestors, from the root down:

- `[features]`, `[fields]`, `[estimates]`, `[changelog]`, `[documents]`, `[people]`, `[rights]`, `[roles]` and `[personas]` accumulate key by key. A descendant MAY redeclare a key, a feature, an estimate, a person, a right, a role or a persona inherited from an ancestor, and the descendant's declaration wins: a feature switched off by an ancestor is switched on again by a descendant that sets it to `true`. Rights, roles and personas accumulate whether or not their feature is on, and are read where it is: rights and roles where `stories.roles` is on, personas where `stories.personas` is.
- A `[[workflow]]` declared in a node replaces the inherited workflow **as a whole**; entries are never merged.
- A `[[release]]` list declared in a node replaces the inherited list **as a whole**, the same way. A node with no list anywhere above it has none, and its items keep free `release` values.
- `description`, `vision` and `[proxy]` (or `[[proxy]]`) are never inherited.
- A node with no workflow anywhere above it uses the **default workflow**: one status per category, whose `id` equals the category.

**Changing a node.** A node's `description` and `[features]` are written in its own `node.toml`, through `ariane node set` or the interface (`PATCH /api/nodes`), which run the same code, write at once and never commit ([ADR-0036](docs/adr/0036-gather-node-settings-in-a-settings-section.md)):

- `ariane node [node]` prints, for a node, by default the current directory's, the first line of its description, the value of each feature with where it comes from (`own`, `from <node>`, or `default`), and where its workflow, releases, tracker, people, rights, roles and personas come from (rights and roles where `stories.roles` is on, personas where `stories.personas` is). `--json` gives `node`, `description`, `features`, `features_from` (each feature's node, `null` for a default) and `inherited` (`workflow_from`, `releases_from`, `tracker_from`, `estimates_from`, `people_from`, `rights_from`, `roles_from` and `personas_from`, the last four by handle or id). `GET /api/nodes` gives `features`, `features_from`, `workflow_from`, `people_from`, `rights` and `rights_from`, `roles` and `roles_from`, `personas` and `personas_from` for every node.
- `ariane node set <node>` with `--description <text>` (`-` reads it from standard input; written between `"""` when it spans several lines), `--no-description`, and `--feature <key>=on|off|inherit`, repeated for several, sets the description, removes it, or sets a feature or removes it so that it is inherited again. `stories` stays a boolean while it is alone, and becomes the `[features.stories]` table, its value in `enabled`, once `roles` or `personas` is set beside it. An unknown feature or value, an unknown node, or nothing to change is refused and nothing is written. Removing the last feature removes the table.
- `PATCH /api/nodes` takes `node`, `description` (a string; `null` or empty removes it) and `features`, an object whose keys are features and whose values are booleans, or `null` to inherit again; all of it is written or none. It answers as `--json`.
- **Not implemented yet.** `ariane node <node> --vision` prints the node's vision: the body of its ressource, as `ariane show` prints it, or the text of its document on the branch read (§5.4). It exits `1`, saying why, when the node has no `vision`, when the ressource does not exist, or when the document is missing, ambiguous or in a repository with no clone here. `--json` gives `node` and `vision`: `null`, or an object with its `value`, its `kind` (`ressource` or `document`), the `ref` of a ressource or the `resolution` of a document (§5.4), and its `text` once read. `ariane node <node> --json` and `GET /api/nodes` give the same `vision` without `text`, and the effective `documents` with where each comes from. `ariane node set <node> --vision <value>` and `--no-vision`, and `vision` in `PATCH /api/nodes` (`null` or empty removes it), write or remove the key, refusing a value of neither form.

**Tracker.** A `[tracker]` table binds the node to an external tracker. Its content is specified with the connectors (ADR-0011) and is out of scope of this section.

**Proxy.** A `[proxy]` table gives the node's development server a local name (ADR-0016): `host` MUST be a host name — labels of lowercase letters, digits and inner hyphens, separated by dots, such as `express.local` — and `port` MUST be the port it listens on, on `127.0.0.1`, from 1 to 65535. A node that runs several servers declares one `[[proxy]]` entry per server instead, each with its own `host` and `port`. No two entries of the tree MAY declare the same `host`. Routes are not inherited.

**Changing releases.** A release list is changed only in the `node.toml` that declares it, through `ariane release` or the interface (`POST`, `PATCH` and `DELETE /api/releases`, and `release` in `PATCH /api/items`), which run the same code; both write at once and never commit:

- `ariane release add <node> <name>` declares a release, last unless `--top`, `--before <release>` or `--after <release>` places it, with `--parking`, `--target YYYY-MM-DD` and `--depends-on <node>@<release>`, repeated for several. The name is trimmed; a blank name, a name the list already has or a target that is not a date is refused. A node with no list anywhere above it starts its own.
- `ariane release move <node> <name>` with one of `--top`, `--bottom`, `--before <release>`, `--after <release>` changes its place in the delivery order.
- `ariane release set <node> <name>` with `--parking` or `--no-parking`, `--target YYYY-MM-DD` or `--no-target`, and `--depends-on <node>@<release>` (repeated for several) or `--no-depends-on`, marks it as a parking release or not, sets or removes its target date, and replaces or removes the releases it waits for, the rest of its entry kept; at least one is required, and a target that is not a date is refused. `PATCH /api/releases` takes the same as `parking` (a boolean), `target` (a date, or `null` to remove it) and `depends_on` (a list, `[]` to remove it); `POST /api/releases` takes `depends_on` too.
- A `depends_on` is refused, on an add as on a set, when one of its references is not `<node>@<release>`, names a node that does not exist, a release its list does not declare or a parking release, or would close a cycle of releases, which the refusal names. `--parking` is refused on a release another one waits for.
- `ariane release rename <node> <old> <new>` renames it and rewrites `release` in every item, archived ones included, whose own value is the old name and whose node plans against that list, and the `depends_on` references to it in every `node.toml`, each keeping its node part.
- `ariane release remove <node> <name>` removes it, and is refused while an item of that scope still names it, listing them, or while another release waits for it in `depends_on`, naming them. Removing the last entry removes the list: the node then plans against its ancestors' list, or none.
- `ariane release assign <node>#<id> <name>` writes `release` on an epic, a story or a task that is not archived, and `--none` removes it. A name the item's effective list does not declare is refused, and so is a closed release, and any name when no list applies.
- `ariane release set <node> <name> --parking` is refused on a closed release.

A node that inherits its list cannot change it: the change is refused, naming the node that declares the list, rather than copying the list down. Every change of `node.toml` keeps its comments, the order of its tables and the keys Ariane does not know, touches only the lines it changes, and writes nothing when the result would not be a valid `node.toml`.

**Closing a release.** `ariane release close <node> <name>`, or `POST /api/releases/close` with `node`, `name`, `carry_over` and `dry_run`, closes a delivered release of the list `node` declares ([ADR-0029](docs/adr/0029-close-a-release-in-node-toml-and-give-its-changelog.md)). It writes at once and never commits:

1. It refuses an unknown, parking or already closed release, and a node that inherits its list.
2. The **open work** of the release is every task, and every story or epic not split yet, outside `archives/`, whose effective release (§1.3) is the release and whose status is neither `done` nor `dropped`. While there is some, the close is refused and lists it (`409` with its `items` from the API). With `--carry-over`, each open item gets `release` set, on itself, to the next release of the list that is neither parking nor closed; there being none is refused.
3. The **finished work** of the release (`done` and `dropped`, not archived) moves under `archives/tasks/`, `archives/stories/` or `archives/epics/` of its node. A story, then an epic, whose effective release is the release or one of whose children moves, follows when its own status is `done` or `dropped` and none of its children is left outside `archives/`; otherwise it stays, and the plan says why. Every Markdown file of the repository has its references to a moved file rewritten as `ariane fix` rewrites them, and a moved file has its relative link targets to files that stay rebased. A file already at the destination is refused.
4. It writes `closed = <today>` on the release's entry of `node.toml`, the rest of the file kept.
5. It prints the plan — the open work and where it goes, what moved and how many references were rewritten, the stories and epics kept and why — then the release's changelog entry. `--json` gives the same plan, with `blocked`, `carry_to` and the structured `changelog`.

Neither the close nor `--carry-over` changes a status, so neither touches `claimed_by` (§1.3 *Holder*): carried-over work keeps its holder, and finished work moves to `archives/` as written, a claim left on it being a `stale_claim`.

`--dry-run` (`dry_run`) computes the same plan and writes nothing; it does not refuse on open work, it reports it with `blocked` true, and the CLI then exits `2`. Nothing is written to the host repository.

**Changelog entry.** `ariane release changelog <node> <name>` (and `--json`), or `GET /api/releases/changelog?node=&name=`, gives the raw changelog entry of a release at any time; closing prints the same. It lists the finished work whose effective release is the release, archived or not: tasks, and stories or epics not split yet, of the `done` category. Its format is shared by every node:

```
## 2.4

### Added

- **Live tracking**: live courier map; ETA on the tracking page. (T001, T002)

### Fixed

- **Live tracking**: the tracking page stays readable in dark mode. (T014)
```

- The title is the release's name, without a date.
- A section is written only when it has lines: `Added`, then `Fixed`, which holds the work whose own `type` is `bug` or `fix`, then `Removed`, which holds the work whose own `type` is `removal`. The headings follow `[changelog] language` (`Nouveautés`, `Corrections` and `Retraits` in `fr`, where the subject is followed by ` : `).
- One line per subject, in bold: the largest unit the release delivers in full. A story or an epic is delivered in full when every piece of work under it — its tasks, and its stories not split yet, archived ones included and `dropped` ones excluded — is `done` with the release as its effective release. A piece of work's subject is its epic when the release delivers all of it, else its story when the release delivers all of that, else the work itself, under its own title; a story or an epic not split yet is its own subject unless its epic is delivered in full. The titles of the work of a subject are joined by `; ` on its line, which ends with the ids of that work, bare for the node that declares the list and `<node>#<id>` for a descendant's. Lines come in the order of their subjects: epics, stories, then single pieces of work, each in the order of items (§1.3).

**Changing a workflow.** Renaming a status id MUST go through `ariane status rename <node> <old> <new>`; removing a status still in use MUST go through `ariane status remove <node> <id> --into <other>`. Relabelling a status is an edit of its `label`, which changes no item. Both commands write at once and never commit:

- They change the `[[workflow]]` of the `node.toml` the node itself declares, keeping its comments, and every task, story and epic, archived ones included, whose `status` is the status and whose node takes its workflow from that declaration — the node and the descendants that inherit it. A node that inherits its workflow is refused, naming the node that declares it, and so is a node on the default workflow. Nothing is written when one change is refused.
- `rename` refuses an unknown `<old>`, and a `<new>` that is not a status id (§1.5 *Workflow*) or that the workflow already has. Every status keeps its category, so nothing else changes in the items, except their `history`: the status is rewritten in every line that names it, being the same status under a new id.
- `remove` refuses an unknown status, the last status of a workflow, an `<other>` that is the status itself or not in the workflow, and, without `--into`, a status still in use, listing the items. The items move into `<other>` as `ariane status` moves them (§1.3 *Changing a status*): the closing date, the holder — an item moved into the `backlog`, `todo`, `done` or `dropped` category loses its `claimed_by` (§1.3 *Holder*) —, the keys of waiting, and, into the `dropped` category, the question of *Dropping*, answered by the same `--dependents` and `--dependent`. An `<other>` that would take an archived item out of the `done` and `dropped` categories is refused, listing the items. The moved items get their line of *History* (§1.3); the past lines naming the removed status are left as they are.

### 1.6 Validation

`ariane doctor` checks every item against this section. It never modifies a file (ADR-0004).

| Finding | Severity |
|---|---|
| No front-matter, or `ariane` key absent | error — remedy: `ariane migrate` |
| `ariane` lower than the version the CLI implements | error — remedy: `ariane migrate` |
| `ariane` higher than the version the CLI implements | error — the CLI is outdated |
| A required core key is missing | error |
| A core key has a value of the wrong type (`rank` not an integer, `release` not a string, `refs` not a list, an `external` entry not `<connector>:<id>`, a `branches` entry not `<owner>/<repo>:<branch>`, a `pull_requests` entry not an `https://` URL) | error |
| `node` does not match the file's location | error |
| `id` duplicated within the node | error |
| `status` not in the node's effective workflow | error |
| `release` not a `name` of the node's effective `[[release]]` list, on any kind, when a list applies | error |
| A status or `closed` present on a ressource | error |
| An item in `archives/` whose status category is neither `done` nor `dropped`, a reflexion in `archives/` that is not `settled`, or a question in `archives/` that is `open` | error |
| A question whose `status` is not `open`, `answered` or `dropped`, or without `asked_to` | error |
| An `answered` question without `answer` or `answered`, or `answer`, `answered` or `outcome` on a question that is not `answered` | error |
| An `options` entry without `id` or `label`, with another key, or whose `id` is malformed or repeated; a `recommended` or (with `options`) an `answer` naming no option; `recommended` without `options` | error |
| An `asked_to` or `asked_by` handle declared under no applicable `[people]` (`agent` excepted for `asked_by`) | error |
| `outcome` pointing to an item that does not exist | error |
| On a question, a core key a question does not carry (§1.3 "Questions"); `asked_to`, `asked_by`, `options`, `recommended`, `answer`, `answered` or `outcome` on another kind | warning |
| `parent`, `depends_on` or `excludes` points to an item that does not exist | error |
| `parent` on an epic | error |
| `parent` points to an epic from an item that is not a story or a question | error |
| `parent` of a question that is not a story or an epic, or `parent` pointing to a question | error |
| `size`, `impact`, `priority`, `created`, `closed` or `target` outside its vocabulary or format; `size` written as text (`'5'`) or as a size of version `2` (`M`) in a version `3` file | error — for a `size` that stands for a size, the remedy names the integer to write |
| A custom key declared in `node.toml` has a value of the wrong type | error |
| A status in the `waiting` category without `waiting_for` | error |
| A `waiting_for` handle declared under no applicable `[people]` | error |
| A `roles` id declared under no applicable `[roles]`, where `stories.roles` is on | error (`unknown_role`) |
| A `personas` id declared under no applicable `[personas]`, where `stories.personas` is on | error (`unknown_persona`) |
| On a story, a persona of `personas` whose role is missing from `roles` | error (`persona_role_not_named`) — remedy: add the role to `roles`, or remove the persona |
| `roles` on an item of a node where `stories.roles` is off | warning (`roles_off`) — remedy: switch it on with `ariane node set <node> --feature stories.roles=on` (and `stories=on` where stories are off), or remove the key |
| `personas` on an item of a node where `stories.personas` is off | warning (`personas_off`) — remedy: switch it on with `ariane node set <node>` and `--feature stories.personas=on`, preceded by `--feature stories.roles=on` where roles are off too, or remove the key |
| An item outside `archives/` of a kind whose feature is off in its node | warning (`feature_off`) — remedy: switch the feature on with `ariane node set <node> --feature <feature>=on`, move the item to a node where it is on, or archive it once closed |
| A `[personas]` table in a `node.toml` whose node has `stories.personas` off | warning (`unread_personas`) — it is never read; remedy: switch the feature on, or remove the tables |
| A `[roles]` or `[rights]` table in a `node.toml` whose node has `stories.roles` off | warning (`unread_roles`) — they are never read; remedy: switch the feature on, or remove the tables |
| A role whose `rights` names a right declared under no applicable `[rights]`, where `stories.roles` is on | error (`unknown_right`) — remedy: declare the right, use a declared one, or remove it from `rights` |
| A persona without `role`, where `stories.personas` is on | error (`persona_without_role`) — remedy: declare the role it acts in under `[roles]` and set `role` on the persona, or set `role` to a declared role |
| A persona whose `role` is declared under no applicable `[roles]`, where `stories.personas` is on | error (`unknown_role`) — remedy: declare the role, use a declared one, or set another `role` |
| `roles` or `personas` on an item that is not a story, `rank` on a ressource, or `closed` on a reflexion | warning |
| `waiting_for`, `waiting_on` or `waiting_since` on an item whose status is not in the `waiting` category | warning |
| `claimed_by` neither `agent:<session>` nor `agent:<session>/<agent>` with parts matching `^[A-Za-z0-9][A-Za-z0-9._-]*$`, nor a handle declared under an applicable `[people]` | error (`invalid_claimant`) |
| `claimed_by` on a task whose status is in the `backlog`, `todo`, `done` or `dropped` category | warning (`stale_claim`) — remedy: `ariane unclaim <node>#<id> --force`, or a status of the `in_progress`, `waiting` or `blocked` category |
| `claimed_by` or `touches` on an item that is not a task; `excludes` on an item that is not a task, a story or an epic | warning (`misplaced_claim_key`) |
| A `touches` entry that is not `<path>` or `<owner>/<repo>:<path>` (a path without leading `/`, empty, `.` or `..` segment, or `\`), that names a repository the node does not have, that is a bare path in a node with several repositories, or that the list repeats | error (`invalid_touch`) |
| An `excludes` reference to an item that is not a task, a story or an epic, to the item itself, to its own story or epic, or to a task under it | error (`invalid_exclude`) |
| Two held tasks that are concurrent, by zone or by pair (§1.3 *Claims and concurrency*) | warning (`concurrent_claims`) — a human releases one with `ariane unclaim --force` |
| A claim whose commit, the last that wrote `claimed_by` on the task, is more than 14 days older than the last commit of the content repository; measured on the history, never on today's date | warning (`old_claim`) — remedy: `ariane unclaim <node>#<id> --force` once the holder is known to have stopped, never automatic |
| A `depends_on`, own or inherited from a story or an epic, naming a task, a story or an epic of the `dropped` category, on an item that is neither `done` nor `dropped`; reported once, on the item whose `depends_on` names it, listing every item that waits on it | warning (`dropped_dependency`) — remedy: remove the dependency, drop the dependent, or keep it knowingly; never chosen by `doctor` |
| Items whose `depends_on` loop back on themselves, the `depends_on` of stories and epics included: never ready; finished work breaks a loop | error (`dependency_cycle`) — a human removes one of the dependencies the finding lists |
| A `history` that is not a list of strings, a line that does not parse as `<date> <status>[ <holder>][ ~]` (§1.3 *History*), a holder not written as a `claimed_by` is (a past holder's handle need not be declared any more), or a holder on an item that is not a task | error (`invalid_history`) — a human fixes the line |
| `history` lines out of chronological order | warning (`history_out_of_order`) — a human fixes the dates |
| The last `history` line naming another status than `status`, or another holder than `claimed_by`; only the last line's status is checked against the workflow, a status that left it since being history | warning (`history_mismatch`) — remedy: `ariane fix`, which appends a `~` line with the current status and holder (the holder on a task only), dated to the minute with the committer's UTC offset from the commit where git first saw them in the run of versions that reaches the file's last commit — the walk of the file's history `closed_approx` reads, renames followed —, else now, as when the change is not committed; never dated before the last line, which it never rewrites. A line that does not read leaves the item alone (`invalid_history` first) |
| An item with a status and no `history`, archived or not | warning (`missing_history`) — remedy: `ariane fix`, which recovers the whole `history` from the item's tracker ticket, else from git, else one line dated now, every line `~` (§1.3 *History*); the dry run prints each item's lines and their source, `--json` gives them as `lines` and `source` (`monday`, `git` or `now`) |
| `closed` on a task, an epic or a story whose status is not in the `done` category | warning — remedy: remove `closed`, or set a status of the `done` category |
| Open work (a task, or a story or an epic not split yet, outside `archives/`, neither `done` nor `dropped`) whose effective release is closed | warning — remedy: finish it and archive it, or plan it in a later release |
| A `[[release]]` `depends_on` naming a node that does not exist, a release the named node's list does not declare (or a node no list applies to), or a parking release; reported in the scope of the node declaring the entry | error (`unknown_release_dependency`) — a human fixes the reference or removes it |
| Releases whose `depends_on` loop back on themselves, a release depending on itself included; reported once, from the first release of the cycle in the order of node paths and names, with the path of the cycle (`a@1 -> b@2 -> a@1`), in the scope of any of its nodes | error (`release_dependency_cycle`) — a human removes one of the dependencies the remedy lists |
| A required custom key is missing | error |
| A file name that does not begin with the item's `id`, `-` and a slug | error — remedy: `ariane fix` (renames to `<id>-<current name>` and rewrites the links); a human when the name is the bare id |
| An item in `backlog/` or `archives/backlog/` | error — remedy: `ariane fix` (moves it into `tasks/` or `archives/tasks/` and rewrites the links) |
| A custom key not declared in any applicable `node.toml` | warning — `milestone` on a file of version `2` or later is one ([ADR-0024](docs/adr/0024-remove-milestone-from-the-header.md)) |
| A `node.toml` that does not parse, among others a key that is not allowed — at the top level, in a `[fields.<key>]` table, a `[[workflow]]` or `[[release]]` entry, or the `[features]`, `[features.stories]`, `[changelog]`, `[rights."<id>"]` (`name`, `description`), `[roles."<id>"]` (`name`, `description`, `rights`), `[personas."<id>"]` (`name`, `description`, `role`), `[documents]` (`prd`, `architecture`; not implemented yet) or `[proxy]` tables (the keys of `[people.<handle>]` other than `name` and of `[tracker]` are free) —, a feature that is not a boolean, a `stories` that is neither a boolean nor a table, an `[estimates]` key that is neither a size nor `default`, `test_ratio` or `tester`, hours zero or below, a `default` that is not a size, a negative `test_ratio` or an unknown `tester`, a workflow `category` or `stage` outside its vocabulary, or a `stage` on a status of a category other than the one it requires (`in_progress` for `testing`) | error — the node falls back on its inherited configuration until the file is fixed |
| An `[estimates]` table still keyed by a size of version `2` (`XS` to `XL`), or whose `default` names one | error (`legacy_estimates`) — remedy: `ariane migrate`; the table is read meanwhile, each old key as its new size |
| A `[proxy]` table or `[[proxy]]` entry whose `host` is not a host name, whose `port` is 0, or whose `host` another entry declares | error |
| A `repositories` entry of a `node.toml` that is not `<owner>/<repo>`, or that the list names twice | error (`invalid_repository`) |
| A `[read_branches]` key that is not `<owner>/<repo>`, or a value that is not a branch name | error (`invalid_read_branch`) |
| A `[read_branches]` key that is not among the node's repositories, its own or inherited | warning (`invalid_read_branch`) — it is never read |
| A `[read_branches]` branch whose `origin/<branch>` the clone here does not have | warning (`missing_read_branch`) — the default branch is read instead; a human fetches the clone, fixes the branch or removes the entry |
| A pointer of an item's body (§5.3) found in none of its node's repositories, every one of them cloned on this machine | warning (`broken_pointer`) — a human fixes the path, merges the branch that adds it, fetches the clone, or links the document otherwise |
| A pointer found in several of its node's repositories | warning (`ambiguous_pointer`) — a human moves the item into the node of the repository it means, points to a path only one of them has, or links the document otherwise |
| **Not implemented yet.** A `vision` that is neither a ressource reference nor a pointer path (§1.5), or a `[documents]` value that is not a pointer path | error (`invalid_vision`, `invalid_document`) — a human fixes the value |
| **Not implemented yet.** A `vision` naming an item that does not exist, or an item that is not a ressource | error (`unknown_vision`) — a human names the ressource that holds the vision, or removes the key |
| **Not implemented yet.** A `vision` document missing or ambiguous (§5.4); nothing when it cannot be known | warning (`broken_vision`) — the resolutions of `broken_pointer` or `ambiguous_pointer` |
| An `INDEX.md` anywhere in the tree | warning — remedy: move the node's description into the `description` of its `node.toml`, its judgment into the item it concerns, its rules into a ressource of the node, then delete the file |

### 1.7 Examples

An item, `tree/daedalus/talos/tasks/T038-chauffer-la-coque-avant-le-contact.md`:

```markdown
---
ariane: 3
node: daedalus/talos
id: T038
title: Chauffer la coque avant le contact
status: valide
type: code
parent: S003
depends_on:
  - T036
excludes:
  - S004
touches:
  - firmware/hull/
size: 3
impact: high
created: 2026-09-12
release: "0.1"
refs:
  - docs/adr/0004-heat-before-contact.md
branches:
  - daedalus/talos:feat/hot-hull
pull_requests:
  - https://github.com/daedalus/talos/pull/12
part: hull
tests:
  - heat_up
  - contact_burn
---

# T038 — Chauffer la coque avant le contact

…
```

A question, `tree/minos/labyrinth/questions/Q005-identifiants-des-salles.md`, which `T003` of the same node names in its `depends_on`:

```markdown
---
ariane: 3
node: minos/labyrinth
id: Q005
title: Comment identifier une salle du labyrinthe ?
status: answered
asked_to:
  - minos
asked_by: agent
options:
  - id: sequence
    label: Numéro d'ordre de construction
    summary: Stable, mais ne dit rien de la position de la salle.
  - id: coordinates
    label: Coordonnées sur la grille
    summary: Lisible sur un plan ; change dès que la salle est déplacée.
recommended: sequence
answer: sequence
answered: 2026-11-28
outcome:
  - T012
created: 2026-11-26
---

# Q005 — Comment identifier une salle du labyrinthe ?

…

## Réponse

Numéro d'ordre : une salle garde son identité quand les murs bougent ; les coordonnées décrivent sa place, pas la salle.
```

Its node, `tree/daedalus/talos/node.toml`:

```toml
[fields.part]
type = "string"
required = true

[fields.tests]
type = "list<string>"

[fields.type]
type = "enum"
values = ["code", "decision", "ecriture", "outil", "test"]

[[workflow]]
id = "a-faire"
label = "À faire"
category = "todo"

[[workflow]]
id = "en-cours"
label = "En cours"
category = "in_progress"

[[workflow]]
id = "a-tester"
label = "À tester"
category = "in_progress"

[[workflow]]
id = "valide"
label = "Validé"
category = "done"

[[workflow]]
id = "reporte"
label = "Reporté"
category = "backlog"

[[workflow]]
id = "abandonne"
label = "Abandonné"
category = "dropped"
```

## 2. Work calendar

Decided in [ADR-0026](docs/adr/0026-keep-the-work-calendar-personal.md), busy slots in [ADR-0034](docs/adr/0034-take-recurring-busy-slots-out-of-the-work-calendar.md). The calendar says when the owner works on what; it turns hours of focused work (§1.5) into dates.

### 2.1 Location

The calendar is `calendar.toml`, at the root of the owner's **personal** content repository, next to `settings.toml`. The personal repository is the one the `repo` key of `config.toml` names (`ariane config get repo`); when that key is not set, the content repository being worked on is the personal one. A `calendar.toml` in any other content repository MUST NOT be read: `doctor` reports it. A missing calendar is not an error: the roadmap then has no dates.

### 2.2 Form

```toml
version = 1
timezone = "Europe/Athens"
days_off = ["2026-12-24..2027-01-02"]
busy = [
  { days = "sat", from = "12:00", to = "13:00", label = "Market" },
  { days = "thu", from = "20:00", to = "23:00", every = 2, since = "2026-11-05", label = "Choir" },
]

[node."hermes"]
focus = 0.7
blocks = [{ days = "mon-wed", from = "09:00", to = "17:00" }]

[node."daedalus/talos"]
focus = 0.9
days_off = ["2027-08-02..2027-08-13"]
blocks = [
  { days = "tue,thu", from = "20:00", to = "23:00" },
  { days = "sat", from = "09:00", to = "13:00" },
]
```

| Key | Type | Required | Rule |
|---|---|---|---|
| `version` | integer | MUST | `1`. Changed only by `ariane migrate`. |
| `timezone` | string | MUST | An IANA time zone, such as `Europe/Paris`. Every block is written in it. |
| `days_off` | list of strings | MAY | Days off of every node: dates `YYYY-MM-DD` and inclusive ranges `YYYY-MM-DD..YYYY-MM-DD`, the first day not after the last. |
| `busy` | list of tables | MAY | Recurring busy slots of every node: the time a slot shares with any block, on a date it applies, is not worked. |
| `busy[].days`, `busy[].from`, `busy[].to` | string | MUST | Written as the `days`, `from` and `to` of a block; a slot never crosses midnight. |
| `busy[].label` | string | MAY | What the slot is, free text. |
| `busy[].every` | integer | MAY | The slot applies one week in `every`, `1` or more. Default `1`. |
| `busy[].since` | string | MAY, MUST when `every` > 1 | `YYYY-MM-DD`: the slot applies from that date on, in the weeks whose distance to the week of `since` is a multiple of `every`. Weeks start on Monday and are counted on civil dates in `timezone`. |
| `node."<path>"` | table | MAY | One per node with hours of its own; `<path>` SHOULD be a node of the tree, quoted. |
| `node."<path>".focus` | number | MAY | The share of the blocks that is focused work, above `0` and at most `1`. Default `1`. |
| `node."<path>".blocks` | list of tables | MAY | The node's weekly blocks of work. |
| `node."<path>".blocks[].days` | string | MUST | Days `mon` to `sun`, as single days, ranges and lists: `mon-fri`, `tue,thu`, `sat`, `mon,wed-fri`. A range does not wrap around the week. |
| `node."<path>".blocks[].from` | string | MUST | `HH:MM`, `00:00` to `23:59`. |
| `node."<path>".blocks[].to` | string | MUST | `HH:MM` after `from`, `24:00` at the latest. A block never crosses midnight: one that does is written as two. |
| `node."<path>".days_off` | list of strings | MAY | Days off of this node only, written as the global `days_off`. |

No other key is allowed. Adding `busy` did not change `version`: the key is optional and every earlier file keeps its meaning (ADR-0034). Writing the file keeps its comments and layout: `ariane calendar edit` saves the text exactly as the owner wrote it, and `ariane calendar set|unset` (§2.5) change only the keys they name.

### 2.3 Resolution

A node works on the blocks of the nearest node, itself or an ancestor, whose table has blocks: the **carrier**. Its descendants share the carrier's hours, its `focus` and its `days_off`, and the forecast runs on the carrier over every task below it ([ADR-0028](docs/adr/0028-compute-the-forecast-in-one-place.md)). A node with no carrier has no dates. The hours a carrier has per week are the sum of its blocks' lengths times their days, less the time the busy slots take out of them **on average over their recurrence** (a slot every two weeks covering three hours of blocks takes 1.5 h a week; a minute two slots cover counts once), and its **focused hours** are those times `focus`. The forecast does not average: it takes each slot out of the blocks of the dates it applies to (§3.4).

Only the owner has a calendar: agents and other people declare none ([ADR-0044](docs/adr/0044-forecast-work-held-by-others-beside-the-owners-sequence.md)). The work of a task held by anyone but the owner (§3.4) is laid on the carrier's blocks, for **half a working day of the carrier**: half its focused hours per working day, a working day being a weekday on which it has at least one block — on average, half of a day of blocks in wall-clock time (four hours on `mon-wed 09:00-17:00`). Without a carrier, 4 hours.

`ariane calendar [node]` prints the blocks, focus, days off and busy slots that apply to a node, the carrier when they are inherited, and the hours per week, the busy hours shown apart when there are some; without a node, those of the current directory's node, else of every carrier. `ariane calendar edit` opens the file in `$VISUAL` or `$EDITOR` (`vi` otherwise), from `version` and the system's time zone when it does not exist; it saves the file only when it has no error, and otherwise opens the editor again on the same text with the errors on top. Leaving the text unchanged, or emptying it, leaves the file as it was. `ariane calendar --json` and `GET /api/calendar` give the calendar, its valid part and its problems.

### 2.4 Validation

`ariane doctor` checks the personal calendar along with the tree. The findings of a node's table belong to that node's scope, and an overlap between two nodes to the scope of each of them; the others are reported when the whole tree is checked. Each finding is reported once.

| Finding | Severity |
|---|---|
| The file does not parse, has an unknown key, or lacks `version` or `timezone` | error |
| `version` higher than the version the CLI implements | error — the CLI is outdated |
| `timezone` that is not an IANA time zone | error |
| A day off, `days`, `from` or `to` outside its format, or a block whose `to` is not after its `from` | error |
| A busy slot outside its format, an `every` below `1`, an `every` above `1` without `since`, or a `since` that is not a date | error |
| `focus` outside `]0, 1]` | error |
| Two blocks of **different** nodes that share time on a day: an hour counts once | error |
| Two blocks of one node that overlap; blocks MAY touch (`12:00` ends one, starts the other) | error |
| A busy slot that overlaps a block, or another busy slot | not a finding — cutting blocks is what a slot is for |
| A `node."<path>"` table that names no node of the tree, such as a node renamed or moved | warning — its blocks still count, and still take part in the overlap checks |
| A `node."<path>"` table without blocks: its `focus` and `days_off` are never used | warning |
| A `calendar.toml` in a content repository that is not the personal one | warning — it is never read |

### 2.5 Writing the calendar

Besides `ariane calendar edit`, the calendar is changed one node or one global key at a time, through `ariane calendar set|unset` or the interface (`PATCH` and `DELETE /api/calendar`), which run the same code, write at once and never commit:

- `ariane calendar set <node>` with `--blocks "mon-fri 09:00-18:00; sat 10:00-13:00"` (the days, then the hours, blocks separated by `;`; empty for none) replaces the node's blocks, `--focus <0..1>` sets its focus and `--no-focus` removes it, `--days-off "2026-12-24..2027-01-02, 2027-05-01"` (separated by `,`; empty for none) replaces its own days off. The node's table is created, last, when it has none.
- `ariane calendar set` without a node, with `--timezone <IANA>`, `--days-off` and `--busy "sat 12:00-13:00 Market; thu 20:00-23:00 every 2 since 2026-11-05 Choir"` (per slot the days, the hours, then `every <weeks>` and `since <date>` in any order, then the label; slots separated by `;`; empty for none, which removes the key), sets the keys of every node. `--timezone` and `--busy` are refused with a node, `--blocks` and `--focus` without one.
- `ariane calendar unset <node>` removes the node's table.
- `PATCH /api/calendar` takes `node` with `blocks` (a list of `{days, from, to}`), `focus` (`null` removes it) and `days_off`, or no `node` with `timezone`, `days_off` and `busy` (a list of `{days, from, to, label?, every?, since?}`, replacing the old one); an absent key is left as it is. `DELETE /api/calendar` takes `node`. Both answer as `GET /api/calendar`.

A missing file is created from `version` and the system's time zone. Every change is checked with the rules of §2.4 on the calendar it would leave, and written only when that calendar has no error: an overlap, a value out of its format or range, refuse the change and the file is left as it was, an error already in the file included, until a change fixes it. The command prints each error; the interface answers `422` with `error` and `problems`, where an overlap names its two nodes (`node`, `other`) and the position of each block in its node's list, from 0 (`block`, `other_block`). Warnings do not stop a change and are printed, or found in the answer's `problems`. A new table for a node the tree does not have is refused; an existing one can still be changed or removed. The rest of the file, its comments and its other tables, is kept.

## 3. Forecast

Decided in [ADR-0028](docs/adr/0028-compute-the-forecast-in-one-place.md); the work others hold in [ADR-0044](docs/adr/0044-forecast-work-held-by-others-beside-the-owners-sequence.md). The forecast says when each release of a node should be delivered. One engine computes it, in the binary; every reader gets its result, and nothing it computes is written to a file.

### 3.1 Scope

The forecast of a node runs on the node's **carrier** (§2.3) over every task, story and epic below the carrier, archived ones included: one sequence of the owner's work, shared by its descendants, with the work others hold running beside it (§3.4). Without a carrier, it runs on the node itself and its descendants, in hours from now and without dates.

### 3.2 Work

- A **piece of work** is a task, or a story or an epic not split yet (a story without tasks, an epic without stories), which counts as one block at its provisional size, else at the default size (§1.5).
- Its hours are those of §1.5: for open work its remaining hours and testing, the whole of them for work in progress, since partial progress is not recorded. Work in a status of the `testing` stage (§1.5) has done its work: it counts only its testing hours. A task held by another in progress (§3.4) counts half a working day of the carrier for the holder's part, whatever its size and whoever holds it, then its testing hours, priced on its size as for any task; none of its hours of work are the owner's.
- Its release is its effective release (§1.3). Work of a parking release, open work of a closed release, work without effective release, work whose release no applicable list declares, work that depends on an open question and work that depends on dropped work is listed as **unscheduled**, with the reason (`parking`, `closed_release`, `no_release`, `undeclared_release`, `open_question`, `dropped_dependency`), and never scheduled. A reason of its dependencies comes before one of its release, and `open_question` before `dropped_dependency`. A closed release keeps its place and gives its closing date in `closed_on`: it is delivered, its finished work is shown, and nothing is scheduled in it. When the carrier's descendants declare release lists of their own, a release is identified by its name and the node declaring its list; releases are ordered by their place in their list, then by the path of that node, then moved after the releases they depend on, and each waits for the releases placed before it in its own list (§3.3).
- A question is never a piece of work: it weighs no hours, is never scheduled, and counts in neither the estimate nor the progress of its `parent` ([ADR-0031](docs/adr/0031-record-pending-decisions-as-questions.md)).
- Dropped work is left out. Finished work (`done` category) takes no hours: it is shown in its release at its `closed` date, else at the date approximated from git (§1.3, marked approximate), else without a date.

### 3.3 Order

Releases come in their declared order (§3.2), except that a release comes after the releases its `depends_on` names ([ADR-0030](docs/adr/0030-let-a-release-depend-on-releases-of-other-nodes.md)): the order is rebuilt by taking, each time, the first release of the declared order whose dependencies are all placed, so that without `depends_on` it is the declared order exactly. When none can be taken, the dependencies left loop: the first release left is placed anyway, its dependencies not placed yet are ignored, and the release is warned about as `dependency_cycle`. A dependency on a release the forecast does not schedule — of a list outside the carrier's scope, or parking — is ignored and warned about as `unscheduled_dependency`. Within a release, work is grouped by epic, then by story, each level and the work in the order of items (§1.3), nodes in the order of their paths; the work without epic, and within an epic the work without story, comes last.

**Releases follow each other.** The order of a list is strict ([ADR-0043](docs/adr/0043-keep-releases-in-their-declared-order.md)): a release waits for every release of its own list placed before it in the order above, as if it named them all in `depends_on`, and no piece of its work starts before they are delivered (below). Parking releases are out of the order and hold nothing back; work without release is not scheduled. These waits point backwards in the order, so they never close a cycle; a `depends_on` naming a release below it in the same list moves it after that release first, and the list then waits in that order. Across the lists of different nodes pooled by a carrier, releases interleave by place in their list then path of the declaring node, and only `depends_on` makes one wait for another: work of one list can still fill a gap in another's.

**Started work first, within its release.** Work of the `in_progress` category, `testing` stage included, is scheduled first among the work of its release, since the owner is on it now; among itself, in the order above. It is not pulled ahead of earlier releases: started work of a release that waits for an undelivered release waits in its release's place, and is warned about as `started_out_of_order`. It still waits for its dependencies: one on work not started is scheduled in its own turn, never pulled forward. Work held by another (§3.4) is not the owner's started work: it starts now, before everything, whatever its release's waits and its dependencies, and is still warned `started_out_of_order` when its release waits for an undelivered one; its testing, with `tester = "owner"`, comes first among the owner's work of its release once the holder's part ends, and waits neither for its dependencies nor for its release's waits: it belongs to work already running, and the owner's work concurrent with it waits for it.

Dependencies are met by the rule *Ready* of §1.3, which the CLI and the interface share; the forecast alone also ignores a dependency on open work it never schedules, below, and one on an item that does not exist, which `doctor` reports. `depends_on` is a constraint, the grouping a preference: the scheduler always takes the first piece of work in that order whose dependencies are delivered, and passes over the ones that are not, so a group can show a gap. That gap is filled with ready work of the same release, never with work of a release that waits for it. A dependency on a story or an epic is a dependency on all its work; the `depends_on` of a story and of an epic apply to every piece of work inside them. A dependency on work of the `done` category is met, and so is one on an `answered` or `dropped` question; a dependency on a task, a story or an epic of the `dropped` category is not: the work is unscheduled as `dropped_dependency`, and so is the work waiting on it — until the drop's question is answered (§1.3 *Dropping*); work that depends on an `open` question, directly or through its story or epic, is unscheduled as `open_question`, and so is the work waiting on it. A dependency on open work that is never scheduled (parking, no release, out of scope) is ignored and warned about. Work caught in a dependency cycle, and work waiting on it, stays unscheduled, and the cycle is warned about.

**Concurrent work never overlaps.** Two pieces of work concurrent by zone or by pair (§1.3 *Claims and concurrency*) are never in progress at the same time: a piece of work starts no earlier than the **delivery** of every concurrent piece placed before it, its testing and its validation by others included, since a claim and its zones last through review. Held work — held by another, or in the `waiting` category — is placed first, so the owner's work concurrent with it waits for its delivery; two held tasks concurrent with each other, which `doctor` warns as `concurrent_claims`, are both left running ([ADR-0044](docs/adr/0044-forecast-work-held-by-others-beside-the-owners-sequence.md)). While the owner's testing of work held by another is not placed yet, the owner's work concurrent with it waits for it; other ready work fills the wait.

**Release dependencies are constraints too.** No piece of work of a release starts before every release it waits for — those above it in its list, and those its `depends_on` names — is **delivered**: closed, or with all its scheduled work delivered (validation included), and the releases that one depends on in turn, up to a closed one. A release with no work left to schedule is delivered as soon as its own dependencies are. Started work waits like the rest; work handed to someone (waiting, or in testing by others) ignores release dependencies as it ignores its own. Work that waits, through its release, on work that can never be scheduled stays unscheduled, as `cycle` when it is part of the loop, else as `blocked_by_cycle`. One exception keeps the plan whole: when work depends on work of a release that waits for its own release — a task of `1.0` naming a task of `2.0` — that dependency, and the work it needs in turn, is not held back by its release: it is scheduled when the dependent needs it, ahead of its release, and the dependent is warned about as `depends_on_later_release`.

### 3.4 Scheduling

The owner works in sequence, from now on; the tasks others hold run beside that sequence ([ADR-0044](docs/adr/0044-forecast-work-held-by-others-beside-the-owners-sequence.md)). The scheduler counts in **focused hours from now**. A piece of the owner's work takes its hours, then its testing:

- with `tester = "owner"`, the testing takes the owner's hours right after the work;
- with `tester = "others"`, the testing is a **validation** that elapses from the end of the work, measured in the carrier's focused hours, while the owner goes on with the next piece of work; the work is delivered, and its release can end, only after it.

Work in a status of the `waiting` category takes none of the owner's hours: it is a validation from now that lasts its testing hours. Work in a status of the `testing` stage has no hours of work left: with `tester = "owner"` its testing takes the owner's hours, in its turn among the started work of its release; with `tester = "others"` it is, like waiting work, a validation from now that lasts its testing hours. Work handed to someone this way, waiting or tested by others, ignores its dependencies. Statuses of the `backlog`, `todo` and `blocked` categories are scheduled alike.

**Work held by another.** A task whose `claimed_by` names anyone but the owner — an agent, `agent:<session>[/<agent>]`, or a person's handle other than the owner's (§1.3 *Claims and concurrency*) — and whose status is in the `in_progress` category, outside the `testing` stage, is **held by another**. The owner is the `owner` of `config.toml`; when it is not set, every claim is another's. The holder's part starts now, takes none of the owner's hours, and lasts half a working day of the carrier (§2.3), whoever the holder is, measured in the carrier's focused hours like a validation by others; it ignores its dependencies and its release's waits, as work handed to someone does. Its testing then follows the node's `tester`: with `"owner"`, it takes the owner's hours, first among the owner's work of its release (§3.3); with `"others"`, it is a validation from the end of the holder's part; with `test_ratio = 0`, the task is delivered when the holder's part ends. Nothing else is held by another: there is no number of workers to declare, unclaimed work and work the owner claimed is the owner's, and a task held by another in the `testing` stage or the `waiting` or `blocked` category follows the rules above for its state. Without work held by another and without `touches` or `excludes`, the forecast is exactly the owner's sequence.

With a carrier, focused hours become moments: the carrier's weekly blocks are laid out from now in the calendar's time zone, the global days off and the carrier's skipped, and on each date the time of the busy slots applying that day taken out of them (§2.2), each block worth its length times `focus`, the hours accruing evenly over the block. A piece of work spread over several blocks has one segment per block. Moments are written RFC 3339 with the offset of the calendar's time zone; work further than ten years ahead has hours and no moment.

### 3.5 Result

The result gives, per release in delivery order — with its `name`, the node `declared_by`, its `target`, its `closed_on` and its `depends_on`, the releases it waits for as `<node>@<release>` — its epics then their stories then their work, each with its hours left, its span (from the start of its first scheduled work to the delivery of its last) and the first and last closing dates of its finished work. Each piece of work has its `stage` (`open`, `in_progress`, `testing`, `waiting` or `done`), its `worker` (`owner`, or the `claimed_by` of work held by another), its place in the owner's sequence (that of its testing for work held by another, `null` when the owner has no part in it), its start, its end, its delivery, its segments (work and testing) and its validation. Every moment carries its focused hours from now and, with a carrier, its date. Without a carrier the same sequence comes in hours only (“+36 h”).

### 3.6 Reading the forecast

`ariane roadmap [node]` prints the forecast of a node, by default the current directory's node: a header naming the node whose blocks give the dates (the node itself, or the carrier and the other nodes sharing its sequence), or saying there is none and that `ariane calendar edit` adds blocks; then the releases in delivery order, each followed by `(after <node>@<release>, …)` when it waits for others, their epics, stories and work indented, each with its hours left (work + testing), its span (dates in the calendar's time zone, or `+N h` from now without a carrier), its done and open counts or its stage, its `target` and `MISSED` when the forecast misses it; then the unscheduled work by reason and the warnings by kind, long lists cut with a count. `--release <name>` prints one release. The text does not name workers: the JSON carries each piece of work's `worker`, and the interface's Gantt names the holder of work held by another in the tooltip of its bar only — an agent by its shortened key, `agent 5d2e7b10…`, its whole key on hover, a person by their name in the node's directory —, with no lane, no label on the bar and no other view ([ADR-0044](docs/adr/0044-forecast-work-held-by-others-beside-the-owners-sequence.md) §6). `ariane roadmap <node> --json` and `GET /api/roadmap?node=<node>` give the same JSON: the engine's result, from `now` to the second.

**A node below its carrier** reads its part of the carrier's pooled sequence. The sequence is computed over the whole carrier; the result keeps the work whose node is the node asked or one of its descendants, at the place and moments the pooled sequence gives it (its `sequence` keeps its rank in the whole sequence, so it can show gaps). Every summary — the totals, each release, epic and story — is computed again from that work only: a span is the span of the node's part. A release is kept when it holds some of that work or when its list is declared by the node, an ancestor or a descendant. Unscheduled work and warnings keep the items of the node and its descendants, and the release warnings of the releases kept; a release's missed target is judged on all its work. The JSON says the node asked in `node` and the node whose blocks give the dates in `carrier` (`null` without a carrier, when the sequence runs on the node asked alone).

### 3.7 Warnings

The forecast carries its own warnings, counted by kind with the items they concern; `doctor` reports none of them ([ADR-0028](docs/adr/0028-compute-the-forecast-in-one-place.md) §5):

| Kind | Flags |
|---|---|
| `unsized` | A scheduled task without `size`, counted at the default size |
| `provisional` | A scheduled story or epic not split yet, weighed by its provisional or the default size |
| `without_story` | An open task without story |
| `without_epic` | A story with open work and without epic |
| `without_release` | Open work without effective release |
| `undeclared_release` | Open work whose release no applicable list declares |
| `missed_target` | Work, a story, an epic or a release whose `target` is earlier than its forecast delivery, or than its closing date for finished work; checked on future work only when dated |
| `contradictory_target` | A `target` later than the `target` of the story, the epic or the release that contains the work, or a story's later than its epic's |
| `dependency_cycle` | Work caught in a dependency cycle, left unscheduled; or `release <name>` whose `depends_on` would close a cycle of releases, the dependency ignored |
| `unscheduled_dependency` | Work depending on open work that is never scheduled; or `release <name>` depending on a release the forecast does not schedule; the dependency is ignored |
| `started_out_of_order` | Open work of the `in_progress` category, `testing` stage included, whose release waits for a release not delivered yet — not closed, with open work: one above it in its list or one its `depends_on` names; the detail names them. The work is scheduled in its release's place |
| `depends_on_later_release` | Work depending on work of a release that waits for its own release; that work is scheduled ahead of its release |

## 4. Size × impact matrix

Decided in [ADR-0033](docs/adr/0033-size-in-fibonacci-points-and-place-epics-on-the-matrix.md). The matrix shows what is cheap and worth it, by hours and impact; the interface draws it, and the dashboard reads its quick wins from the same rule.

### 4.1 Units

The matrix places **units**, never archived:

- every **epic**;
- every **story without epic** (no `parent`);
- every **task without story** (no `parent`).

A task under a story is represented by its story, and a story under an epic by its epic, whether or not that story has an epic: the work carried by a placed unit is never placed again. `impact` stays allowed on every kind of work (§1.3), but the matrix reads it on units only; nothing derives an epic's impact from its children. Done and dropped units are left out unless the reader asks to see them.

### 4.2 Columns

A unit's column is read from its computed `estimate` (§1.5): its `remaining_hours`, or its `hours` when done and dropped units are shown. The columns hold, an estimate of exactly the bound included:

| Column | At most |
|---|---|
| `≤ 1 week` | 1 week |
| `≤ 2 weeks` | 2 weeks |
| `≤ 1 month` | 4 weeks |
| `≤ 1 quarter` | 13 weeks |
| `more` | no bound |

A week is the focused hours per week of the node's carrier (§2.3), its blocks, less its busy slots on average, times its `focus`; without a carrier, or when they come to zero, a week is 40 hours, so the bounds are 40, 80, 160 and 520 hours. `GET /api/nodes` gives each node its columns in `matrix`: the `carrier` (`null` without one), the `week_hours`, the `columns` smallest first, each with its `label`, its `weeks` and its upper bound in `hours` (`null` for the last), and `quick_win_columns`. The interface never computes them. When the units shown belong to nodes whose bounds differ, each unit is placed by its own node's bounds and the headers show no hours.

### 4.3 Rows and edits

Rows are the values of `impact`, highest first; a unit without `impact` waits in a tray below the matrix. Dropping a unit in a cell writes its `impact` only: the column follows the estimate, and a unit moves across by a change of its size, or of the sizes of its parts, never by a drop.

### 4.4 Quick wins

A **quick win** is an open unit (neither `done` nor `dropped`) of `high` impact in one of the `quick_win_columns` smallest columns, `2`: at most two weeks of the carrier's work. The matrix highlights those cells; the dashboard lists up to three per pinned node, in the order of items (§1.3).

## 5. Pointers to host repositories

An item's body may point to a document of its node's host repository, such as a market study kept with the code, instead of copying it ([ADR-0041](docs/adr/0041-point-to-host-repository-files-from-item-bodies.md)). Ariane resolves the pointer on the machine where the repository is cloned, `doctor` reports a pointer that leads nowhere, and the interface opens it in its Files page.

### 5.1 Repositories

A node's host repositories are the `repositories` of its `node.toml`, or of its nearest ancestor that declares them (§1.5). The list is content: it is shared with everyone who reads the tree, and it MUST NOT hold a path of a machine.

### 5.2 Clones

Where a repository is cloned is personal: the `[clones]` table of `config.toml` maps each `<owner>/<repo>` to the path of its clone, a leading `~/` standing for the home directory.

```toml
[clones]
"hermes/express" = "~/code/express"
```

A key that is not `<owner>/<repo>` makes the configuration invalid. Every command but `ariane doctor`, and the agent harness's hook, record the clone of the current directory when its main working tree holds a content link or its `origin` remote is a repository some `node.toml` declares, unless the table already gives that repository a path that exists. The path recorded is the main working tree, never a linked worktree, and nothing is recorded under a temporary directory. The owner may edit the table by hand.

### 5.3 Pointers

A pointer is a link of an item's body, written either as a Markdown link, `[Delivery routes](docs/delivery/routes.md)`, or as a shortcut reference with no definition, `[docs/delivery/]`. Its target is a path from the root of the host repository. Fenced code blocks and code spans are not read.

A link target — its `%XX` escapes decoded — is a pointer when all of these hold:

1. it has no URL scheme (`https:`, `mailto:`…) and does not start with `#`, `/`, `~`, `./` or `../`;
2. it holds at least one `/`, and no whitespace and no `\`;
3. none of its segments is empty, `.` or `..`, a trailing `/` aside;
4. its first segment is not an item directory: `tasks`, `epics`, `stories`, `questions`, `reflexions`, `ressources`, `archives`, `backlog`;
5. it does not lead, from the directory of the item's file, to an existing path of the content repository.

A shortcut reference counts only when its label is such a target and the body defines no reference of that label (`[docs/delivery/]: …`); an image is never a pointer. The `#` fragment and a trailing `/` are dropped from the path the pointer names. A file at the root of a repository, whose path holds no `/`, cannot be pointed to. Links into the content repository SHOULD start with `./` or `../`.

### 5.4 Resolution

A pointer is looked up in each repository of its node, on the branch read, as last fetched: `origin/<branch>` when the node's `[read_branches]` names one for the repository and the clone has it; otherwise the clone's default branch, the branch `origin/HEAD` names, else `origin/main`, `origin/master`, else the clone's `HEAD`. A configured branch the clone lacks is reported along with the branch read instead. The working tree is never read, so an uncommitted file is not found. Ariane never fetches. The pointer is:

- **found** when exactly one repository has the path, a file, a directory, a symbolic link or a submodule;
- **ambiguous** when several have it;
- **missing** when none has it and every repository of the node has a clone here;
- **unknown** when none of the clones has it and some repository has no clone here;
- **not checked** when the node declares no repository.

`ariane show` prints each pointer with where it leads; `ariane show --json` gives them in `pointers`, each with its `target`, its `path`, whether it is a `shortcut`, and its `resolution`: a `state` among `found`, `ambiguous`, `missing`, `unknown` and `no_repository`, with the `repository`, `branch` and `kind` of a found one (and its `missing_branch` when the configured branch was not there), the `repositories` and the `branches` read of a missing one, and the `repositories` of the others.

### 5.5 Reading a repository

The interface's Files page shows, read-only, the repositories of the node in scope: their tree, then the directory or file chosen — its entries and its readme for a directory, a Markdown file rendered, any other text as is in a monospace font, and a message for a binary file, a file larger than 1 MiB, a symbolic link (with its target, never followed) or a submodule. A pointer of an item's body opens the page on its path.

Only a repository that a `node.toml` declares and that has a clone here is read, through git, on the branch of §5.4 for the node in scope; the page shows that branch, and says when the configured one is not fetched. A path is refused when it is absolute or holds an empty, `.` or `..` segment, a `\`, a NUL or a line break; nothing outside the repository's history can be reached.

### 5.6 Product documents

**Not implemented yet.** A node's product documents — its product requirements and its architecture — live in its host repository, versioned and reviewed with the code, so that the people who write the code read them ([ADR-0046](docs/adr/0046-name-a-nodes-vision-and-where-its-product-documents-live.md), [ADR-0021](docs/adr/0021-share-content-through-team-repositories.md)). They SHOULD be at `docs/prd.md` and `docs/architecture.md`, or at the paths the node's `[documents]` names (§1.5), and MUST NOT be at the root of the repository, which no pointer reaches. Items point to them (§5.3); a node's `vision` MAY name its product requirements. They are documents of the host repository, never items: no `node.toml`, no item and no `HANDOFF.md` is committed there.
