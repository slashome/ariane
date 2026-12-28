# ADR-0051 — Give a node a project kind that picks its plan document

- **Status:** Proposed
- **Date:** 2026-12-28
- **Concerns:** SPEC §1.5, §1.6, §5.6; tasks `slashome/ariane#T217`, `#T218`, `#T219`, `#T220`, `#T221`; amends [ADR-0046](0046-name-a-nodes-vision-and-where-its-product-documents-live.md)
- **Depends on:** [ADR-0046](0046-name-a-nodes-vision-and-where-its-product-documents-live.md), [ADR-0041](0041-point-to-host-repository-files-from-item-bodies.md)

## Context

[ADR-0046](0046-name-a-nodes-vision-and-where-its-product-documents-live.md) gives a node a `vision` key and a `[documents]` table whose only keys are `prd` and `architecture`, and its rule 7 has the agent write the owner's vision at the `prd` location. It assumes every node builds a product.

The owner pointed out on 2026-12-28 that a product requirements document (PRD) only fits a product, an application such as the delivery service of the demo, `hermes`. A game is planned in a game design document (GDD), whose sections — mechanics, levels, story, look and feel — have no place in a PRD; a PRD's — success metrics, release criteria — say little about a game. Other projects use other plans. Writing a game's vision into a PRD template would push the agent to fill sections that do not apply, which is the invented-core failure ADR-0046 exists to prevent. The owner's decision: **known kinds, each with a template**. Declaring a project says what kind it is: `product` gives a PRD, `game` a GDD, and `other` a free-form plan.

### The name of the key

The task asked for `kind`, since `type` is already the item header's classification (`[fields.type]`, SPEC §1.3). The code shows that `kind` is taken too, by the kind of an item:

- SPEC §1.1: "The **kind** of an item is given by its directory" (`grep -n 'kind' SPEC.md`).
- `ariane new <NODE> <KIND> <TITLE>` and `ariane tasks --kind <KIND>` (`ariane new --help`, `ariane tasks --help`).
- `ariane schema --json` lists under `node_toml.features` "the `kind` it switches" (SPEC §1.5), every item in `ariane tasks --json` and `GET /api/items` carries `kind`, and the web interface types it (`web/src/features/filter-items/model/filter-items.ts`).
- ADR-0046 itself already gives `vision` a `kind`, `ressource` or `document`, in `ariane node --vision --json`.

A top-level `kind` in `node.toml` would parse, but `GET /api/nodes` would then serve nodes whose `kind` is `game` beside items whose `kind` is `task`, and `ariane node --json` a `kind` beside a `vision.kind` meaning something else. This ADR therefore names the key **`project_kind`**: plain words, read as "what kind of project this is", and free everywhere. The choice stays the owner's (decision A below).

### What established plans contain

The templates below are cut from published structures, not invented. Sources:

