# Roles and personas

Stories › Roles: whom the stories of a node are written for — the **roles** that act, each holding **rights**, and the **personas**, typical users each holding a role — declared on a node and shared by everything below it, where the feature `stories.roles` is on.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/roles-dark.webp">
  <img alt="Roles and personas of hermes/express: the roles Courier, Sender and Dispatcher with their rights, the personas Courier and Sender with the role each holds, and the rights" src="../images/roles-light.webp">
</picture>

## Three notions

- A **role** is an actor: who acts in the product because of what they are — a courier, a sender, an HR manager, a visitor. A story names the roles it is written for in `roles`.
- A **right** is what a role may do: track a parcel, administer the account. Only roles name rights; a story never does.
- A **persona** is a typical user of a role, with a name and a story of their own — Penelope, who sends a parcel to Ithaca and wants to follow it to the door, holding the `sender` role. Personas are optional: a node may have roles and no persona. A story may name personas in `personas`, and then names the role of each in `roles`.

Ids read `[<group>:]<name>`: `member`, `penelope`, or with a group where it means something, `hermes:admin`, `user:rh`.

## What it shows

- Three sections for the node chosen in the header, each row with where it comes from (`own` or `from <node>`):
  - **Roles**: each role's name, its description rendered from Markdown, its id, the rights it holds, the personas that hold it, and the stories written for it, each clickable.
  - **Personas**: each persona's name and description, its id, the role it holds, and the stories written for it.
  - **Rights**: each right's name and description, its id, and the roles that hold it.
- With **All nodes** in the header, the sections for each node of the directory.
- Where `stories.roles` is off, the reason — off by default, turned off by this node, or by an ancestor named — and a button to turn roles on here; where roles are on but `stories.personas` is off, the same for personas.
- The **Roles** entry under Stories in the sidebar only shows where `stories.roles` is on (with **All nodes**: on in at least one node), and Stories only where `stories` is on. The former `/stories/personas` address leads to this page.

On the demo, `hermes/express` turns roles and personas on and declares three rights, three roles — Courier and Sender, each held by a persona of the same name, and Dispatcher, held by none — and the two personas. Its stories name their roles: S004 is written for the courier and the dispatcher. `daedalus/icarus-wings` declares the role Pilot, holding the right to silence the altitude alarm, and the persona Pilot, whose description spans several lines. `hermes/express/courier-app` turns personas off for itself and keeps the roles it inherits.

## What you can do

- **Add a right**: a name, an id, and optionally a description in Markdown.
- **Add a role**: a name, an id — what stories write in `roles` —, optionally a description, and the rights it holds, among those that apply to the node.
- **Add a persona**: a name, an id — what stories write in `personas` —, the role it holds, required, among the roles of the node, and optionally a description: who they are and what they want.
- **Edit** one of the node's own entries: its name, its description (emptying it removes it from `node.toml`), a role's rights, a persona's role. Changing an id rewrites everything that names it: a role's id in the `roles` of its stories and the `role` of its personas, a persona's id in the `personas` of its stories, a right's id in the `rights` of its roles.
- **Remove** one; refused while something still names it — stories, personas holding a role, roles holding a right — which the page then lists.
- An inherited entry is edited where it is declared: its row says **Edit in <node>**, linking there.
- **Turn roles on here**, or personas, where the feature is off: it writes `[features.stories] roles = true` (or `personas = true`) in the node's own `node.toml`.

Every change writes the node's `node.toml` in place, keeping its comments and other tables, and leaves it to commit from the [Repository](repository.md) page. The same editor is the Roles tab of [Settings › Node](node-settings.md).

## The file behind it

```toml
[features.stories]
roles = true
personas = true

[rights."parcels:track"]
name = "Track a parcel"

[rights."parcels:deliver"]
name = "Mark a parcel delivered"
description = "With a photo taken at the door."

[roles.courier]
name = "Courier"
description = "Has the courier app and a round for the day."
rights = ["parcels:track", "parcels:deliver"]

[roles.sender]
name = "Sender"
rights = ["parcels:track"]

[personas."hermes:courier"]
name = "Courier"
role = "courier"
description = "Carries the parcels door to door, phone in hand, **never** at a desk."
```

`name` is required everywhere, and `role` on a persona; `description` is optional Markdown, written between `"""` when it spans several lines, like a node's description; a role's `rights` is optional. The three tables accumulate down the tree, a sub-node's declaration of the same id winning. Rights and roles are read only where `stories.roles` is on, personas only where `stories.personas` is on too, and `stories` with them. A story names them in its header:

```
roles:
- courier
- sender
personas:
- 'hermes:courier'
- 'hermes:sender'
```

## Migrating a node that used personas

Before roles existed, `personas` held everything: actors, typical profiles, access rights. A node that switches personas on now needs roles on too, and every persona a role.

1. Run `ariane migrate`. It writes `roles = true` beside `personas = true` where needed, but leaves alone each `node.toml` with a persona that holds no role, reported as *needs a human*, one line per persona: *persona `hermes:penelope` holds no role: declare the role it acts in, …, then run `ariane migrate` again*. It never invents a role.
2. Sort the old personas out:
   - an **actor** (`user:rh`, `public:visitor`) becomes a role: move its table from `[personas]` to `[roles]`, rename `personas` to `roles` in its stories;
   - an **access right** (`hermes:admin`) becomes a right under `[rights]`, held by the roles that have it, and leaves the stories;
   - a **typical profile** (`hermes:penelope`) stays a persona, and gets the role it acts in: declare it once, say `[roles.sender]`, and set `role = "sender"` on each such persona.
3. Name the role of each persona in the `roles` of the stories that name the persona.
4. Run `ariane migrate` again, then `ariane doctor`: it reports `persona_without_role`, `unknown_role`, `unknown_right` and `persona_role_not_named` — a story naming a persona whose role is missing from its `roles` —, each with what to write.

## From the command line

There is no `ariane roles` command: rights, roles and personas are declared in `node.toml`, by hand or from this page. The features are switched with `ariane node`:

```sh
ariane node set daedalus/talos --feature stories.roles=on --feature stories.personas=on
ariane node hermes/express
#   hermes/express
#     …
#     features
#       epics             on   default
#       stories           on   default
#       stories.roles     on   own
#       stories.personas  on   own
#       …
#     inherits
#       …
#       rights            3 own
#       roles             3 own
#       personas          2 own
ariane show --repo examples/demo hermes/express#S003
```

`ariane show` gives the roles and personas a story is written for, and `ariane tasks --json` gives them in each row.

## See also

- [Stories](stories.md) — the stories written for these roles and personas.
- [Node settings](node-settings.md) — the features of a node, and the same editor in its Roles tab.
- [Health](health.md) — an undeclared role, right or persona, a persona without a role, a persona whose role a story does not name are errors; `roles` or `personas` where their feature is off, and tables never read, are warnings.
- [`SPEC.md` §1.3](../../SPEC.md#13-core-keys) (`roles`, `personas`) and [§1.5](../../SPEC.md#15-nodetoml) (`[rights]`, `[roles]`, `[personas]`, `[features]`).
- [ADR-0038](../adr/0038-give-stories-roles-and-rights-beside-personas.md) — roles and rights beside personas, and why they are two notions.
- [ADR-0018](../adr/0018-name-the-personas-a-story-is-written-for.md) — personas, and why they are declared per node.
- [ADR-0035](../adr/0035-switch-features-on-per-node.md) — why roles and personas are off unless a node turns them on.
- [ADR-0036](../adr/0036-gather-node-settings-in-a-settings-section.md) — why this editor lives under Stories and in Settings › Node.
