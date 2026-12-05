---
name: write-an-adr
description: 'Use when a change settles a design decision or alters one already recorded: write, amend or supersede an ADR under docs/adr/, or judge that a SPEC.md edit is enough.'
---

# Write an ADR

`PLAN.md` says where the method is going and `SPEC.md` what it requires. Neither says **why**, nor what was rejected. ADRs keep that, so a settled question is not reopened in good faith a year later. The format is fixed in `docs/adr/README.md` and `docs/adr/0000-template.md`; this skill is how to apply it.

## New ADR, amendment, or SPEC edit

- **New ADR**: a new decision with real alternatives — a key, a file, a command, a storage place, a behavior someone could reasonably have chosen otherwise.
- **Amendment** of the ADR in force: the decision stands but grows or narrows (a new value, a new screen, a port moved). Most evolutions in this repository are amendments.
- **New ADR that supersedes**: the decision is reversed. Never edit the old reasoning away.
- **Superseded in part**: a new ADR replaces only one aspect of an older one, which stays in force for the rest.
- **SPEC edit alone**: the wording of a requirement gets clearer and no choice is made. If you hesitate, a choice was made: record it.

The SPEC carries the resulting requirement in every case; the ADR carries the reasoning.

## A new ADR

1. **Number**: the next one after the highest in `docs/adr/` **and** `docs/adr/archives/`, four digits. Numbers are never reused. Check `origin/develop` before merging: if another branch took the number, renumber yours (file, title, links, index row).
2. **File**: `docs/adr/NNNN-imperative-title.md`, the slug of the title (`0027-record-when-an-item-closes.md`).
3. **Start from `0000-template.md`**:

   ```markdown
   # ADR-NNNN — Imperative title in one line

   - **Status:** Proposed
   - **Date:** YYYY-MM-DD
   - **Concerns:** SPEC §1.3, §1.5; task `slashome/ariane#T150`; amends [ADR-0023](0023-….md)
   ```

   *Concerns* names the SPEC or PLAN sections, the items or questions behind it (`slashome/ariane#Q9`), and the ADRs it amends or supersedes in part. Add `- **Depends on:**` when it builds on another ADR.
4. **Sections**, in this order: *Context*, *Decision*, *Consequences*, *Alternatives considered* (one `### Option — one line` each), *Revisit if*.
5. **Status**: `Proposed` until the owner settles it, then `Accepted`. Do not mark your own proposal accepted.
6. **Index**: add a row to *Decisions in force* in `docs/adr/README.md`.

The three rules that make the record worth keeping:

- *Consequences* carries the **negative** effects as much as the positive. An ADR that costs nothing settled nothing.
- Each alternative carries the **failure case** that rules it out — the collision, the precedent, the command whose output contradicts it — never "it was less good".
- **Facts carry their proof**: a claim about a tool's behavior carries the command that shows it, so the reader re-runs it rather than believes it.

*Revisit if* names the conditions that would make the decision wrong. If you cannot name one, it was not a real arbitration.

## An amendment

Append a dated block quote at the end of the section it changes, usually *Decision* or *Consequences*:

```markdown
> **Amended 2026-12-04: one line saying what changed** ([ADR-0035](0035-switch-features-on-per-node.md), `slashome/ariane#Q6`). What changes, stated so it can be implemented.
```

If an earlier line becomes misleading, leave it and add a pointer to it: `(Amended below: …)`. When a new ADR amends this one, the amendment links to it, and the new ADR's *Concerns* says `amends [ADR-…]`.

## Superseding

- Write the new ADR; its *Concerns* names the one it replaces.
- In the old one, set `- **Status:** Superseded by [ADR-NNNN](../NNNN-….md)` (or `Deprecated` when nothing replaces it), move it to `docs/adr/archives/`, and fix its relative links (`../`).
- Move its row from *Decisions in force* to *Archived* in `docs/adr/README.md`.
- For a partial replacement, do not archive: add an amendment `> **Amended YYYY-MM-DD: superseded in part by [ADR-NNNN](…)**` saying which part, and write `(superseded in part)` next to it in the new ADR's *Concerns*.

## In the same change

Write in English. Update `SPEC.md` with the requirement, and the agent definition and shipped skill with the rule (see the `keep-the-agent-in-sync` skill). Name the ADR in the commit message ("Record … in ADR-0037").
