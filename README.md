# shirube — Graph-Routed Markdown Memory

A general-purpose memory framework for agents and knowledge bases. A **JSONL knowledge graph** is indexed into **SQLite** for fast, budgeted retrieval; **Markdown notes** hold the detailed content; **original sources** (code, docs, PDFs) stay the authority.

```
.shirube/graph/nodes.jsonl + edges.jsonl   canonical store, versioned in git
        │  shirube import (rebuilds in one command)
        ▼
.shirube/graph/shirube.db                  query layer: FTS5 search, traversal, audits
        │  route only
        ▼
notes/*.md                                 content: definitions, decisions, concepts
        │  verify only
        ▼
src/, docs/, …                             authority: exact behavior, values, freshness
```

The graph answers *"where do I find it?"* — never *"what is it?"*. Every query returns ranked, LIMIT-capped, projected results, so the agent's context stays small and pagination is enforced by the tool, not by discipline.

## Where things live

Every folder and file shirube generates — `graph/`, `index/`, and any other project-specific memory — lives inside a single `.shirube/` directory at the **root of your project**. Nothing is written anywhere else, so a workspace can be created, moved, backed up, ignored, or deleted as one unit.

```text
your-project/
├── .shirube/                 ← everything shirube generates
│   ├── .gitignore              derived files excluded from git
│   ├── graph/
│   │   ├── nodes.jsonl       canonical node store   (commit this)
│   │   ├── edges.jsonl       canonical edge store   (commit this)
│   │   ├── shirube.db        derived index          (rebuildable: shirube import)
│   │   ├── viz.html          derived visualizer     (rebuildable: shirube viz)
│   │   └── nodes.export.jsonl  output of shirube export (backup only)
│   ├── index/
│   │   └── ROOT.md           entry-point index      (commit this)
│   └── notes/
│       └── *.md              knowledge notes        (commit these)
└── src/ …                    original sources — still the authority
```

Notes default to `.shirube/notes/` — a node's `path` is written relative to the project root, so use `path: ".shirube/notes/thing.md"`. Keep them there and the whole memory travels with the repo: commit `.shirube/`, and `shirube init` has already written a `.shirube/.gitignore` that drops the rebuildable artifacts (DB, visualizer, export) so you don't ship caches. Anyone you share the project with gets a working memory on `shirube import`.

All of this is default, not requirement: `--db`, `--nodes`, `--edges`, `--out`, and `--viz-out` override any location, and a node's `path` can point at a note anywhere in the project.

## One-prompt setup (any OS, any agent)

Paste this into your coding agent (Claude Code, Codex, Cursor, Gemini CLI, or anything with a shell) from the root of your project. It installs the CLI, installs the skill where your agent will find it, and builds the first graph. No config files, no MCP server, no cloning this repo.

