# Personas

Stories › Personas: whom the stories of a node are written for, declared on a node and shared by everything below it, where the feature `stories.personas` is on.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/personas-dark.webp">
  <img alt="Personas of hermes/express: Courier and Sender, both its own, each with its description under its name and the stories written for it" src="../images/personas-light.webp">
</picture>

## What it shows

- One row per persona that applies to the node chosen in the header: its name, with its description rendered from Markdown under it, its id, where it comes from (`own` or `from <node>`), and the stories written for it, each clickable.
- With **All nodes** in the header, one table per node where the feature is on, with the personas it declares.
- Where the feature is off, the reason — off by default, turned off by this node, or by an ancestor named — and a **Turn personas on here** button.
- The **Personas** entry under Stories in the sidebar only shows where `stories.personas` is on (with **All nodes**: on in at least one node), and Stories only where `stories` is on.

On the demo, `hermes/express` turns the feature on and declares two personas: Courier (`hermes:courier`), written for by S002, S003 and S004, and Sender (`hermes:sender`), by S001 and S003. `daedalus/icarus-wings` declares Pilot (`wings:pilot`), whose description spans several lines. `hermes/express/courier-app` turns the feature off for itself, so its page offers to turn it on rather than inheriting Courier and Sender.

## What you can do

- **Add a persona** to the node: a name, an id (`group:role`, such as `user:rh`) — what stories write in `personas` — and, optionally, a description in Markdown: who they are and what they want.
- **Edit** a persona's description; emptying it removes it from `node.toml`.
- **Edit** one of the node's own personas; changing its id rewrites every story written for it.
- **Remove** one; refused while a story is still written for it, which the page then lists.
- An inherited persona is edited where it is declared: its row says **Edit in <node>**, linking there.
- **Turn personas on here**, where the feature is off: it writes `[features.stories] personas = true` in the node's own `node.toml`.

Every change writes the node's `node.toml` in place, keeping its comments and other tables, and leaves it to commit from the [Repository](repository.md) page. The same editor is the Personas tab of [Settings › Node](node-settings.md).

## The file behind it

```toml
[features.stories]
personas = true

[personas."hermes:courier"]
name = "Courier"
description = "Carries the parcels door to door, phone in hand, **never** at a desk."

[personas."hermes:sender"]
name = "Sender"
description = "Hands over a parcel and wants to know where it is until it arrives."
```

`name` is required; `description` is optional Markdown, written between `"""` when it spans several lines, like a node's description:

```toml
[personas."wings:pilot"]
name = "Pilot"
description = """
Flies the wings, eyes on the horizon rather than on a screen.

Wants to **hear** the danger coming: the wax gives no second warning.
"""
```

`[personas]` accumulate down the tree, a sub-node's declaration of the same id winning, but they are read only where `stories.personas` is on, and `stories` with it. A story names them in its header:

```
personas:
- 'hermes:courier'
- 'hermes:sender'
```

## From the command line

There is no `ariane personas` command: personas are declared in `node.toml`, by hand or from this page. The feature is switched with `ariane node`:

```sh
ariane node set daedalus/talos --feature stories.personas=on
ariane node hermes/express
#   hermes/express
#     description  Same-day delivery for gods and mortals: tracking, couriers, proof of delivery. Monorepo `hermes/express`; the courier app is its sub-node.
#     features
#       epics             on   default
#       stories           on   default
#       stories.personas  on   own
#       questions         on   default
#       reflexions        on   default
#       ressources        on   default
#     inherits
#       workflow          default
#       releases          own
#       tracker           own
#       people            5 from the home node, 1 own
#       personas          2 own
ariane show --repo examples/demo hermes/express#S003
```

`ariane show` gives the personas a story is written for. `ariane migrate` turns the feature on in a node that declares `[personas]` but inherits it off, so personas written before features stay read.

## See also

- [Stories](stories.md) — the stories written for these personas.
- [Node settings](node-settings.md) — the features of a node, and the same editor in its Personas tab.
- [Health](health.md) — `personas` on a story where the feature is off, or `[personas]` declared where it is off, are warnings doctor reports.
- [`SPEC.md` §1.3](../../SPEC.md#13-core-keys) (`personas`) and [§1.5](../../SPEC.md#15-nodetoml) (`[personas]`, `[features]`).
- [ADR-0018](../adr/0018-name-the-personas-a-story-is-written-for.md) — personas, and why they are declared per node.
- [ADR-0035](../adr/0035-switch-features-on-per-node.md) — why personas are off unless a node turns them on.
- [ADR-0036](../adr/0036-gather-node-settings-in-a-settings-section.md) — why personas moved from People to Stories.