- **PRD.** Marty Cagan, [*How to Write a Good PRD*](https://www.svpg.com/assets/Files/goodprd.pdf) (Silicon Valley Product Group, 2005): a PRD has four areas — *Product purpose* (the problems to solve, not the solution; who the product is for; the big picture; scenarios), *Features* (each traced to the objective it serves), *Release criteria* (performance, scalability, reliability, usability, supportability, localizability) and *Schedule*; earlier steps define the *user profiles, goals and tasks*, the *product principles*, and the *assumptions* to question. Atlassian's [product requirements template](https://www.atlassian.com/software/confluence/templates/product-requirements): *Objective*, *Success metrics*, *Assumptions*, requirements as user stories with priorities, *Supporting documentation*, *Open questions*, *Out of scope*. Kevin Yien's PRD template (Square), as [summarised here](https://www.scribd.com/document/647116082/kevinyien-PRD-Template): *Problem alignment*, *Solution alignment*, *Launch readiness*. Wikipedia's [Product requirements document](https://en.wikipedia.org/wiki/Product_requirements_document) list (purpose and scope, stakeholders, use cases, requirements, assumptions, constraints, dependencies, evaluation metrics) is uncited and used only as a cross-check.
- **GDD.** Tim Ryan, *The Anatomy of a Design Document*, [part 1](https://www.gamedeveloper.com/design/the-anatomy-of-a-design-document-part-1-documentation-guidelines-for-the-game-concept-and-proposal) (Gamasutra, 1999): the game concept is *Introduction* (one sentence: title, genre, setting, platform and "the edge"), *Background*, *Description* (the player's experience, in the second person), *Key features*, *Genre*, *Platform(s)*, *Concept art*; [part 2](https://www.gamedeveloper.com/design/the-anatomy-of-a-design-document-part-2-documentation-guidelines-for-the-functional-and-technical-specifications): the functional specification is *Game mechanics*, *User interface*, *Art and video*, *Sound and music*, *Story*, *Level requirements*, written from what the player sees and does, apart from the technical specification. Mark Baldwin, [*Game Design Document Outline*](https://www.kth.se/social/files/545bbfadf276545bbefa9cf6/BaldwinGameDesignDocumentTemplate.doc) (2005): *Game overview* (concept, feature set, genre, target audience, game flow summary, look and feel, project scope), *Gameplay and mechanics*, *Story, setting and character*, *Levels*, *Interface*, *Artificial intelligence*, *Technical*, *Game art*, *Secondary software*, *Management*; it calls the GDD "a living document" and warns that sections "will be totally meaningless to your game". Wikipedia's [Game design document](https://en.wikipedia.org/wiki/Game_design_document), citing Oxland (2004) and Adams and Rollings (2003), adds *Accessibility*, *Monetization* and *Target audience*. Stone Librande's [*One-Page Designs*](https://gdcvault.com/play/1012785/One-Page) (GDC 2010) argues for short designs that are read rather than long ones that are not.

The templates in Decision 4 say, section by section, which of these they come from and which part is this ADR's proposal.

## Decision

> **A node says what kind of project it is in a top-level `project_kind` key of its `node.toml`: `product`, `game` or `other`. The kind picks the plan document the vision is written in — a PRD at `docs/prd.md`, a GDD at `docs/gdd.md`, or a plan the owner names and places — and the template, shipped in the binary, it is written from. A node without the key keeps working as today; the agent asks for the kind when it needs to write a plan.**

1. **The key.** `project_kind` is a top-level string of `node.toml`, one of `product`, `game`, `other`. Any other value is an error. It sits beside `description` and `vision`, on the node the plan describes: a project node, or a repository node that is a project of its own (a library under a product).
2. **Not inherited** (decision B). Like `description` and `vision`, it describes the node whose `node.toml` holds it: a library under a game is not a game. A node whose vision is its parent's (`vision = "hermes#D002"`) needs no kind of its own, since it writes no plan.
3. **Nodes without the key.** Absent means *not declared*, never `product` (decision C). Nothing that works today changes: `vision`, `[documents] prd` and `[documents] architecture` are read as ADR-0046 says, whatever the kind. Only the agent's rule 7 reads the kind, and asks for it when it is missing.
4. **What each kind gives.** A plan document, its `[documents]` key, its default path, and a template:

   | `project_kind` | Plan | `[documents]` key | Default path |
   | --- | --- | --- | --- |
   | `product` | Product requirements document | `prd` | `docs/prd.md` |
   | `game` | Game design document | `gdd` | `docs/gdd.md` |
   | `other` | A plan the owner names | `plan` | none: the owner gives it |

   `architecture` stays, for every kind, at `docs/architecture.md` by default. The templates are Markdown headings with one line under each saying what it holds; they are prompts for the owner's answers, not text to fill:

   **PRD** (`product`):

   | Section | Source |
   | --- | --- |
   | Purpose — the problem, not the solution | Cagan *Product purpose*; Atlassian *Objective*; Yien *Problem alignment* |
   | Users and their goals | Cagan *User profiles, goals and tasks*, "who is the product for" |
   | Scenarios | Cagan *Product purpose* |
   | Principles | Cagan *Product principles* |
   | Success metrics | Atlassian *Success metrics* |
   | Requirements, each tied to the goal it serves | Cagan *Features* and traceability; Atlassian requirements; Yien *Solution alignment* |
   | Assumptions | Cagan *Identify and question your assumptions*; Atlassian *Assumptions* |
   | Out of scope | Atlassian *Out of scope* |
   | Release criteria | Cagan *Release criteria*; Yien *Launch readiness* |
   | Open questions | Atlassian *Open questions* |

   **GDD** (`game`):

   | Section | Source |
   | --- | --- |
   | High concept — one sentence | Ryan *Introduction*; Baldwin *Title page*, high concept sentence |
   | The player's experience | Ryan *Description* |
   | Key features | Ryan *Key features*; Baldwin *Feature set* |
   | Genre, platforms, audience | Ryan *Genre*, *Platform(s)*; Baldwin *Target audience*; Wikipedia |
   | Gameplay and mechanics — core loop, objectives, progression, rules | Ryan *Game mechanics*; Baldwin *Gameplay and mechanics*, *Game flow summary* |
   | Story, setting and characters | Ryan *Story*; Baldwin section III |
   | Levels and world | Ryan *Level requirements*; Baldwin *Levels* |
   | Interface and controls | Ryan *User interface*; Baldwin *Interface*; Wikipedia |
   | Look and feel — art, sound, music | Baldwin *Look and feel*, *Game art*; Ryan *Art and video*, *Sound and music* |
   | Accessibility | Wikipedia (Oxland; Adams and Rollings) |
   | Scope — how many levels, characters, items | Baldwin *Project scope* |
   | Out of scope | This ADR's proposal, mirroring the PRD |
   | Open questions | This ADR's proposal, mirroring the PRD |

   **Plan** (`other`), this ADR's proposal, unsourced: *Purpose*, *For whom*, *What it delivers*, *Out of scope*, *Open questions* (decision F).

   Left out on purpose, this ADR's proposal: Cagan's *Schedule* and Baldwin's *Management* (dates live in the node's releases and `ariane roadmap`, SPEC §3); Baldwin's *Technical* and Ryan's technical specification (they belong in `architecture`); Monetization (Wikipedia) and Ryan's proposal sections (market, cost and revenue), which a team adds when it needs them. The merges and the wording of each heading are also this ADR's.
5. **Where templates live** (decision D). In the binary, versioned with the method, like the shipped skill. `ariane node <node> --template` prints the template of the node's kind, and `ariane schema --json` lists the kinds with their `[documents]` key, default path and sections. A node without `project_kind` exits `1`, saying so. No override in this decision: a team that wants another structure edits its document after it is written; Revisit if.
6. **`[documents]`.** The table allows `prd`, `gdd`, `plan` and `architecture` (decision E). Each is a pointer path (rules 1 to 4 of SPEC §5.3), accumulated key by key as ADR-0046 says. `prd`, `gdd` and `architecture` keep their defaults; `plan` has none. The node's **plan location** is the value of the key its kind names: `ariane node <node> --json` and `GET /api/nodes` give `project_kind` (`null` when absent) and `plan`: `null`, or its `key`, `path` and where it comes from (`own`, `from <node>`, `default`).
7. **Writing it.** `ariane node set <node> --project-kind <value>` and `--no-project-kind`, and `project_kind` in `PATCH /api/nodes`, write and remove the key in the node's own `node.toml`, refusing any other value; they write at once and never commit. The interface shows it as a choice in *Settings › Node › General*, beside the vision. No command creates a node (a node is a directory, SPEC §1.1): the agent that declares a project asks its kind in the same questionnaire as its description and vision, and writes it with `ariane node set`.
8. **`doctor`.**
   - a `project_kind` outside the allowed values: **error**, `invalid_project_kind`;
   - a `[documents]` key other than the four: the existing `node.toml` parse error;
   - a node with `project_kind = "other"` whose effective `[documents]` has no `plan`: **warning**, `missing_plan_location`; remedy: declare `plan` in the node's `[documents]`.
   
   A node without `project_kind` is not reported, for the reason ADR-0046 gives for `vision`: many nodes need none.

> **Amends ADR-0046, rule 5:** the `[documents]` table holds `prd`, `gdd`, `plan` and `architecture`; `prd` is the plan of a `product` only.
>
> **Amends ADR-0046, rule 7:** before cutting a node's epics or stories, the agent reads its vision. When the node has none, it asks the owner, through the interactive questionnaire, where the vision is or what it is, and the node's `project_kind` when it has none. It then prints the kind's template (`ariane node <node> --template`) and writes the owner's answers under its headings — as a ressource of the node, or as a document at the kind's plan location —, leaving every section the owner did not answer with *Not decided yet.* rather than a sentence of its own. With `other`, it first asks the plan's name and where it lives, writes the path in `[documents] plan`, and uses the name as the document's title. The `vision` key then names the ressource or the document.

All of the above is **not implemented yet**, as ADR-0046 is not. Until it is, the CLI refuses `project_kind`, `gdd` and `plan` as keys `node.toml` does not allow, and the agent asks the kind in the questionnaire and writes the plan from this ADR's headings without writing the key. On acceptance, the SPEC (§1.5, §1.6, §5.6), `agents/ariane/AGENT.md` and the shipped skill take the rules above in the same change.

### Owner decisions

Each is listed with the options, the recommended one first.

- **A — the key's name.** (1) `project_kind = "game"`: free everywhere, reads plainly. (2) `kind = "game"`: shortest, as first asked; `GET /api/nodes` then serves a node `kind` beside every item's `kind` and `vision.kind`. (3) `plan = "gdd"`: names the document rather than the project; `other` reads badly (`plan = "other"`).
- **B — inheritance.** (1) Not inherited: a library under a game is not a game. (2) Inherited from the nearest ancestor, like `repositories`: one declaration per project, but a library under a product silently gets a PRD template, the failure ADR-0046 rejected for `vision`.
- **C — nodes without the key.** (1) Not declared; the agent asks when it writes a plan. (2) `product` by default: today's behaviour exactly, but a game nobody declared gets a PRD, which is the case this ADR fixes.
- **D — where templates live.** (1) In the binary, no override: one source, updated with Ariane. (2) In the binary, overridable by a ressource of the content repository named in a `[templates]` table (`gdd = "D012"`), inherited: a team's own structure, at the cost of a table and a `doctor` check. (3) In each host repository (`docs/templates/gdd.md`): read by the code's reviewers, but copied into every repository and unreadable without a clone.
- **E — the `[documents]` keys.** (1) One key per plan, `prd`, `gdd`, `plan`: a project's convention for its PRD never lands on a game below it. (2) One `plan` key for every kind, its default given by the kind: two keys only, but a project that sets `plan = "docs/product/prd.md"` hands that path to a game repository below it, through the key-by-key inheritance of ADR-0046.
- **F — the `other` template.** (1) The five headings of rule 4, so the agent still asks the essential questions. (2) Blank: the owner gives every heading, closest to "free-form", but nothing reminds anyone of scope or open questions.
- **G — other kinds**, an open question, nothing decided: `library` (an API and its users: a design document or RFC), `website` (a site brief: audience, pages, content), `research` (a research protocol: question, method, sources), `content` (a book, a course, a manifesto: an outline). Each would need its own sourced template; `other` covers them meanwhile.

### Tasks already planned

The ADR-0046 tasks are not started, so they take this decision rather than being redone:

- `slashome/ariane#T217` (read and check `vision` and `[documents]`) also reads and checks `project_kind`, allows `gdd` and `plan` in `[documents]`, adds `invalid_project_kind` and `missing_plan_location` to `doctor`, and exposes `project_kind` and `plan` in `ariane schema --json`, `ariane node --json` and `GET /api/nodes`. Its size likely holds at 5, with more tests.
- `slashome/ariane#T218` (`--vision` and `set --vision`) also takes `set --project-kind` / `--no-project-kind` and `project_kind` in `PATCH /api/nodes`.
- `slashome/ariane#T219` (the vision in the node's settings) also shows the kind as a choice and the plan location with where it comes from, and documents both in the guide.
- `slashome/ariane#T220` (the menu in groups) is unchanged: the *Vision* entry opens the vision whatever document holds it.
- `slashome/ariane#T221` (the demo) shows one node of each kind: a `product` with a `docs/prd.md`, a `game` with a `docs/gdd.md`.
- Not covered by any task: the templates shipped in the binary with `ariane node <node> --template`, and the rule 7 change in `agents/ariane/AGENT.md` and the shipped skill. They would need a task once this ADR is accepted; none is created here.

## Consequences

- The vision of a game is written in a GDD's terms, and the agent asks about levels and mechanics instead of success metrics and release criteria. The templates come from published practice, so the questions are the ones the trade asks.
- Every section the owner did not answer stays marked *Not decided yet.*: the template guides the questions without inviting the agent to fill them, and a reader sees what is missing.
- Existing nodes need nothing: absent means undeclared, and every ADR-0046 rule reads the same. The cost moves to the first plan written for a node: one more question.
- Not inherited, so a project with several repository nodes that write their own plans declares the kind on each; the same cost ADR-0046 accepted for `vision`.
- Two kinds and a catch-all are a closed list written into a tool. A team planning a library or a website gets the `other` plan, with five generic headings, until a kind is added — which is a new ADR and a release, not a setting.
- Templates in the binary change only with Ariane: a team that disagrees with a heading edits its document, and its next document starts from Ariane's template again.
- The `[documents]` table grows from two keys to four, and T217, T218 and T219 grow with it; a new piece of work, the shipped templates and `--template`, has no task yet.
- `project_kind` is longer than `kind`, and sits beside `description` and `vision` in a file where every other top-level key is one word.

## Alternatives considered

### Keep the PRD for every node, its sections optional

No key, no new table. Fails on the case that prompted this ADR: a game's vision written under *Success metrics* and *Release criteria* either leaves most headings empty or pushes the agent to fill them, and the GDD's own sections — mechanics, levels, look and feel — have no heading to go under.

### A free-form plan for every node, no templates

Nothing to maintain. Fails rule 7's purpose: without headings, the agent asks the questions it thinks of, and the owner's answer covers what came to mind. The product and game cases both have an established structure that says what to ask.

### The template in the content repository, written by each owner

Full control per team. Fails the first use: a new project has no template, so the agent would have to write one, the invention this ADR and ADR-0046 prevent. Kept as an override option (decision D2), not as the source.

### Deduce the kind from the repository (a Unity or Godot project is a game)

No question asked. Fails on nodes without a repository, on a game whose repository is not cloned here, and on a product built with a game engine; a deduction that is wrong silently picks the wrong template.

### Name the key `kind`

As first asked. Fails on the vocabulary already in place: `kind` is the item kind in SPEC §1.1, in `ariane new <NODE> <KIND>`, `ariane tasks --kind`, every item's JSON and `vision.kind`. Kept as decision A2.

## Revisit if

- The owner, or a team, rewrites the same headings of a shipped template on every new plan: the template is wrong, or an override is needed (decision D2).
- Plans written under `other` keep the same headings for the same kind of project: that kind deserves its own entry and template (decision G).
- Repository nodes of one project routinely declare the same `project_kind` as their parent, so that inheritance would cost nothing.
- A project changes kind in its life (a product that becomes a game, a prototype that becomes a product) often enough that one plan per node no longer fits.
