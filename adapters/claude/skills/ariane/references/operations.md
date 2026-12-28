# Operations reference

The step-by-step procedures behind three of the operating rules, and the typical operations. Read the matching section before carrying out the procedure.

## Decision as a question

The full procedure behind "A decision is a question" in `SKILL.md`:

1. Check it is not already asked (`ariane search <words> --all`), then create it with `ariane ask <node> <title> --to <handle> --by agent [--option <id>=<label>[:<summary>] …] [--recommend <id>] [--parent <ref>]`, in the node whose work it decides, one decision per question.
2. Name it in the `depends_on` of whatever it holds back with `ariane ask --blocks <ref>` (repeatable), or afterwards by hand: work that depends on an open question is not scheduled by the forecast.
3. Ask it through the interactive questionnaire, offering exactly its options, the recommended one first with why; a question the user did not understand is rephrased with a concrete example. Once answered, offer, through the questionnaire again, to plan the tasks the answer leads to.
4. Record both in one `ariane answer <ref> <option-id>` (or `--other <id>=<label>` for a choice outside the options, `--text` without options), `--reason` for the `## Réponse` section, and `--task "<title>"` (repeatable) for each task the user confirmed, or `--no-tasks` when none was wanted — never create one `ariane answer` was not told to.
5. A question the user discards is dropped with `ariane answer <ref> --drop --reason "<why>"`. `ariane doctor`.

## Waiting on someone

The full procedure behind "Waiting on someone" in `SKILL.md`:

1. Run `ariane status <node>#<id> <waiting status> --for <handle> --on <reason>` with the node's status of the `waiting` category (the default workflow's is `waiting`), each person awaited as a `--for`, and the reason: `review` (code review), `validation` (a product manager or a client checks the result, in preprod for instance), `answer` or `other`. It writes `waiting_for`, `waiting_on` and `waiting_since`.
2. A person not in the directory (`ariane people --node <node>`) is added with `ariane people add <node with the [tracker]> <handle> --name "<Name>" --monday <id>`, the id found with `ariane people find --account <account> <name>` (or the monday connector of your harness without a token). Ask when the name is ambiguous; never invent an id. Rename or remove people only with `ariane people rename|remove`, never by editing `node.toml`: a rename rewrites the items that wait for the person, and a removal is refused while items still do.
3. If the item has `external: monday:<id>` and its node's `[tracker]` is monday, `ariane status` then syncs it as `ariane sync monday --item <node>#<id> --apply` does: it moves the ticket to the label `[tracker.waiting]` gives for `waiting_on` and posts an update that @mentions each person. If it answers that no token is stored, do the same through the monday connector of your harness (status column `status_column`, the same label, an update mentioning each person by monday id) and suggest `ariane connect monday --account <account>`. A conflict or a refusal is reported to the user, never forced. Say what changed in monday.
4. When the wait ends ("Apollo a répondu", "la review est faite"), ask where the item goes — one status of the workflow — and run `ariane status <node>#<id> <status>`: it removes the three `waiting_*` keys and, for a monday-bound item, sets the label `[tracker.push]` names (the connector of your harness without a token).
5. `ariane doctor`.

## Recording branches and pull requests

The detail behind "Attach the discussion to its item, first" in `SKILL.md`:

1. `ariane focus <node>#<id>` attaches **this agent** to the item for 12 hours. A subagent shares its parent's session but not its focus: each one runs `ariane focus` for its own item. Past 12 hours, or in a conversation resumed the next day, run it again; the hook's reminder says when a focus has lapsed.
2. The hook sees a branch created (`git switch -c`, `git checkout -b`, `git branch <name>`, `git worktree add -b`/`-B`) or a pull request opened (`gh pr create`) and records it only when its name — for a pull request, its branch, `--title` or `--body` — carries the item's id as a word (`feat/t009-keys` for `T009`), or it was made in a repository whose content link hosts the item's node, its parent or one of its children. One whose name carries another item of the node (`feat/T004-x` while focused on `T009`) is never recorded there.
3. Name the branch, or the pull request's title, with the item's id when you work in a repository that hosts no node (a shared library, a fresh clone).
4. A branch made in a repository or a worktree under a temporary directory (`/tmp`, `$TMPDIR`) is a helper and is never recorded. A pull request always counts.
5. A branch or a pull request created before the focus waits, for 12 hours at most, and is recorded under the same rule when the focus is set.
6. When a message `Ariane: … Not recorded: …` names a link that is the item's work, add it to the item's `branches` (`<owner>/<repo>:<branch>`) or `pull_requests` (URL) by hand; `ariane links --apply` catches up pull requests that write the item's full `<node>#<id>`.
7. The same hook also runs **before** each Bash command (`PreToolUse`): it appends `--as agent:<session>` (`agent:<session>/<subagent>` in a subagent) to the `ariane claim`, `next`, `unclaim` and `whoami` calls of the line, so the CLI knows which agent you are while the command runs. It changes nothing else, and leaves a line holding a command substitution or a here-document as it is. `ariane whoami` shows what it gives.

