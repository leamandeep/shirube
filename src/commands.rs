use crate::db;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

#[derive(Debug, Deserialize)]
struct NodeRow {
    id: String,
    #[serde(default)]
    r#type: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    status: String,
    #[serde(default)]
    updated: Option<String>,
    #[serde(default)]
    signature: String,
    #[serde(default)]
    detail: String,
    #[serde(default)]
    aliases: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct EdgeRow {
    source: String,
    target: String,
    relation: String,
    #[serde(default)]
    provenance: Option<String>,
}

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

// ---------- init ----------

const ROOT_MD: &str = "# Knowledge Base Index\n\nEntry point for the graph-routed memory system.\n\n- Graph store: `graph/nodes.jsonl` + `graph/edges.jsonl` (canonical, versioned)\n- Query index: `graph/shirube.db` (rebuilt via `shirube import`)\n- Notes: add your Markdown notes and register them as nodes\n\n## Sections\n\n<!-- add project/concept/decision indexes here as the base grows -->\n";

pub fn init(path: &Path) -> Result<(), String> {
    db::open(path)?;

    // Scaffold the workspace layout. Never overwrite existing files.
    let mut created: Vec<String> = Vec::new();
    let scaffold: &[(&str, &str)] = &[
        ("graph/nodes.jsonl", ""),
        ("graph/edges.jsonl", ""),
        ("index/ROOT.md", ROOT_MD),
    ];
    for (rel, content) in scaffold {
        let rel_path = Path::new(rel);
        if let Some(parent) = rel_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        if !rel_path.exists() {
            std::fs::write(rel_path, content).map_err(|e| format!("write {rel}: {e}"))?;
            created.push(rel.to_string());
        }
    }

    println!("initialized {}", path.display());
    for c in &created {
        println!("  created {c}");
    }
    if created.is_empty() {
        println!("  workspace already scaffolded; nothing to create");
    }
    println!("next: append nodes to graph/nodes.jsonl, then run `shirube import`");
    Ok(())
}

// ---------- import ----------

pub fn import(db_path: &Path, nodes_path: &Path, edges_path: &Path) -> Result<(), String> {
    if !nodes_path.exists() {
        return Err(format!("nodes file not found: {}", nodes_path.display()));
    }
    let mut conn = db::open(db_path).map_err(err)?;
    let tx = conn.transaction().map_err(err)?;

    // Rebuild from scratch: JSONL is the canonical store.
    tx.execute("DELETE FROM g_nodes", []).map_err(err)?;
    tx.execute("DELETE FROM g_edges", []).map_err(err)?;
    tx.execute("DELETE FROM g_aliases", []).map_err(err)?;
    tx.execute("DELETE FROM g_nodes_fts", []).map_err(err)?;

    let nodes_text = std::fs::read_to_string(nodes_path)
        .map_err(|e| format!("read {}: {e}", nodes_path.display()))?;
    let mut n_nodes = 0usize;
    let mut n_edges = 0usize;
    // Collected for the graphqlite graph store (id, type, name).
    let mut graph_nodes: Vec<(String, String, String)> = Vec::new();
    // Collected for the graphqlite graph store (source, target, relation).
    let mut graph_edges: Vec<(String, String, String)> = Vec::new();

    for (i, line) in nodes_text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let node: NodeRow = serde_json::from_str(line)
            .map_err(|e| format!("{} line {}: {e}", nodes_path.display(), i + 1))?;
        tx.execute(
            "INSERT INTO g_nodes (id, type, name, summary, path, source, status, updated, signature, detail)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(id) DO UPDATE SET
               type=excluded.type, name=excluded.name, summary=excluded.summary,
               path=excluded.path, source=excluded.source, status=excluded.status,
               updated=excluded.updated, signature=excluded.signature, detail=excluded.detail",
            params![node.id, node.r#type, node.name, node.summary, node.path, node.source, node.status, node.updated, node.signature, node.detail],
        ).map_err(err)?;

        // FTS row: name + summary + aliases concatenated per node.
        let alias_text = node.aliases.join(" ");
        tx.execute(
            "INSERT INTO g_nodes_fts (id, name, summary, alias) VALUES (?1, ?2, ?3, ?4)",
            params![node.id, node.name, node.summary, alias_text],
        ).map_err(err)?;

        for alias in &node.aliases {
            tx.execute(
                "INSERT OR IGNORE INTO g_aliases (node_id, alias) VALUES (?1, ?2)",
                params![node.id, alias],
            ).map_err(err)?;
        }
        graph_nodes.push((node.id.clone(), node.r#type.clone(), node.name.clone()));
        n_nodes += 1;
    }

    if edges_path.exists() {
        let edges_text = std::fs::read_to_string(edges_path)
            .map_err(|e| format!("read {}: {e}", edges_path.display()))?;
        for (i, line) in edges_text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let edge: EdgeRow = serde_json::from_str(line)
                .map_err(|e| format!("{} line {}: {e}", edges_path.display(), i + 1))?;
            tx.execute(
                "INSERT OR IGNORE INTO g_edges (source, target, relation, provenance)
                 VALUES (?1, ?2, ?3, ?4)",
                params![edge.source, edge.target, edge.relation, edge.provenance],
            ).map_err(err)?;
            graph_edges.push((edge.source.clone(), edge.target.clone(), edge.relation.clone()));
            n_edges += 1;
        }
    }

    tx.commit().map_err(err)?;

    // Mirror into the graphqlite graph store (same DB file) so graph algorithms
    // (god-nodes, communities, cycles) run over live data. Best-effort: a graph
    // store failure must not lose the successfully rebuilt SQL index.
    match populate_graph(db_path, &graph_nodes, &graph_edges) {
        Ok(()) => println!("mirrored into graphqlite graph store"),
        Err(e) => println!("warning: graphqlite mirror skipped ({e}); SQL index is current"),
    }

    println!("imported {n_nodes} nodes, {n_edges} edges into {}", db_path.display());
    Ok(())
}

/// Clear and repopulate the graphqlite graph store from collected nodes/edges.
fn populate_graph(
    db_path: &Path,
    nodes: &[(String, String, String)],
    edges: &[(String, String, String)],
) -> Result<(), String> {
    use graphqlite::PropertyValue as P;
    let g = db::open_graph(db_path)?;
    // Wipe any prior graph data so re-import is a clean rebuild.
    let _ = g.query("MATCH (n) DETACH DELETE n");
    for (id, ty, name) in nodes {
        let props = vec![("type", P::from(ty.as_str())), ("name", P::from(name.as_str()))];
        g.upsert_node(id, props, ty).map_err(|e| e.to_string())?;
    }
    for (src, tgt, rel) in edges {
        g.upsert_edge(src, tgt, Vec::<(&str, P)>::new(), rel)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

// ---------- search ----------

pub fn search(db_path: &Path, query: &str, limit: usize, node_type: Option<&str>) -> Result<(), String> {
    let conn = db::open_existing(db_path)?;

    // Sanitize: wrap tokens in quotes so user input can't break FTS syntax.
    let fts_query: Vec<String> = query
        .split_whitespace()
        .map(|t| format!("\"{t}\""))
        .collect();
    let fts_query = fts_query.join(" OR ");

    let type_filter = node_type.map(|t| format!(" AND n.type = '{t}'")).unwrap_or_default();
    // FTS5 requires the fts table; join back to nodes for type/status.
    let sql = format!(
        "SELECT f.id, n.type, n.name, n.summary, n.path, n.status,
                bm25(g_nodes_fts) AS rank
         FROM g_nodes_fts f JOIN g_nodes n ON n.id = f.id
         WHERE g_nodes_fts MATCH ?1 {type_filter}
         ORDER BY rank
         LIMIT {limit}"
    );

    let mut stmt = conn.prepare(&sql).map_err(err)?;
    let rows = stmt
        .query_map(params![fts_query], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, f64>(6)?,
            ))
        })
        .map_err(err)?;

    let mut count = 0;
    for row in rows {
        let (id, ty, name, summary, path, status, _rank) = row.map_err(err)?;
        println!("{id} [{ty}] {name} ({status})");
        println!("  {summary}");
        if let Some(p) = path {
            println!("  note: {p}");
        }
        count += 1;
    }
    if count == 0 {
        println!("no matches for: {query}");
    }
    Ok(())
}

// ---------- get ----------

pub fn get(db_path: &Path, id: &str) -> Result<(), String> {
    let conn = db::open_existing(db_path)?;
    let mut stmt = conn
        .prepare("SELECT id, type, name, summary, path, source, status, updated, signature, detail FROM g_nodes WHERE id = ?1")
        .map_err(err)?;
    let row = stmt
        .query_row(params![id], |r| {
            Ok(serde_json::json!({
                "id": r.get::<_, String>(0)?,
                "type": r.get::<_, String>(1)?,
                "name": r.get::<_, String>(2)?,
                "summary": r.get::<_, String>(3)?,
                "path": r.get::<_, Option<String>>(4)?,
                "source": r.get::<_, Option<String>>(5)?,
                "status": r.get::<_, String>(6)?,
                "updated": r.get::<_, Option<String>>(7)?,
                "signature": r.get::<_, String>(8)?,
                "detail": r.get::<_, String>(9)?,
            }))
        })
        .map_err(|_| format!("node not found: {id}"))?;

    let mut aliases: Vec<String> = Vec::new();
    let mut asmt = conn
        .prepare("SELECT alias FROM g_aliases WHERE node_id = ?1 ORDER BY alias")
        .map_err(err)?;
    let arows = asmt
        .query_map(params![id], |r| r.get::<_, String>(0))
        .map_err(err)?;
    for a in arows {
        aliases.push(a.map_err(err)?);
    }

    let mut edges: Vec<Value> = Vec::new();
    let mut esmt = conn
        .prepare("SELECT target, relation FROM g_edges WHERE source = ?1 ORDER BY relation LIMIT 50")
        .map_err(err)?;
    let erows = esmt
        .query_map(params![id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(err)?;
    for e in erows {
        let (target, relation) = e.map_err(err)?;
        edges.push(serde_json::json!({"target": target, "relation": relation}));
    }

    let mut out = row;
    if let Some(obj) = out.as_object_mut() {
        obj.insert("aliases".into(), serde_json::json!(aliases));
        obj.insert("edges".into(), serde_json::json!(edges));
    }
    println!("{}", serde_json::to_string_pretty(&out).map_err(err)?);
    Ok(())
}

// ---------- neighbors ----------

pub fn neighbors(db_path: &Path, start: &str, depth: usize, limit: usize, relations: &[String]) -> Result<(), String> {
    let conn = db::open_existing(db_path)?;

    let relation_filter = if relations.is_empty() {
        String::new()
    } else {
        let list: Vec<String> = relations
            .iter()
            .map(|r| format!("'{}'", r.replace('\'', "''")))
            .collect();
        format!(" AND e.relation IN ({})", list.join(", "))
    };

    // Undirected traversal: follow edges in both directions.
    let sql = format!(
        "WITH RECURSIVE walk(id, depth) AS (
            SELECT ?1, 0
            UNION
            SELECT CASE WHEN w.id = e.source THEN e.target ELSE e.source END, w.depth + 1
            FROM walk w JOIN g_edges e ON (w.id = e.source OR w.id = e.target)
            WHERE w.depth < {depth} {relation_filter}
         )
         SELECT w.id, w.depth, n.type, n.name, n.summary, n.path
         FROM walk w LEFT JOIN g_nodes n ON n.id = w.id
         WHERE w.depth > 0
         ORDER BY w.depth, w.id
         LIMIT {limit}"
    );

    let mut stmt = conn.prepare(&sql).map_err(err)?;
    let rows = stmt
        .query_map(params![start], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?,
            ))
        })
        .map_err(err)?;

    let mut count = 0;
    for row in rows {
        let (id, d, ty, name, summary, path) = row.map_err(err)?;
        print!("d{d} {id}");
        if let Some(ty) = ty {
            print!(" [{ty}]");
        }
        if let Some(name) = name {
            print!(" {name}");
        }
        println!();
        if let Some(s) = summary {
            println!("    {s}");
        }
        if let Some(p) = path {
            println!("    note: {p}");
        }
        count += 1;
    }
    if count == 0 {
        println!("no neighbors within depth {depth} (or node not found: {start})");
    }
    Ok(())
}

