# Proxy

The Proxy page gives local names to the interface and to each node's development server, and checks that the chain behind those names still holds.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/proxy-dark.webp">
  <img alt="The Proxy page: every route with its host, port and owner, the chain of checks, and the root step" src="../images/proxy-light.webp">
</picture>

## What it shows

- **Routes**: a table of every name, its port, which node owns it (or the interface itself, from `server.host` in `config.toml`, shown read-only), whether the name is declared in `/etc/hosts`, and whether its upstream is listening. The **Upstream** column updates on its own: while the interface is open, `ariane serve` probes each route's port every 2 seconds, so a dev server you start or stop, or a route written by hand in a `node.toml`, shows up within a couple of seconds.
- **The chain**, foldable, open automatically when something is broken: the same checks as `ariane proxy status`, from the machine inward to each route, each with its hint when it fails.
- **The root step**, foldable, open when something needs it: the `ariane proxy setup` and `ariane proxy teardown` commands, copyable, with what each one does. The interface never runs them itself — they need `sudo`.
- Anything left out of the routes (an invalid or duplicated `[proxy]` table) under "Left out".

## What you can do

- **Re-check** every link on demand — the chain (aliases, redirects, `/etc/hosts`) is not watched, only checked on load, on Re-check, and every 30 seconds for the sidebar's dot.
- **Add a route**: pick a node, a host (suggested from the node's name) and a port; written to that node's `node.toml` as a `[proxy]` table for its first route, or added as a `[[proxy]]` entry from the second. A node can run several servers this way, each under its own name.
- **Edit** or **remove** a route of a node — the interface's own route, from `config.toml`, cannot be edited or removed here.
- After adding or editing a route whose name is not yet in `/etc/hosts`, a reminder appears to run `ariane proxy setup` again.
- Open any route's `http://<host>` in a new tab.

Saving a route leaves the content repository with a change to commit, like any other edit to `node.toml`.

## From the command line

```sh
ariane proxy                      # open the front door for every route, when ariane serve is not running
ariane proxy wings.local          # only the routes named, by host or by node path/last segment
ariane proxy status               # the same checks as the page's "chain", without root
ariane proxy setup                # with sudo: alias, redirect and /etc/hosts, until the next reboot
ariane proxy teardown             # with sudo: undo setup
```

All accept `--repo <path>`. `ariane serve` opens the front door itself, so `ariane proxy` on its own refuses while the server already holds it.

## See also

- [Repository](repository.md) — a route's edit is a change to `node.toml`, committed from there.
- [Health](health.md) — an invalid or duplicated `[proxy]` table is a finding doctor reports.
- [ADR-0016](../adr/0016-name-local-servers-through-a-front-door.md) — the whole chain: the alias, the redirect, the front door, and why `.local` needs both an IPv4 and an IPv6 line.
- [SPEC §1.5](../../SPEC.md) — the `[proxy]` and `[[proxy]]` tables of `node.toml`.
