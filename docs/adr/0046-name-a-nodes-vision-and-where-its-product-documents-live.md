# ADR-0046 — Name a node's vision and where its product documents live

- **Status:** Accepted
- **Date:** 2026-12-28
- **Concerns:** SPEC §1.5, §1.6, §5; amends [ADR-0017](0017-keep-a-nodes-judgment-in-its-items.md) and [ADR-0041](0041-point-to-host-repository-files-from-item-bodies.md)
- **Depends on:** [ADR-0021](0021-share-content-through-team-repositories.md), [ADR-0041](0041-point-to-host-repository-files-from-item-bodies.md)

## Context

A node's **vision** — what the product is for, who it serves, what its core is, the product requirements document (PRD) — is what every epic and every story of the node is cut from. Nothing in Ariane says where it is.

[ADR-0017](0017-keep-a-nodes-judgment-in-its-items.md) already gives it a possible home: a rule or the role of a node goes into a **ressource** of the node (`D` id). [ADR-0041](0041-point-to-host-repository-files-from-item-bodies.md) gives it another: a document kept in the host repository, pointed to from an item. Both are used, and neither can be found without reading every ressource of the node or every pointer of its items. An agent asked to plan the node's work does not look, or cannot tell a vision from a convention.

The cost of that gap has been paid: in a game project managed with Ariane, an agent asked to cut the first epics and stories found no written vision and invented the core of the game to fill the gap. The epics were coherent, well split, and about a game the owner had not decided to make.

Two further facts shape the answer:

- **Product documents are shared with people who write the code.** A PRD and an architecture document are read in code reviews and by colleagues who never open Ariane. Kept with the code, they reach them; kept in a content repository, they do not ([ADR-0021](0021-share-content-through-team-repositories.md), as amended on 2026-12-28).
- **A file at the root of a host repository cannot be pointed to** (SPEC §5.3, ADR-0041): a target without `/` cannot be told from a link to a sibling item. `PRD.md` at the root is out of reach.

## Decision

> **A node names where its vision is in a top-level `vision` key of its `node.toml`: a ressource, or a document of its host repository. The key only points: the vision itself stays an item or a document. A `[documents]` table says where the node's product documents live in its host repository, `docs/prd.md` and `docs/architecture.md` unless it says otherwise.**

1. **The `vision` key.** A top-level string of `node.toml`, in one of two forms, told apart by their shape:
   - a **reference to a ressource**, a bare id of the node or `<node>#<id>` (SPEC §1.4): `vision = "D004"`, `vision = "hermes#D002"`. The item it names MUST be a ressource (`ressources/`, or `archives/ressources/`);
   - a **pointer** to a document of the node's host repositories, a path as SPEC §5.3 defines it, without `#`: `vision = "docs/prd.md"`. It is resolved as every pointer is (SPEC §5.4), on the branch read, through git.

   A value holding `#`, or matching an item id, is a reference; any other value is a pointer, and MUST satisfy rules 1 to 4 of SPEC §5.3.
2. **Not inherited.** Like `description`, `vision` describes the node whose `node.toml` holds it. A repository node under a project does not silently take the project's vision: a library and the product it serves do not share one. A node whose vision *is* its parent's says so, `vision = "hermes#D002"`.
3. **Reading it.** `ariane node <node> --vision` prints the node's vision: the body of the ressource, as `ariane show` prints it, or the text of the document on the branch read. It exits `1`, saying why, when the node has no `vision`, when the ressource does not exist, or when the document is missing, ambiguous or in a repository with no clone here. `--json` gives `node` and `vision`: `null`, or its `value`, its `kind` (`ressource` or `document`), the `ref` of a ressource or the pointer `resolution` of a document (SPEC §5.4), and its `text` when it was read. `ariane node <node> --json` gives the same `vision` without `text`; `GET /api/nodes` serves it.
4. **Writing it.** `ariane node set <node> --vision <value>` and `--no-vision`, and `vision` in `PATCH /api/nodes`, write and remove the key in the node's own `node.toml`, refusing a value of neither form; they write at once and never commit. The interface shows it in *Settings › Node › General*.
5. **Product documents.** A `[documents]` table names where the node's product documents live in its host repository, as pointer paths: `prd` (the product requirements, the vision when it is kept with the code) and `architecture`. Each defaults to `docs/prd.md` and `docs/architecture.md`; a node changes them by declaring the key. The table accumulates key by key, like `[estimates]`: a project sets its convention once for its repositories. No other key is allowed. A value MUST satisfy rules 1 to 4 of SPEC §5.3, so a root file such as `PRD.md` is refused. These are the paths at which a new product document is written, by the agent or by hand, and the ones `vision` names when the vision is kept with the code; Ariane never reads a vision from them unless `vision` names it.
6. **`doctor`.**
   - a `vision` of neither form, or a `[documents]` value that is not a pointer path: **error**, `invalid_vision` and `invalid_document`;
   - a `vision` naming an item that does not exist, or an item that is not a ressource: **error**, `unknown_vision`, like any reference to a missing item;
   - a `vision` document missing or ambiguous (SPEC §5.4): **warning**, `broken_vision`, with the resolutions of `broken_pointer` and `ambiguous_pointer`; nothing when it cannot know, as for every pointer.
   
   A node without `vision` is not reported: many nodes need none, and the agent asks when it does (7).