// ---------- path ----------

pub fn path(db_path: &Path, from: &str, to: &str, max_depth: usize) -> Result<(), String> {
    let conn = db::open_existing(db_path)?;
    let sql = format!(
        "WITH RECURSIVE walk(id, path, depth) AS (
            SELECT ?1, ?1, 0
            UNION ALL
            SELECT e.target, w.path || ' -> ' || e.target, w.depth + 1
            FROM walk w JOIN g_edges e ON w.id = e.source
            WHERE w.depth < {max_depth}
              AND w.path NOT LIKE '%' || e.target || '%'
         )
         SELECT path, depth FROM walk WHERE id = ?2 ORDER BY depth LIMIT 1"
    );
    let mut stmt = conn.prepare(&sql).map_err(err)?;
    let result = stmt
        .query_row(params![from, to], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
        .ok();
    match result {
        Some((p, d)) => println!("{p}  ({d} hops)"),
        None => println!("no path from {from} to {to} within {max_depth} hops"),
    }
    Ok(())
}

// ---------- audit ----------

pub fn audit(db_path: &Path, root: &Path) -> Result<(), String> {
    let conn = db::open_existing(db_path)?;

    println!("== audit: {} ==", db_path.display());

    // 1. Nodes with a path that doesn't exist on disk.
    let mut stmt = conn
        .prepare("SELECT id, path FROM g_nodes WHERE path IS NOT NULL")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(err)?;
    let mut broken = 0;
    for row in rows {
        let (id, path) = row.map_err(err)?;
        if !root.join(&path).exists() {
            println!("[broken-path] {id}: {path} not found under {}", root.display());
            broken += 1;
        }
    }
    println!("broken paths: {broken}");

    // 2. Edges referencing nodes that don't exist.
    let mut stmt = conn
        .prepare("SELECT source, target, relation FROM g_edges
                  WHERE source NOT IN (SELECT id FROM g_nodes)
                     OR target NOT IN (SELECT id FROM g_nodes)")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))
        .map_err(err)?;
    let mut dangling = 0;
    for row in rows {
        let (s, t, rel) = row.map_err(err)?;
        println!("[dangling-edge] {s} -{rel}-> {t}");
        dangling += 1;
    }
    println!("dangling edges: {dangling}");

    // 3. Orphan nodes (no edges at all).
    let orphans: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM g_nodes n
             WHERE NOT EXISTS (SELECT 1 FROM g_edges e WHERE e.source = n.id OR e.target = n.id)",
            [],
            |r| r.get(0),
        )
        .map_err(err)?;
    if orphans > 0 {
        println!("[orphan-nodes] {orphans} nodes have no edges");
        let mut stmt = conn
            .prepare("SELECT id, name FROM g_nodes n
                      WHERE NOT EXISTS (SELECT 1 FROM g_edges e WHERE e.source = n.id OR e.target = n.id)
                      LIMIT 20")
            .map_err(err)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(err)?;
        for row in rows {
            let (id, name) = row.map_err(err)?;
            println!("  {id} ({name})");
        }
    } else {
        println!("orphan nodes: 0");
    }

    // 4. Duplicate names.
    let mut stmt = conn
        .prepare("SELECT name, COUNT(*) c, GROUP_CONCAT(id) ids FROM g_nodes
                  GROUP BY name HAVING c > 1 LIMIT 20")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))
        .map_err(err)?;
    let mut dupes = 0;
    for row in rows {
        let (name, c, ids) = row.map_err(err)?;
        println!("[duplicate-name] '{name}' x{c}: {ids}");
        dupes += 1;
    }
    println!("duplicate names: {dupes}");

    // 5. Non-current nodes.
    let stale: i64 = conn
        .query_row("SELECT COUNT(*) FROM g_nodes WHERE status != 'current'", [], |r| r.get(0))
        .map_err(err)?;
    println!("non-current nodes: {stale}");

    Ok(())
}

// ---------- export ----------

#[derive(Serialize)]
struct ExportNode {
    id: String,
    r#type: String,
    name: String,
    summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<String>,
    status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    updated: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    signature: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    detail: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    aliases: Vec<String>,
}

pub fn export(db_path: &Path, out: &Path) -> Result<(), String> {
    let conn = db::open_existing(db_path)?;
    let mut stmt = conn
        .prepare("SELECT id, type, name, summary, path, source, status, updated, signature, detail FROM g_nodes ORDER BY id")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(ExportNode {
                id: r.get(0)?,
                r#type: r.get(1)?,
                name: r.get(2)?,
                summary: r.get(3)?,
                path: r.get(4)?,
                source: r.get(5)?,
                status: r.get(6)?,
                updated: r.get(7)?,
                signature: r.get(8)?,
                detail: r.get(9)?,
                aliases: Vec::new(),
            })
        })
        .map_err(err)?;

    let mut file = std::fs::File::create(out).map_err(|e| format!("create {}: {e}", out.display()))?;
    use std::io::Write;
    let mut count = 0;
    for row in rows {
        let mut node: ExportNode = row.map_err(err)?;
        let mut aliases: Vec<String> = Vec::new();
        let mut asmt = conn
            .prepare("SELECT alias FROM g_aliases WHERE node_id = ?1")
            .map_err(err)?;
        let arows = asmt
            .query_map(params![node.id], |r| r.get::<_, String>(0))
            .map_err(err)?;
        for a in arows {
            aliases.push(a.map_err(err)?);
        }
        node.aliases = aliases;
        let line = serde_json::to_string(&node).map_err(err)?;
        writeln!(file, "{line}").map_err(err)?;
        count += 1;
    }
    println!("exported {count} nodes to {}", out.display());
    Ok(())
}
// ---------- graph algorithms (graphqlite-backed) ----------

