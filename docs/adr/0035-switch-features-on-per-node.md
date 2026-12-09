# ADR-0035 — Switch features on and off per node, in an inherited `[features]` table

- **Status:** Accepted
- **Date:** 2026-12-04
- **Concerns:** SPEC §1.5, §1.6; [ADR-0008](0008-give-every-item-a-versioned-front-matter.md), [ADR-0009](0009-migrate-content-with-versioned-migrations.md), [ADR-0018](0018-name-the-personas-a-story-is-written-for.md) (amended), [ADR-0021](0021-share-content-through-team-repositories.md)

## Context

Every node offers every kind of item: epics, stories, questions, reflexions, ressources. Most nodes use a few. A small website has tasks and nothing else; a personal project may never write a story. The interface still shows every menu entry, empty, on every node.

Personas are the sharpest case. They were enabled by their mere declaration (ADR-0018): a node with `[personas]` above it has them, a node without has none, and nothing can say "not here". A project node such as `hermes` declares several, and every repository below it inherits them, including those whose stories are not written for anyone in particular. A child cannot cut them, and the interface cannot tell whether a node *uses* personas or merely *inherits* some.

The decision that settles it was asked as a question (slashome/ariane#Q6, answered `features-table`): a `[features]` table in `node.toml`, inherited, where the nearest node wins.

## Decision

> **A node says which kinds of items it uses in a `[features]` table of its `node.toml`, each key inherited on its own.**

1. **Five features, on by default:** `epics`, `stories`, `questions`, `reflexions`, `ressources`, each a boolean. Tasks are always there and have no switch. On by default, so that nothing disappears from a tree that never wrote the table.
2. **One sub-feature, off by default:** `stories.personas`, written `[features.stories] personas = true`. It counts only where stories are on. `stories` itself may be a boolean (`stories = false`) or the `[features.stories]` table with `enabled` and `personas`; TOML cannot hold both a boolean and a table under one key, so `enabled` is the boolean once `personas` sits beside it.
3. **Inheritance key by key:** the value of a feature on a node is that of the nearest node, itself or an ancestor, that declares it. A child switches a feature off below a parent that has it on, and back on below one that has it off. Any other key in the table is a parse error of `node.toml`, as in every other table.
4. **Personas are read only where `stories.personas` is on.** `[personas]` keeps its additive inheritance (ADR-0018), but a node where the feature is off has no personas: `/api/nodes` gives none, the story page shows bare ids, and `doctor` does not check them.
5. **`doctor` warns, never fails, on what a switch hides:** an item outside `archives/` of a kind switched off in its node (remedy: switch it on, or move or archive the item); `personas` on an item where `stories.personas` is off (switch it on, or remove the key); a `[personas]` table in a node where it is off (switch it on, or remove the table). A switch hides; it never deletes, and the items stay valid.
6. **Migration:** `ariane migrate` writes `[features.stories] personas = true` in every node that declares `[personas]` and inherits the feature off, once per branch, so that the personas already declared are still read after the upgrade. Nothing else changes: the other features are on by default. Like the renaming of `[estimates]` keys (ADR-0033), it is planned, shown as a diff and written only with `--apply` (ADR-0009).
7. **Read and written in one place:** `ariane node [node]` prints a node's description, the value of each feature with where it comes from (`own`, `from <node>`, `default`), and where the rest of its configuration comes from; `ariane node set <node> --feature <key>=on|off|inherit` and `--description` write the node's own `node.toml` at once, comments kept, never committed. `PATCH /api/nodes` runs the same code; `GET /api/nodes` gives each node `features` and `features_from`; `ariane schema --json` lists the keys, their defaults and the kind each switches.
8. **The interface hides what is off:** a menu entry of a kind switched off on the node chosen in the header disappears; with every node shown, an entry stays while one node has it on.

> **Amends ADR-0018.** Declaring `[personas]` no longer enables them: `stories.personas` does. The *Personas* tab of *People* moves to *Stories › Personas* ([ADR-0036](0036-gather-node-settings-in-a-settings-section.md)).

> **Amended 2026-12-05: a second sub-feature, `stories.roles`** ([ADR-0038](0038-give-stories-roles-and-rights-beside-personas.md)). Off by default and belonging to `stories`, it has `[roles]`, `[rights]` and a story's `roles` read; `stories.personas` now belongs to it, and counts only where roles are on. `ariane migrate` writes `roles = true` beside `personas = true` where a node switches personas on while inheriting roles off.

## Consequences

- A node reads as what it uses: the menu of a website with only tasks shows tasks, and a child of `hermes` can say its stories have no personas.
- Personas become a choice made once, in the node that owns them, rather than a side effect of a declaration above.
- A tree upgraded without `ariane migrate` loses its personas from the interface until the migration runs; `doctor` says so, on each node and story concerned.
- Switching a kind off where items of it exist leaves them on disk and in `ariane tasks`, out of the menu: the warnings are the only reminder, by design.
- The table can grow: a future switch is one more key, with its default chosen so that nothing disappears.

## Alternatives considered

### Declaring `[personas]` enables them

The rule before this decision, made explicit: an empty `[personas]` table means "on". Rejected: a child cannot switch them off below a parent, an empty table is fragile (a tool tidying the file removes it), and the rule serves no other feature.

### A central list in `settings.toml`

`[features] personas = ["hermes", "daedalus/icarus-wings"]` at the root of the content repository. Rejected: it moves a node's configuration out of its `node.toml`, so it does not travel with a team repository ([ADR-0021](0021-share-content-through-team-repositories.md)), and contradicts the rule that a node describes itself.

### Features off by default

Each node switches on what it uses. Rejected for the five kinds: every existing tree would lose its menus until edited, which a migration could fix only by writing the whole table into every root. Kept for personas, the one feature most nodes do not use.

### A flat key `personas` in `[features]`

Simpler to write. Rejected: personas only make sense for stories, and a flat key would let a node switch personas on with stories off; the sub-table says what it belongs to.

## Revisit if

- A feature needs more than on and off, such as a mode, at which point its key becomes a table like `stories`.
- Switching a kind off must also forbid creating items of it, rather than hide them, which would turn the warnings into errors.
- Teams want a feature decided once for every repository they share, beyond what inheritance from their common ancestor gives.
