# Architecture Decision Records (ADR)

A log of Ariane's design decisions. One file per decision: what prompted it, what was chosen, what it costs, and what was ruled out.

`PLAN.md` says where the method is going, and `SPEC.md` will say what it requires. Neither says **why**, nor what was considered and rejected — the part which, once lost, gets re-litigated in good faith a year later by someone with no way of knowing the question was already settled.

Same format and same lifecycle as the sibling project [dotflies](https://github.com/slashome/dotflies), deliberately: a method about conventions should not invent a second one for itself.

## Lifecycle

An ADR at the root of this folder is in force. When a decision is revisited we do not edit the old file and we do not delete it: we write a new ADR, flip the old one to `Superseded` with a link to its successor, and move it into [`archives/`](archives/). Obsolete reasoning stays readable — it is usually what explains a constraint that has since become mysterious.

| Status | Meaning |
| --- | --- |
| `Proposed` | Written, not yet settled. |
| `Accepted` | In force. |
| `Superseded` | Replaced by a later ADR. Archived. |
| `Deprecated` | No longer relevant, no successor. Archived. |

## Writing convention

[Michael Nygard](https://cognitect.com/blog/2011/11/15/documenting-architecture-decisions) format: **Status**, **Context**, **Decision**, **Consequences**, **Alternatives considered**.

Files are named `NNNN-imperative-title.md`, four-digit sequential numbering, never reused after archiving.

Three rules Ariane adds, because they are what make the record worth keeping:

- The *Consequences* section carries the **negative** effects as much as the positive ones. An ADR that costs nothing is usually an ADR that settled nothing.
- *Alternatives considered* carries the **reason** each one was rejected, and the reason has to be a failure case rather than a preference — the collision that exists, the precedent that shows the option does not survive contact, the command whose output contradicts the assumption. Without it, anyone can re-propose the rejected option and nothing in the repository will stop them.
- **Facts carry their proof.** A claim about a tool's behaviour carries the command that establishes it, so the next reader re-runs rather than believes. Same rule as `HANDOFF.md`'s (PLAN §11), for the same reason.

A closing *Revisit if* section names the conditions under which the decision would become wrong. If none can be named, the decision was not a real arbitration.

## Decisions in force

| № | Decision | Status | Date |
| --- | --- | --- | --- |
| [0001](0001-central-repository-layout.md) | Mirror the logical tree in the central repository, under a reserved prefix | Accepted | 2026-08-15 |
| [0002](0002-handoff-hosting.md) | Host `HANDOFF.md` centrally, not in the host repository | Accepted | 2026-08-15 |
| [0003](0003-no-git-hooks.md) | Use no git hooks, and enumerate worktrees on demand | Accepted | 2026-08-15 |
| [0004](0004-write-or-judge.md) | Separate the commands that write from the command that judges | Accepted | 2026-08-15 |
| [0005](0005-write-ariane-in-rust.md) | Write the `ariane` CLI in Rust | Accepted | 2026-08-15 |
| [0006](0006-skill-pack-placement.md) | Declare skill packs per node, install them once at user level | Accepted | 2026-08-15 |
| [0007](0007-write-the-handoff-on-request.md) | Write `HANDOFF.md` on explicit request, never on session end | Accepted | 2026-08-20 |
| [0008](0008-give-every-item-a-versioned-front-matter.md) | Give every item a versioned front-matter, extended per node | Accepted | 2026-10-20 |
| [0009](0009-migrate-content-with-versioned-migrations.md) | Migrate content and configuration with versioned migrations | Accepted | 2026-10-20 |
| [0011](0011-sync-external-trackers-through-connectors.md) | Sync external trackers through per-node connectors | Accepted | 2026-10-20 |
| [0012](0012-serve-the-interface-from-the-binary.md) | Serve the interface from the `ariane` binary | Accepted | 2026-10-20 |
| [0013](0013-define-the-configuration-schema-in-code.md) | Define the configuration schema in code | Accepted | 2026-10-20 |
| [0014](0014-record-branches-and-pull-requests-through-the-agent-harness.md) | Record branches and pull requests through the agent's harness | Accepted | 2026-10-23 |
| [0015](0015-name-whom-an-item-waits-for.md) | Name whom an item waits for | Accepted | 2026-10-23 |
| [0016](0016-name-local-servers-through-a-front-door.md) | Name local servers through a front door in `ariane` | Accepted | 2026-10-23 |
| [0017](0017-keep-a-nodes-judgment-in-its-items.md) | Keep a node's judgment in its items, drop `INDEX.md` | Accepted | 2026-10-23 |
| [0018](0018-name-the-personas-a-story-is-written-for.md) | Name the personas a story is written for | Accepted | 2026-10-23 |
| [0019](0019-group-stories-into-epics.md) | Group stories into epics | Accepted | 2026-10-27 |
| [0020](0020-ship-a-method-skillset-under-arianes-authority.md) | Ship a method skillset under Ariane's authority | Proposed | 2026-10-28 |
| [0021](0021-share-content-through-team-repositories.md) | Share content through team content repositories, never through the host repository | Accepted | 2026-10-31 |
| [0022](0022-order-items-by-a-sparse-rank-in-their-header.md) | Order items by a sparse rank in their header | Accepted | 2026-10-31 |
| [0023](0023-plan-by-releases-declared-in-order-per-node.md) | Plan by releases declared in order per node | Accepted | 2026-11-11 |
| [0024](0024-remove-milestone-from-the-header.md) | Remove `milestone` from the header | Accepted | 2026-11-11 |
| [0025](0025-estimate-in-hours-of-focused-work-per-node.md) | Estimate in hours of focused work, declared per node | Accepted | 2026-11-11 |
| [0026](0026-keep-the-work-calendar-personal.md) | Keep the work calendar personal, in the personal content repository | Accepted | 2026-11-11 |
| [0027](0027-record-when-an-item-closes.md) | Record when an item closes | Accepted | 2026-11-11 |
| [0028](0028-compute-the-forecast-in-one-place.md) | Compute the forecast in one place, and keep its warnings in the roadmap | Accepted | 2026-11-11 |
| [0029](0029-close-a-release-in-node-toml-and-give-its-changelog.md) | Close a release in `node.toml`, and give its changelog entry | Accepted | 2026-11-14 |
| [0030](0030-let-a-release-depend-on-releases-of-other-nodes.md) | Let a release depend on releases of other nodes | Accepted | 2026-11-18 |
| [0031](0031-record-pending-decisions-as-questions.md) | Record pending decisions as questions | Accepted | 2026-11-26 |
| [0032](0032-ship-a-demo-content-repository-in-the-binary.md) | Ship a demo content repository in the binary | Accepted | 2026-11-28 |
| [0033](0033-size-in-fibonacci-points-and-place-epics-on-the-matrix.md) | Size in Fibonacci points, and place epics and loose work on the matrix | Accepted | 2026-12-04 |
| [0034](0034-take-recurring-busy-slots-out-of-the-work-calendar.md) | Take recurring busy slots out of the work calendar | Accepted | 2026-12-04 |
| [0035](0035-switch-features-on-per-node.md) | Switch features on and off per node, in an inherited `[features]` table | Accepted | 2026-12-04 |
| [0036](0036-gather-node-settings-in-a-settings-section.md) | Gather a node's settings in a Settings section, and personas under Stories | Accepted | 2026-12-04 |
| [0037](0037-surface-waiting-questions-as-dashboard-badges.md) | Surface waiting questions on the dashboard as a banner and node badges | Accepted | 2026-12-05 |
| [0038](0038-give-stories-roles-and-rights-beside-personas.md) | Give stories roles and rights beside personas | Accepted | 2026-12-05 |
| [0039](0039-tie-recorded-work-to-the-focused-item.md) | Tie recorded branches and pull requests to the focused item | Accepted | 2026-12-12 |
| [0040](0040-add-a-crt-appearance-beside-light-and-dark.md) | Add a CRT appearance beside light and dark | Accepted | 2026-12-23 |
| [0041](0041-point-to-host-repository-files-from-item-bodies.md) | Point to host repository files from item bodies | Accepted | 2026-12-23 |
| [0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md) | Claim tasks in their header, and lock them by a push to the content repository | Accepted | 2026-12-24 |
| [0043](0043-keep-releases-in-their-declared-order.md) | Keep releases in their declared order in the forecast | Accepted | 2026-12-25 |
| [0044](0044-forecast-work-held-by-others-beside-the-owners-sequence.md) | Forecast work held by others beside the owner's sequence | Accepted | 2026-12-27 |
| [0045](0045-date-every-status-change-in-the-header.md) | Date every status change and holder in the header's `history` | Accepted | 2026-12-27 |
| [0046](0046-name-a-nodes-vision-and-where-its-product-documents-live.md) | Name a node's vision and where its product documents live | Accepted | 2026-12-28 |
| [0047](0047-group-the-menu-under-fixed-titles-ordered-by-use.md) | Group the menu under fixed titles ordered by use | Accepted | 2026-12-28 |
| [0048](0048-change-header-keys-through-one-generic-setter.md) | Change header keys through one generic setter | Accepted | 2026-12-28 |
| [0049](0049-write-item-bodies-through-the-cli.md) | Write item bodies through the CLI | Accepted | 2026-12-28 |
| [0051](0051-give-a-node-a-project-kind-that-picks-its-plan-document.md) | Give a node a project kind that picks its plan document | Proposed | 2026-12-28 |

## Archived

| № | Decision | Status | Date |
| --- | --- | --- | --- |
| [0010](archives/0010-keep-only-judgment-in-index-files.md) | Keep only judgment in `INDEX.md`, compute aggregates on demand | Superseded by [0017](0017-keep-a-nodes-judgment-in-its-items.md) | 2026-10-20 |

## Adding one

Take the next number (archives included), write the five sections, add the row above. If the decision replaces another, archive the old one and drop it from the table. [`0000-template.md`](0000-template.md) is the starting point.
