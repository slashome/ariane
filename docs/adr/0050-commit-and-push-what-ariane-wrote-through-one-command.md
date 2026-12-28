# ADR-0050 — Commit and push what Ariane wrote through one command

- **Status:** Proposed
- **Date:** 2026-12-28
- **Concerns:** SPEC §1.3 *Claims and concurrency*, *One writer at a time in a clone*, and every "writes at once and never commits" of §1.3, §1.5, §2.5; task `slashome/ariane#T214`; amends [ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md) §6, [ADR-0009](0009-migrate-content-with-versioned-migrations.md) §3, [ADR-0012](0012-serve-the-interface-from-the-binary.md) *Writing*
- **Depends on:** [ADR-0039](0039-tie-recorded-work-to-the-focused-item.md) (the key of an agent), [ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md) (the clone's lock, the claimant), [ADR-0048](0048-change-header-keys-through-one-generic-setter.md), [ADR-0049](0049-write-item-bodies-through-the-cli.md)

## Context

Every write an agent makes to the content now has a command: `ariane new`, `set`, `status`, `body`, `ask`, `answer`, `rank`, `release`, `node set`, `calendar set`, `estimates set` ([ADR-0048](0048-change-header-keys-through-one-generic-setter.md), [ADR-0049](0049-write-item-bodies-through-the-cli.md)). They all write at once and never commit. Publishing what they wrote is still a git gesture: an agent runs `git add`, `git commit` and `git push` in the content repository itself, or leaves the files for the owner to commit through the interface's indicator (ADR-0012).

Both fail as soon as several sessions share one clone, which ADR-0042 made the normal case:

- **An agent's `git add -A` publishes another session's work.** Two agents on one machine each change items; the first to commit sweeps the second's half-finished changes under its own message. `git add <path>` is no better when both changed the same file.
- **The interface's commit stages everything under `tree/`** (`src/serve/git.rs`, `commit`). It is the owner's act and stays so, but it cannot be what an agent uses: it does not know which changes are whose.
- **An agent that runs git needs the clone.** The owner's reason (2026-12-28): Ariane may one day become an online API with no files behind it. ADR-0049 already made every content write a command so that agents keep working on that day. Committing and pushing are the last content gestures an agent still makes with git; while they stay git commands, an agent written today stops working the day the files go away.

What exists to build on:

- **One commit path already publishes one file alone, under a lock.** `ariane claim`, `next --claim` and `unclaim` commit their item's file with `git commit --only -- <file>`, push to the default branch, and on a push refused because the remote moved, undo the commit (`reset --soft`) and start again from a fetch and a fast-forward (`src/claim/lock.rs`, `Clone::publish`). Every git write of Ariane holds the clone's lock (`src/clone_lock.rs`).
- **The CLI knows who calls, for some commands.** The `PreToolUse` hook appends `--as agent:<session>[/<agent>]` to `ariane claim`, `next`, `unclaim` and `whoami` (ADR-0042 §1, amended; `src/hook.rs`); `CLAUDE_CODE_SESSION_ID` gives the session, not the subagent.
- **Writers are scattered.** About twenty call sites write content files directly with `std::fs::write` (`src/status/change.rs`, `src/body/command.rs`, `src/release/declare.rs`, `src/question/answer.rs`, `src/rank.rs`, `src/serve/write.rs`, `src/calendar/write.rs`, `src/fix.rs`, `src/migrate/mod.rs`…), and `ariane set` with a new title renames a file and rewrites the links to it in other files. One gesture can write several files.
- **ADR-0042 rejected "committing every write of Ariane"**: one commit per card moved, no review of a batch, a branch chosen on the owner's behalf. A separate command answers the first two — it commits when called, in one batch — and the third is the same choice claims already made: the content repository's default branch.

Re-run the proof of the sweep: in a clone with two uncommitted item files, `git add -A && git commit -m x` commits both, whoever wrote them; `git status --porcelain` shows nothing that says which session wrote which.

## Decision

> **Every content write of an Ariane command is recorded in a journal kept per caller, outside the content repository: the paths written and the text each one was left with. `ariane commit` commits, alone, the files of the caller's journal that still hold exactly what Ariane wrote, under the clone's lock, with a generated message and the machine's git identity, and pushes them to the default branch, starting again when the remote moved. A file someone else touched since is left out with its whole gesture, and said.**

### 1. The journal

- **One journal per caller and clone**, in the platform's state directory (owner's decision, 2026-12-28): `$XDG_STATE_HOME/ariane/journal/<clone>/<caller>.jsonl` on Linux (`~/.local/state/ariane` by default), `~/Library/Application Support/ariane/journal/…` on macOS — never the system's temporary directory, where `<clone>` names the content clone by its common git directory and `<caller>` is the claimant of ADR-0042 §1 — `agent:<session>[/<agent>]` for an agent, the `owner` handle otherwise. Nothing of it is in the content repository: it is the state of a machine, as the focus is (ADR-0039).
- **One record per gesture**, appended under an operating-system lock on the journal file when the command's writes are done: the command (`status T214 in_progress`), the date, and for each file it wrote its path from the clone's root, its blob hash before the write (or `absent`), its blob hash after (or `deleted`), and the former path of a rename. A gesture that writes nothing records nothing.
- **One writing seam.** Every command that writes content goes through one function that writes the file and returns what the journal needs; the scattered `std::fs::write` calls of content files move there. The claim commands keep writing through `Clone::publish`, which commits at once and so records nothing.
- **The caller is known to every writing command.** The `PreToolUse` hook appends `--as` to every `ariane` command that writes content, not only to the claim commands; a command without `--as` takes `ARIANE_CLAIMANT`, then the `owner`, as ADR-0042 §1 orders it.
- **The journal cleans itself, like a system log** (owner's decision, 2026-12-28). It holds only writes not published yet:
  - A record is **deleted as soon as `ariane commit` has pushed it** — committed, with `--no-push` —, so a session that publishes normally leaves nothing on disk. It is also deleted when every file it wrote holds its committed text again by other means: committed by the interface or by hand, or discarded.
  - A record holds **paths and fingerprints only, never file contents**.
  - A **hard size cap**, 1 MiB per journal file: past it, the oldest records are dropped, with a warning on stderr naming the gestures dropped.
  - A record **expires 7 days** after its gesture was written (owner's decision, 2026-12-28): the leftovers of a crashed or abandoned session go by themselves. Before that, `ariane pending` lists them and `ariane doctor` warns about them (`pending_writes`, with the caller and the age). Once expired, the file change stays in the working tree but no longer belongs to anyone: publishing or discarding it is a manual git step of the owner, and no `ariane commit` publishes it.
  - **Removed lazily by Ariane itself** (owner's decision, 2026-12-28): every `ariane` command first drops the expired records of the clone's journals, as `git gc --auto`, Homebrew's periodic cleanup or cargo's cache collection do; capped records go when a journal is appended to. Empty journal files and directories are removed with them. No daemon, no cron or launchd job.

### 2. `ariane commit`

`ariane commit [<ref>…] [--no-push] [-m <subject>] [--json]`:

1. **Takes the clone's lock** (30 s, `ARIANE_LOCK_WAIT`) and holds it until the push is settled, as a claim does.
2. **Reads the caller's journal**, narrowed to the gestures that wrote the items `<ref>` names when refs are given.
3. **Keeps a gesture only when it is clean**: for each of its files, the text on disk still has the last hash the caller's journal gave it, and the text before the caller's first pending write to it was the committed one (`HEAD`'s blob, or absent). A gesture with one file that fails either test is held back whole, never split: a title change without its link rewrites, or a dropped task without its dependents' answers, would publish a broken tree.
4. **Refuses at once**, writing nothing, outside the default branch, without an upstream, or when the branch has commits its upstream lacks — the same conditions as a claim (ADR-0042 §6, steps 1 and 2). With `--no-push`, only the commits not pushed yet stop it.
5. **Fetches and fast-forwards** to the upstream; a fast-forward that would touch a kept file is a conflict (§3).
6. **Commits the kept files alone** — `git commit --only -- <paths>`, renames as their two paths —, never `git add -A`, whatever else is staged or changed in the clone. No `-c user.name`, no `-c user.email`, no `--author`: the machine's git identity, as `ariane serve` commits.
7. **Pushes**, unless `--no-push`. A push refused because the remote moved undoes the commit (`reset --soft`, the files left as written) and starts again at step 5, three times at most; any other failure undoes the commit and reports git's message.
8. **Prints** what it committed (`committed a1b2c3d: 2 gestures, 3 files, pushed`), then each held-back gesture with its reason and whose change is in the way (`held back: set T214 title=… — tree/…/T214-….md changed since Ariane wrote it, not by an Ariane command`, or `— also pending in agent:9f2c/a17`). Exit `0` when everything clean was published, `1` when something was held back or refused. `--json` gives `commit`, `pushed`, `gestures`, `held_back`.

An empty journal, or nothing clean in it, commits nothing and says so, exit `0` when nothing was pending.

### 3. Conflicts

A fast-forward that would overwrite a kept file means someone pushed a change to an item the caller also changed. `ariane commit` does not merge, rebase or resolve: it commits nothing, leaves every file as written, and names the files and the commits in the way. The owner resolves it in git; the journal then sees the file no longer holding Ariane's text and holds that gesture back until the caller writes it again. An agent never needs git to learn this: the refusal says which items to look at.

### 4. The message

- **Subject**: `Update <node>#<id>` for one item, `Update <node>#<id>, #<id>` for items of one node, `Update <n> items in <node>, <node>` beyond; `-m` replaces the subject.
- **Body**: one line per gesture, in order, as the journal recorded it (`status slashome/ariane#T214 in_progress`, `body slashome/ariane#T214 --section Progress`).
- **Trailer**: `Ariane-Caller: <caller>`, so that the history says which session or person ran the commands, as `claimed_by` already publishes the session (ADR-0042, *Consequences*).

### 5. Around it

- **Claims are unchanged.** A claim still commits its file at once and alone; it still refuses an item file with uncommitted changes, so a claim never sweeps pending gestures: the caller runs `ariane commit` first, and the refusal says so. `Clone::publish` and `ariane commit` share the fetch, fast-forward, push and undo code.
- **`--no-sync` is unrelated.** It skips sending a status to a tracker (SPEC §1.3 *Changing a status*); the file is written and recorded either way, and `ariane commit` never calls a tracker. The files a tracker sync writes (`ariane sync --apply`) are recorded like any gesture.
- **`ariane migrate --apply` and `ariane fix` are recorded too**, as gestures of their caller: ADR-0009 §3 kept their commit for the owner because a migration is reviewed; with this command, committing them stays a deliberate call, and the owner can still commit them through a branch instead.
- **The interface keeps its own buttons.** Its edits are the owner's and go through the same writing seam, recorded under the `owner`; its commit button keeps staging everything under `tree/`, the owner's act. `ariane commit` run by the owner then publishes the interface's edits too, and only those that are clean.
- **The rule changes name.** "Ariane writes at once and never commits" becomes "a command writes at once and never commits; `ariane commit` and the claim commands commit". ADR-0042 §6, ADR-0009 §3, ADR-0012 and every SPEC line that states the rule are amended when this is accepted; `AGENT.md` and the shipped skill tell an agent to run `ariane commit` at the end of its work and never git in the content repository.
- **`ariane pending`** (or `ariane commit --dry-run`) lists, read-only, every journal of the clone with its pending gestures, whether each is clean, and when it expires, so the owner sees what a crashed session left before it goes. `ariane commit --from <caller>` lets the owner publish another caller's journal by name, as a takeover is asked for by name (ADR-0042 §5).

### 6. For the owner to settle

Each point gives the options, the recommended one first; the decision above follows the recommendations.

1. **How Ariane knows what it wrote.**
   - *A journal per caller, with the hashes Ariane left* (recommended). Session A runs `ariane status T214 done`, session B runs `ariane body T215 --append …`; A's `ariane commit` publishes T214 only, and if the owner then edits T214 by hand before A commits, A is told instead of publishing the owner's edit. It is the only option that tells two sessions apart on one file; it costs the writing seam and a hook that names the caller on every command.
   - *Explicit references only, no journal*: `ariane commit T214` commits T214's file. Simple, but it publishes whatever is in the file — B's pending edit of T214 included — and misses the other files a gesture wrote (the links a title change rewrote, the `node.toml` a release change wrote).
   - *Diff the item files*: commit every changed file under `tree/` that passes `doctor`. No state at all, and exactly the sweep the task exists to forbid.
2. **What a call publishes, by default.**
   - *The caller's whole journal, refs to narrow it* (recommended): an agent ends its work with `ariane commit`, and `ariane commit T214` publishes one task when it worked on two. Nothing to remember; it cannot reach another session.
   - *Refs required*: `ariane commit` alone is refused. Safer against a forgotten write, but an agent must list every item, and the node files (`node.toml`, `calendar.toml`) have no ref.
   - *Every Ariane-written file of the clone, all callers*: one call publishes every session's pending work — the sweep again, only limited to Ariane's files.
3. **A journal per agent or per session.**
   - *Per agent*, `agent:<session>/<agent>` (recommended): two subagents of one conversation working on two tasks in parallel each publish their own, under their own trailer; it needs the hook to append `--as` to every writing command.
   - *Per session*, from `CLAUDE_CODE_SESSION_ID`: no hook change, but a subagent's `ariane commit` publishes its siblings' finished gestures under its own name.
4. **Push by default.**
   - *Push, `--no-push` to keep the commit local* (recommended): an agent that must push with git afterwards still needs git, which the command exists to remove; an unpushed commit also blocks the next claim on that clone (ADR-0042 §6, step 2).
   - *Commit only, `--push` to publish*: closer to git's own split, and lets the owner look before publishing; every agent then has to remember `--push`, and forgetting it locks the clone's claims.
5. **One commit per call or per gesture.**
   - *One per call, gestures listed in the body* (recommended): five status changes and two body edits make one commit, which ADR-0042 asked for ("no review of a batch" was the objection).
   - *One per gesture*: the history mirrors the commands one for one, and a single gesture can be reverted alone; a working session becomes twenty commits.
6. **A file changed both by Ariane and by someone else.** Example: an agent sets `size=3` on T214, then the owner fixes a typo in T214's body in their editor, then the agent runs `ariane commit`.
   - *Hold the whole gesture back, commit the rest, say who is in the way* (recommended): the owner's typo is never published under the agent's name, and the agent's other gestures still go out; the agent writes `size=3` again after the owner commits, or the owner commits both.
   - *Refuse the whole call*: nothing is published until the conflict is gone; one stray edit blocks an agent's whole session.
   - *Commit the file anyway, with a warning*: nothing is ever stuck, and the owner's edit is published under the agent's message — the failure the task forbids.
   - Same question when the other change is another session's Ariane write (A and B both edited T214): *hold back and name the other caller* (recommended), or *publish both together* when both are clean, which commits B's work under A's call.
7. **The branch and the owner's unpushed commits.**
   - *Default branch only, refused when the branch holds unpushed commits* (recommended): the same rule as claims, so the push never publishes the owner's own commits under an agent's message.
   - *Any branch, push to its upstream*: lets the owner work in the content repository through branches and pull requests (ADR-0009); an agent's commit then lands wherever the clone happens to be checked out.
8. **Conflicts with the remote.**
   - *Fast-forward only, refuse on overlap, never merge* (recommended): the rule `ariane pull` and claims already follow (ADR-0012, amended); the agent is told which items collide.
   - *Rebase the new commit on the upstream*: fewer refusals, since a rebase of one fresh commit rewrites nothing published; a textual conflict in a header still needs a person, and it brings a rebase into a tool that never rewrites history.
9. **Bulk writers.**
   - *Record `migrate --apply` and `fix` like any gesture* (recommended): an agent can finish a repair it ran without git.
   - *Leave them out of the journal*: their output stays the owner's to commit, reviewed through a branch as ADR-0009 §3 wanted; an agent that runs `fix` must then ask the owner to commit.
10. **What a crashed session leaves.** *Settled by the owner, 2026-12-28*: records expire after 7 days, listed by `ariane pending` and warned about by `ariane doctor` until then; an expired change stays in the working tree, nobody's, published or discarded by the owner in git (§1). The journal cleans itself after every push and is capped in size. Rejected: keeping records until someone acts, which leaves files that grow on people's machines for nothing; and the focus's 12 hours, which would orphan a slow session's writes the same evening.

Points 1 to 9 stay open.

## Consequences

- An agent never runs git in the content repository: it writes through commands and publishes through `ariane commit`. On the day the content moves behind an online API, each command is published as it runs and `ariane commit` becomes a call that has nothing left to do; agents written today keep working unchanged.
- Sessions sharing a clone no longer publish each other's work, and an edit made by hand is never published under an agent's message.
- Ariane commits outside claims. The rule everyone relied on changes, and every text that states it is amended; a commit the owner did not type appears more often in the history, with a generated message and a trailer naming the caller.
- Every content writer moves behind one seam, and the hook names the caller on every writing command: a broader change than the command itself, and a new writer must use the seam or its files are never published by `ariane commit` — which `ariane pending` cannot show either, since nothing recorded them.
- Holding a gesture back can leave an agent's work unpublished at the end of its session; `ariane pending` and the exit code `1` are the only signals, and someone must act on them.
- The journal is machine state: a clone moved to another path or another machine loses its journal, and its pending writes can only be committed by the interface or by hand.
- The journal takes no lasting space: a session that publishes leaves nothing, a record holds paths and fingerprints only, a journal never passes its cap, and nothing outlives 7 days.
- A session abandoned for more than 7 days loses the right to publish its writes through Ariane: they stay in the working tree for the owner to commit or discard in git. Past the cap, the oldest unpublished gestures of a very busy session are forgotten the same way, with a warning.
- A content repository whose default branch is protected, or worked through pull requests only, cannot use `ariane commit` without `--no-push`, as it cannot use claims.
- Committing and pushing needs the network, and the clone's lock makes a commit wait behind a claim or an interface write of up to 30 s.

## Alternatives considered

### A `--commit` flag on every writing command

`ariane status T214 done --commit` publishes in the same gesture, with no journal. It is the "commit every write" ADR-0042 rejected — one commit and one push per card moved, a fetch per command — and a gesture that writes several files in several commands (create an item, then set its keys, then write its body) is published half done between them.

### Commit in a separate worktree per session

Each session writes in its own worktree of the content repository, and commits there without seeing the others. It isolates sessions perfectly, but every read of the tree (the forecast, `next`, availability) would see only its own worktree, so claims, concurrency and the roadmap would disagree between sessions of one machine.

### Let the agent pass the paths to commit

`ariane commit tree/…/T214-….md`. The agent then needs to know file paths, which the online API will not have, and which ADR-0049 removed from an agent's view; it still publishes whatever else is in those files.

### Stash other sessions' changes during the commit

Stash everything, apply only the caller's files, commit, pop. A stash touches files other sessions are writing at that moment, and a failed pop loses their work, which no lock of Ariane covers since writes of commands take no lock.

### Expire records through a scheduled task

A cron or launchd job cleans journals even on a machine where Ariane is no longer run. It is a second thing to install, per platform, that outlives an uninstalled Ariane, for files that only Ariane reads: cleaning when Ariane runs is enough, since a journal nobody reads harms no one but by its size, which the cap bounds.

### Keep the journal in the system's temporary directory

The system cleans it for free. A reboot, or macOS's own purge of `/tmp` and `$TMPDIR`, would then drop pending writes of a session still at work, before any 7 days.

## Revisit if

- The content moves behind an online API: the journal and the git steps go, and `ariane commit` becomes a confirmation or disappears.
- Held-back gestures become frequent — a sign that people and agents edit the same items by hand and through commands at once, and that the owner's hand edits need a command too.
- Agents need to publish to a branch and open a pull request on the content repository, rather than push to its default branch.
- Claude Code exposes the subagent's id to Bash commands: the hook's `--as` on every writing command could go (as for claims, `slashome/ariane#T202`).
- Pushes are refused because the remote moved often enough that three retries are not enough.
