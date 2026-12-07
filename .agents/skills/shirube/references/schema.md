# Schema and note templates

## Node (`.shirube/graph/nodes.jsonl`, one JSON object per line)

| Field | Required | Meaning |
|---|---|---|
| `id` | yes | Stable, prefixed: `function:mod.fn`, `file:path/to.zig`, `concept:Name`, `decision:short-slug`, `project:id`, `document:path` |
| `type` | yes | `function`, `class`, `module`, `file`, `concept`, `decision`, `project`, `document`, `dataset`, `milestone` |
| `name` | yes | Display name |
| `summary` | yes | Routing hint: what it is **and when to fetch it**. 1–2 sentences. |
| `path` | no | Markdown note, relative to the workspace root. Default home: `.shirube/notes/` |
| `source` | no | Original authority: file path, doc, or URL |
| `status` | yes | `current`, `stale`, `superseded`, `needs_review` |
| `updated` | no | Last verified date, `YYYY-MM-DD` |
| `aliases` | no | Array of alternative names/phrases users actually type (fed into FTS) |
| `signature` | no | Verified exact signature extract, copied from the note at write time |
| `detail` | no | Short behavior digest (bounded extract, not the whole note) |

`signature` and `detail` are plain passthrough fields: `import` stores whatever the
JSONL contains. Keep them short and refresh them when the source changes.

Example:

```json
{"id":"function:data_array.select","type":"function","name":"select","summary":"The selection engine: general multi-dim selection from DimSel. Fetch for selection-method questions.","path":".shirube/notes/data_array.md","source":"src/data_array.zig","status":"current","updated":"2026-12-06","aliases":["selection engine"],"signature":"pub fn select(self: *DataArray, dim_sel: DimSel) !*DataArray","detail":"Builds the output dims by resolving each DimSel; .one drops the dim, .slice/.vector gather."}
```

## Edge (`.shirube/graph/edges.jsonl`)

```json
{"source":"function:data_array.selMethod","target":"function:data_array.select","relation":"calls","provenance":"src/data_array.zig:142"}
```

| Field | Required | Meaning |
|---|---|---|
| `source` | yes | Node ID |
| `target` | yes | Node ID |
| `relation` | yes | One of the types below |
| `provenance` | no | Where the relationship was observed (file:line, doc section, user statement) |

Relation vocabulary: `contains`, `calls`, `called_by`, `depends_on`, `uses`, `used_by`,
`produces`, `consumes`, `implements`, `defined_in`, `documents`, `related_to`,
`decided_because`, `supersedes`, `derived_from`, `contradicts`.

Only add edges the source material supports or the user confirmed. Record
provenance for anything uncertain.

## Markdown note templates

Notes carry the detail; keep them focused, not exhaustive.

### Function

```markdown
---
id: function:module.function_name
type: function
name: function_name
source: path/to/source_file
status: current
updated: YYYY-MM-DD
---

# function_name

## Purpose
## Definition        (verified signature)
## Inputs            (args, types, constraints, defaults)
## Outputs           (returns, side effects)
## Behavior          (implementation steps, assumptions)
## Dependencies
## Relationships     (upstream/downstream node IDs)
## Decisions and caveats
## Source references (file path + symbol + line range)
```

### Decision

```markdown
---
id: decision:short-slug
type: decision
name: <what was decided>
status: current
updated: YYYY-MM-DD
---

# <Decision>

## Decision
## Context
## Alternatives considered
## Rationale
## Consequences
## Confirmed by        (user / source, with date)
## Revisit if
```

When a decision changes: mark the old note `superseded`, keep it, and add a
`supersedes` edge to the new note.

### Concept / document

Summary, key points, caveats, relationships (as node IDs), source references.
Do not copy a whole document into the note.

## Layout

```text
.shirube/graph/nodes.jsonl        canonical node store
.shirube/graph/edges.jsonl        canonical edge store
.shirube/graph/shirube.db         derived index (rebuildable via import)
.shirube/graph/viz.html           derived visualizer
.shirube/index/ROOT.md            entry point index
.shirube/notes/*.md               detailed knowledge notes (default home for `path`)
.shirube/.gitignore               excludes the derived files above from git
```