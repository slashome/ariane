# ADR-0042 — Claim tasks in their header, and lock them by a push to the content repository

- **Status:** Accepted, amended by [ADR-0044](0044-forecast-work-held-by-others-beside-the-owners-sequence.md)
- **Date:** 2026-12-24
- **Concerns:** SPEC §1.3, §1.5, §1.6, §3.3; reflexion `slashome/ariane#R020`; impact map `slashome/ariane#T189`; task `slashome/ariane#T190`; amends [ADR-0001](0001-central-repository-layout.md), [ADR-0002](0002-handoff-hosting.md), [ADR-0008](0008-give-every-item-a-versioned-front-matter.md), [ADR-0009](0009-migrate-content-with-versioned-migrations.md), [ADR-0011](0011-sync-external-trackers-through-connectors.md), [ADR-0012](0012-serve-the-interface-from-the-binary.md), [ADR-0014](0014-record-branches-and-pull-requests-through-the-agent-harness.md), [ADR-0015](0015-name-whom-an-item-waits-for.md), [ADR-0022](0022-order-items-by-a-sparse-rank-in-their-header.md), [ADR-0028](0028-compute-the-forecast-in-one-place.md), [ADR-0032](0032-ship-a-demo-content-repository-in-the-binary.md), [ADR-0039](0039-tie-recorded-work-to-the-focused-item.md)
- **Depends on:** [ADR-0021](0021-share-content-through-team-repositories.md) (changing a status is a commit to the content repository), [ADR-0041](0041-point-to-host-repository-files-from-item-bodies.md) (a node's `repositories`), [ADR-0031](0031-record-pending-decisions-as-questions.md) (a reserved non-handle value, `agent`)

## Context

The owner wants Ariane able to run many agents on one project at once — the image set in `slashome/ariane#R020` is a hundred — each taking a task, across machines, without a central server. Nothing in the method says **who is working on what**, nor that two tasks must never run at the same time although neither waits for the other.

- `ariane focus` (ADR-0014, ADR-0039) ties an agent to the item whose branches and pull requests it records. The focus is machine state (`$XDG_STATE_HOME/ariane/sessions.json`), per session, lapsing after 12 hours: another machine never sees it, and it says nothing to another agent looking for work.
- `depends_on` orders work: `T005` waits for `T004`. Two tasks that edit `src/doctor/` have no order between them, yet run together they produce two pull requests that conflict, or two halves of one design decision taken twice.
- "Ready" exists nowhere as a shared computation. The forecast has its own (`src/forecast/gather.rs` `unit`, `src/forecast/schedule.rs`), and the interface a second copy (`web/src/pages/story/model/story-tasks.ts`, the "Can start" column). They agree with each other and not with the first wording of R020: a `dropped` dependency counts as met, and a task inherits the `depends_on` of its story and its epic.
- `in_progress` is a **category**, not a status: a node's workflow may declare several statuses of it, one of them at the `testing` stage (SPEC §1.5). Only the default workflow has a status whose id is `in_progress` (`src/node/mod.rs`, `default_workflow`).
- **Ariane never commits.** SPEC §1.3, §1.5, ADR-0009 §3, ADR-0011, ADR-0012 ("Nothing is committed behind the owner's back"), ADR-0014 and ADR-0022 say it, and so do `AGENT.md` and the shipped skill. A lock that holds across machines without a server has to be published somewhere every machine reads; the content repository is the only such place Ariane has (ADR-0021).
- ADR-0002 rejected "a hand-rolled mutex over a git branch" for the handoff marker. Locking a task through git has to say why that rejection does not catch it.
- Today the CLI does not know the agent's session before a command runs: the session id reaches Ariane only through the `PostToolUse` hook's input (`src/hook.rs`, `Event`), after the command. The focus is keyed by `<session>` or `<session>/<agent>` for a subagent (ADR-0039).

## Decision

> **A task is held by whoever its header names in `claimed_by`. It is available when it is open, ready, free and not concurrent with a held task. Three commands claim and release a task, and they alone in Ariane commit and push: one file, on the content repository's default branch, so that the push is the lock.**

### 1. Three keys

- **`claimed_by`**, a string, on a **task** only: who holds it.
  - A person: a handle declared under an applicable `[people]` (ADR-0015), such as `daedalus`. When no agent is behind the command, the CLI writes the `owner` of `config.toml` (ADR-0013), and refuses to claim when it is not set or not declared in the node's `[people]`.
  - An agent: `agent:<session>`, or `agent:<session>/<agent>` for a subagent — the same key its focus has (ADR-0039), so that two subagents of one conversation never share a claim. Each part matches `^[A-Za-z0-9][A-Za-z0-9._-]*$`. A handle never holds a `:`, so the two forms cannot collide. How the CLI learns the session before the command runs is settled by `slashome/ariane#T202`; this decision fixes the value only. (Amended below: how the CLI learns it.)
- **`touches`**, a list of strings, on a **task** only: the zones of the host repositories the task works in. An entry is `<path>` or `<owner>/<repo>:<path>`, the path from the root of the repository, without a leading `/`, without an empty, `.` or `..` segment, without a `\`; a trailing `/` is allowed and means nothing more. Unlike a pointer (ADR-0041), a file at the root of a repository (`Cargo.toml`) is a zone, and the path need not exist: a task may create it.
- **`excludes`**, a list of references (SPEC §1.4), on a task, a story or an epic: the items this one must never run at the same time as. It is written **on one side only** and read both ways, as ADR-0031 chose for `blocks`: writing it twice is harmless, never required, and `doctor` does not ask for the other side.

None is allowed on a question. The schema version stays `3`: the keys are optional, every existing file stays valid, as for `rank` (ADR-0022) and `target` (ADR-0028). An older binary reads them as undeclared custom keys — a warning — and ignores claims silently: the price of not forcing every file through `ariane migrate`.

> **Amended 2026-12-24: the CLI learns who is calling from a `PreToolUse` hook that rewrites the command** (`slashome/ariane#T202`). A command that names a holder takes it from `--as <claimant>`, then `ARIANE_CLAIMANT`, then the `owner` of `config.toml`. In Claude Code, `ariane hook claude-code` also runs as a `PreToolUse` hook on `Bash`: it reads `session_id` and, in a subagent, `agent_id` from the hook's input, and returns the command with `--as agent:<session>[/<agent>]` appended to each `ariane claim`, `next`, `unclaim` and `whoami` that lacks it, as `updatedInput`, with no `permissionDecision`. A line holding `$(…)`, a backtick or a here-document is not rewritten. A command run by Claude Code that reaches the `owner` step is refused instead: it means the hook is not installed, and both fallbacks are wrong there. `ariane whoami` shows the result.
>
> Why this channel, from Claude Code's documentation as of 2.1.283:
> - **The environment gives the session, not the agent.** `CLAUDE_CODE_SESSION_ID` is "set automatically to the current session ID in Bash and PowerShell tool subprocesses […] this matches the `session_id` field in the hook JSON input" (<https://code.claude.com/docs/en/env-vars>), and tool events "fired inside a subagent" carry the parent's session with "`agent_id` and `agent_type` […] that identify the subagent" (<https://code.claude.com/docs/en/hooks>, *Common input fields*). No variable carries the agent id: `agent:<session>` from the environment alone would give two subagents one claim.
> - **`CLAUDE_ENV_FILE` is per session.** Only `SessionStart`, `Setup`, `CwdChanged` and `FileChanged` hooks may write it (*hooks*, *Persist environment variables*), and its variables reach every later Bash command of the session, subagents included: it cannot tell them apart either.
> - **`updatedInput` is the per-call channel.** A `PreToolUse` hook's `updatedInput` "modifies the tool's input parameters before execution. Replaces the entire input object […] Claude Code evaluates permission rules against the input your hook returns" (*hooks*, *PreToolUse decision control*). The hook copies every other field and decides no permission, so the user's rules still apply. It appends a flag to the `ariane` call rather than prefixing `ARIANE_CLAIMANT=…`, because "an allow rule matches past only certain known-safe variables" (<https://code.claude.com/docs/en/permissions>, *Environment variable assignments*): a prefix would make `Bash(ariane *)` stop matching, a trailing flag keeps `Bash(ariane claim *)` matching too.
>
> Re-run the proof: in a Claude Code Bash command, `env | grep CLAUDE_CODE_SESSION_ID` prints the session and nothing prints the agent; with the hook installed, `ariane whoami` prints `agent:<session>` in the main conversation and `agent:<session>/<agent>` in each subagent.


### 2. Concurrency: zones and pairs

Two distinct tasks are **concurrent** when either holds:

- **Zones.** A zone of one **overlaps** a zone of the other: same repository, and the segments of one path are a prefix of the other's (`src/api` overlaps `src/api/x.rs` and `src/api/`, never `src/apix`). The repository of a zone is the one it names; for a bare path, the node's only repository (its own `repositories` or its nearest ancestor's). A bare path is not allowed in a node with several repositories — it would match in each and give false overlaps — and in a node with none, a bare path is compared only with the bare paths of the same node. No glob: a zone is a directory or a file.
- **Pairs.** One of them, its story or its epic names the other, its story or its epic in `excludes`. A story or an epic in `excludes` stands for every task under it, and an `excludes` on a story or an epic applies to every task under it. An item never excludes itself, its own story or epic, nor a task under it.

Concurrency is symmetric and has no order: it never makes a task wait for another to be **done**, only for it to be **not held**. `depends_on` keeps the order.

### 3. Held, ready, available — one rule each

- **Held.** A task is held when it carries `claimed_by`, or when its status is in the `in_progress` category without it (work started before claims existed, or moved by hand or in the interface): someone is on it, unnamed. A held task blocks the tasks concurrent with it.
- **Ready.** A task is ready when every item named in its own `depends_on`, its story's and its epic's is **met**: a task, or a story or an epic not split yet, in the `done` category; a story or an epic that is split, when it is not dropped and all its work that is not dropped is done; a question when `answered` or `dropped` (a question is not work: dropping it means there is no answer to give, ADR-0031); and when every release its effective release waits for (ADR-0030) is delivered — closed, or with all its work in `done` or `dropped`. A dependency on an item that does not exist, or caught in a cycle, is never met. **A dependency on a dropped task, story or epic is not met** (§4 bis): dropping it asks what becomes of its dependents, and one kept anyway waits, visibly. This is the one rule: the forecast, the CLI and the interface call one resolver (`slashome/ariane#T200`). It **changes the forecast**, which today counts a dropped dependency as met: such work becomes unscheduled, with the reason `dropped_dependency`, and so does the work waiting on it.
- **Free.** Not held.
- **Available.** Open — its status is in the `backlog` or `todo` category —, ready, free, and concurrent with no held task. A task in the `waiting` or `blocked` category is not available, whatever its keys; it can still be **resumed** by its holder or **taken over** by someone else (§5).

A tool that reports availability gives the first reason that fails, in this order: `closed` (`done`, `dropped`), `claimed` (with its holder), `in_progress` (held without a name), `not_open` (`waiting`, `blocked`), `not_ready` (with the unmet dependencies), `concurrent` (with the held tasks, and whether by zone or by pair); `available` otherwise.

### 4. What claiming writes, and when a claim ends

- `claim` writes `claimed_by` and the **first status of the `in_progress` category** in the node's effective workflow, in declaration order, **outside the `testing` stage** — what the kanban writes when a card enters the column. A workflow with none is refused, naming the node.
- A claim lasts while the task is in the `in_progress`, `waiting` or `blocked` category: a task held in review still has its zones busy, since its pull request is not merged. It ends there only when its holder resumes the task, when someone else takes it over (§5), or when it is released.
- **Every tool that moves a task into the `backlog`, `todo`, `done` or `dropped` category removes `claimed_by`** — the CLI, the interface, a connector, an agent editing the header — as it writes `closed` (ADR-0027). That change is an ordinary edit, left uncommitted like any other: until the owner commits it, other machines still see the task held, which errs on the safe side.
- `claimed_by` on a task of any other category is a `doctor` warning (§7), never repaired silently.
- **No expiry.** An agent that crashed keeps its task until someone releases it. A claim that expires on its own would hide a slow agent as well as a dead one, and the owner prefers to judge. How long a task has been held is shown, never acted on.

### 4 bis. Dropping work that others depend on

When a tool moves a task, a story or an epic into the `dropped` category, its **dependents** — the items whose `depends_on` names it, and through them the tasks that inherit it from their story or epic — would wait forever. The tool **asks**, for each item that names it or for all at once, what to do, and writes nothing until it has every answer:

- **`remove`**: remove the dropped item from that `depends_on`; the dependent is ready if nothing else holds it back;
- **`drop`**: drop the dependent too, which asks the same of its own dependents;
- **`keep`**: keep the dependency; the dependent stays not ready, and `doctor` warns about it (`dropped_dependency`, §7).

The interface asks in a dialog when a card is dropped; an agent asks through the user's interactive questionnaire, as it offers to plan the tasks of an answer (ADR-0031); the command that changes a status takes it as flags, `--dependents remove|drop|keep` for all and `--dependent <ref>=remove|drop|keep` for one, and without them refuses, listing the dependents. A drop written by hand skips the question: the dependency is then not met, the forecast leaves the dependent unscheduled as `dropped_dependency`, and `doctor` warns until someone decides.

> **Amended 2026-12-25: whom the question is asked of** (`slashome/ariane#T074`). The question goes to each item whose own `depends_on` names the dropped work, not closed and not archived — the item whose header an answer rewrites. A story or an epic answers for the tasks and stories under it that inherit the dependency, which the question lists beside it as `inherited_by`: `remove` frees them all, `keep` leaves them all waiting, `drop` drops the story or the epic, whose own dependents are asked in turn. A dependent already dropped by the same change is not asked again. `ariane status` asks it as flags and, without an answer for every dependent, writes nothing and lists them; an answer `drop` that brings dependents of its own refuses again with those listed, so the caller asks again. Rejected: asking each inheriting task on its own, since `remove` on one of them would have to rewrite its story's `depends_on` and so decide for its siblings too.

### 5. The commands

- **`ariane claim <ref>`** claims one task if it is available, and is refused otherwise with the reason of §3 — except for a task in the `waiting` or `blocked` category that is ready and concurrent with no **other** held task:
  - held by the caller, `claim` **resumes** it;
  - held by someone else, `claim` **takes it over**, without `--force`: it rewrites `claimed_by` to the new holder, under the same lock (§6), and says whose claim it took — the commit says it too, `Claim <node>#<id> for <holder> (taken over from <former holder>)`;
  - held by nobody, `claim` takes it like an available task.

  Either way it writes the `in_progress` status of §4 and removes the `waiting_*` keys. The zones stay protected from the moment the task was first claimed to the takeover, with no gap. A task in the `backlog`, `todo` or `in_progress` category held by someone else is never taken over: its holder may be working on it now, and only `ariane unclaim --force` frees it.
- **`ariane next <node>`** prints the first available task of the node and its descendants; **`--claim`** claims it in the same run, and on a lost race moves on to the next available one. The order is the forecast's (SPEC §3.3): releases in delivery order, then epic, story and the order of items (ADR-0022), nodes by path; the tasks the forecast does not schedule follow, in the order of items. `next` hands out only tasks of the `todo` category: a `backlog` task is not planned yet, and only `claim <ref>` takes one, on a person's explicit choice. **`next --claim` never takes over** a task in `waiting` or `blocked`: such a task waits for a person — a reviewer, a validation, an answer — and an agent asking for work cannot know that the wait is over; handed out automatically, a task in review would be pulled back to `in_progress` under its reviewer and given to whichever agent asked first, and its holder would find it gone. A takeover is a deliberate act, by name.
- **`ariane unclaim <ref>`** releases the caller's own claim; **`--force`** releases anyone's, after naming the holder. It removes `claimed_by` and, for a task in the `in_progress` category, writes the first status of the `todo` category; a task in `waiting` or `blocked` keeps its status. Not `ariane release`, which already names the releases of a node.
- **A claim sets the focus.** `claim` and `next --claim` focus the claiming agent on the task, with the same key (ADR-0039), so its branches and pull requests are recorded there by the existing mechanism, not by a second one. The focus still lapses after 12 hours; the claim does not. The hook recognises `ariane claim <ref>`, and the task `next --claim` printed, as it recognises `ariane focus`.

### 6. The narrow exception to "Ariane never commits"

`ariane claim`, `ariane next --claim` and `ariane unclaim` (with or without `--force`) commit and push. Nothing else in Ariane does. Each of them:

1. **Works on the content repository's default branch only** — the branch `origin/HEAD` names, else `origin/main`, else `origin/master` — checked out and tracking its upstream. On any other branch, without an upstream (the demo, ADR-0032), or behind a remote that cannot be reached, it is refused: a claim pushed to a feature branch, or kept local, locks nothing.
2. **Refuses at once** when the item's file has uncommitted changes, staged or not, or when the branch has commits its upstream lacks: the push would publish the owner's work under the claim's message.
3. **Fetches**, fast-forwards the branch to its upstream (refused if that would touch an uncommitted file), reads the tree again, and checks availability on what everyone sees.
4. **Writes the item's file and commits it alone** — never `git add -A` —, with a fixed message: `Claim <node>#<id> for <holder>`, `Unclaim <node>#<id> (held by <holder>)`.
5. **Pushes.** A push refused because the upstream moved (someone pushed first) undoes the local commit, leaving every other file as it was, and starts again at step 3: `claim` then answers "already taken by <holder>" or the new reason, `next --claim` takes the next available task. Any other failure undoes the commit and reports the error; nothing is claimed.

> **Amended 2026-12-25: one writer at a time in a clone** (`slashome/ariane#T203`). The push locks a task across machines; nothing locked the clone itself, and `ariane serve` serialised only its own writes. In the same clone, a commit of the interface — which stages everything under `tree/` — could land between a claim's write and its commit and publish the claim's file under the owner's message, or fail on git's `index.lock`; a discard could revert the claim's file there, and a pull could move the branch under it. Every git write of Ariane in a clone now holds the **clone's lock**: an operating-system file lock (`flock`) on `ariane/clone.lock` under the repository's common git directory, so the system releases it when the process ends, a crash or a kill included, and no stale lock is ever left to clean. The claim commands hold it from opening the clone until the push is settled — fetch, write, commit, push, and the undo of a lost push —, so a claim is never seen half done; `ariane serve` holds it, after its own `busy` lock, for each of its writes, `POST /api/commit`, `/api/push`, `/api/pull`, `/api/discard` and the pull at start included; `ariane pull` holds it too. The wait is bounded — 30 s for the CLI, 10 s for the interface, `ARIANE_LOCK_WAIT` seconds for either — and past it the answer is that the clone is busy: a refusal for a claim command, a failure for `ariane pull`, `423` for the interface. Reads take no lock. With the lock, a claim's file is never left uncommitted outside it, so the interface's commit needs no list of files to leave out. The interface's *Unclaim* (`slashome/ariane#T193`) runs inside a write of the server that already holds the lock: it must run the release on that lock rather than take it a second time. Rejected: retrying on git's `index.lock`, which guards one git command, not the write-commit-push sequence of a claim, so a commit of the interface could still slip between the write and the commit; and a lock that is a file whose presence locks, which a crash leaves behind.

The interface's *Unclaim* button (ADR-0012, amended) runs `unclaim --force`, the same code: it is that command, not a fourth writer. The interface never claims.

**Why this is not the mutex ADR-0002 rejected.** ADR-0002 rejected a marker committed **in the host repository**, on **one file shared by every handoff**, which **carried no value** and whose commits **described no work**, so that every contributor conflicted on noise. A claim is committed in the content repository, where the item's state already lives (ADR-0021); it is the item's own header, so two machines conflict only when they contend for the same task — which is exactly what the lock must detect —; its value, who holds the task, is read by every reader of the tree; and its commit says who took which task. What ADR-0002 rejected in general — a lock built on git — is overridden here knowingly: it is the only way to guarantee one task, one holder across machines without running a server, and git's refusal of a non-fast-forward push is the atomic operation the lock needs. It stays narrow: three commands, one file, one branch.

### 7. What `doctor` checks

`doctor` stays independent of today's date and of the machine (ADR-0028): it reads the content and its history. Its new findings, implemented by `slashome/ariane#T192` (the claim keys), `#T204` (`old_claim`) and `#T205` (`dropped_dependency`, `dependency_cycle`):

| Code | Severity | Finding |
|---|---|---|
| `invalid_claimant` | error | `claimed_by` neither `agent:<session>[/<agent>]` nor a handle declared under an applicable `[people]` |
| `stale_claim` | warning | `claimed_by` on a task of the `backlog`, `todo`, `done` or `dropped` category; remedy `ariane unclaim <ref> --force`, or a status that keeps the claim |
| `misplaced_claim_key` | warning | `claimed_by` or `touches` on an item that is not a task, `excludes` on an item that is not a task, a story or an epic |
| `invalid_touch` | error | A `touches` entry that is not a path of §1, names a repository the node does not have, is a bare path in a node with several repositories, or is repeated |
| `invalid_exclude` | error | An `excludes` reference to an item that is not a task, a story or an epic, to the item itself, its own story or epic, or a task under it; a missing item is `dangling_reference`, as for `depends_on` |
| `concurrent_claims` | warning | Two held tasks concurrent by zone or by pair — what claims prevent, written by hand; a human releases one |
| `old_claim` | warning | A claim whose commit is more than 14 days older than the content repository's last commit — measured on the history, not on the clock; remedy `ariane unclaim <ref> --force` once the owner has checked, never automatic |
| `dropped_dependency` | warning | A `depends_on` naming a task, a story or an epic of the `dropped` category, the dependent not closed itself; remedy: remove the dependency, drop the dependent, or keep it knowingly — never chosen by `doctor` |
| `dependency_cycle` | error | Items whose `depends_on` loop back on themselves, through stories and epics included: never ready, so never available; a human breaks the cycle |

A task in the `in_progress` category **without** `claimed_by` is not a finding: existing content and the interface produce it, and it is already held.

> **Amended 2026-12-27: a claim dates itself in `history`** ([ADR-0045](0045-date-every-status-change-in-the-header.md)). A claim, a resumption and a takeover append to the task's `history` the line `<date> <status> <holder>`, and commit it with `claimed_by` in the same one-file commit; `unclaim` appends its line too, without a holder, even when the status stays `waiting` or `blocked`. A holder is thus kept once `claimed_by` is removed, which is what velocity per kind of worker reads.

## Consequences

- Any number of agents on any number of machines can each take a task without colliding, with nothing to run: the content repository and git's push are the whole mechanism.
- Ariane now commits. The rule everyone relied on — "Ariane writes at once, never commits" — gains a named exception, and every text that states the rule says so. A commit appears in the owner's history that the owner did not type; its message names the command.
- A claim needs the network and a clean default branch. An owner who works in the content repository on a feature branch, or with unpushed commits, cannot claim until they push or switch; a content repository whose default branch is protected cannot be claimed in at all.
- Claiming is slow — a fetch and a push per claim, a retry per lost race — which is fine for tasks that last hours and would not be for anything finer.
- A crashed agent's task stays held until a human releases it. `old_claim` and the interface surface it; nothing frees it alone.
- `claimed_by` publishes an agent's session id in shared content, which ADR-0039 kept in machine state. It is opaque and identifies a holder only; it does not say on whose behalf the agent works.
- A node with several repositories must qualify its zones; a node without any compares bare paths within itself only, and can miss an overlap with another node that names the same repository.
- Dropping work that others depend on is no longer one gesture: the interface, the CLI and an agent all stop to ask about each dependent. A drop written by hand leaves the dependents waiting, and the forecast, which counted a dropped dependency as met until now, unschedules them as `dropped_dependency`; the roadmap of a tree with such drops changes on upgrade, and `doctor` names every case.
- A task in review held by an agent that stopped is not lost: anyone takes it over by name, without `--force` and without a gap in its zones. The other side: a task can change hands while its first holder still thinks it is theirs; the holder learns it from `claimed_by` and from the commit.
- Until `slashome/ariane#T197` lands, the forecast still schedules a task held by an agent as the owner's own work, at the head of the owner's sequence; the parallel-workers forecast is `slashome/ariane#E012`. (Amended below.)

> **Amended 2026-12-27** ([ADR-0044](0044-forecast-work-held-by-others-beside-the-owners-sequence.md)): the forecast places a task held by anyone but the owner — an agent or another person — beside the owner's sequence, for half a working day of the carrier, the owner keeping its testing; concurrent work never overlaps in the forecast, from its start to its delivery, review included — the forecast's reading of "not held". T197 is merged into `slashome/ariane#T195`, which implements it.
- An older binary reads the three keys as unknown, writes them back unchanged (ADR-0008 §8), and ignores both claims and concurrency.

## Alternatives considered

### A claim server, or a lock in a service such as GitHub issues

Atomic and fast. It is a server to run, or a dependency on one forge, and a second source of truth beside the item: the very drift the content repository exists to remove. The owner asked for no new server.

### Claims kept in machine state, like the focus

No commit at all. It locks nothing for another machine, which is the whole point: two agents on two laptops would take the same task.

### Committing on a claims branch, or in a separate claims file

Keeps the default branch free of claim commits. A separate file is one file every claim conflicts on, the ADR-0002 failure exactly; a dedicated branch is read by no other tool, so the interface, `doctor` and the forecast would need a second place to look, and a claim and a status change could disagree.

### Committing every write of Ariane, now that some commit

Consistent. It brings back every reason ADR-0009 and ADR-0012 refused it: one commit per card moved, no review of a batch, a branch chosen on the owner's behalf. The claim commits because nothing else can lock across machines; nothing else has that reason.

### Writing `excludes` on both sides

Each item shows its pairs without a reverse lookup. Every pair then touches two files, two claims of either side conflict in git, and a pair half-written is a new kind of error to repair — the edge stored twice that ADR-0031 refused for `blocks`.

### A `dropped` dependency met automatically

What the forecast and the interface did until now. Abandoning a prerequisite then silently releases everything that waited on it — an agent may start work whose premise was just dropped, and nothing says the plan changed. The owner wants that choice made when the drop happens, by whoever drops.

### A `dropped` dependency that blocks silently

The first wording of R020 ("all done"). A task depending on abandoned work would never be available, `next` would skip it forever, and nothing would say why. Kept as the state of a dependency nobody decided about, it is now said: by the drop's question, by `doctor` and by the forecast's reason.

### `next --claim` taking over tasks in review

More work handed out when every `todo` task is taken. It hands an agent a task whose reviewer is still on it, and the first holder loses it without being asked; a takeover needs someone who knows the wait is over, so it is asked for by name.

### Expiring a claim after a delay

Frees a crashed agent's task without anyone. It frees a slow agent's too, and two agents then work on one task without knowing it — the failure claims exist to prevent. The owner chose to judge by hand.

### `touches` on stories and epics, inherited by their tasks

Shorter to write for a story whose tasks all work in one directory. It makes a task's zones depend on where it is filed, and a task moved to another story silently changes what it locks; a story-wide exclusion is said by `excludes` on the story, explicitly.

## Revisit if

- Claims conflict often enough that the retries become the cost — a sign that tasks are too short for a git round-trip, or that a real lock service is needed.
- A team needs claims in a content repository whose default branch is protected, or that works only through pull requests.
- Claude Code exposes the subagent's id to Bash commands: the CLI could read it from the environment and the `PreToolUse` rewrite could go (`slashome/ariane#T202`).
- In auto mode, a rewritten call is denied as changed after review often enough to cost a retry per claim (*hooks*, *PreToolUse `updatedInput` in auto mode*).
- An agent harness exposes the identity of whom an agent works for: `claimed_by` could then carry it (`agent:<handle>/<session>`).
- Zones need globs, or a whole repository as a zone, often enough to be worth the syntax.
- `old_claim`'s 14 days turns out wrong in use: agents hold tasks for hours, people for days.
