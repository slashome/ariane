# Node settings

Settings › Node: everything a node declares in its `node.toml` and inherits from the nodes above it — its description, the kinds of items it uses, its sizes, releases, people, personas, routes, workflow, tracker, fields and changelog — one tab each.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/node-settings-dark.webp">
  <img alt="Node settings of hermes/express: its description, the features table with personas turned on here, and what it inherits" src="../images/node-settings-light.webp">
</picture>

## What it shows

- A **node picker**, the same foldable tree as the [header's](README.md#the-node-picker), bound to the node chosen there (`?node=`), and the path of the node's `node.toml`. Without a node, the page asks for one; the gear of a card on the [Dashboard](dashboard.md) opens it on that card's node.
- One tab per part of the file, `?tab=` naming the one open:
  - **General**: the node's **description**, in Markdown, never inherited; the **Features** table — `epics`, `stories`, `stories.personas`, `questions`, `reflexions`, `ressources` — each with its own setting (on, off or inherit), the result, and where it comes from (`own`, `from <node>`, `from the home node`, or `default`); and an **Inherited** summary: where the node takes its workflow, releases, sizes, tracker, people and, where they are on, personas from.
  - **Sizes**: the `[estimates]` table — the sizes `1`, `2`, `3`, `5`, `8`, `13` in hours, the `default` size, the `test_ratio` and the `tester` — each value tagged with where it comes from.
  - **Releases**: the node's releases in delivery order, with their target, closed and parking marks, where they are declared, and a link to plan them in [Releases](releases.md).
  - **People**: who the node's items may wait for, its own and those it inherits, with where each comes from; edited in [People](people.md).
  - **Personas**, only where `stories.personas` is on: the same editor as [Stories › Personas](personas.md).
  - **Routes**: the local names of the node's development servers, whether each is listening, with a link to open it; edited in [Proxy](proxy.md).
  - **Workflow**, **Tracker**, **Fields**, **Changelog**: the statuses, the tracker binding, the custom header keys and how a release's changelog is written, with where each comes from; read-only for now.

On the demo, `hermes/express` turns `stories.personas` on in its own file, so its Features table shows it `on`, `own`, and its two personas, Courier and Sender, appear in the Personas tab; `hermes/express/courier-app` turns it off again for itself. `daedalus/workshop-site` turns `epics`, `stories` and `reflexions` off: the sidebar hides those screens while it is the node in the header.

## What you can do

- Pick another node, from the picker or the header.
- Edit the **description** and save it, or cancel the draft; an emptied description is removed from the file.
- Switch a **feature** on, off, or back to **inherit**: each key is inherited on its own, from the nearest node — itself or an ancestor — that sets it, and the default applies when none does (every kind on, `stories.personas` off; tasks are always on). Turning a kind off here turns it off for the nodes below that do not set it themselves.
- Edit any **size** value inline — a size's hours, the `default` size, `test_ratio`, `tester` — written at once to this node's own table; the ↺ button next to a value you set removes it so the node inherits it again.
- Add, edit or remove the node's **personas** in its Personas tab.
- Follow the links to Releases, People and Proxy to change what those tabs only show.

Every change writes the node's own `node.toml` at once, keeping its comments and other tables, and leaves it to commit from the [Repository](repository.md) page.

A feature off does not delete anything: the items of that kind stay on disk, and [Health](health.md) warns about each one outside `archives/`, as it does about `personas` on a story where `stories.personas` is off, and `[personas]` declared in a node that does not read them.

## How sizes become hours

Every task weighs **hours**: its own `size` priced by the node's `[estimates]`, or the `default` size when it has none. On the demo, the root of the tree prices `1=2, 2=4, 3=12, 5=24, 8=48, 13=80` with `default = "3"` and `test_ratio = 0.25`, so an unsized task counts as 12 h of work plus 12 × 0.25 = 3 h of testing, 15 h in all — exactly the `15 h` shown on several unsized tasks of `hermes/express` in the Gantt, which also flags them under the `Unsized` warning. A story or an epic not yet split into tasks weighs its own provisional size the same way, hatched in the Gantt to show it is a guess.

Testing is added after the work, and who does it changes how it counts: with `tester = owner` (the demo's default) the testing takes the same person's hours, right after the work, so a 24 h task with `test_ratio = 0.25` reserves 30 h of that person's time in a row; with `tester = others`, the testing instead runs as a **validation** that only elapses in the background — it never takes the owner's hours, but the release still cannot be delivered until it finishes.

Your [Calendar](calendar.md) then turns those hours into dates.

## The file behind it

```toml
description = """
Same-day delivery for gods and mortals: tracking, couriers, proof of delivery. Monorepo `hermes/express`; the courier app is its sub-node.
"""

[features.stories]
personas = true

[personas."hermes:courier"]
name = "Courier"
```

`stories` takes either a boolean (`stories = false`) or the table `[features.stories]`, with `enabled` and `personas`. A node switching kinds off writes them in `[features]`, as `daedalus/workshop-site` does:

```toml
[features]
epics = false
stories = false
reflexions = false
```

## From the command line

```sh
ariane node hermes/express/courier-app
#   hermes/express/courier-app
#     description  The couriers' mobile app, in the `apps/courier` folder of the monorepo.
#     features
#       epics             on   default
#       stories           on   default
#       stories.personas  off  own
#       questions         on   default
#       reflexions        on   default
#       ressources        on   default
#     inherits
#       workflow          default
#       releases          own
#       tracker           from hermes/express
#       people            1 from hermes/express, 5 from the home node
ariane node daedalus/workshop-site --json
ariane node set daedalus/talos --feature stories.personas=on
ariane node set daedalus/talos --feature stories.personas=inherit
ariane node set daedalus/workshop-site --feature epics=on --feature reflexions=inherit
ariane node set daedalus/talos --description "Talos, the bronze guardian of Crete."
ariane node set daedalus/talos --description - < description.md
ariane node set daedalus/talos --no-description
ariane estimates hermes/express
ariane estimates set daedalus/icarus-wings 5 30
ariane estimates unset daedalus/icarus-wings 5
```

`ariane node` prints the node's description (its first line), each feature with its result and origin, then where the node inherits its workflow, releases, tracker, people and personas from; `--json` gives the same, with `features`, `features_from` and `inherited`. `ariane node set` writes the node's own `node.toml` at once, never committing, keeping its comments; `inherit` removes the key so the node takes its parent's value again. `ariane estimates` reads and sets the Sizes tab the same way. `ariane migrate` turns `stories.personas` on in a node that declares `[personas]` but inherits the feature off, so content written before features keeps its personas.

## See also

- [Personas](personas.md) — the personas a node's stories are written for, where `stories.personas` is on.
- [Calendar](calendar.md) — the personal half of the forecast, turning these sizes into dates.
- [Releases](releases.md), [People](people.md), [Proxy](proxy.md) — where the Releases, People and Routes tabs are edited.
- [Health](health.md) — items of a kind switched off, and personas not read, are warnings doctor reports.
- [`SPEC.md` §1.5](../../SPEC.md#15-nodetoml) — `node.toml`, its tables and how each is inherited.
- [ADR-0035](../adr/0035-switch-features-on-per-node.md) — why kinds of items are switched on and off per node, key by key.
- [ADR-0036](../adr/0036-gather-node-settings-in-a-settings-section.md) — why a node's settings gather in one Settings section.
- [ADR-0025](../adr/0025-estimate-in-hours-of-focused-work-per-node.md) — estimating in hours of focused work per node.
