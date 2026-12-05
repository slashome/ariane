# ADR-0037 — Surface waiting questions on the dashboard as a banner and node badges

- **Status:** Accepted
- **Date:** 2026-12-05
- **Concerns:** amends the "dashboard panel" consequence of [ADR-0031](0031-record-pending-decisions-as-questions.md) and the dashboard cards of [ADR-0012](0012-serve-the-interface-from-the-binary.md); [ADR-0035](0035-switch-features-on-per-node.md)

## Context

ADR-0031 made the dashboard's "Waiting for your answer" panel one of the two places that answer "what waits for me", across every node. The panel lists every open question asked to the owner, one row each, above the pinned cards.

Once the owner's decisions became questions, the list outgrew the screen. On 2026-12-05 the reference tree holds 26 open questions asked to the owner (`ariane questions --all --status open --asked-to slashome --json | jq length`), and none of them lives under one of the six pinned nodes (`ariane settings` gives `dashboard.pinned`). The panel pushed the cards below the fold, and it said nothing about which pinned project a question holds up: a row names a question, not the card it belongs to.

The Questions page already reads, filters and answers them. The dashboard needs to say how many wait, how many block work, and where, then hand over.

## Decision

> **The dashboard summarises the questions waiting for the owner and links to them; it no longer lists them. A one-line banner gives the whole tree, a badge on each pinned card gives that node. Both open the Questions page, which stays the place to read and answer them.**

1. **Banner.** At the top of the dashboard, one line: « N questions waiting for you · B blocking — O outside pinned nodes », in the violet of open questions, the blocking part in red when B > 0. N counts the open questions asked to the owner across the tree, B those among them that block an item, O those under no pinned node whose card shows a badge. It opens `/questions?status=open&mine=1`. It does not show when N is 0. Until the owner is declared, while some question is open, a one-line note says how to declare them instead.
2. **Card badge.** Next to a pinned node's name, a pill « ? n · b blocking »: n counts the open questions asked to the owner in the node and its sub-nodes — the scope of the card's own statistics — and b those that block an item. Violet, red when b > 0. It is absent when n is 0, and when the node switches questions off (ADR-0035). It opens `/questions?node=<path>&descendants=1&status=open&mine=1`.
3. **Sub-nodes in the address.** `descendants=1` (or `0`) in a page's address includes (or leaves out) the sub-nodes of the scoped node, overriding the stored toggle for that page; using the toggle removes the parameter. Navigating between sections carries it with the node scope. Without it, the stored toggle applies as before, so the badge's link shows exactly the questions it counts.

## Consequences

- The cards are back at the top of the dashboard whatever the number of questions, and each card tells which project a decision holds up.
- The question's title, its age and what it blocks are one click further, on the Questions page; the dashboard no longer lets the owner open one question directly.
- "What waits for me" is still answered in one place across every node — the banner gives the count and the link, `ariane questions --asked-to <handle>` the list.
- A question under a pinned node that switches questions off counts as outside: it shows in the banner, never in a badge.
- The scope of a page can now come from two sources, the address and the stored toggle; the address wins, which a shared link needs, at the cost of one more rule to know.

## Alternatives considered

### Keep the panel, folded or capped

Show the first five rows and a "more" link. It keeps one question one click away. Rejected: it still answers "which questions" where the dashboard asks "which project", and with 26 questions outside every pinned node, the five rows shown would belong to none of the cards below them.

### Badges only, no banner

Each card carries its count, nothing else. Rejected: on the reference tree every waiting question is outside the pinned nodes, so the dashboard would show no question at all while 26 wait.

### A link that leaves sub-nodes to the stored toggle

The badge links to `?node=<path>&status=open&mine=1` and relies on the switch. Rejected: with the switch off — its default — the page shows fewer questions than the badge counted, and the owner cannot tell a missing question from a wrong count.

## Revisit if

- The owner pins most nodes questions are asked in, so that the banner's "outside" part is always zero and the banner repeats the badges.
- A question needs to be answered from the dashboard itself, which the summary no longer offers.
