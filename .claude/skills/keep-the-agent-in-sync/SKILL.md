---
name: keep-the-agent-in-sync
description: 'Use when changing SPEC.md, PLAN.md, an ADR or the ariane CLI: update agents/ariane/AGENT.md and the shipped skill under adapters/claude/skills/ariane/ in the same change.'
---

# Keep the agent in sync with the method

Ariane ships an agent that people run against their own projects. That agent learns the method only from two places, and both must describe the method as it is after your change, in the same commit:

| File | Read by | Role |
| --- | --- | --- |
| `agents/ariane/AGENT.md` | everyone, any runtime | Authoritative definition: persona, mandate, rules. Platform-neutral. |
| `adapters/claude/skills/ariane/SKILL.md` | the agent at the start of every task | Short adapter: what the agent must know up front. |
| `adapters/claude/skills/ariane/references/item-headers.md` | the agent, on demand | Per-key reference of the item header. |
| `adapters/claude/skills/ariane/references/operations.md` | the agent, on demand | Step-by-step procedures and typical operations. |
| `adapters/claude/skills/ariane/references/commands.md` | the agent, on demand | The full command table, every flag. |

`AGENT.md` states it in its header: when the method changes, it changes in the same commit. Where `AGENT.md` and the adapter disagree, `AGENT.md` wins and the adapter is the bug.

## When this applies

Any change to what the agent must do or know:

- a new or changed rule in `SPEC.md` or `PLAN.md`;
- a new ADR, an amendment, or a superseded ADR;
- a CLI change the agent can observe: a command or flag added, renamed or removed, a new item key or status, a new `doctor` finding, a new `node.toml` table or feature switch.

A refactor with no visible effect, a test, or an interface change the agent never drives does not need it.

## Find what to change

1. Name the concept the change touches, with every spelling it has: the key (`waiting_for`), the command (`ariane rank`), the feature (`stories.personas`), the old name when you rename something.
2. Search every surface for each spelling:

   ```sh
   git grep -n -i -e '<concept>' -e '<old name>' -- agents adapters SPEC.md README.md docs/guide
   ```

3. Every hit is a candidate. Read the sentence around it and decide whether it is now false, incomplete or still right.
4. A concept with no hit in the adapter but present in `AGENT.md` is a gap: decide whether the agent needs it up front (SKILL.md), on demand (a reference), or not at all.
5. Recent commits show the usual spread: a method change touches `SPEC.md`, the ADR and `docs/adr/README.md`, `AGENT.md`, the adapter, and often `README.md` and the screens in `docs/guide/`.

## Write it in the right place

**`AGENT.md`** gets the full rule, in the third person ("she"), with its source: the SPEC section and the ADR, as relative links (`[ADR-0027](../../docs/adr/0027-record-when-an-item-closes.md)`). Contributors follow those links to find why a rule exists.

**The shipped skill** gets the same rule, in the second person ("you"), with three constraints that exist because it is installed away from this repository and read by an agent that uses Ariane rather than changes it:

- **No ADR references.** Not a number, not a link. They serve contributors, not the agent at work, and they were removed on purpose. State the rule itself.
- **Absolute links** for anything outside the skill directory: `https://github.com/slashome/ariane/blob/develop/SPEC.md`, never `../../SPEC.md`. Links from `SKILL.md` to its own `references/` stay relative.
- **Keep `SKILL.md` small.** It is loaded whole on every use; it was cut from about 24,000 to about 8,800 characters by moving detail into `references/`. Put a new rule in `SKILL.md` only if the agent must apply it without being asked; put the detail — keys, flags, procedures, examples — in the matching reference, and leave a one-line pointer in `SKILL.md` saying when to read it ("Read `references/commands.md` before running …").

Keep the `description` in the front-matter a single-quoted string, and touch it only when what the skill is for changes.

## Check before committing

- `git grep -n 'ADR' -- adapters/claude/skills/ariane` finds nothing.
- `git grep -n '](\.\./' -- adapters/claude/skills/ariane` finds nothing.
- `wc -c adapters/claude/skills/ariane/SKILL.md` has not grown much; if it did, move detail into a reference.
- Read the changed rule once in `AGENT.md` and once in the adapter: they say the same thing.
