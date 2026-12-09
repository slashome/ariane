# ADR-0038 — Give stories roles and rights beside personas

- **Status:** Accepted
- **Date:** 2026-12-05
- **Concerns:** SPEC §1.3, §1.5, §1.6; [ADR-0018](0018-name-the-personas-a-story-is-written-for.md) (superseded in part), [ADR-0035](0035-switch-features-on-per-node.md) (amended), [ADR-0036](0036-gather-node-settings-in-a-settings-section.md)

## Context

ADR-0018 gave a story one key to say whom it is written for: `personas`, ids declared under `[personas]`. Trees use it, and not for the same thing.

- A team project such as `hermes` declares **actors**: `hermes:courier`, `hermes:sender`, `public:visitor`, people who act in the product because of what they are.
- A product written from a PRD declares **typical profiles**: `app:phaedra`, `app:theseus`, the journeys of its PRD, each a person with a story of their own.
- The team project may also declare `hermes:admin`, which is neither: it is an **access right**, something an actor may do.

One key mixing three notions means no tool can say which stories a profile walks through, what an actor may do, or which stories touch an administrative right without listing actors. The mandatory `<group>:<role>` form made it worse: the PRD's node had to invent an `app:` group for people who have a first name, not a group.

The question was asked as slashome/ariane#Q10 and answered `profiles`: two separate notions, as Mike Cohn separates them (*User Stories Applied*, ch. 3): **user roles**, the actors a story is written for, and **personas**, typical users who each embody a role. Rights describe a role, not a story. The work is slashome/ariane#T174.

## Decision

> **A node declares rights, roles holding rights, and personas holding a role; a story names its roles, and may name personas whose roles it names.**

1. **Rights, `[rights."<id>"]`:** `name` required, `description` optional Markdown. What a role may do. Only roles name rights; a story never does.
2. **Roles, `[roles."<id>"]`:** `name` required, `description` optional Markdown, `rights` an optional list of right ids. A role is an actor holding a set of rights. A role needs no persona: a node of actors only has roles and nothing else.
3. **Personas, `[personas."<id>"]`:** `name` required, `description` optional Markdown, and `role` **required**, the id of a declared role. A persona is a typical user acting in that role: the PRD's Phaedra is a persona holding a `member` role.
4. **Stories:** a core key `roles`, a list of role ids, meant for stories like `personas`. `personas` stays optional; every persona a story names must have its role in the story's `roles`, so that listing a role's stories never misses one written through a persona.
5. **Ids:** `[<group>:]<name>` for the three, each part `^[a-z][a-z0-9-]*$`. The group is optional (`member`, `phaedra`) and stays where it means something (`hermes:admin`, `hermes:courier`, `public:visitor`).
6. **Inheritance:** the three tables accumulate down the tree key by key, the nearest declaration winning, like `[personas]` and `[people]` (ADR-0018, ADR-0015). A role's rights are checked against the rights that apply to the node declaring it, a persona's role against its roles.
7. **Feature flags** (ADR-0035): a new sub-feature, **`stories.roles`**, off by default, belongs to `stories` and is written `[features.stories] roles = true`. It has `[roles]`, `[rights]` and a story's `roles` read. **`stories.personas` now belongs to `stories.roles`**: it counts only where roles are on, and `stories` with them. One switch per notion, rights riding with the roles that hold them; the key-by-key inheritance of ADR-0035 is kept, so a child still switches either off below its parent.
8. **`doctor`:**
   - errors: `unknown_role`, a story's `roles` id or a persona's `role` declared under no applicable `[roles]`; `unknown_right`, a role's right declared under no applicable `[rights]`; `persona_without_role`; `persona_role_not_named`, a story naming a persona whose role is missing from its `roles` (checked on stories only);
   - warnings: `roles_off`, `roles` on an item where `stories.roles` is off; `unread_roles`, `[roles]` or `[rights]` declared where it is off; `discouraged_key` for `roles` on another kind than a story. The remedies of `personas_off` and `unread_personas` name every switch needed, `stories.roles=on` before `stories.personas=on`.
   - A persona's `role` is read as optional, so that a `node.toml` written before this decision still parses and `doctor` can name the persona lacking it; the specification requires it.
9. **Migration:** `ariane migrate` writes `roles = true` beside `personas = true` in a node that switches personas on, itself or by the same migration, while it inherits roles off, once per branch, so that personas already read stay read. It **never invents a role**: a persona without one makes its `node.toml` *need a human*, with the remedy — declare the role it acts in, set `role` on the persona, name the role in the `roles` of the stories that name the persona, then run `ariane migrate` again.
10. **Interface and output:** `/api/roles` and `/api/rights` serve and change roles and rights as `/api/personas` does personas (ADR-0018, amended). Renaming a role rewrites the `roles` of the stories that name it and the `role` of the personas that hold it; renaming a right rewrites the `rights` of the roles that hold it; removing one is refused while something still names it, with `409` and what does. `/api/nodes` and `ariane node --json` give `roles`, `roles_from`, `rights` and `rights_from`; `ariane tasks --json` and `ariane show --json` give a story's `roles`. *Stories › Personas* becomes *Stories › Roles*, the page *Roles and personas* (`/stories/roles`, the former `/stories/personas` redirecting), with three sections: roles with their rights, personas with their role, and the rights; *Settings › Node* has the same editor in its *Roles* tab (ADR-0036).

> **Supersedes in part ADR-0018:** persona ids no longer need a group, a persona holds a required role, and stories name roles beside personas. **Amends ADR-0035:** a second sub-feature, `stories.roles`, which `stories.personas` belongs to.

## Consequences

- A role's stories, a persona's journey and a role's rights can each be listed; an access right is named once, on the roles that hold it, instead of posing as someone a story is written for.
- Every story with personas gains a `roles` key, and every persona a `role`. Existing trees with personas are migrated by hand: `ariane migrate` and `doctor` name each persona and story to fix, but deciding which role a persona acts in is the owner's.
- Until a node's personas hold roles, `ariane migrate` exits `2` on it and leaves the file alone, so the switch `roles = true` lands only once the roles exist.
- A node that used personas without switching roles on loses them from the interface until it does; `doctor` says so on each node and story, with the command.
- A role holding no right is allowed: rights are a vocabulary a node adopts when it needs one, not a toll on every role.
- The `<group>:<role>` convention of ADR-0018 is gone; existing ids stay valid.

## Alternatives considered

### One notion, "whom the story is for", with an optional group

Option `one-concept` of Q10: keep `personas`, relax the id, and say in the guide what to put there. Rejected: the trees in use show two notions — one has only profiles, another only actors, and an admin right is neither — and one key keeps listing Phaedra and the dispatcher as the same kind of thing. The only argument for it was the cost of the migration.

### Rights named by stories

A story would list the rights it exercises. Rejected: a right describes what a role may do; a story says who acts. Naming rights on stories duplicates what the roles already say, and drifts the day a role gains a right.

### A separate switch for rights

`stories.rights` beside `stories.roles`. Rejected: rights are only ever named by roles; a node with rights and no roles would declare a vocabulary nothing reads.

### Personas independent of roles

Personas and roles side by side, a persona naming no role. Rejected: a persona is a typical user *of a role*; without the link, a story written for Phaedra says nothing about who acts, and the role's stories miss it.

## Revisit if

- Stories routinely need to say which right they exercise, beyond the roles they name.
- A persona needs to hold several roles.
- Rights need to be checked against something outside the tree, such as the permissions of the product's code.
