# ADR-0018 — Name the personas a story is written for

- **Status:** Accepted
- **Date:** 2026-10-23
- **Concerns:** SPEC §1.3, §1.5, §1.6; [ADR-0008](0008-give-every-item-a-versioned-front-matter.md), [ADR-0015](0015-name-whom-an-item-waits-for.md), [ADR-0017](0017-keep-a-nodes-judgment-in-its-items.md)

## Context

A user story is written for someone: *as a Hermes developer*, *as an HR manager*. Today that someone is a phrase in the story's body, spelled differently from one story to the next, so nothing can list the stories of one persona, and a persona renamed in one story keeps its old name in the others.

The `hermes` nodes serve several audiences at once — the company's own developers, its clients' HR teams, their employees — and the same personas recur across their repositories. With `INDEX.md` gone (ADR-0017), the node has no other place to say who its stories are for.

## Decision

> **A node declares its personas in `node.toml`, and a story names the ones it is written for by id.**

- **A sixth table, `[personas."<id>"]`,** with one key, `name`, the readable label. An id reads `<group>:<role>` — `hermes:dev`, `user:rh` — so it is a quoted TOML key. Personas are inherited and accumulate like `[people]` (ADR-0015): declared once at `hermes`, they apply to every repository below it, and a nearer declaration wins.
- **A core key, `personas`,** a list of ids, meant for stories. `doctor` reports an id declared under no applicable `[personas]` as an error, and `personas` on any other kind as a warning: the key is not forbidden there, but it is out of place.
- **Exposed where it costs nothing:** in the rows of `ariane tasks --json` and `ariane show --json`, in `/api/nodes` with the effective personas of each node, and on the story page of the interface, by name.

> **Amended 2026-10-26: personas are edited in the interface.** The *People* page has a *Personas* tab beside *People*: per node that binds a tracker or declares personas, each persona with the stories written for it, added, named, or renamed — the new id rewritten in the `personas` of every story that names it — and removed only when no story names it any more. `/api/personas` serves and changes them, as `/api/people` does for people (ADR-0015).

> **Amended 2026-12-04: personas are a feature of a node, edited under Stories** ([ADR-0035](0035-switch-features-on-per-node.md), [ADR-0036](0036-gather-node-settings-in-a-settings-section.md), `slashome/ariane#Q6`, `#Q7`). Declaring `[personas]` no longer enables them: `[features.stories] personas = true` does, inherited from the nearest node that sets it and off by default; `[personas]` keeps accumulating, but is read only where the feature is on, and `doctor` warns about a table or a story's `personas` where it is off instead of checking the ids. The *Personas* tab of *People* becomes the *Personas* page of the *Stories* section, and a tab of *Settings › Node*.

> **Amended 2026-12-05: a persona may carry a description** (`slashome/ariane#T173`). Beside `name`, `[personas."<id>"]` takes an optional `description`, Markdown, multi-line like a node's: who the persona is and what they want. `/api/personas` and `/api/nodes` give it; the interface edits it in the persona dialog and shows it under the name in the Personas table. It is not inherited apart from its persona: a sub-node redeclaring an id redeclares the whole persona.

> **Amended 2026-12-05: superseded in part by [ADR-0038](0038-give-stories-roles-and-rights-beside-personas.md)** (`slashome/ariane#Q10`, `#T174`). Personas were mixing actors, typical profiles and access rights. A node now declares `[rights]` and `[roles]` beside `[personas]`; a role holds rights, a persona holds a required `role`, and a story names its roles in `roles`, the role of each of its personas among them. Ids read `[<group>:]<name>`, the group optional. `stories.personas` belongs to a new sub-feature, `stories.roles`, which must be on for personas to be read.

## Consequences

- Stories of one persona can be listed and filtered by id; a persona's label changes in one place.
- A new requirement level, `should_not`, appears in `ariane schema --json` for the kinds a key is not meant for; consumers that switch over requirement values must know it.
- The interface does not edit `personas` yet; the story's header is changed by hand or by the agent.
- A persona id is not validated beyond being declared: `doctor` does not enforce the `<group>:<role>` form, which stays a convention.

## Alternatives considered

### Personas as a custom field

`[fields.personas]` of type `enum` in each node. Rejected: an enum lists bare values with no label, so the readable name would live nowhere; and a node adding one persona would redeclare the whole list, since a redeclared field replaces the inherited declaration instead of extending it.

### Reuse `[people]`

A persona is a role, not a person: it has no tracker id, nobody waits for it, and `ariane people` would list it among the people to chase. Its ids carry a colon, which a handle does not allow (`^[a-z][a-z0-9-]*$`).

### A persona's description as a ressource of the node

Considered when personas needed a description (2026-12-05), as the *Revisit if* below suggested: a ressource per persona, referenced by id. Rejected: a few lines of who the persona is do not earn an item with a header, a status and a file of its own, and the description would live apart from the name it explains. A `description` key in the persona's table, as a node has one, keeps both in one place.

### Forbid `personas` outside stories

An error on a task carrying it. Rejected: a task promoted from a story, or a ressource describing a persona's journey, may legitimately keep it while the owner decides; a warning flags it without blocking `doctor`.

## Revisit if

- Personas need more than a label and a description — goals, journeys, research — at which point they are better as ressources of the node, referenced by id.
- Tasks routinely need personas too, which would make the key general rather than meant for stories.
