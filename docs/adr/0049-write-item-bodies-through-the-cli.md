# ADR-0049 — Write item bodies through the CLI

- **Status:** Accepted
- **Date:** 2026-12-28
- **Concerns:** SPEC §1.3 *Writing the body*; task `slashome/ariane#T212`
- **Depends on:** [ADR-0048](0048-change-header-keys-through-one-generic-setter.md)

## Context

`ariane new --body` writes a body at creation and `ariane set` changes every header key that no command owns ([ADR-0048](0048-change-header-keys-through-one-generic-setter.md)). Once an item exists, its body has no command: an agent that records progress, adds a note or rewrites a description opens the file and edits it by hand. A hand edit can damage the header next to it — a stray `---`, a reformatted key — and nothing checks it until someone runs `ariane doctor`. The most frequent write is the smallest one: a line of progress added under the same section of a task, session after session.

Ariane may one day become an online API with no files behind it (owner, 2026-12-28). An agent that edits files by hand would stop working on that day; one that writes content only through commands — the body included — keeps working unchanged. Every write therefore needs a command now, before the storage changes.

## Decision

> **`ariane body <ref>` writes an item's body in one of three modes — `--append <text>`, `--section <heading> <text>`, `--replace <text>` — with `-` reading the text from standard input, the header's text left as it is in the file, checked as `ariane set` checks a change and never committed.**

1. **Append** adds the text as a block at the end, after one blank line.
2. **Section** adds the text at the end of the first `## <heading>` section, before the next heading of level 1 or 2 (headings in fenced code ignored), and creates the section at the end of the body when it is missing. Progress notes therefore land under one heading instead of piling at the end. A section with subsections receives the block after its last subsection (owner's decision, 2026-12-28).
3. **Replace** rewrites the whole body but keeps a leading level-1 heading, the `# <id> — <title>` line some items open on (SPEC §1.7). A text that repeats that same heading is not given it twice; a text that opens on another level-1 heading is refused, since it would put a second title over the item. The command never generates a heading: a body without one stays without one (owner's decision, 2026-12-28).
4. **The header is not rendered again.** The new file is the header's original text followed by the new body, so a body write never reorders keys, changes quotes or drops a comment in the header, unlike `ariane set`, which serializes it.
5. **Checked as `ariane set` checks.** The item's `doctor` findings are computed before and after, and a new error, `feature_off`, `roles_off` or `personas_off` refuses the write; new warnings are printed. Every kind is accepted, ressources and questions included: they all have bodies.
6. **Text is normalized.** Surrounding blank lines and trailing spaces are trimmed, the body ends with one newline; an empty text to append or to add under a section is refused; an empty replacing text leaves only the kept heading. Text options accept a leading `-`, so a Markdown list can be passed directly.

## Consequences

- An agent never needs to open an item's file: the header has `ariane set` and the owning commands, the body has `ariane body`.
- The `doctor` gate is dormant for now: the checks `ariane body` runs (`doctor` on the item, host repositories left aside) read no body, so no body can be refused by it today. It costs one tree check per write and catches a future body check without a code change.
- Only the first section of a heading receives a `--section` block; a body that repeats a heading gets the block in the first one.
- A block added to a section that has subsections lands after the last subsection, since the section ends at the next heading of level 1 or 2.
- The leading heading rule depends on a convention the SPEC shows but does not require; a body that opens on a level-1 heading for another reason keeps it too.
- Agents written against `ariane body` today need no change if the content moves behind an online API.
- A follow-up task makes every writing command print the item's final header every time, and its body only with `--show`; the default output of `ariane body` stays a short summary of what changed.
- The rule that a body must not restate a fact the header carries (SPEC §1.3) stays the writer's responsibility: the command cannot tell prose that restates a key from prose that does not.

## Alternatives considered

### A `--body` pair on `ariane set`

`set` takes `<key>=<value>` pairs and renders the header again; a body is free text over many lines with three distinct modes, and a pair `body=` would collide with a custom key named `body`, which the schema allows.

### Regenerate `# <id> — <title>` on every replace

It would add a heading to items that never had one and impose a convention the SPEC only illustrates, and `ariane new` writes no heading either: the two commands would disagree on what a body looks like.

### Append the section block right under its heading

Progress read top to bottom would then run newest first in one section and oldest first everywhere else; appending at the end of the section keeps the order of writing.

### Edit by line numbers or patterns

A `--line` or search-and-replace mode makes the agent read the file first and couple its write to the file's current layout, the fragility the command exists to remove; `--replace` covers the rare full rewrite.

## Revisit if

- `doctor` gains a check on bodies (restated header facts, broken links): the gate wakes up and its refusals need wording.
- Agents need to edit inside a section rather than append to it, or to remove a section.
- The leading-heading convention is dropped or made mandatory by the SPEC.
