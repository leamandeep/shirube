# shirube — Graph-Routed Markdown Memory

A general-purpose memory framework for agents and knowledge bases. A **JSONL knowledge graph** is indexed into **SQLite** for fast, budgeted retrieval; **Markdown notes** hold the detailed content; **original sources** (code, docs, PDFs) stay the authority.

```
nodes.jsonl / edges.jsonl   canonical store, versioned in git
        │  shirube import (rebuilds in one command)
        ▼
     shirube.db             query layer: FTS5 search, traversal, audits
        │  route only
        ▼
  Markdown notes            content: definitions, decisions, concepts
        │  verify only
        ▼
  original sources          authority: exact behavior, values, freshness
```

The graph answers *"where do I find it?"* — never *"what is it?"*. Every query returns ranked, LIMIT-capped, projected results, so the agent's context stays small and pagination is enforced by the tool, not by discipline.

## One-prompt setup (any OS, any agent)

Paste this into your coding agent (Claude Code, Codex, Cursor, Gemini CLI, or anything with a shell) from the root of your project. It installs the CLI, installs the skill where your agent will find it, and builds the first graph. No config files, no MCP server, no cloning this repo.

```text
Set up shirube (https://github.com/leamandeep/shirube) as the memory system for this project.
Work on whatever OS and shell you are running in; detect them, don't assume.

1. Install the CLI.
   - If `shirube --version` already works, skip to step 2.
   - Otherwise download the prebuilt binary for this OS and CPU architecture from
     https://github.com/leamandeep/shirube/releases/latest, put it in a directory on
     PATH (e.g. ~/.local/bin on macOS/Linux, %USERPROFILE%\.local\bin on Windows,
     adding it to PATH if needed), and make it executable on Unix.
   - Only if no prebuilt binary fits, fall back to `cargo install shirube`
     (install Rust from https://rustup.rs first if cargo is missing).
   - Confirm with `shirube --version` and tell me where the binary lives.

2. Install the skill.
   - Copy the folder .agents/skills/shirube/ from the main branch of the repo
     (SKILL.md plus everything under references/) into the skills directory that
     YOU, this agent, load skills from — for example .claude/skills/shirube/ for
     Claude Code, or .agents/skills/shirube/ for agents that follow the Agent
     Skills convention. Use a shallow clone into a temp directory or fetch the files
     from https://raw.githubusercontent.com/leamandeep/shirube/main/.agents/skills/shirube/
     — whichever works here. Delete any temp clone afterwards.
   - If you have no skills directory, put it at .agents/skills/shirube/ and add a
     short note to AGENTS.md (or CLAUDE.md / your rules file) telling future
     sessions to read .agents/skills/shirube/SKILL.md before answering questions
     about this project.
   - Never overwrite an existing skill without asking me.

3. Read SKILL.md, then references/schema.md and references/protocol.md. Follow them —
   don't invent your own schema.

4. Run `shirube init` in this project to scaffold graph/nodes.jsonl,
   graph/edges.jsonl, and index/ROOT.md. Never overwrite files that already exist.

5. Ingest this project: read the entry points and the files that matter, and write
   one node per module, function, concept, and decision worth retrieving later.
   Give each node a prefixed id, a short routing summary (what it is + when to fetch
   it), a path to a focused Markdown note, the source path, status, and today's date.
   Add edges only where the source material supports them, with provenance.

6. Append nodes and edges to the JSONL files, then run `shirube import` and
   `shirube audit`. Fix everything audit reports.

7. Report: OS detected, where the binary and skill were installed, nodes and edges
   created, notes written, sources inspected, and anything you did not verify.

Going forward, retrieve through the graph — `shirube search` then `shirube get` —
and open a Markdown note or source file only when the graph routes you to it.
Never fabricate signatures or behavior; verify from the source.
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
# 1. Scaffold a workspace (creates graph/nodes.jsonl, graph/edges.jsonl, index/ROOT.md; never overwrites)
shirube init

# 2. Add nodes (one JSON object per line) to graph/nodes.jsonl:
echo '{"id":"function:app.train","type":"function","name":"train","summary":"Trains model from prepared features. Fetch for training-loop questions.","path":"notes/train.md","source":"src/app.py","status":"current","updated":"2026-12-06","aliases":["fit","training loop"]}' >> graph/nodes.jsonl

# 3. Add edges to graph/edges.jsonl:
echo '{"source":"function:app.train","target":"concept:dataset","relation":"consumes"}' >> graph/edges.jsonl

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
| `init` | Scaffold workspace + create DB (idempotent, non-destructive) |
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

Global flag: `--db PATH` (default `graph/shirube.db`).

**Structural commands** (`god-nodes`, `communities`, `cycles`, `cypher`) run over a graphqlite graph store that `import` mirrors from the JSONL into the same DB file. They answer structural questions ("how does the codebase fit together?") natively at ~50–150 tokens, so no separate graph-analysis tool is required. shirube's routing tables use a `g_` prefix; graphqlite owns the unprefixed `nodes`/`edges` tables.

## Visualization

`shirube viz` writes a **single HTML file** — no server, no build step — that renders the graph as an interactive force-directed layout. Its data is embedded in the file; the styles and libraries (daisyUI, Tailwind, D3, Google Fonts) load from CDNs, so the page needs network access to render as designed.

```bash
cd your-workspace
shirube viz --out graph/viz.html --title "my-project"
# open graph/viz.html in any browser
```

**It regenerates automatically:** every `shirube import` rebuilds the visualizer next to the DB (`graph/viz.html`) unless you pass `--no-viz`. Override the location with `--viz-out PATH`. So after any capture/update, the HTML snapshot is always fresh.

It reads nodes, edges, digests (signature/detail), and aliases straight from the DB and embeds them. In the page you can:

- **Drag** nodes, **pan** the background, **scroll** to zoom
- **Click** a node for a detail panel: summary, verified signature, behavior digest, aliases, source/note paths, and clickable incoming/outgoing edges
- **Search** by name/id/summary/alias and **filter by type**
- Read the **legend** (node types with counts) and node **sizes** (by degree)

Because the HTML embeds its data, it's ideal for sharing, archiving, or dropping into a repo/docs as a snapshot of the knowledge graph.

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

## License

MIT — see [LICENSE](LICENSE).
