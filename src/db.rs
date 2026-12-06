use rusqlite::Connection;
use std::path::Path;

/// shirube's routing/index tables use the `g_` prefix: graphqlite owns the
/// unprefixed `nodes`/`edges` tables in the same DB file for graph algorithms.
pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS g_nodes (
  id      TEXT PRIMARY KEY,
  type    TEXT NOT NULL,
  name    TEXT NOT NULL,
  summary TEXT NOT NULL DEFAULT '',
  path    TEXT,
  source  TEXT,
  status  TEXT NOT NULL DEFAULT 'current',
  updated TEXT,
  signature TEXT NOT NULL DEFAULT '',
  detail    TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS idx_g_nodes_type ON g_nodes(type);
CREATE INDEX IF NOT EXISTS idx_g_nodes_status ON g_nodes(status);

CREATE TABLE IF NOT EXISTS g_edges (
  source     TEXT NOT NULL,
  target     TEXT NOT NULL,
  relation   TEXT NOT NULL,
  provenance TEXT,
  PRIMARY KEY (source, target, relation)
);
CREATE INDEX IF NOT EXISTS idx_g_edges_target ON g_edges(target);

CREATE TABLE IF NOT EXISTS g_aliases (
  node_id TEXT NOT NULL,
  alias   TEXT NOT NULL,
  PRIMARY KEY (node_id, alias)
);

CREATE VIRTUAL TABLE IF NOT EXISTS g_nodes_fts USING fts5(
  id UNINDEXED,
  name,
  summary,
  alias
);
"#;

/// Migrate pre-g_ prefix databases (schema v1/v2). JSONL remains canonical,
/// so renamed tables stay valid; the old FTS table is derived and dropped.
fn migrate(conn: &Connection) {
    let table_exists = |name: &str| -> bool {
        conn.query_row(
            "SELECT 1 FROM sqlite_master WHERE name = ?1 LIMIT 1",
            [name],
            |_| Ok(true),
        )
        .unwrap_or(false)
    };
    for (old, new) in [("nodes", "g_nodes"), ("edges", "g_edges"), ("aliases", "g_aliases")] {
        if table_exists(old) && !table_exists(new) {
            let _ = conn.execute(&format!("ALTER TABLE {old} RENAME TO {new}"), []);
        }
    }
    if table_exists("nodes_fts") {
        let _ = conn.execute("DROP TABLE IF EXISTS nodes_fts", []);
    }
    // Drop legacy indexes from the old schema if present.
    for idx in ["idx_nodes_type", "idx_nodes_status", "idx_edges_target"] {
        let _ = conn.execute(&format!("DROP INDEX IF EXISTS {idx}"), []);
    }
}

pub fn open(path: &Path) -> Result<Connection, String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")
        .map_err(|e| e.to_string())?;
    migrate(&conn);
    conn.execute_batch(SCHEMA).map_err(|e| e.to_string())?;
    // Migration: add digest columns to databases created before they existed.
    for col in ["signature", "detail"] {
        let _ = conn.execute(&format!("ALTER TABLE g_nodes ADD COLUMN {col} TEXT NOT NULL DEFAULT ''"), []);
    }
    Ok(conn)
}

/// Open without creating the file (for read-only commands).
pub fn open_existing(path: &Path) -> Result<Connection, String> {
    if !path.exists() {
        return Err(format!(
            "database not found: {} (run `shirube init` first)",
            path.display()
        ));
    }
    open(path)
}

/// Open the graphqlite graph store living in the same DB file.
pub fn open_graph(path: &Path) -> Result<graphqlite::Graph, String> {
    graphqlite::Graph::open(path).map_err(|e| format!("graphqlite: {e}"))
}