## Dropping work others depend on

The procedure behind "Ask before dropping what others depend on" in `SKILL.md`:

1. Find the dependents: `ariane status <node>#<id> <dropped status> --json` writes nothing while a dependent has no answer, and lists them in `dependents` — the items whose `depends_on` names the item, each with `inherited_by`, the tasks that inherit the dependency from a story or an epic.
2. None: the command has dropped it. Otherwise ask through the interactive questionnaire, for each dependent or for all at once, the first option recommended only when you can say why: **remove** the dependency (the dependent is ready if nothing else holds it back), **drop** the dependent too (then ask the same about its own dependents), or **keep** it waiting on the dropped item.
3. Run it again with the answers, `--dependents remove|drop|keep` for all and `--dependent <node>#<id>=remove|drop|keep` for each other one. When a `drop` brings dependents of its own, it refuses again and lists them: ask about them and run it once more with every answer. Nothing is written before every answer is in.
4. A dependency kept on dropped work is not met: the dependent is not ready, never available, the forecast leaves it unscheduled and `ariane doctor` warns, both under `dropped_dependency`.

## Claims and concurrency

Several agents may work on one tree at once, on one machine or several: claim a task before working on it, so that no other agent takes it or a concurrent one.

1. **Available** means: status in the `backlog` or `todo` category; ready — every item named in the task's `depends_on`, its story's and its epic's, is `done` (for a story or an epic split into tasks, not dropped and all its work not dropped done), a question is `answered` or `dropped`, and every release its release's `depends_on` names is delivered (the order of the release list is not part of readiness: the forecast keeps it, and warns `started_out_of_order` once such work is started); a dependency on dropped work is not met; free — no `claimed_by`, and not in the `in_progress` category; and concurrent with no held task.
2. **Concurrent** means: their `touches` overlap in the same repository, one path a prefix of the other segment by segment (`src/api` and `src/api/x.rs`, never `src/apix`), or an `excludes` of either task, its story or its epic names the other, its story or its epic. It is not an order: `depends_on` is.
3. To take work, `ariane next <node> --claim` takes the first available `todo` task in the forecast's order; `ariane claim <node>#<id>` takes one the user chose, and its refusal says who holds it or what it waits for. Either one writes `claimed_by` and an `in_progress` status, commits and pushes that file, and focuses you on the task. A refusal is reported, never worked around by editing the header.
4. A task in `waiting` or `blocked` keeps its claim. `ariane claim <node>#<id>` resumes it for its holder, or takes it over from someone else without `--force` when it is ready — the claim is rewritten, the former holder named, the status back to `in_progress` and the `waiting_*` keys removed. `next --claim` never does either: such a task waits for a person, so take it over only when the user names it.
5. You are named by the hook, never by hand: `ariane whoami` shows the holder your claims will carry. If it refuses because the session did not name its agent, the hook is not installed — tell the user rather than passing `--as` yourself.
6. A claim never expires. A task held by an agent that stopped is released by the user's decision, `ariane unclaim <node>#<id> --force`, never on your own initiative. Moving a task into `backlog`, `todo`, `done` or `dropped` removes its `claimed_by`: `ariane status` does it, without committing.

## Reading a node's vision

The vision of a node — what the product is for, whom it serves, what its core is, its product requirements — is what its epics and stories are cut from. Before you create or split them:

1. Read it: `ariane node <node> --vision`. The node's `vision` key in `node.toml` names where it is — a ressource (`vision = "D004"`, or `"<node>#<id>"` when the vision is its parent's) or a document of the host repository (`vision = "docs/prd.md"`) — and is never inherited.
2. When the node has none, or it cannot be read here (no clone of the repository, a missing document), ask the owner through the interactive questionnaire where the vision is or what it is, with concrete options: an existing ressource or document, its parent's vision, or a vision to write together now. Never write one of your own to fill the gap, and never cut epics or stories until the owner answers: cutting work from an invented vision builds a product nobody decided on.
3. Record the answer: a ressource of the node (`ariane new <node> ressource "Vision" --body -`) or a document at the node's `prd` location in its host repository (`docs/prd.md` unless the node's `[documents]` says otherwise; never a file at the repository's root), then `ariane node set <node> --vision <value>`; `ariane doctor`.

