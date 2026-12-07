---
name: shirube
description: "Retrieve and record project knowledge through a graph-routed memory index. Use whenever answering questions about a codebase or knowledge base that has a `.shirube/graph/nodes.jsonl` + `.shirube/graph/shirube.db` workspace, or when ingesting new sources, code, documents, or work sessions into long-lived memory. Teaches the route-only-then-verify workflow: search the graph, open only routed Markdown notes, confirm exact behavior against original sources."
---

# shirube — graph-routed markdown memory

`shirube` is a CLI over a JSONL knowledge graph indexed into SQLite. It answers
*"where do I find this?"* — never *"what is it?"*. Markdown notes hold the content;
original sources stay the authority.

Resolve the binary once per session, in this order:

```bash
shirube --version                              # on PATH
SHIRUBE=/path/to/shirube/target/release/shirube --version   # built from a checkout
```

Everything shirube generates lives under `.shirube/` at the project root: `.shirube/graph/`
for the JSONL stores, DB and visualizer, `.shirube/index/` for entry-point indexes, and
`.shirube/notes/` as the default home for the Markdown notes a node's `path` points at
(write the path relative to the project root: `.shirube/notes/thing.md`). Original sources
stay wherever the project keeps them.

Use `--db PATH` for any workspace that is not the current directory (default `.shirube/graph/shirube.db`).

## Retrieval workflow

Never scan files by default. Route first.

1. **Search** for the concept, not the file:
   ```bash
   shirube search "selection pad" --limit 5
   ```
   Matches id/name/summary/aliases with FTS5 ranking. Add `--type function` when the
   layer is known.
2. **Read the routing metadata** before opening anything:
   ```bash
   shirube get function:data_array.select
   ```
   Returns summary, `path` (the note), `source` (the authority), digests, aliases,
   and outgoing edges. This is usually enough to answer.
3. **Traverse only if the answer spans more than one node:**
   ```bash
   shirube neighbors concept:DimSel --depth 2 --limit 20
   shirube neighbors function:data_array.select --relation calls --relation consumed_by
   shirube path file:src/array.zig concept:DimSel
   ```
4. **Open the routed Markdown note** — only the ones the graph named.
5. **Open the original source** when you need exact signatures, values, line numbers,
   or the note is `stale` / `needs_review`.

Stop as soon as evidence is sufficient. Do not load every neighbor; rank by the
question. Track node IDs you already visited.

## Capture workflow

When asked to ingest a source, codebase, or work session:

1. Confirm the source is readable.
2. `shirube search` first — **update existing nodes rather than duplicating them.**
3. Extract durable knowledge, not everything in the source.
4. Write or update focused Markdown notes in `.shirube/notes/` (templates in `references/schema.md`).
5. Append node lines to `.shirube/graph/nodes.jsonl`, edge lines to `.shirube/graph/edges.jsonl`.
6. `shirube import` (rebuilds the index and regenerates `viz.html`).
7. `shirube audit` — fix broken paths, dangling edges, duplicates.
8. Report: nodes/edges added, notes written, sources inspected, anything unverified.

## Structural questions

Run these over the mirrored graph store instead of guessing from the graph text:

```bash
shirube god-nodes --limit 10      # PageRank: what dominates the graph
shirube communities               # clusters
shirube cycles                    # strongly connected components + self-loops
shirube cypher "MATCH (a)-[:calls]->(b) RETURN a.id, b.id"
```

## Hard rules

- **JSONL is canonical.** The DB and `viz.html` are derived — edit JSONL, then `import`.
- **Node summaries are routing hints**: *what it is + when to fetch it*. One or two sentences.
- **Never fabricate** signatures, types, defaults, or behavior. Verify from the source.
- **Preserve provenance**: `source` path, symbol or line range, `updated` date.
- **Separate facts from inference.** Mark uncertain edges with `provenance`.
- **Never delete source files.** Supersede: keep the old note, mark it `superseded`, link the replacement.
- **Report honestly.** If a query found nothing, say so instead of filling the gap.

## References

- `references/schema.md` — node/edge fields, ID prefixes, note templates.
- `references/protocol.md` — full command reference, budgets, and the retrieval/capture checklists.