# Health

The Health page lists what `ariane doctor` finds wrong with the tree, each with how to repair it.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/health-dark.webp">
  <img alt="The Health page: findings grouped by node, each with its severity and remedy" src="../images/health-light.webp">
</picture>

## What it shows

- Three tiles: the number of errors, the number of warnings, and how many nodes are concerned.
- The findings, grouped by **node** or by **check** (a toggle in the header).
- Each finding: its severity (error or warning), its message, which check it comes from, the item or node it concerns — linked to the item when it is one — and its **remedy**: a command to copy when one repairs it, or the resolutions available when the decision is a human's. A finding never carries both: doctor either names the exact command that fixes it, or lays out the choices, never a flag to pick one itself.
- An empty state, "Healthy", when nothing is found for the node in scope.
- Findings are scoped to the current node filter, descendants included.

## What you can do

- Switch the grouping between node and check.
- Copy a finding's remedy command to the clipboard.
- Open the item a finding points to, from its path.
- Read the resolutions of a finding that has no single command, such as a real directory where a symlink is expected.

The page itself writes nothing: doctor only observes. Repairing a finding means running the command it names, or `ariane fix` or `ariane migrate` from the command line.

## From the command line

```sh
ariane doctor                 # check the current node and its descendants, write nothing
ariane doctor --all --json    # the whole tree, machine-readable
ariane doctor --strict        # treat warnings as errors, for CI
ariane migrate                # print what bringing items to the current schema version would change
ariane migrate --apply        # write it
ariane fix                    # print the repairs doctor names: files renamed after their id, links kept, history lines caught up or recovered
ariane fix --apply            # write them
```

`doctor`, `migrate` and `fix` all accept `--repo <path>` and `--node <node>` to scope to one part of the tree. `migrate` and `fix` only ever write with `--apply`; without it they print the plan and touch nothing, the same plan the Health page would otherwise have to diagnose again after.

## See also

- [Repository](repository.md) — what `fix` or `migrate --apply` changes is left uncommitted there.
- [Proxy](proxy.md) and [People](people.md) — the `[proxy]` and `[people]` findings doctor reports about `node.toml`.
- [SPEC §1.6](../../SPEC.md) — every check doctor runs, with its exact severity and remedy.
- [ADR-0004](../adr/0004-write-or-judge.md) — why doctor never writes, and never gets a `--fix` flag of its own.
- [ADR-0009](../adr/0009-migrate-content-with-versioned-migrations.md) — how `migrate` brings items forward by schema version.
