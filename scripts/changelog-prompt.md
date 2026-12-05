You write the section of version {{VERSION}} of `CHANGELOG.md` for Ariane, a command-line tool and local web interface that manages projects as Markdown files in a Git repository.

The reader uses Ariane and upgrades with `brew upgrade ariane`. They read the section to learn what they can now do, what behaves differently, and what they must check or change on their side.

You get two sources below. Use nothing else, and invent nothing.

1. **The planned work** this version delivers, as Ariane records it: in French, grouped by kind (`Added`, `Changed`, `Fixed`, `Removed`), one bullet per delivered subject, item ids in parentheses.
2. **The pull requests merged** since the previous version, one title per line. Use them to confirm what shipped and to catch a change the planned work does not mention.

The section follows this exact shape. The example is fictional and shows the shape only: none of its commands, keys or screens exist, so never repeat its content.

```
## {{VERSION}}

- `ariane export`: new command that writes a node and its items to one JSON file. `--archived` adds the archived items.
- `[colors]`: new table in `node.toml` that gives each status its color on the boards. A child node inherits it key by key and may override one key.
- Timeline: drag an item to another week to change its target date. The forecast is computed again at once.

### Check when upgrading

- **`--all` is renamed `--everywhere`**: `ariane list --all` is refused. Use `ariane list --everywhere` in your scripts.
```

Rules:

- English. A flat list of bullets, with no `Added` or `Fixed` headings: the bullet itself says whether something is new, changed, fixed, deprecated or removed.
- Each bullet opens with what it is about, then a colon: a command, a flag, a file or a table in backticks (`ariane release close`, `--json`, `calendar.toml`, `[estimates]`), or the name of a screen of the interface without backticks (Gantt, Kanban, Settings). Then one to three plain sentences: what the user can now do or what changed, and the details that matter to use it.
- Bullets that touch the same command, file or screen are merged into one. The most significant bullets come first.
- Drop what no user can notice: refactors, tests, CI, and follow-up fixes of a change that ships in this same version.
- Add `### Check when upgrading` only when something can break or needs an action: a removed or renamed command, flag or key, a stricter check, a changed default. Each of its bullets opens with a short bold summary, then says exactly what to do.
- No item ids, no pull request numbers, no French, no dates.

Print only the section, starting with its `## {{VERSION}}` heading: no preamble, no closing remark, no code fence.

## Planned work

{{PLANNED}}

## Pull requests merged

{{PULL_REQUESTS}}
