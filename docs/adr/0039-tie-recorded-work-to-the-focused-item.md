# ADR-0039 — Tie recorded branches and pull requests to the focused item

- **Status:** Accepted
- **Date:** 2026-12-12
- **Concerns:** SPEC §1.3; [ADR-0014](0014-record-branches-and-pull-requests-through-the-agent-harness.md) (amended), [ADR-0003](0003-no-git-hooks.md)

## Context

ADR-0014 keyed the focus on Claude Code's session id and recorded every branch and pull request the session created afterwards in the focused item. In use, that wrote work into the wrong item, in three ways:

- **Subagents share their parent's session id.** An orchestrating conversation that focuses `hermes/courier#T005` and hands `hermes/courier#T004` to a subagent gets the subagent's branch and pull request recorded on T005: the last focus of the session wins, whoever set it. Claude Code's hook reference says so: tool events fired inside a subagent carry the parent's `session_id`, plus `agent_id` and `agent_type` to tell the subagent apart (<https://code.claude.com/docs/en/hooks>, *Common input fields*).
- **A session id outlives a day of work.** A conversation resumed the next day, or kept open for several, keeps its id and its focus; work started without any new `ariane focus` went into the item of the day before.
- **Helper branches are branches.** An agent that makes a throwaway worktree or clone under `/tmp` to test something creates a branch the hook dutifully recorded.

Each time, an agent had to undo the record by hand. A wrong record is worse than a missing one: a missing one is caught up by `ariane links` or by hand, a wrong one misleads whoever reads the item and nothing reports it.

## Decision

> **A focus belongs to one agent for one working day, and a link goes into it only when something ties it to the item.**

- **Per agent.** The focus and the waiting links are keyed on `<session_id>`, or `<session_id>/<agent_id>` for a subagent. A subagent starts without a focus, and its focus never changes its parent's.
- **For a working day.** A focus lapses 12 hours after `ariane focus` set it, and a link waiting for a focus is dropped after the same time. Running `ariane focus` again renews it. When a lapsed focus is met, the reminder says so.
- **Tied, or left.** A branch or a pull request is recorded in the focused item only when, in this order:
  1. its text names the item's id as a word, case ignored — the branch's name; for a pull request, the branch it comes from and the command line that opened it (`--title`, `--body`): `feat/t005-keys` names `T005`;
  2. it does **not** name another item of the item's node instead: `feat/T004-x` while focused on T005 is left out, and the agent is told it names `hermes/courier#T004`;
  3. or it was made in a repository whose content link hosts the item's node, the node's parent or one of its children (never the home node), the main working tree's link counting for its worktrees.
  Anything else is not recorded, and the hook tells the agent why and to add it by hand if it is that item's work. Links that waited for a focus are judged by the same rule when it is set.
- **Helpers are not work.** A branch created in a repository or a worktree under a temporary directory (`$TMPDIR`, `/tmp`, `/var/tmp`) is never recorded nor kept waiting. A pull request is always considered: opening one is deliberate.

> **Amended 2026-12-24: a claim focuses, and outlives the focus** ([ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md)). `ariane claim` and `ariane next --claim` set the claiming agent's focus with the key it claims under, `agent:<session>` or `agent:<session>/<agent>`, so a subagent's claim is its own. That key is written in the item's `claimed_by` and pushed: the session id, kept so far in machine state, becomes visible in shared content, as an opaque holder. The focus still lapses after 12 hours; the claim never does, and running `ariane focus` again renews only the focus.

## Consequences

- Parallel subagents of one conversation record into their own items, and a conversation picked up the next day records nothing until it focuses again.
- Some right records are lost: a branch with a neutral name made in a repository that hosts no node — a shared library, a fresh clone in `/tmp` — is no longer recorded, even when the focus is right. The agent is told and records it by hand, or `ariane links` catches the pull request up if it names the item. This is the price chosen: missing beats wrong.
- An agent that works across midnight on a long task focuses again after 12 hours. The reminder tells it to.
- The state file changes shape (`focused`, `waiting` with each link's host and text). A former file loads with every focus lapsed and its pending links forgotten, which is what a stale focus deserves.
- The hook now asks git for the main working tree of each repository it sees a branch or a pull request in (`git rev-parse --git-common-dir`), one more process per such command.

## Alternatives considered

### Clearing the focus on `SessionEnd`

A second hook to install, and it fixes only the resumed session: subagents share the session, which never ends while they run, and a conversation left open for days never ends either.

### Recording only links whose name carries the id

The simplest unambiguous rule, and the one ADR-0014 rejected for a reason that still holds: it imposes a naming convention on team repositories that have their own. The host repository rule keeps the neutral-named branches of the item's own repository.

### Recording what the focus says and warning afterwards

Keeps every right record. But a warning in the agent's context is read by the agent, not by the owner, and the wrong record stays in the item until someone notices — which is how the three cases above were found.

### Expiring the focus on inactivity instead of from when it was set

A conversation that keeps working would never lose its focus, including the conversation resumed the next day that does a first command before anything else. Measured from `ariane focus`, the lapse is predictable.

## Revisit if

- Claude Code gives the hook a resume or conversation-turn marker that tells a resumed session apart: the lapse could then follow it instead of the clock.
- The lost records turn out to be common: a catch-up on branches (ADR-0014, *Revisit if*) would recover them.
