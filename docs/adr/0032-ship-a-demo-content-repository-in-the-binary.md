# ADR-0032 — Ship a demo content repository in the binary

- **Status:** Accepted
- **Date:** 2026-11-28
- **Concerns:** `examples/demo/`, `ariane demo`; tasks `slashome/ariane#T062`, `slashome/ariane#T162`, `slashome/ariane#T015`; [ADR-0012](0012-serve-the-interface-from-the-binary.md), [ADR-0013](0013-define-the-configuration-schema-in-code.md), [ADR-0026](0026-keep-the-work-calendar-personal.md)

## Context

Nobody can try Ariane without first writing a content repository of their own, and the README has no screenshot that does not show someone's real projects. `examples/demo/` now holds a fictional content repository — the workshop of Daedalus, an independent developer — that covers every item kind, every status category and every header key.

It cannot be opened as it is:

- **A content repository needs `.git`.** `repo::is_content_repository` requires `tree/` and `.git`, and git refuses to version a `.git` directory inside another repository, so `ariane serve --repo examples/demo` is refused.
- **An installed binary has no checkout.** Homebrew installs `ariane` alone; there is no `examples/` on the disk to point at.
- **The machine's configuration gets in the way.** The calendar is read only from the personal repository, the one `repo` of `config.toml` names (ADR-0026): on a machine set up with its own content, the demo's calendar is ignored and its roadmap has no dates. `server.port` is the port the user's own `ariane serve` already listens on, and the front door of `ariane proxy` is already open.

## Decision

> **The demo is embedded in the binary. `ariane demo` writes it into a new temporary directory, makes it a git repository with one commit, and serves it with a configuration of its own, until Ctrl-C removes the directory.**

1. **Embedded.** `examples/demo/` is compiled into the executable with `rust-embed`, as the front is (ADR-0012). The binary needs no file on disk to run the demo.
2. **A new directory every time.** Each run writes the demo into a fresh temporary directory, runs `git init` and commits everything under a fixed demo identity, so the Repository page has a clean history and the user's git identity is never involved. Whatever the user changes in the interface is lost when the demo stops; the next run starts clean. The path is printed, for whoever wants to read the files or run other commands on them with `--repo`.
3. **A configuration of its own.** The run uses a `config.toml` of its own in the temporary directory instead of the machine's: no `repo` key, so the demo is its own personal repository and its calendar is read, and `owner = "daedalus"`, so the questions asked to Daedalus are the user's; nothing of the machine's configuration is read or written.
4. **Beside the user's server.** It listens on `27318` by default (`--port` changes it), opens no front door and pulls nothing: it has no upstream and must not take the names the user's proxy routes. `--open` opens it in the browser.
5. **Removed on exit.** The directory is removed when the server stops on Ctrl-C. A run killed otherwise leaves it in the system's temporary directory, which the system clears.
6. **Test data too.** `examples/demo/` is the data of the end-to-end tests: `ariane doctor --strict` must find nothing in it, and every status category, item kind and header key must appear at least once in the tree. A change that removes the last use of one fails the tests.
7. **Screenshots.** The screenshot script works on its own copy of `examples/demo/`, whose dates it shifts so that the day it runs falls at the same point of the story; the demo itself keeps the dates it is written with.

> **Amended 2026-12-24: no claim in the demo** ([ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md)). The demo has no upstream, so `ariane claim`, `next --claim` and `unclaim` are refused there: a claim that is not pushed locks nothing. Its files may still carry `claimed_by`, `touches` and `excludes`, so that the interface shows them.

## Consequences

- The binary grows by the size of the demo, under half a megabyte.
- `examples/demo/` is a public, tested contract: a change of the specification that breaks it fails the tests and must update it.
- The README's first step can be `ariane demo`, before any content of one's own.

## Alternatives considered

### Accept a content repository without `.git`

It would change what a content repository is for one example, and the Repository page would have nothing to show.

### Instructions in the README (`cp -r`, `git init`, `ariane serve --repo`)

Three commands to copy, a checkout required, and the machine's `repo` key still hides the calendar.

### A persistent directory (`~/.local/share/ariane/demo`, reset with `--reset`)

Keeps the user's experiments, but a demo that drifts from the one in the README is no longer a demo.

### A frozen clock in the binary (`ARIANE_NOW`)

Makes screenshots stable without touching the data, but adds a time source to every computation for the sake of one script.

## Revisit if

- The demo grows until the size it adds to the binary matters to whoever installs `ariane`.
- Users want to keep what they change in the demo from one run to the next, which a fresh directory on every run throws away.
- A content repository stops requiring `.git`, or the calendar stops being read only from the personal repository, so that the demo could be served in place with the machine's configuration.
