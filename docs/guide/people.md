# People

The People page lists who items wait for, declared per node and inherited by everything below it.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/people-dark.webp">
  <img alt="The People page: directories of people by node, their handles and who waits for each" src="../images/people-light.webp">
</picture>

## What it shows

- One section per node that declares its own `[people.<handle>]` entries or binds a tracker, each with its name, handle, monday id (when it has one), the items currently waiting for it (**Awaited by**) and the tasks they hold (**Holds**). A node bound to monday also shows its tracker and account.

In Delphi's `oracle-api`, for instance, Pythia, Apollo and Croesus are declared there directly; in Hermes's `express`, Hermes himself is declared with a monday id, next to the node's `[tracker]`. The node filter and search apply: searching narrows people to those awaited by, or holding, a matching item.

Who a story is written for — its roles and personas — is not here: see [Roles and personas](roles.md), under Stories; the former `/people?tab=personas` address leads there. Which people apply to one node, its own and inherited, with where each comes from, is also in the People tab of [Settings › Node](node-settings.md).

## What you can do

- **Add a person** to a node: a name, a handle (suggested from the name, and what items write in `waiting_for`), and an optional monday id — searchable by name when the node's tracker is monday.
- **Edit** a person's name, monday id, or handle; renaming rewrites every item that names them: who it waits for, who a question is asked to or by, who holds a task.
- **Remove** a person; refused while any item still waits for them or they hold a task, which the page then lists.

Every change writes the node's `node.toml` in place, keeping its comments and other tables, and leaves it to commit from the Repository page.

## From the command line

```sh
ariane people                                   # list the directories, like this page
ariane people add perso dedalus --name Dédale   # declare a handle in a node's node.toml
ariane people set perso dedalus --monday 42
ariane people rename perso dedalus daedalus     # rewrites node.toml and every item naming them
ariane people remove perso dedalus              # refused while an item waits for them or they hold a task
ariane people find --account hermes-express Pythia   # search monday users by name
```

All accept `--repo <path>` and, for `ariane people` itself, `--node <node>` to scope the listing.

## See also

- [Repository](repository.md) — a `node.toml` change made here is left to commit there.
- [Health](health.md) — an undeclared `waiting_for` handle, or a status of the `waiting` category without one, is a finding doctor reports.
- [Dashboard](dashboard.md) — surfaces what is waiting on someone across pinned nodes.
- [Roles and personas](roles.md) — who stories are written for, under Stories.
- [Node settings](node-settings.md) — the people that apply to one node, and where each comes from.
- [ADR-0015](../adr/0015-name-whom-an-item-waits-for.md) — why waiting is its own category, and handles rather than free names or tracker ids.
- [SPEC §1.3](../../SPEC.md) — `waiting_for`, `waiting_on` and `waiting_since`; [SPEC §1.5](../../SPEC.md) — the `[people.<handle>]` tables.
