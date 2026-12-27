# ADR-0045 — Date every status change in the header

- **Status:** Accepted
- **Date:** 2026-12-27
- **Concerns:** SPEC §1.3, §1.5, §1.6; story `slashome/ariane#S020`, tasks `#T072`, `#T073`, `#T076`, `#T077`, `#T208`; reflection `slashome/ariane#R022`; amends [ADR-0027](0027-record-when-an-item-closes.md) and [ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md)
- **Depends on:** [ADR-0017](0017-keep-a-nodes-judgment-in-its-items.md), [ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md)

## Context

An item says which status it is in, not which ones it went through, nor when, nor who held it. Three needs ask for that record:

- **Seeing an item's path.** The daily of `slashome/ariane#S021` needs what changed yesterday; the owner needs to see how long an item waited, and in which status.
- **Measuring velocity per kind of worker** (`slashome/ariane#R022`). Sizes are hours declared for the owner's focused work ([ADR-0025](0025-estimate-in-hours-of-focused-work-per-node.md), [ADR-0033](0033-size-in-fibonacci-points-and-place-epics-on-the-matrix.md)); work held by an agent or a colleague lasts half a working day by fiat ([ADR-0044](0044-forecast-work-held-by-others-beside-the-owners-sequence.md)). Replacing both with measurements needs, for each task, when it entered `in_progress`, when it reached `testing` and `done`, and **who held it** meanwhile.
- **Dating the start of work.** [ADR-0027](0027-record-when-an-item-closes.md) dates the end only, in `closed`, and names its own limit: "Velocity needs start dates too, and `started` would be the second key of the same pattern. If a third follows, a transition log becomes worth its cost."

Git is the only record today, and a poor one. `src/history.rs` reads the statuses of every committed version of a file and the date of each commit. A status changed on Monday and committed on Friday is dated Friday; twenty content commits landed between 02:13 and 02:40 in the night of 2026-10-29 (checked in `slashome/ariane#S020`). `ariane status` writes at once and never commits (SPEC §1.3 *Changing a status*), so the gap is the rule, not the exception. Who held a task leaves no trace once it is done: every status writer removes `claimed_by` on entering the `done` category (SPEC §1.3 *Holder*).

The owner settled the format in `slashome/ariane#S020` (2026-10-29), before claims existed, and added the holder on 2026-12-27 while this ADR was written.

## Decision

> **A core key `history` lists every change of an item's status or holder, one line each: `<date> <status>[ <holder>][ ~]`. Every tool that changes a status or a holder appends the line.**

1. **The key.** `history`, a list of strings, oldest first, MAY on every item that carries a status — task, story, epic, question, reflexion — and MUST NOT on a ressource. It lives in the header because the header is where an item's state lives ([ADR-0017](0017-keep-a-nodes-judgment-in-its-items.md)).

   ```yaml
   status: done
   closed: 2026-12-28
   history:
   - 2026-12-20T09:00+01:00 todo ~
   - 2026-12-27T10:02+01:00 in_progress agent:3f2a/t072
   - 2026-12-27T15:40+01:00 testing agent:3f2a/t072
   - 2026-12-28T09:10+01:00 done
   ```

2. **The line.** Fields separated by one space:
   - the **date**: ISO 8601 to the minute with the writer's UTC offset, `YYYY-MM-DDTHH:MM±HH:MM`;
   - the **status** after the change, a status id;
   - the **holder** after the change, when someone holds the task: its full `claimed_by`, a `[people]` handle or `agent:<session>[/<agent>]`. Absent when nobody holds it, and always absent on a story, an epic, a question or a reflexion;
   - `~` when the date is **deduced** rather than observed: recovered from a tracker or from git, or added by `ariane fix`. It means nothing else, and is the only suffix.

3. **What makes a line.** A change of the status or of the holder; nothing else. A claim, a resumption and a takeover write their line in the same commit as `claimed_by`. An `unclaim` that keeps a `waiting` or `blocked` status writes the same status without a holder. An edit of another key, of the body, or of the keys of waiting writes nothing. A command that creates an item writes its first line.

4. **Who writes it.** Every tool that changes a status or a holder, through the same code where it can: `ariane status` and the interface's `PATCH /api/items` and `POST /api/items/rank`; `ariane claim`, `next --claim` and `unclaim`; `ariane ask` and `ariane answer`; `ariane status remove`, which moves items as `ariane status` does; `ariane fix`. A tracker connector that writes a status on pull, and a node's own script, follow the same rule ([ADR-0027](0027-record-when-an-item-closes.md) already binds them for `closed`).

5. **Renames rewrite, removals do not.** `ariane status rename` rewrites the status in every `history` line, since the status is the same one under a new id; `ariane people rename` rewrites the handle in the holders as it does in `claimed_by`. `ariane status remove` appends the move of the items it moves and leaves the past lines as they are: a status that left the workflow is still what happened.

6. **The header stays right; the history follows it.** `status` and `claimed_by` remain the source of truth for the present. `doctor` checks that the last line names them: a mismatch, or an item with a status and no `history`, is a warning whose remedy is `ariane fix`, which appends a `~` line dated from the commit where git first saw the current status and holder in their latest run, else now. `doctor` checks that every line parses, that the lines are in chronological order and that the **last** status is in the node's workflow; earlier lines only need a well-formed status id. It does not compare dates with today: it stays independent of the clock ([ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md)).