/// God nodes: PageRank over the live graph store, highest score first.
pub fn god_nodes(db_path: &Path, limit: usize) -> Result<(), String> {
    let g = db::open_graph(db_path)?;
    let stats = g.stats().map_err(|e| e.to_string())?;
    if stats.node_count == 0 {
        println!("graph store is empty (run `shirube import` first)");
        return Ok(());
    }
    let mut ranks = g.pagerank(0.85, 20).map_err(|e| e.to_string())?;
    ranks.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    println!("god nodes (page rank, {} nodes):", stats.node_count);
    for (i, r) in ranks.iter().take(limit).enumerate() {
        println!("{:>2}. {} — {:.4}", i + 1, r.user_id.as_deref().unwrap_or(&r.node_id), r.score);
    }
    Ok(())
}

/// Community detection over the live graph store.
pub fn communities(db_path: &Path, iterations: i32) -> Result<(), String> {
    let g = db::open_graph(db_path)?;
    let stats = g.stats().map_err(|e| e.to_string())?;
    if stats.node_count == 0 {
        println!("graph store is empty (run `shirube import` first)");
        return Ok(());
    }
    let results = g.community_detection(iterations).map_err(|e| e.to_string())?;
    let mut groups: std::collections::BTreeMap<i64, Vec<String>> = std::collections::BTreeMap::new();
    for r in &results {
        groups.entry(r.community).or_default().push(r.user_id.clone().unwrap_or_else(|| r.node_id.clone()));
    }
    println!("communities ({} nodes, {} groups):", stats.node_count, groups.len());
    for (cid, members) in &groups {
        let shown: Vec<&str> = members.iter().take(10).map(|s| s.as_str()).collect();
        let more = members.len().saturating_sub(10);
        println!("  community {cid} ({} members): {}", members.len(), shown.join(", "));
        if more > 0 {
            println!("    ... and {more} more");
        }
    }
    Ok(())
}

