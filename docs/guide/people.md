# People

The People page lists who items wait for, and who stories are written for, declared per node and inherited by everything below it.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/people-dark.webp">
  <img alt="The People page: directories of people by node, their handles and who waits for each" src="../images/people-light.webp">
</picture>

## What it shows

Two tabs:

- **People**: one section per node that declares its own `[people.<handle>]` entries or binds a tracker, each with its name, handle, monday id (when it has one) and the items currently waiting for it. A node bound to monday also shows its tracker and account.
- **Personas**: the same, for `[personas."<id>"]` — who a story is written for — with the stories currently written for each.

In Delphi's `oracle-api`, for instance, Pythia, Apollo and Croesus are declared there directly; in Hermes's `express`, Hermes himself is declared with a monday id, next to the node's `[tracker]`. The node filter and search apply to both tabs: searching narrows people and personas to those awaited or written for by a matching item.

## What you can do

- **Add a person** to a node: a name, a handle (suggested from the name, and what items write in `waiting_for`), and an optional monday id — searchable by name when the node's tracker is monday.
- **Edit** a person's name, monday id, or handle; renaming rewrites every item that waits for them.
- **Remove** a person; refused while any item still waits for them, which the page then lists.
- **Add, edit or remove a persona** the same way, under its own tab; removing one is refused while a story is still written for it.

Every change writes the node's `node.toml` in place, keeping its comments and other tables, and leaves it to commit from the Repository page.

## From the command line

```sh
ariane people                                   # list the directories, like the People tab
ariane people add perso dedalus --name Dédale   # declare a handle in a node's node.toml
ariane people set perso dedalus --monday 42
ariane people rename perso dedalus daedalus     # rewrites node.toml and every waiting item
ariane people remove perso dedalus              # refused while an item still waits for them
ariane people find --account hermes-express Pythia   # search monday users by name
```

All accept `--repo <path>` and, for `ariane people` itself, `--node <node>` to scope the listing.

## See also

- [Repository](repository.md) — a `node.toml` change made here is left to commit there.
- [Health](health.md) — an undeclared `waiting_for` handle, or a status of the `waiting` category without one, is a finding doctor reports.
- [Dashboard](dashboard.md) — surfaces what is waiting on someone across pinned nodes.
- [ADR-0015](../adr/0015-name-whom-an-item-waits-for.md) — why waiting is its own category, and handles rather than free names or tracker ids.
- [ADR-0018](../adr/0018-name-the-personas-a-story-is-written-for.md) — personas, the same way.
- [SPEC §1.3](../../SPEC.md) — `waiting_for`, `waiting_on` and `waiting_since`; [SPEC §1.5](../../SPEC.md) — the `[people.<handle>]` and `[personas."<id>"]` tables.
