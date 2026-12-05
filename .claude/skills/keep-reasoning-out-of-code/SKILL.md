---
name: keep-reasoning-out-of-code
description: 'Use when you want to explain code with a comment, or the no-comments check fails: choose between a better name, rustdoc, an ADR, or deleting it.'
---

# Keep reasoning out of code

This repository has no comments in code. `tools/check-no-comments.sh` (run by `make check` and the CI job `check`) and the web linter fail on a comment outside a short list of exceptions. The check tells you a comment is there; it cannot tell you where the explanation should go instead. That is the judgment below.

## Why

A comment is a second description of the code that nothing keeps true. It drifts, and the reader cannot tell which of the two is right. An explanation lives either in the code itself, or in a document whose job is to stay true.

## Where an explanation goes

Ask what the comment is trying to say.

- **What the code does.** The code is unclear. Rename the variable or function, extract a well-named function, or split the block. Then delete the comment.
- **The contract of a Rust item**: what a module is for, what a function promises, an invariant a caller must respect. Write it as rustdoc, in English (see *Rust documentation* below). Rustdoc documents an item; it never narrates a function body.
- **Why a choice was made, and what was rejected.** If it is costly to undo or someone could reasonably undo it, it is a decision: record it in an ADR (see the `write-an-adr` skill) and let the code stand without it. If an ADR already covers it, delete the comment.
- **A workaround for a bug in a dependency or a tool.** Keep a short comment with the link to the upstream issue, so it can be removed when the issue is fixed.
- **Something a tool requires**: a lint suppression (`eslint-disable`, `@ts-expect-error`, `noqa:`) with the reason the tool needs, a license or SPDX header, a shebang, a `##` help line in the `Makefile`.
- **A TODO, or reasoning still in progress.** It belongs in the task or the pull request that tracks it, not in the code.

The precedent is task `slashome/ariane#T159`: three rationale comments of the Rust code became rustdoc on the items they explained, and a fourth was dropped because an ADR already recorded it.

## Rust documentation

The rule, in Rust:

- a `//!` header on every file;
- a `///` doc on every function, type and module;
- in English;
- no `//` comment inside a function body.

The repository does not meet it yet: every file under `src/` has its `//!` header, but about 621 of 1,740 functions have no `///`. That backfill is tracked separately. It is not a reason to skip the rule: any function, type or module you add or touch gets its `///` in the same change.

## Data is not code

Documentation inside a data file, such as a `_comment` key in a JSON file, is content and stays. Markdown documents are not code either.

## When the check fails

Run `./tools/check-no-comments.sh` locally; each finding gives the file, the line and the text. Apply the list above to each one. Do not widen the list of allowed markers in the script to make a finding pass: a new kind of exception is a decision, and a decision is an ADR.
