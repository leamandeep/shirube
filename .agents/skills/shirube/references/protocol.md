# Command reference and protocols

Global flag: `--db PATH` (default `.shirube/graph/shirube.db`). Every command is LIMIT-capped
and projected, so output stays small by construction. All generated paths default to somewhere
under `.shirube/` at the project root.

## Setup

| Command | Notes |
|---|---|
| `shirube init` | Creates `.shirube/graph/nodes.jsonl`, `.shirube/graph/edges.jsonl`, `.shirube/index/ROOT.md`, an empty `.shirube/notes/`, and a `.shirube/.gitignore` for the derived files — plus the DB. Never overwrites existing files. |
| `shirube import [--nodes F] [--edges F] [--no-viz] [--viz-out F]` | **Rebuilds** the index from JSONL (deletes then reinserts). JSONL is canonical. Also mirrors into the graphqlite graph store and regenerates `viz.html` next to the DB unless `--no-viz`. |
| `shirube export [--out F]` | Dump nodes to JSONL (default `.shirube/graph/nodes.export.jsonl`). Backup / round-trip only — do not edit the export as your source of truth. |

## Retrieval

| Command | Budget | Use for |
|---|---|---|
| `search <q> [--limit N] [--type T]` | default 10 | Entry point. FTS5 over id/name/summary/aliases. |
| `get <id>` | edges capped at 50 | One node's full routing metadata as JSON. Usually the cheapest sufficient answer. |
| `neighbors <id> [--depth N] [--limit N] [--relation R]` | depth 1, limit 30 | Undirected traversal; `--relation` is repeatable to filter edge types. |
| `path <from> <to> [--max-depth N]` | default 6 | Directed shortest path between two IDs. |
| `audit [--root DIR]` | — | Broken note paths, dangling edges, orphans (first 20), duplicate names, non-current nodes. |

## Structural

These run over the graphqlite graph store that `import` mirrors from the JSONL.
Routing tables use a `g_` prefix; graphqlite owns the unprefixed `nodes`/`edges` tables
in the same DB file.

| Command | Notes |
|---|---|
| `god-nodes [--limit N]` | PageRank (damping 0.85), highest score first |
| `communities [--iterations N]` | Community detection; 10 members listed per group |
| `cycles` | Strongly connected components with >1 node, plus self-loops |
| `cypher "<q>"` | Raw Cypher passthrough, truncated at 50 rows |

If the store is empty, run `shirube import` first.

## Visualization

`shirube viz [--out F] [--title T]` writes an interactive force-directed HTML page
(daisyUI + Tailwind + D3, per `DESIGN.md`). Data is embedded in the file, but the
page pulls its styles and libraries from CDNs, so it needs network access to render
correctly. Regenerated automatically on every `import`.

## Retrieval checklist

1. Start with `search`, not `grep` and not file scanning.
2. `get` the top hit — read the summary before opening any note.
3. Traverse (`neighbors` / `path`) only when the answer spans multiple nodes.
4. Open only the notes the graph named.
5. Open the original source only to resolve a gap, verify exact behavior, or when the
   node is `stale` / `needs_review`.
6. Stop when evidence is sufficient. Prefer a few high-value paths over breadth.
7. Deduplicate before putting anything into context.

## Capture checklist

1. Source accessible?
2. `search` for existing nodes — update rather than duplicate.
3. Extract durable knowledge, not everything.
4. Write/update focused Markdown notes.
5. Append nodes and edges to the JSONL files.
6. `shirube import`.
7. `shirube audit` and fix what it reports.
8. Report changes, provenance, and anything left unverified.

## Change detection

When a source changes:

1. Find nodes whose `source` points at it (`shirube cypher` or by grep on the JSONL).
2. Mark affected nodes `needs_review` or `stale` in the JSONL.
3. Re-inspect only the changed symbols.
4. Update the note and node, refresh `updated`.
5. `shirube import` and re-run `audit`.

A changed file does not prove which explanation is now wrong — revalidate the
knowledge before marking it `current`.