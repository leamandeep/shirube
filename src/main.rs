mod db;
mod commands;
mod viz;

use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "shirube", version, about = "Graph-routed memory: SQLite index over JSONL knowledge graph")]
struct Cli {
    /// Path to the SQLite database file
    #[arg(long, global = true, default_value = "graph/shirube.db")]
    db: PathBuf,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create an empty database with schema
    Init,
    /// Rebuild the SQLite index from nodes.jsonl / edges.jsonl
    Import {
        /// Nodes file (JSONL). Default: graph/nodes.jsonl
        #[arg(long, default_value = "graph/nodes.jsonl")]
        nodes: PathBuf,
        /// Edges file (JSONL). Default: graph/edges.jsonl
        #[arg(long, default_value = "graph/edges.jsonl")]
        edges: PathBuf,
        /// Skip auto-regenerating the HTML visualizer after import
        #[arg(long)]
        no_viz: bool,
        /// Override the visualizer output path (default: viz.html next to the db)
        #[arg(long)]
        viz_out: Option<PathBuf>,
    },
    /// FTS5-ranked search over id, name, summary, aliases
    Search {
        query: String,
        #[arg(short, long, default_value_t = 10)]
        limit: usize,
        /// Filter by node type (function, concept, ...)
        #[arg(long)]
        r#type: Option<String>,
    },
    /// Show one node's routing metadata as JSON
    Get { id: String },
    /// Traverse edges outward from a node (budgeted)
    Neighbors {
        id: String,
        #[arg(short, long, default_value_t = 1)]
        depth: usize,
        #[arg(short, long, default_value_t = 30)]
        limit: usize,
        /// Only these relation types (repeatable)
        #[arg(long = "relation")]
        relations: Vec<String>,
    },
    /// Shortest path between two node ids
    Path {
        from: String,
        to: String,
        #[arg(short, long, default_value_t = 6)]
        max_depth: usize,
    },
    /// Audit: orphans, broken note paths, duplicate names, missing notes
    Audit {
        /// Root dir to check `path` fields against (default: current dir)
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    /// Export all nodes as JSONL (canonical store backup)
    Export {
        #[arg(long, default_value = "graph/nodes.export.jsonl")]
        out: PathBuf,
    },
    /// God nodes: PageRank ranking over the graph store
    GodNodes {
        #[arg(short, long, default_value_t = 10)]
        limit: usize,
    },
    /// Community detection over the graph store
    Communities {
        #[arg(short, long, default_value_t = 10)]
        iterations: i32,
    },
    /// Detect cycles (strongly connected components + self-loops)
    Cycles,
    /// Raw Cypher query over the graph store
    Cypher {
        query: String,
    },
    /// Generate a self-contained interactive HTML graph visualizer
    Viz {
        #[arg(short, long, default_value = "graph/viz.html")]
        out: PathBuf,
        /// Title shown in the page header
        #[arg(short, long)]
        title: Option<String>,
    },
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Init => commands::init(&cli.db),
        Command::Import { nodes, edges, no_viz, viz_out } => {
            commands::import(&cli.db, &nodes, &edges).and_then(|_| {
                if no_viz {
                    return Ok(());
                }
                let out = viz_out.unwrap_or_else(|| viz::default_path(&cli.db));
                match viz::generate(&cli.db, &out, None) {
                    Ok(()) => Ok(()),
                    // A viz failure must not mask a successful import.
                    Err(e) => { eprintln!("warning: viz generation failed: {e}"); Ok(()) }
                }
            })
        }
        Command::Search { query, limit, r#type } => commands::search(&cli.db, &query, limit, r#type.as_deref()),
        Command::Get { id } => commands::get(&cli.db, &id),
        Command::Neighbors { id, depth, limit, relations } => commands::neighbors(&cli.db, &id, depth, limit, &relations),
        Command::Path { from, to, max_depth } => commands::path(&cli.db, &from, &to, max_depth),
        Command::Audit { root } => commands::audit(&cli.db, &root),
        Command::Export { out } => commands::export(&cli.db, &out),
        Command::GodNodes { limit } => commands::god_nodes(&cli.db, limit),
        Command::Communities { iterations } => commands::communities(&cli.db, iterations),
        Command::Cycles => commands::cycles(&cli.db),
        Command::Cypher { query } => commands::cypher(&cli.db, &query),
        Command::Viz { out, title } => viz::generate(&cli.db, &out, title.as_deref()),
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}