7. **The agent reads the vision before planning.** Before creating or splitting the epics or the stories of a node, the agent reads its vision (`ariane node <node> --vision`). When the node has none, it asks the owner through the interactive questionnaire — where the vision is, or what it is — and never writes one of its own. The owner's answer becomes a ressource or a document at the `prd` location, and the `vision` key names it.

> **Amends ADR-0017**: the vision is a ressource or a document, never an `INDEX.md`; only the pointer to it moves into `node.toml`, next to the `description`. **Amends ADR-0041**: Ariane recommends where product documents live in the host repository.

All of the above is **not implemented yet**. Until it is, the CLI refuses `vision` and `[documents]` as keys `node.toml` does not allow — a file holding them does not parse, and its node falls back on its inherited configuration — so neither is written yet; the agent looks for the vision among the node's ressources and, failing that, asks.

## Consequences

- The vision has one place to be looked up, for the agent and the interface, whatever form it takes. The agent's rule (7) turns the invented-core failure into a question.
- A vision kept with the code reaches the people who write it, and changes through their reviews; a vision kept as a ressource stays with the owner's judgment. The node chooses, and the key reads the same either way.
- Two keys a tool parses gain a meaning that prose had: `vision` and `[documents]`. The cost: a `vision` can go stale — the ressource archived, the document moved — which `doctor` reports, and a document read through git is the one last fetched.
- `vision` is not inherited: a project with ten repository nodes declares the reference ten times, or the agent asks ten times. Accepted: a silent inheritance would hand a library its product's vision, which is the invention this decision prevents.
- A document vision is unreadable on a machine without a clone of the repository: `ariane node --vision` exits `1`, and the agent then asks rather than plans.
- `docs/prd.md` and `docs/architecture.md` are a recommendation written into a tool. A team with another layout declares it once in `[documents]`; a team that keeps its PRD at the root has to move it to point to it.

## Alternatives considered

### The vision as a ressource only, found by a convention on its title or id

`D001` is the vision, or the ressource titled *Vision*. It needs no key. It fails on documents kept with the code, which are the ones colleagues read, and on any node whose `D001` was already a convention: the existing trees give `D001` to whatever came first, so the rule would be false on day one.

### Inherit `vision` from the nearest ancestor

One declaration per project. It fails on mixed projects: a project node `hermes` with a product, an internal library and a website below it would give all three the product's vision, and the agent would cut the library's stories from it — the invented-core failure again, with a real document behind it.

### Fall back to `[documents] prd` when `vision` is absent

A node with a `docs/prd.md` would have a vision without declaring it. It makes the presence of a file a decision: a stale `docs/prd.md` left by a previous team would silently become what the agent plans from, and a node without a clone here would have one vision on one machine and none on another.

### A `[vision]` table with `ressource` and `document` keys

Explicit about the form. It allows both keys at once, which then need a rule, and it differs from `description`, the key the vision sits beside; a string whose form is told by its shape is the convention `touches` and `release` references already use.

### Product documents in the content repository

Next to the items, versioned with the judgment. It fails the readers of a PRD and an architecture document: the people who write the code, who do not read the content repository and, in a team, may not have access to it (ADR-0021).

## Revisit if

- Nodes routinely declare the same `vision` reference as their parent, so that inheritance would cost nothing and save the declarations.
- A third kind of product document becomes common enough to want a default location (`docs/glossary.md`, `docs/data/`).
- Visions are read mostly on machines without a clone of the host repository, so that a document vision is unreadable where it is needed.
- The agent keeps planning without reading the vision, and the rule needs a check (a warning of `doctor` on epics written in a node without one).