7. **`closed` stays.** `closed` remains the closing date and the source of truth for it, written by the same tool in the same change ([ADR-0027](0027-record-when-an-item-closes.md)). `closed_approx` remains the approximation from git for a `done` item without `closed`. `waiting_since` stays too.

8. **Recovery.** The items that exist before the key get their history once, every line marked `~`: from the tracker's activity log when the item has a ticket (monday today), from the git history of the content repository otherwise, the holder taken from the `claimed_by` of each version. That reconstruction is `slashome/ariane#T077`.

9. **No rotation.** A task goes through about ten changes; the key is never truncated nor moved out of the header.

10. **No version change.** An optional key leaves every file valid, as `rank` and `closed` did; the schema stays at `ariane: 3`.

> **Amended 2026-12-27: the recovery is a repair of `ariane fix`** (`slashome/ariane#T077`). An item with a status and no `history` is the `missing_history` warning of point 6, and its remedy recovers the whole key rather than appending one line: `ariane fix` already holds the dry run, `--apply`, the git walk and the date of the catch-up, and a second command would split one repair across two names. Sources are taken in order and never mixed within an item: the tracker's activity log, when every label it gives reads as exactly one status of the node's workflow; git otherwise; one line dated now when neither knows anything. An ambiguous label sends the whole item to git, since a history half-guessed from labels would look observed where it is not. Monday is only read, a missing token or an unreachable API falls back on git with a note rather than failing the repair, and an item that has a `history` is never recovered again, so the command stays idempotent. The tracker gives no holder; the line that brings the history up to the header adds the current one.

## Consequences

- Durations become measurable from the file alone: time in `in_progress`, in `testing`, in `waiting`, per holder, per size and per node. `slashome/ariane#R022` can replace the declared hours and the half day of [ADR-0044](0044-forecast-work-held-by-others-beside-the-owners-sequence.md) by measured ones.
- The daily of `slashome/ariane#S021` reads what moved since a date without walking git.
- Headers grow by about ten lines per finished task. Hand-reading gets longer; the interface and `ariane show` read it for the user.
- Every writer has one more rule to follow. A writer that forgets leaves a header whose last line disagrees with its status; unlike a forgotten `closed`, `doctor` sees it, and `fix` repairs it — with a deduced date.
- A hand edit of `status` is still possible and still discouraged: it costs a `~` line, which velocity may choose to ignore.
- Two facts are now stored twice: the closing date, in `closed` and in the last `done` line, and the start of a wait, in `waiting_since` and in the line that entered `waiting`. One tool writes each pair in one change, so they agree; when they disagree after a hand edit, `closed` and `waiting_since` win.
- An agent's session key ends up in content history. It names a session, not a person, and is already in `claimed_by` and in the claim's commit.
- A status removed from a workflow survives in old lines without a category. A measure that needs the category of a past status skips such lines.
- `doctor` cannot flag a date in the future, since it does not read the clock: a machine with a wrong clock writes wrong dates unnoticed.

## Alternatives considered

### A log of transitions in a separate file

A file per node, or per item, appended by every writer. Rejected for the reasons [ADR-0027](0027-record-when-an-item-closes.md) and [ADR-0022](0022-order-items-by-a-sparse-rank-in-their-header.md) gave: a second source of truth for the status, and a file every machine appends to at once, so every two status changes made on two machines conflict on merge (the risk of sharing content across machines, `slashome/ariane#E001`).

### Deduce everything from git

No key at all, as `closed_approx` does. Rejected: git dates commits, not changes. `ariane status` never commits, a commit groups many changes, a body edit or a migration hides the status change in the same commit, and nothing tells a wrong date from a right one. Kept only for recovery, marked `~`.

### A footer in the body

The same lines under a heading at the end of the body. Rejected: it does not make the header shorter where it matters, and the body is free text that people and agents rewrite without regard for a machine-written section.

### Structured YAML objects

`- {at: 2026-12-27T10:02+01:00, status: in_progress, by: agent:3f2a}`. Rejected: three to four times longer per line in a hand-read header, for no field a single-line grammar cannot hold.

### Only the kind of holder, or no holder

`in_progress agent` would be enough to measure per kind of worker, and shorter. Rejected by the owner: which agent held what is lost for good once `claimed_by` is removed, and the session key is already written in `claimed_by` and in the claim's commit. No holder at all would leave velocity per kind of worker to git archaeology on the claim commits, which works only for claims, never for a status set by `ariane status`.

### A `started` key beside `closed`

The second key [ADR-0027](0027-record-when-an-item-closes.md) foresaw. Rejected: it dates one moment of one path. A task resumed after a wait, handed over, or sent back from `testing` needs every segment, and `testing` and `waiting` would need keys of their own — the "third key" that ADR-0027 named as the point where a log pays for itself.

## Revisit if

- Headers of long-lived items (an epic, a reflexion on trial) grow past a few dozen lines, and the interface or the readers suffer.
- Writers routinely forget the line, so most lines end up `~` and velocity cannot trust them.
- Velocity turns out to need nothing beyond the start, the end and the holder: three keys would then be shorter than a list.
- Content is shared across machines so often that two writers append to the same item's history concurrently and conflict.
