# Item header reference

Read this before creating or editing any item's YAML front-matter. For the base shape and the worked example, see the "Item headers" section of `SKILL.md`.

- `id`: `T` task, `E` epic, `S` story, `Q` question, `R` reflexion, `D` ressource, numbered after the highest id of that prefix in the node and padded like the node's ids (`T045` after `T044`, `Q14` after `Q13`, three digits in a node without ids); unique within the node; referenced across nodes as `acme/web#T009`.
- `parent`: a task names its story, a story its epic; an epic has none, and only a story or a question may point to an epic. A question may name a story or an epic; nothing names a question as its parent.
- File name: the id, a `-` and a slug of the title — `T009-login-form.md`. Never rename by hand: after a new id (promotion), `ariane fix --apply` renames the file and rewrites the links to it.
- `status`: an id of the node's workflow (its `node.toml`, inherited from ancestors, else the default `backlog`, `todo`, `in_progress`, `blocked`, `done`, `dropped`). Reflexions use `open`, `trial` or `settled`; questions `open`, `answered` or `dropped`; ressources have no status.
- `size` `1`, `2`, `3`, `5`, `8` or `13` (Fibonacci points, an unquoted integer: `size: 5`), `impact` and `priority` `low`/`medium`/`high`, `created` `YYYY-MM-DD` — only when actually known, never from git.
- `size` stands for hours of focused work, priced by the `[estimates]` table of the nearest `node.toml` (default `1` 2 h, `2` 4 h, `3` 12 h, `5` 24 h, `8` 48 h, `13` 80 h; an unsized item counts as `3`). A size of the former scale (`XS`…`XL`) is migrated by `ariane migrate`, never rewritten by hand. On a story or an epic it is a provisional estimate, ignored once it is split (a story with tasks, an epic with stories; all of them dropped weighs 0 h): `ariane tasks --json` gives each item its computed `estimate` (sum of tasks, default size assumed for an unsized task). Never write hours into an item.
- `impact` is allowed on every kind of work, but the size × impact matrix and the dashboard's quick wins read it only on **epics, stories without epic and tasks without story**, placed by the hours of their computed `estimate` in weeks of the node's calendar (SPEC §4). Set an epic's impact by asking the user about the epic itself; never derive it from its children's.
- `closed` (`YYYY-MM-DD`, tasks, stories and epics): when the item entered a status of the `done` category. Whenever you change a status by hand, write `closed:` with today's date if the new status is in `done` and the former one was not, remove it if the new status is in another category, keep it between two `done` statuses. Never back-fill it from git or memory: an older finished item without it gets `closed_approx` in `ariane tasks --dates --json`, an approximation never written. The interface writes it on its own.
- `rank`: the item's place in the manual order of its node and kind, an integer. Never written at creation nor on your own initiative: when the user says what comes before what, run `ariane rank`. Ranked items come first, then the unranked ones by `priority`.
- `external`: the item's own ticket, `monday:<pulse id>` — never a board id, never another item's ticket.
- `branches` (`<owner>/<repo>:<branch>`) and `pull_requests` (URLs): where the item's work lives. Recorded by the hook after `ariane focus` when the link's name carries the item's id or its repository hosts the item's node; by hand only for what the hook says it left out or never saw.
- `waiting_for` (handles of the node's `[people]`), `waiting_on` (`review`, `validation`, `answer`, `other`) and `waiting_since` (`YYYY-MM-DD`): only while the status is in the `waiting` category, which requires `waiting_for`.
- `roles` (stories only, where `stories.roles` is on): the ids of the roles the story is written for, e.g. `[member]` or `["user:rh"]`, each declared in an applicable `node.toml` as `[roles."<id>"]` with a `name`, an optional Markdown `description` (who acts in this role) and `rights`, a list of ids each declared as `[rights."<id>"]` (`name`, optional `description`): what the role may do. Rights are named only by roles, never by a story. Ids read `[<group>:]<name>`, the group optional (`member`, `hermes:admin`). Roles and rights accumulate down the tree, the nearest declaration wins, and are read only where the node's `stories.roles` feature is on (off by default; `[features.stories] roles = true`). A role needs no persona.
- `personas` (stories only, where `stories.personas` is on, which needs `stories.roles` on too): the ids of the personas the story is written for, e.g. `[penelope]`, each declared in an applicable `node.toml` as `[personas."<id>"]` with `name = "Penelope"`, a required `role` (a declared role id) and an optional Markdown `description` (who the persona is, what they want; between `"""` when multi-line). The role of each persona a story names must be in its `roles`. Tell the notions apart: an actor is a role, an access right is a right, a typical profile with a name is a persona. A new role, right or persona goes into the `node.toml` of the highest node whose stories share it, its label (a description if they have one, and for a persona the role it holds — never guessed) asked of the user — and, if the feature is off there, whether to turn it on (`ariane node set <node> --feature stories.roles=on --feature stories.personas=on`) in the same question. `doctor` errors on an undeclared role, right or persona (`unknown_role`, `unknown_right`, `unknown_persona`), on a persona without `role` (`persona_without_role`) and on a story naming a persona whose role is missing from its `roles` (`persona_role_not_named`); it warns when a non-story carries `roles` or `personas`, when a story carries them where their feature is off (`roles_off`, `personas_off`), and when `[roles]`, `[rights]` or `[personas]` are declared where they are not read (`unread_roles`, `unread_personas`).
- `release`: the release the item is delivered in, a `name` of the `[[release]]` list of the nearest `node.toml` that declares one (quote numbers: `release: "1.0"`). Decided on a task; on a story or an epic it is a forecast its tasks without one inherit, the nearest winning (task, story, epic). `ariane tasks --json` gives each item its `effective_release` and where it comes from; `doctor` errors on a name absent from the applicable list. Free when no node above declares releases. There is no `milestone`: an intermediate target is a release of its own, declared in order.
- **Question keys** (questions only): `asked_to` (required, handles of `[people]`; the user's handle is declared once at the root of the tree), `asked_by` (a handle, or `agent` when you raised it), `options` (a list of `{id, label, summary}`, `id` lowercase with `-`), `recommended` (an option id), and once answered `answer` (the chosen option id; free text only for a question without options) and `answered` (`YYYY-MM-DD`), plus `outcome` (the items the answer produced). A question also takes `title`, `status`, `created`, `parent`, `priority`, `impact`, `rank`, `depends_on`, `refs`, `external` — never `size`, `release`, `target`, `closed` nor `waiting_*`: it is not work, weighs no hours and is never scheduled. The reasoning of the answer goes into a `## Réponse` section of the body.

  ```yaml
  ---
  ariane: 3
  node: acme/web
  id: Q001
  title: Quel carrousel garder sur l'accueil ?
  status: open
  parent: S004
  asked_to:
  - slashome
  asked_by: agent
  options:
  - id: none
    label: Aucun
    summary: Une image fixe, plus légère.
  - id: swiper
    label: Swiper
  recommended: none
  created: 2026-11-26
  ---
  ```
- Unknown keys are preserved where they are.

## Pointers to host repositories

A body may point to a document of the node's host repository instead of copying it (see the [specification](https://github.com/slashome/ariane/blob/develop/SPEC.md#5-pointers-to-host-repositories)).

- **Write** a Markdown link whose target is the path from the root of the host repository, `[Delivery routes](docs/delivery/routes.md)`, or the shortcut `[docs/delivery/]`, label and path at once. Any item kind may hold pointers.
- **What counts**: a target with at least one `/`, no URL scheme, not starting with `#`, `/`, `~`, `./` or `../`, without empty, `.` or `..` segments, whose first segment is not an item directory (`tasks`, `ressources`…), and that leads to no existing path of the content tree. Links into the content tree keep their `./` or `../`. A file at the root of a repository (no `/`) cannot be pointed to: point to its directory. Code spans and code blocks are never read.
- **Where it is looked up**: the node's `repositories = ["<owner>/<repo>"]` in its `node.toml`, or its nearest ancestor's, on the branch `[read_branches]` names for the repository (`"<owner>/<repo>" = "develop"`, inherited the same way) or else its default branch. Each machine records its clones under `[clones]` of `config.toml` (`"<owner>/<repo>" = "~/code/express"`); Ariane fills it when it runs inside a clone, the user may edit it. Never write a machine path into the content.
- **Resolution**, on that branch as last fetched (`origin/<branch>`, else `origin/HEAD`; a configured branch the clone lacks falls back on the default one, and `show` says so): `found`, `ambiguous` (several repositories have it), `missing` (none has it, all cloned here), `unknown` (some repository has no clone here), `no_repository`. `ariane show` prints it; `--json` gives `pointers`.
- **`doctor`** warns `broken_pointer` (fix the path, merge the branch that adds the document, fetch the clone, or link it otherwise) and `ambiguous_pointer` (move the item into the node of the repository it means, or point to a path only one has), and errors `invalid_repository` on an entry that is not `<owner>/<repo>` or is repeated. `invalid_read_branch`: a `[read_branches]` entry that is not a repository and a branch name (error), or names a repository the node does not have (warning). `missing_read_branch` (warning): the clone has not fetched the configured branch. A document on a branch other than the one read is missing: read the integration branch through `[read_branches]` when it is the team's convention, or wait for the merge before replacing a body with a pointer.
- The interface's **Files** page shows the repositories read-only, on the branch read, and a pointer opens it on its path.