```
Set up shirube (https://github.com/leamandeep/shirube) as an available memory and knowledge retrieval tool for your agent.

Work on whatever OS, architecture, shell, and agent harness you are running. Detect them rather than assuming.

Your task is ONLY to install the shirube CLI and integrate its skill into your agent environment.

Do not initialize a project, create a knowledge graph, ingest files, or modify the current project's source files.

### 1. Detect the environment

- Identify the operating system and CPU architecture.
- Identify the available shell and package management capabilities.
- Identify the current agent harness and how it discovers and loads skills.
- Determine the appropriate skill installation location for this harness.

### 2. Install the CLI

- First check whether `shirube --version` already works.
- If installed, skip the installation and report its location and version.
- Otherwise, download the appropriate prebuilt binary from:

  https://github.com/leamandeep/shirube/releases/latest

- Select the correct binary for the detected OS and CPU architecture.
- Install it in a suitable user-level directory on PATH.
  Examples:
  - macOS/Linux: `~/.local/bin`
  - Windows: `%USERPROFILE%\.local\bin`
- Add the directory to PATH if necessary, using the appropriate mechanism for the detected OS and shell.
- On Unix systems, ensure the binary has executable permissions.
- Only if no compatible prebuilt binary is available, fall back to installing through Cargo. Install Rust from https://rustup.rs if necessary.
- Verify using `shirube --version`.

Report the installed version and actual binary location.

### 3. Install the shirube skill

Retrieve the latest skill from the main branch:

https://github.com/leamandeep/shirube/tree/main/.agents/skills/shirube

The skill includes:
- `SKILL.md`
- `references/schema.md`
- `references/protocol.md`

Install the complete skill directory into the location supported by the detected agent harness.

Examples:
- Claude Code: `.claude/skills/shirube/`
- Agent Skills-compatible harnesses: `.agents/skills/shirube/`

Use a temporary clone or fetch the individual files if necessary. Clean up temporary files afterwards.

Important:
- Never overwrite an existing shirube skill without asking.
- Preserve unrelated skills and existing agent configuration.
- If the harness has no native skill-discovery mechanism, install the skill under `.agents/skills/shirube/` and add a short reference to the appropriate agent instruction file (AGENTS.md, CLAUDE.md, or equivalent).
- If the harness cannot load skills or the installation location is inaccessible, explain the limitation rather than claiming successful integration.

### 4. Verify the installation

- Confirm the CLI works.
- Confirm all skill files are present.
- Read `SKILL.md`.
- Read `references/schema.md`.
- Read `references/protocol.md`.
- Verify that the skill instructions are accessible to the current agent.
- Confirm that the CLI and skill are ready to use.

Do not run `shirube init`.
Do not create `.shirube/`, `graph/`, `index/`, or any project-specific memory files.
Do not ingest the current repository.
Do not modify project source files.

### 5. Report the result

Provide a concise report containing:

- Detected OS and architecture.
- Detected agent harness.
- CLI version and installation location.
- Skill installation location.
- Verification results.
- Any installation limitations or steps requiring manual intervention.

### Going forward

shirube is now available as a memory system for projects you choose to use it with.

When I explicitly ask you to initialize shirube for a project, follow the installed skill instructions to scaffold the workspace, ingest relevant information, build the knowledge graph, and verify it.

Until then, do not initialize or modify any project-specific memory structures.

```
Agents that support the [Agent Skills](https://agentskills.io) spec load the installed skill automatically in later sessions; it carries the same workflow plus the schema and protocol references.

## Quickstart (manual)

If you'd rather drive it yourself:

**Install the CLI** — grab a prebuilt binary from the [releases page](https://github.com/leamandeep/shirube/releases), or:

```bash
cargo install shirube
```

**Install the skill** into your agent's skills directory (`.agents/skills/`, `.claude/skills/`, …):

```bash
git clone --depth 1 https://github.com/leamandeep/shirube /tmp/shirube
mkdir -p .agents/skills
cp -r /tmp/shirube/.agents/skills/shirube .agents/skills/
```

**Build and query a graph:**

```bash
# 1. Scaffold a workspace (creates .shirube/graph/nodes.jsonl, .shirube/graph/edges.jsonl,
#    .shirube/index/ROOT.md, and the DB; never overwrites)
shirube init

# 2. Add nodes (one JSON object per line) to .shirube/graph/nodes.jsonl:
echo '{"id":"function:app.train","type":"function","name":"train","summary":"Trains model from prepared features. Fetch for training-loop questions.","path":".shirube/notes/train.md","source":"src/app.py","status":"current","updated":"2026-12-06","aliases":["fit","training loop"]}' >> .shirube/graph/nodes.jsonl

# 3. Add edges to .shirube/graph/edges.jsonl:
echo '{"source":"function:app.train","target":"concept:dataset","relation":"consumes"}' >> .shirube/graph/edges.jsonl

# 4. Build the index and query it
shirube import
shirube search "training loop" --limit 5
shirube get function:app.train
shirube neighbors function:app.train --depth 2
shirube audit
```

## Commands

| Command | Purpose |
|---|---|
| `init` | Scaffold the `.shirube/` workspace (graph, index, notes, `.gitignore`) + create DB — idempotent, non-destructive |
| `import [--nodes F] [--edges F] [--no-viz] [--viz-out F]` | Rebuild SQLite index from JSONL (JSONL is canonical); regenerates the HTML visualizer |
| `search <q> [--limit N] [--type T]` | FTS5-ranked search over id/name/summary/aliases |
| `get <id>` | One node's metadata + aliases + outgoing edges (JSON) |
| `neighbors <id> [--depth N] [--limit N] [--relation R]` | Budgeted bidirectional traversal |
| `path <from> <to> [--max-depth N]` | Shortest path between nodes |
| `audit [--root DIR]` | Broken note paths, dangling edges, orphans, duplicate names, stale nodes |
| `export [--out F]` | Dump nodes back to JSONL (backup / round-trip) |
| `god-nodes [--limit N]` | PageRank ranking over the graph store |
| `communities [--iterations N]` | Community detection over the graph store |
| `cycles` | Strongly connected components + self-loops |
| `cypher "<q>"` | Raw Cypher over the graph store |
| `viz [--out F] [--title T]` | Generate an interactive HTML graph visualizer |

Global flag: `--db PATH` (default `.shirube/graph/shirube.db`). Every generated path defaults to somewhere under `.shirube/`.

**Structural commands** (`god-nodes`, `communities`, `cycles`, `cypher`) run over a graphqlite graph store that `import` mirrors from the JSONL into the same DB file. They answer structural questions ("how does the codebase fit together?") natively at ~50–150 tokens, so no separate graph-analysis tool is required. shirube's routing tables use a `g_` prefix; graphqlite owns the unprefixed `nodes`/`edges` tables.

## Visualization

`shirube viz` writes a **single HTML file** — no server, no build step — that renders the graph as an interactive view. Its data is embedded in the file; the styles and libraries (daisyUI, Tailwind, D3, Google Fonts) load from CDNs, so the page needs network access to render as designed.

```bash
cd your-project
shirube viz --out .shirube/graph/viz.html --title "my-project"
# open .shirube/graph/viz.html in any browser
```

**It regenerates automatically:** every `shirube import` rebuilds the visualizer next to the DB (`.shirube/graph/viz.html`) unless you pass `--no-viz`. Override the location with `--viz-out PATH`. So after any capture/update, the HTML snapshot is always fresh.

It reads nodes, edges, digests (signature/detail), and aliases straight from the DB and embeds them. In the page you can:

- **Read the structure in Orbit mode** (the default): the project at the centre, what it contains on the dashed ring, and each node's members orbiting around it — so segregation is geometry, not guesswork. Drag anywhere to **spin the orbit**; switch to **Free** for the force layout.
- **Tell types apart by shape as well as color** — project (ringed circle), module (triangle), file (circle), class (square), function (dot), concept (diamond), decision (hexagon), document (page), dataset (pentagon), milestone (star). Anything else is a dashed circle, which says "not styled yet".
- **Drag** nodes, **pan** the background, **scroll** to zoom
- **Click** a node for a detail panel: summary, verified signature, behavior digest, aliases, source/note paths, and clickable incoming/outgoing edges
- **Search** by name/id/summary/alias and **filter by type**
- Read the **legend** (node shapes and types with counts, relation styles with toggles)

Query parameters link a saved view: `?select=function:app.train` opens one node, `?mode=free` picks the layout, `?theme=black|wireframe` pins the look, `?still=1` skips the entrance animation for screenshots and embeds.

Because the HTML embeds its data, it's ideal for sharing, archiving, or dropping into a repo/docs as a snapshot of the knowledge graph. [DESIGN.md](DESIGN.md) specifies the whole view.

## Schema

Nodes: `id` (prefixed, e.g. `function:mod.fn`), `type`, `name`, `summary` (routing hint: *what it is + when to fetch it*), `path`, `source`, `status` (`current`/`stale`/`superseded`/`needs_review`), `updated`, optional `aliases`, and optional digest fields `signature` + `detail` (bounded extracts from the note).

Edges: `source`, `target`, `relation` (`contains`, `calls`, `depends_on`, `uses`, `produces`, `consumes`, `implements`, `defined_in`, `documents`, `related_to`, `decided_because`, `supersedes`, `derived_from`, `contradicts`, `used_by`), optional `provenance`.

> `signature` and `detail` are passthrough fields — `import` stores exactly what the JSONL contains. Keep them short, and refresh them when the source changes.

Full field tables and note templates: [`.agents/skills/shirube/references/schema.md`](.agents/skills/shirube/references/schema.md).

## Building from source

```bash
git clone https://github.com/leamandeep/shirube && cd shirube
cargo build --release
# binary: target/release/shirube (or shirube.exe)
```

Requires [Rust](https://rustup.rs). SQLite is bundled — no system dependencies.

## Design principles

1. **JSONL is the authority, SQLite is the index** — the DB is rebuildable at any time; you lose nothing.
2. **Routing metadata, not content** — nodes stay tiny; detail lives in Markdown notes.
3. **Budgeted retrieval** — every query has limits; agents never read whole files.
4. **Provenance preserved** — source paths, verification dates, and edge provenance are first-class.
5. **Zero dependencies at runtime** — one static binary, SQLite bundled.
6. **One directory** — every generated file lives under `.shirube/` at the project root; your source tree stays untouched.

## License

MIT — see [LICENSE](LICENSE).
