# ADR-0048 — Change header keys through one generic setter

- **Status:** Accepted
- **Date:** 2026-12-28
- **Concerns:** SPEC §1.3 *Changing a key*, *Creating an item*; task `slashome/ariane#T213`
- **Depends on:** [ADR-0004](0004-write-or-judge.md), [ADR-0042](0042-claim-tasks-in-their-header-and-lock-them-by-a-push.md), [ADR-0045](0045-date-every-status-change-in-the-header.md)

## Context

An agent creates an item with `ariane new` and changes its status with `ariane status`, its release with `ariane release assign`, its holder with the claim commands, its rank with `ariane rank`. Every other key — `size`, `depends_on`, `refs`, `touches`, `excludes`, `roles`, `external`, `target`, a custom key — has no command: the agent edits the YAML by hand. A hand edit is checked only when someone runs `ariane doctor` afterwards, it may reorder or reformat the header, and nothing stops it from writing `status` or `claimed_by` around the commands that own them, which skips `closed`, the holder rule and the `history` line ([ADR-0045](0045-date-every-status-change-in-the-header.md)).

`ariane new` has the same gap at creation: each key it takes needs its own option, and the rare ones (`touches`, `excludes`, `target`, `external`) have none.

## Decision

> **`ariane set <ref> <key>=<value>…` changes any key that no dedicated command owns, read by the type the schema gives it, and writes only a header that brings no new `doctor` error. `ariane new` takes the same pairs with `--set`.**

1. **Pairs.** `<key>=<value>` replaces the value, `<key>=` removes the key, `<key>+=<entry>` and `<key>-=<entry>` add an entry to a list once and take one out; a list left empty loses its key. Adding an entry already there changes nothing; removing one that is not there changes nothing and warns (`` `docs/old.md` is not in `refs`, nothing removed ``, on stderr and in `warnings`) while the other pairs apply. Pairs apply in order, so `refs= refs+=a refs+=b` rewrites a list. A list value is never split on commas: `refs=a,b` is one entry.
2. **Types.** A core key takes its type from `CORE_KEYS` (a size out of `1, 2, 3, 5, 8, 13` for `size`, a list for the list keys, a string otherwise); a custom key declared under `[fields]` takes its declared type (`integer`, `number`, `boolean`, lists); an undeclared custom key is a string, or a list when it is one already or the pair adds or removes. A reference to an existing item is written as `ariane new` writes it: the bare id within the node, `<node>#<id>` across nodes. `-=` matches an entry by its text or by the item it names.
3. **Owned keys are refused, naming their command.** `status` (`ariane status`), `release` (`ariane release assign`), `rank` (`ariane rank`), `claimed_by` (`ariane claim`, `ariane unclaim`), `waiting_for`, `waiting_on`, `waiting_since` (`ariane status` into a waiting status), `closed` and `history` (written by the status and claim commands), `answer` and `answered` (`ariane answer`), `options` (`ariane ask`, `ariane answer --other`), `ariane` (`ariane migrate`), and `id`, `node`, `created`, which never change. Under `ariane new`, `status` and `release` point to `--status` and `--release`, and `title` to the third argument.
4. **Checked as `doctor` checks it.** The new header is built in memory and the item's findings are computed before and after. A finding that is new and is an error, or says that a kind or a key is not read where its feature is off (`feature_off`, `roles_off`, `personas_off`), refuses the change: nothing is written, the reasons go to stderr and, with `--json`, to `{"refused": …}`. An error the item already had does not block a change elsewhere in it. New warnings are printed and the change is written.
5. **Writes, never commits.** Keys keep their place; a new key goes to its canonical place (`set_key` in `src/item.rs`); the body is kept. A header left as it was writes nothing and says so.
6. **A new title renames the file.** `title=` moves the file to `<id>-<slug of the new title>.md` in the same gesture, every Markdown link to it rewritten by the code `ariane fix` uses for its renames, so the name never drifts from the title. A name already taken refuses the change.

## Consequences

- An agent never needs to edit an item's YAML: every key is either set by `ariane set` or owned by a command that names itself in the refusal.
- The rare keys of a new item need no option each; `ariane new` stays small.
- Writing the whole header through the YAML serializer normalises its formatting (quotes, indentation), as `ariane release assign` already does; comments inside a header are lost.
- Blocking only new errors lets an agent fix an item one key at a time, but it also lets it change an item that is already broken without fixing it.
- Running the same `set` twice is safe: `+=` an entry already there changes nothing, and `-=` one that is not warns without refusing, so a typo in `-=` is visible but does not stop the rest.
- A title change touches other files — the links to the item — and so is the only pair whose effects reach beyond the item's header.

## Alternatives considered

### One option per key on a `ariane edit` command

Each new core or custom key would need a new option, and custom keys, declared per node, could not have one at all.

### Splitting list values on commas

`refs` holds free text and `touches` paths; a comma in either would be split silently. Repeated pairs say the same without that failure.

### Refusing every error on the item, as `ariane new` does

`ariane new` checks an item that did not exist, so every error is its own. On an existing item, an error elsewhere in the header — an old `priority` out of vocabulary — would block every change, including the one that fixes it.

### Leaving the file name to `ariane fix` after a title change

`doctor` checks only that a file name starts with its id, so a renamed title would leave a stale slug that nothing reports, and the file would no longer say what it holds.

### Refusing `-=` on an absent entry

A second run of the same command would fail where the first succeeded, which breaks scripts that apply a change until it holds.

### Letting `set` write owned keys and apply their rules

It would duplicate the closing date, holder, waiting and history rules of `ariane status` and the push of the claim commands in a second place, the drift ADR-0045 closes.

## Revisit if

- Agents need to change several items at once, or a key in many items, and call `set` in loops.
- A header's comments or formatting turn out to matter to its readers.
- A new dedicated command takes a key over: it joins the owned list.