/// Cycles: strongly connected components with >1 node, plus self-loops.
pub fn cycles(db_path: &Path) -> Result<(), String> {
    let conn = db::open_existing(db_path)?;
    let g = db::open_graph(db_path)?;
    let mut found = 0;

    let comps = g.scc().map_err(|e| e.to_string())?;
    let mut groups: std::collections::BTreeMap<i64, Vec<String>> = std::collections::BTreeMap::new();
    for r in &comps {
        groups.entry(r.component).or_default().push(r.user_id.clone().unwrap_or_else(|| r.node_id.clone()));
    }
    for (_, members) in &groups {
        if members.len() > 1 {
            println!("[cycle] {} form a strongly connected component: {}", members.len(), members.join(" -> "));
            found += 1;
        }
    }

    let mut stmt = conn
        .prepare("SELECT source, relation FROM g_edges WHERE source = target")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(err)?;
    for row in rows {
        let (src, rel) = row.map_err(err)?;
        println!("[self-loop] {src} -{rel}-> itself");
        found += 1;
    }

    if found == 0 {
        println!("no cycles detected");
    } else {
        println!("total: {found}");
    }
    Ok(())
}

/// Raw Cypher passthrough over the graph store.
pub fn cypher(db_path: &Path, query: &str) -> Result<(), String> {
    let g = db::open_graph(db_path)?;
    let result = g.query(query).map_err(|e| format!("cypher: {e}"))?;
    println!("{} row(s)", result.len());
    for row in result.iter().take(50) {
        let cols = result.columns();
        let vals: Vec<String> = cols
            .iter()
            .map(|c| row.get_value(c).map(|v| format!("{v:?}")).unwrap_or_else(|| "null".into()))
            .collect();
        println!("  {}", vals.join(" | "));
    }
    if result.len() > 50 {
        println!("  ... truncated at 50 rows");
    }
    Ok(())
}
