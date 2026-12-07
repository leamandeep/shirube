//! Default locations for every file shirube generates.
//!
//! All project-specific memory — the canonical JSONL stores, the SQLite index, the
//! visualizer, the exports, and the entry-point index — lives under a single
//! `.shirube/` directory at the root of the project, so a workspace can be created,
//! moved, ignored, or deleted as one unit.

/// Project-root directory holding everything shirube generates.
pub const DIR: &str = ".shirube";

/// Canonical node store.
pub const NODES: &str = concat!(".shirube", "/graph/nodes.jsonl");

/// Canonical edge store.
pub const EDGES: &str = concat!(".shirube", "/graph/edges.jsonl");

/// SQLite query index (derived; rebuildable with `shirube import`).
pub const DB: &str = concat!(".shirube", "/graph/shirube.db");

/// Interactive HTML visualizer (derived).
pub const VIZ: &str = concat!(".shirube", "/graph/viz.html");

/// Default `shirube export` destination.
pub const EXPORT: &str = concat!(".shirube", "/graph/nodes.export.jsonl");

/// Entry-point index note.
pub const INDEX_ROOT: &str = concat!(".shirube", "/index/ROOT.md");

/// Placeholder that keeps the (otherwise empty) notes directory in git.
pub const NOTES_KEEP: &str = concat!(".shirube", "/notes/.gitkeep");

/// Ignore rules for the generated workspace, so a project can commit its memory
/// (JSONL + notes + index) while leaving derived artifacts out of git.
pub const GITIGNORE: &str = concat!(".shirube", "/.gitignore");

/// Legacy (pre-`.shirube/`) node store, kept so `init` can point old workspaces
/// at the new layout instead of silently scaffolding an empty one.
pub const LEGACY_NODES: &str = "graph/nodes.jsonl";
