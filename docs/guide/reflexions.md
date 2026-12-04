# Reflexions

The reasoning behind a choice already made, kept open until it is settled — not work, never estimated or scheduled (SPEC.md §1.3).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/reflexions-dark.webp">
  <img alt="Reflexions board: one open, one on trial, one settled, with a link to the journal of settled ones" src="../images/reflexions-light.webp">
</picture>

## What it shows

- Three lanes, fixed regardless of the node's workflow: **Open** ("Still being thought through"), **On trial** ("Applied, not confirmed yet") and **Settled** ("Decided"), each with a count and a stack of cards.
- Each card: the title, an excerpt of the body, the id, the node (when out of scope), `archived` when it is, and the date of its latest change.
- A header line "N reflexions — drag a card, or use its menu, to change where it stands", a search field, and an **Order** switch between **Manual** (drag to reorder within a lane) and **Latest change first**.
- A link to the **Journal**, which lists every `settled` reflexion by month of its latest change, most recent first, with reflexions **on trial** called out at the top as "decided, to be confirmed".

## What you can do

- Drag a card between lanes to change its `status`, or within a lane to reorder it (writes its `rank`) when **Order** is **Manual**.
- Change a card's status from its own dropdown instead of dragging.
- Search, scope to a node, switch the order, open the Journal.
- Click a card to open the reflexion's full body.

## The file behind it

```
---
ariane: 3
node: daedalus/talos
id: R001
title: One vein, one weakness
status: trial
created: 2026-10-04
---

# R001 — One vein, one weakness

A single vein makes Talos simple to build and simple to kill. Kept on trial until the patrol has run a full month.
```

Reflexions live under a node's `reflexions/` directory, archived under `archives/reflexions/`; the home node's own reflexions sit directly under the tree's `reflexions/`.

## From the command line

```sh
ariane tasks --repo examples/demo --kind reflexion --all
ariane show --repo examples/demo daedalus/talos#R001
```

`tasks --kind reflexion` lists every reflexion with its node and status; `show` gives the full body, where the reasoning lives — a reflexion's header carries no more than any item's core keys plus `status`.

## See also

- [Ressources](ressources.md) — the durable rules a reflexion's conclusion can turn into.
- [`SPEC.md` §1.3](../../SPEC.md#13-core-keys) (`status` for reflexions).
- [ADR-0017](../adr/0017-keep-a-nodes-judgment-in-its-items.md) — a node's judgment lives in its items.