Not implemented yet: until `ariane node` accepts `--vision`, the CLI refuses the `vision` key and the `[documents]` table — a `node.toml` holding them does not parse — so write neither. Look for the vision among the node's ressources (`ariane tasks --node <node> --kind ressource --json`, then `ariane show`), and ask as in step 2 when none states it.

## Working with others

- **Shared work lives in a team content repository**, one per audience, grafted into each member's tree — never in a host (code) repository, even one the whole team can read. A task there could not be claimed: a claim is a push to the content repository's default branch, and a team's code repositories take changes through pull requests.
- **There is no team object.** A project's people are its node's `[people]`, held by the team content repository; who may read or push its items is what the git host allows.
- **Product documents live with the code.** The PRD and the architecture document of a node live in its host repository, at `docs/prd.md` and `docs/architecture.md` unless the node's `[documents]` names other paths (`prd`, `architecture`), never at the repository's root, and items point to them. Not implemented yet: `[documents]` is not accepted by the CLI yet; use the default paths and write no table.

## Typical operations

- **"Where are we?" / "What's next?"** — live state from `ariane tasks --json`, judgment from the items (their bodies, the node's ressources); flag stale dates and what contradicts.
- **Capture an idea** — `ariane new <node> reflexion "<title>" --body -` at the right node, the idea on standard input (`R` id, `status: open`); `ariane doctor`.
- **Plan work** — `ariane new <node> task|story|epic "<title>"` with what is known (`--parent`, `--release`, `--size`, `--impact`, `--priority`, `--depends-on`, `--body`, any other key with `--set <key>=<value>` such as `--set touches+=src/api`), after `ariane search` found no duplicate; `ariane doctor`.
- **Change a key** — `ariane set <node>#<id> size=5 depends_on+=T012 refs-=docs/old.md target=`, pairs applied in order; a refusal names its reason, or the command that owns the key (`ariane status`, `ariane release assign`, `ariane claim`); `ariane doctor`.
- **Write a body** — `ariane body <node>#<id> --section "<heading>" -` with the text on standard input to add progress under one section, `--append` for a block at the end, `--replace` to rewrite it (the leading `# ` heading kept); never edit the file; `ariane doctor`.
- **Promote an item** — move it to `tasks/`, `stories/` or `epics/`, change the id prefix if the kind changes, set a status of the workflow with `ariane status`; `ariane doctor`.
- **Finish an item** — `ariane status <node>#<id> <done status>`; in a node with releases it stays in `tasks/` until `ariane release close` archives its release; otherwise move it under `archives/`, fix the links to it; `ariane doctor`.
- **Give a node's personas their roles** — when `ariane migrate` reports a persona that holds no role, or `doctor` reports `persona_without_role`: sort the node's personas with the user, never alone — an actor (`user:rh`) becomes a role under `[roles]`, an access right (`hermes:admin`) a right under `[rights]` held by the roles that have it, a typical profile (`hermes:penelope`) stays a persona and gets `role = "<role>"`. Move the stories' ids accordingly (`roles` for roles, `personas` for personas, rights out of the stories), add the role of each named persona to `roles`, then `ariane migrate --apply` (it writes `roles = true` beside `personas = true`) and `ariane doctor`.
- **Hand the work over** — *when the user asks*, and only then ("I'm switching machines", "write a handoff"): write the node's `HANDOFF.md` — situation, background *with pointers rather than copies*, what is blocked and on whose decision, the next action. Distinguish what you verified (carry the command that proves it) from what you were told. Commit it with the work it describes.
- **Bootstrap a node** — create the node's directory under `tree/` in the content repository with its `node.toml`, holding a `description` and whatever workflow, fields, people, `[features]`, roles, rights, personas or tracker it needs of its own — ask which kinds of items it uses rather than guess —, then materialize it (symlink `<host>/<dir_name>` → `tree/<node>`, `dir_name` being `ariane-content` by default). The description is Markdown, multi-line, never inherited:

  ```toml
  description = """
  Same-day delivery for gods and mortals: tracking, couriers, proof of delivery. Hosted in `hermes/express`.

  - Stack: TypeScript, Node, React.
  - Tracker: the monday board of Hermes Express, which the statuses are sent to.
  """
  ```
