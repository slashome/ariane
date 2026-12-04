# Ressources

A ressource is an external reference kept for later — a site, a book, a repository to come back to — never a status, never estimated (SPEC.md §1.1, §1.3).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/ressources-dark.webp">
  <img alt="Ressources: Flight safety rules, Forge temperatures and How the workshop works, one card per reference" src="../images/ressources-light.webp">
</picture>

## What it shows

- A card per ressource in scope: its first linked host's initial (or the title's) as a badge, its title, id and node, an excerpt of its body — the matching snippet when a search is active — and up to four links found in its body as pills, each opening in a new tab.
- A header line "N references kept for later", and a search field whose count covers titles, ids and the full text of each ressource.
- The empty state: "A ressource is a Markdown file under `ressources/`: a site, a book, a repository to come back to."; when a search keeps none, a note that the search covers full text too.

## What you can do

- Search across every ressource's title, id and body; scope to a node.
- Click a card to open the ressource's full body.
- Open any of its links directly from the card, without opening the ressource.

## The file behind it

```
---
ariane: 3
node: daedalus/talos
id: D001
title: Forge temperatures
created: 2026-09-20
---

# D001 — Forge temperatures

| Alloy | Casting | Tempering |
|---|---|---|
| Bronze | 1100 °C | 300 °C |
| Iron | 1540 °C | 450 °C |
```

Ressources live under a node's `ressources/` directory, archived under `archives/ressources/`; the home node's own ressources sit directly under the tree's `ressources/`. A ressource carries no `status` and no `closed`: it is never work, just something kept.

## From the command line

```sh
ariane tasks --repo examples/demo --kind ressource --all
ariane search --repo examples/demo --kind ressource forge
```

`tasks --kind ressource` lists every ressource with its node; `search` finds one by a word in its title or body, best match first.

## See also

- [Reflexions](reflexions.md) — the reasoning a ressource's rules can follow from.
- [Repository](repository.md) — the git state of the content these ressources live in.
- [`SPEC.md` §1.1](../../SPEC.md#11-scope) — a node's judgment lives in its items.
- [ADR-0017](../adr/0017-keep-a-nodes-judgment-in-its-items.md).
