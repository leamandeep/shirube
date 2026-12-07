use std::path::{Path, PathBuf};

/// A node record as embedded into the visualizer.
#[derive(serde::Serialize)]
struct VizNode {
    id: String,
    #[serde(rename = "type")]
    node_type: String,
    name: String,
    summary: String,
    path: Option<String>,
    source: Option<String>,
    status: String,
    signature: String,
    detail: String,
    aliases: Vec<String>,
}

/// An edge record as embedded into the visualizer.
#[derive(serde::Serialize)]
struct VizEdge {
    source: String,
    target: String,
    relation: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    provenance: Option<String>,
}

/// Default visualizer output path: `viz.html` next to the DB file.
pub fn default_path(db_path: &Path) -> PathBuf {
    db_path
        .parent()
        .map(|p| p.join("viz.html"))
        .unwrap_or_else(|| PathBuf::from("viz.html"))
}

/// Generate a self-contained interactive HTML visualizer from the DB.
pub fn generate(db_path: &Path, out: &Path, title: Option<&str>) -> Result<(), String> {
    let conn = crate::db::open_existing(db_path)?;

    // Gather nodes.
    let mut stmt = conn
        .prepare("SELECT id, type, name, summary, path, source, status, signature, detail FROM g_nodes ORDER BY id")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(VizNode {
                id: r.get(0)?,
                node_type: r.get(1)?,
                name: r.get(2)?,
                summary: r.get(3)?,
                path: r.get(4)?,
                source: r.get(5)?,
                status: r.get(6)?,
                signature: r.get(7)?,
                detail: r.get(8)?,
                aliases: Vec::new(),
            })
        })
        .map_err(|e| e.to_string())?;
    let mut nodes: Vec<VizNode> = rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;

    // Attach aliases.
    let mut alias_map: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();
    let mut asmt = conn
        .prepare("SELECT node_id, alias FROM g_aliases ORDER BY alias")
        .map_err(|e| e.to_string())?;
    let arows = asmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| e.to_string())?;
    for row in arows {
        let (nid, alias) = row.map_err(|e| e.to_string())?;
        alias_map.entry(nid).or_default().push(alias);
    }
    for node in nodes.iter_mut() {
        if let Some(aliases) = alias_map.get(&node.id) {
            node.aliases = aliases.clone();
        }
    }

    // Gather edges.
    let mut estmt = conn
        .prepare("SELECT source, target, relation, provenance FROM g_edges ORDER BY source, relation, target")
        .map_err(|e| e.to_string())?;
    let edges: Vec<VizEdge> = estmt
        .query_map([], |r| {
            Ok(VizEdge {
                source: r.get(0)?,
                target: r.get(1)?,
                relation: r.get(2)?,
                provenance: r.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    // Serialize and embed safely (escape "</" so it can't close the script tag).
    let mut json = serde_json::to_string(&serde_json::json!({
        "nodes": nodes,
        "edges": edges,
    }))
    .map_err(|e| e.to_string())?;
    json = json.replace("</", "<\\/");

    let title = title
        .map(|t| t.to_string())
        .unwrap_or_else(|| {
            db_path
                .parent()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "shirube".into())
        });

    let html = HTML_TEMPLATE.replace("__TITLE__", &html_escape(&title)).replace("__GRAPH_DATA__", &json);

    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(out, html).map_err(|e| format!("write {}: {e}", out.display()))?;

    println!(
        "wrote {} ({} nodes, {} edges)",
        out.display(),
        nodes.len(),
        edges.len()
    );
    Ok(())
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
/// The self-contained HTML template. Placeholder `__GRAPH_DATA__` is replaced
/// with the embedded JSON; `__TITLE__` with the page title.
/// Design spec: DESIGN.md (daisyUI 5 + Tailwind browser + D3 7).
const HTML_TEMPLATE: &str = r##"<!DOCTYPE html>
<html lang="en" data-theme="wireframe">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>shirube — __TITLE__</title>
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link href="https://fonts.googleapis.com/css2?family=Archivo:wdth,wght@100..125,400..800&family=JetBrains+Mono:wght@400;500;600&display=swap" rel="stylesheet">
<link rel="stylesheet" href="https://cdn.jsdelivr.net/npm/daisyui@5.8.2/daisyui.css">
<link rel="stylesheet" href="https://cdn.jsdelivr.net/npm/daisyui@5.8.2/themes.css">
<script src="https://cdn.jsdelivr.net/npm/@tailwindcss/browser@4.3.5"></script>
<script src="https://cdn.jsdelivr.net/npm/d3@7.9.0/dist/d3.min.js"></script>
<style>
  :root{
    --font-sans:"Archivo",ui-sans-serif,system-ui,sans-serif;
    --font-mono:"JetBrains Mono",ui-monospace,Menlo,Consolas,monospace;
  }
  /* Graph color tokens (DESIGN.md §3.1). Node shapes carry the same information,
     so colour never has to work alone (§1.5). */
  [data-theme="wireframe"]{
    --g-fn: var(--color-info);
    --g-file: var(--color-warning);
    --g-concept: var(--color-success);
    --g-class: oklch(55% .17 295);
    --g-decision: oklch(58% .18 350);
    --g-document: color-mix(in oklch, var(--color-base-content) 55%, transparent);
    --g-project: var(--color-base-content);
    --g-module: oklch(58% .16 52);
    --g-dataset: oklch(58% .12 205);
    --g-milestone: oklch(56% .14 122);
    --g-calls: var(--color-info);
    --g-uses: color-mix(in oklch, var(--color-base-content) 70%, transparent);
    --g-consumes: var(--color-warning);
    --g-produces: oklch(60% .12 190);
    --g-implements: var(--color-success);
    --g-depends: color-mix(in oklch, var(--color-base-content) 55%, transparent);
    --g-related: color-mix(in oklch, var(--color-base-content) 30%, transparent);
    --g-documents: color-mix(in oklch, var(--color-base-content) 42%, transparent);
    --g-contains: color-mix(in oklch, var(--color-base-content) 16%, transparent);
    --g-grid: color-mix(in oklch, var(--color-base-content) 9%, transparent);
    --g-x1: var(--color-error);
    --g-x2: var(--color-warning);
    --g-orbit: color-mix(in oklch, var(--color-base-content) 20%, transparent);
  }
  [data-theme="black"]{
    --g-fn: color-mix(in oklch, var(--color-info) 68%, white);
    --g-file: var(--color-warning);
    --g-concept: color-mix(in oklch, var(--color-success) 82%, white);
    --g-class: oklch(76% .14 295);
    --g-decision: oklch(76% .15 350);
    --g-document: color-mix(in oklch, var(--color-base-content) 60%, transparent);
    --g-project: var(--color-base-content);
    --g-module: oklch(78% .14 52);
    --g-dataset: oklch(78% .11 205);
    --g-milestone: oklch(80% .13 122);
    --g-calls: color-mix(in oklch, var(--color-info) 68%, white);
    --g-uses: color-mix(in oklch, var(--color-base-content) 72%, transparent);
    /* warning is bright yellow on black, so consumes moves to error (§3.1). */
    --g-consumes: var(--color-error);
    --g-produces: oklch(78% .11 190);
    --g-implements: color-mix(in oklch, var(--color-success) 82%, white);
    --g-depends: color-mix(in oklch, var(--color-base-content) 58%, transparent);
    --g-related: color-mix(in oklch, var(--color-base-content) 32%, transparent);
    --g-documents: color-mix(in oklch, var(--color-base-content) 40%, transparent);
    --g-contains: color-mix(in oklch, var(--color-base-content) 18%, transparent);
    --g-grid: color-mix(in oklch, var(--color-base-content) 8%, transparent);
    --g-x1: var(--color-error);
    --g-x2: var(--color-warning);
    --g-orbit: color-mix(in oklch, var(--color-base-content) 26%, transparent);
  }
  html,body{height:100%;margin:0}
  body{font-family:var(--font-sans);overflow:hidden}
  .mono,code,kbd,pre{font-family:var(--font-mono)}
  /* Canvas: base-200/40 with a 1px dot grid every 24px (§3.2). */
  #canvas{
    background-color:color-mix(in oklch, var(--color-base-200) 40%, transparent);
    background-image:radial-gradient(circle, var(--g-grid) 1px, transparent 1.6px);
    background-size:24px 24px;
  }
  .anim{transition:opacity .15s, stroke-width .15s, stroke .15s, fill .15s}
  @media (prefers-reduced-motion:reduce){.anim,#drawer,.elabel{transition:none!important}}
  /* Label halo so text stays readable over edges (§4). */
  .nlabel{paint-order:stroke;stroke:var(--color-base-100);stroke-width:4px;stroke-linejoin:round}
  .elabel-halo{paint-order:stroke;stroke:var(--color-base-100);stroke-width:4px;stroke-linejoin:round}
  /* Function and unstyled-type labels stay hidden below zoom 1.15 (§7). */
  .small-labels .lbl-dense{display:none}
  .small-labels .lbl-dense.hot,.small-labels .lbl-dense.sel,.small-labels .lbl-dense.hit{display:block}
  /* Edge relation labels hidden until highlighted (§5). */
  .elabel{display:none}
  .elabel.show{display:block}
  /* Drawer slide (§9.4). */
  #drawer{transform:translateX(100%);transition:transform .2s}
  #drawer.open{transform:translateX(0)}
  .node{cursor:pointer}
  svg{display:block}
  .glyph{display:inline-block;vertical-align:-2px;flex:none}
  /* Orbit guides and cluster wedges (§6.5). */
  #orbit circle{fill:none;stroke:var(--g-orbit);stroke-width:1px;stroke-dasharray:3 6}
  #orbit line{stroke:var(--g-orbit);stroke-width:1px}
  .wedge{fill:var(--color-base-content);stroke:none;fill-opacity:0;transition:fill-opacity .2s}
  #orbit .ray{stroke:var(--g-grid);stroke-width:1px}
  @media (prefers-reduced-motion:reduce){.wedge{transition:none}}
</style>
</head>
<body class="bg-base-100 text-base-content">

  <!-- Navbar (§9.1) -->
  <nav class="navbar fixed top-0 inset-x-0 h-14 bg-base-100 border-b border-base-300 z-30 px-3 gap-3">
    <div class="flex items-baseline gap-1.5 shrink-0 select-none">
      <span class="text-[17px] font-extrabold" style="font-stretch:115%">shirube</span>
      <span class="text-[13px] font-medium opacity-50">graph</span>
    </div>
    <span id="stats" class="mono text-xs opacity-50 shrink-0"></span>
    <div class="flex-1"></div>
    <div class="relative shrink-0">
      <input id="search" type="search" placeholder="Search nodes…" autocomplete="off"
             class="input input-sm w-72 pr-9">
      <kbd class="kbd kbd-xs absolute right-2 top-1/2 -translate-y-1/2 opacity-60">/</kbd>
    </div>
    <div id="typeFilter" class="join shrink-0 max-xl:hidden"></div>
    <div id="typeDropdown" class="dropdown dropdown-end shrink-0 hidden xl:flex">
      <label id="typeDropTrigger" class="btn btn-sm" tabindex="0" role="button">
        <span id="typeDropLabel">Types</span>
        <svg class="h-3 w-3 opacity-60" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true"><path d="M5.5 7.5 10 12l4.5-4.5z"/></svg>
      </label>
      <ul id="typeDropList" tabindex="0" class="dropdown-content menu bg-base-100 border border-base-300 rounded-box w-56 p-1 shadow-lg z-30"></ul>
    </div>
    <div id="layoutMode" class="join shrink-0" role="group" aria-label="Layout mode">
      <button class="btn btn-sm join-item" data-mode="orbit" title="Containment rings: the container at the centre, what it contains on the orbit, each group's members around it">Orbit</button>
      <button class="btn btn-sm join-item" data-mode="free" title="Free-floating force layout">Free</button>
    </div>
    <button id="fitBtn" class="btn btn-sm shrink-0">Fit</button>
    <label class="swap swap-rotate shrink-0" title="Toggle theme">
      <input type="checkbox" id="themeToggle">
      <svg class="swap-on h-5 w-5" fill="currentColor" viewBox="0 0 24 24"><path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/></svg>
      <svg class="swap-off h-5 w-5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" viewBox="0 0 24 24"><circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M4.9 4.9l1.4 1.4m11.4 11.4 1.4 1.4M2 12h2m16 0h2M4.9 19.1l1.4-1.4m11.4-11.4 1.4-1.4"/></svg>
    </label>
  </nav>

  <!-- Graph canvas -->
  <div id="canvas" class="absolute inset-0 top-14">
    <svg id="graph" class="w-full h-full"></svg>
  </div>

  <!-- Legend (§9.2) -->
  <div id="legend" class="card card-sm bg-base-100 border border-base-300 fixed bottom-4 left-4 w-60 z-20 p-3"></div>

  <!-- Hover card (§9.3) -->
  <div id="hoverCard" class="card card-sm w-72 shadow-lg bg-base-100 border border-base-300 fixed z-40 hidden pointer-events-none p-3"></div>

  <!-- Detail drawer (§9.4) -->
  <aside id="drawer" class="fixed top-0 right-0 bottom-0 w-[380px] bg-base-100 border-l border-base-300 shadow-xl z-30 overflow-y-auto">
    <div id="drawerBody"></div>
  </aside>

  <!-- Hint (§9.5) -->
  <div id="hint" class="fixed bottom-3 right-3 mono text-[11px] opacity-40 z-20 pointer-events-none select-none">hover to trace · click to pin · drag nodes · esc to clear</div>

<script>
const DATA = __GRAPH_DATA__;

/* ---------- helpers ---------- */
const esc = s => String(s==null?'':s).replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));

/* ---------- theme (§3) ----------
   A snapshot link can pin the look it was taken in: ?theme=black|wireframe. */
const params = new URLSearchParams(location.search);
const themeToggle = document.getElementById('themeToggle');
function applyTheme(t){
  document.documentElement.setAttribute('data-theme', t);
  try { localStorage.setItem('shirube-theme', t); } catch(e){}
  themeToggle.checked = (t === 'black');
}
applyTheme((function(){
  const q = params.get('theme');
  if (q === 'black' || q === 'wireframe') return q;
  try { const s = localStorage.getItem('shirube-theme'); if (s) return s; } catch(e){}
  return matchMedia('(prefers-color-scheme: dark)').matches ? 'black' : 'wireframe';
})());
themeToggle.addEventListener('change', () => applyTheme(themeToggle.checked ? 'black' : 'wireframe'));

/* ---------- relation styling (§5, §10) ---------- */
const REL_COLOR = { calls:'--g-calls', uses:'--g-uses', depends_on:'--g-depends',
                    consumes:'--g-consumes', produces:'--g-produces',
                    implements:'--g-implements', derived_from:'--g-uses',
                    decided_because:'--g-decision', documents:'--g-documents',
                    related_to:'--g-related', contains:'--g-contains' };
const DASH      = { derived_from:'6 3', decided_because:'5 4', documents:'5 4',
                    related_to:'1 4', contains:'2 3' };
const NO_ARROW  = new Set(['related_to', 'contains']);
const CONTAINS  = new Set(['contains']);
const relColor  = r => 'var(' + (REL_COLOR[r] || '--g-x2') + ')';
const relDash   = r => DASH[r] || null;
const relWidth  = r => (r === 'related_to' || CONTAINS.has(r)) ? 1.2 : 1.5;

/* ---------- node encodings: shape and hue (§4, §10) ----------
   Each known type has its own shape or hue, so no two share both. A type outside
   the palette is a circle in a fallback hue with a dashed outline, labelled like a
   function — the dash reads as "this type is not styled yet". */
const TYPE_COLOR = { project:'--g-project', file:'--g-file', module:'--g-module', class:'--g-class',
                     function:'--g-fn', concept:'--g-concept', decision:'--g-decision',
                     document:'--g-document', dataset:'--g-dataset', milestone:'--g-milestone' };
const R = { project:16, file:12, module:13, concept:11, class:9, decision:10, document:10,
            dataset:10, milestone:10 };
const FALLBACK_TOKENS = ['--g-x1', '--g-x2'];
const typeToken = new Map(Object.entries(TYPE_COLOR));
const isMono = n => n.type==='function' || n.type==='class';
/* A hub with no entry of its own behaves like a file (§6.1), so it keeps its name.
   Everything else outside the palette, plus every function, waits for zoom (§7). */
const isDense = n => n.type==='function' || (!TYPE_COLOR[n.type] && !isHub(n));

/* One path for the canvas, the legend, the chips and the drawer (§4). */
function shapeD(type, r){
  switch (type){
    case 'concept':  return `M0 ${-r}L${r} 0L0 ${r}L${-r} 0Z`;
    case 'class':    { const s = r*.85; return `M${-s} ${-s}H${s}V${s}H${-s}Z`; }
    case 'decision': return d3.range(6).map(i => { const a = Math.PI/3*i;
                        return (i?'L':'M') + r*Math.cos(a) + ' ' + r*Math.sin(a); }).join('') + 'Z';
    case 'document': { const w = r*.75, h = r, f = r*.4;
                        return `M${-w} ${-h}H${w-f}L${w} ${-h+f}V${h}H${-w}Z`; }
    case 'module':   return `M0 ${-r}L${r*.9} ${r*.72}L${-r*.9} ${r*.72}Z`;
    case 'dataset':  return d3.range(5).map(i => { const a = Math.PI*2/5*i - Math.PI/2;
                        return (i?'L':'M') + r*Math.cos(a) + ' ' + r*Math.sin(a); }).join('') + 'Z';
    case 'milestone': return d3.range(8).map(i => { const a = Math.PI/4*i - Math.PI/2, rr = i%2 ? r*.42 : r;
                        return (i?'L':'M') + rr*Math.cos(a) + ' ' + rr*Math.sin(a); }).join('') + 'Z';
    default:         return `M${-r} 0A${r} ${r} 0 1 0 ${r} 0A${r} ${r} 0 1 0 ${-r} 0`;
  }
}

/* Label typography and offset, per type (§4). */
const LABEL = {
  project:  { font:'var(--font-sans)', weight:750, size:'15px',   dy:36        },
  file:     { font:'var(--font-sans)', weight:650, size:'13.5px', dy:30        },
  class:    { font:'var(--font-mono)', weight:600, size:'12.5px', dy:n => n.r+16 },
  concept:  { font:'var(--font-sans)', weight:650, size:'13px',   dy:28        },
  decision: { font:'var(--font-sans)', weight:650, size:'13px',   dy:n => n.r+16 },
  document: { font:'var(--font-sans)', weight:650, size:'13px',   dy:n => n.r+16 },
  module:   { font:'var(--font-sans)', weight:650, size:'13.5px', dy:n => n.r+18 },
  dataset:  { font:'var(--font-mono)', weight:600, size:'12.5px', dy:n => n.r+16 },
  milestone:{ font:'var(--font-sans)', weight:650, size:'13px',   dy:n => n.r+16 },
};
const LABEL_DEFAULT = { font:'var(--font-mono)', weight:400, size:'12.5px', dy:n => n.r+15 };
const labelStyle = n => LABEL[n.type] || (isHub(n) ? LABEL.file : LABEL_DEFAULT);   // hubs read as files (§6.1)

/* Shape icon at the size a list or chip needs; the canvas uses the same `shapeD`. */
function typeIcon(type, size){
  const r = size*0.42, styled = !!TYPE_COLOR[type];
  const stroke = styled ? ' stroke="var(--color-base-100)" stroke-width="1.4"' : '';
  return '<svg class="glyph" width="'+size+'" height="'+size+'" viewBox="'+(-size/2)+' '+(-size/2)+' '+size+' '+size+'">'
       + '<path d="'+shapeD(type, r)+'" fill="'+typeColor(type)+'"'+stroke+' stroke-linejoin="round"/></svg>';
}

/* ---------- data model ---------- */
const nodes = DATA.nodes.map(n => ({ ...n, degree:0, children:[], parent:null, alsoIn:[] }));
const byId  = new Map(nodes.map(n => [n.id, n]));
/* used_by is uses seen from the other side: flip it, then keep one edge per
   source, target and relation. Counts and the legend use the result (§5.1). */
const seenEdge = new Set();
const edges = [];
for (const e of DATA.edges){
  let s = byId.get(e.source), t = byId.get(e.target), relation = e.relation;
  if (!s || !t) continue;                        // drop missing endpoints (§10)
  if (relation === 'used_by'){ const x = s; s = t; t = x; relation = 'uses'; }
  const key = s.id + '|' + t.id + '|' + relation;
  if (seenEdge.has(key)) continue;
  seenEdge.add(key);
  edges.push({ relation, provenance:e.provenance, source:s, target:t });
}
for (const e of edges) if (!CONTAINS.has(e.relation)){ e.source.degree++; e.target.degree++; }
/* Only the first contains edge makes a parent, so a re-export file cannot steal a
   class from the file that defines it. Later ones stay drawn, and show as
   "Also contained by" in the drawer (§6.1). */
for (const e of edges){
  if (!CONTAINS.has(e.relation)) continue;
  if (!e.target.parent){ e.source.children.push(e.target); e.target.parent = e.source; }
  else if (e.source !== e.target.parent && !e.target.alsoIn.includes(e.source)) e.target.alsoIn.push(e.source);
}
/* A group is the highest ancestor below a project, so each file stays its own
   cluster (§6.1). */
function groupOf(n){ let c = n; while (c.parent && c.parent.type !== 'project') c = c.parent; return c; }
for (const n of nodes) n.group = groupOf(n);
/* A hub contains something, or is a file or a project (§6.1). */
const isHub = n => n.children.length > 0 || n.type === 'file' || n.type === 'project';
const radiusOf = n => (isHub(n) && !R[n.type]) ? 12
                     : (R[n.type] ?? 6 + Math.min(n.degree, 4) * 0.8);
for (const n of nodes) n.r = radiusOf(n);

const relations = [...new Set(edges.map(e => e.relation))];
const typesPresent = [...new Set(nodes.map(n => n.type))].sort();
/* Types outside the palette take the next fallback hue, in a stable order (§10). */
for (const [i,t] of typesPresent.filter(t => !typeToken.has(t)).entries())
  typeToken.set(t, FALLBACK_TOKENS[i % FALLBACK_TOKENS.length]);
const typeColor = t => 'var(' + typeToken.get(t) + ')';
/* Legend and filter order: the known types first, then anything else A–Z (§9.2). */
const TYPE_ORDER = ['project','module','file','class','function','concept','decision','document','dataset','milestone'];
const typesListed = [...TYPE_ORDER.filter(t => typesPresent.includes(t)),
                     ...typesPresent.filter(t => !TYPE_ORDER.includes(t))];
const relationsListed = [...relations.filter(r => !CONTAINS.has(r)), ...relations.filter(r => CONTAINS.has(r))];
const containLinks = edges.filter(e => CONTAINS.has(e.relation) && e.target.parent === e.source);  // layout only (§6.1)
const relLinks     = edges.filter(e => !CONTAINS.has(e.relation));

/* ---------- rank layering over group graph, excl. contains (§6.1) ---------- */
const groups = [...new Set(nodes.map(n => n.group))];
const preds = new Map(groups.map(g => [g, []]));
const succs = new Map(groups.map(g => [g, []]));
for (const e of edges){
  if (CONTAINS.has(e.relation)) continue;
  const a = e.source.group, b = e.target.group;
  if (a !== b){ succs.get(a).push(b); preds.get(b).push(a); }
}
const rank = new Map();
function computeRank(g, stack){
  if (rank.has(g)) return rank.get(g);
  if (stack.has(g)) return 0;                 // cycle guard
  stack.add(g);
  let r = 0;
  const ps = preds.get(g);
  if (ps.length) r = 1 + Math.max(...ps.map(p => computeRank(p, stack)));
  stack.delete(g);
  rank.set(g, r);
  return r;
}
for (const g of groups) computeRank(g, new Set());
const rankValues = [...new Set(rank.values())].sort((a,b)=>a-b);
const rankIndex = new Map(rankValues.map((v,i)=>[v,i]));

/* ---------- seeded start positions (§6.2) ---------- */
const rnd = d3.randomLcg(42);
for (const n of nodes){
  if (n.type === 'project'){ n.x = 0; n.y = 0; continue; }        // projects start at the centre
  n.x = (rankIndex.get(rank.get(n.group)) || 0) * 260 + (rnd()-.5)*120;
  n.y = (rnd()-.5)*360;
}

/* ---------- force simulation (§6.3) — the free layout ---------- */
const collideRadius = n => n.type==='function' ? Math.max(24, n.name.length*4.3)
                         : n.type==='class'     ? Math.max(30, n.name.length*4.6)
                         : Math.max(42, n.name.length*5);
const chargeStrength = n => n.type==='project' ? -1600
                        : (isHub(n) || n.type==='concept') ? -1100
                        : (n.type==='class' || n.type==='decision' || n.type==='document') ? -600
                        : -220;
const fromProject = e => e.source.type === 'project';
const sim = d3.forceSimulation(nodes)
  .randomSource(rnd)
  .alphaDecay(0.02)
  .force('contain', d3.forceLink(containLinks)
    .distance(e => fromProject(e) ? 260 : 70 + Math.min(e.source.children.length,12)*7)
    .strength(e => fromProject(e) ? 0.3 : 0.9))                 // weak project spokes let files spread
  .force('rel', d3.forceLink(relLinks).distance(190).strength(0.025))
  .force('charge', d3.forceManyBody().distanceMax(520).strength(chargeStrength))
  .force('collide', d3.forceCollide().radius(collideRadius).strength(1).iterations(2))
  .force('x', d3.forceX(0).strength(0.025))
  .force('y', d3.forceY(0).strength(0.04));
sim.stop();
if (nodes.length) sim.tick(900);              // settle before first draw
for (const n of nodes){ n.freeX = n.x; n.freeY = n.y; }   // cached, so free mode is identical on every load

/* ---------- orbit layout (§6.5) — the default view ----------
   Containment decides the rings: the project sits at the centre, everything one
   level out sits on the orbit around it, and each group's children orbit their
   parent. Cluster order comes from a seriation over the group graph, so linked
   clusters land side by side. No randomness: the view is the same on every load. */
const coreNodes = nodes.filter(n => n.type === 'project' && !n.parent);
const core = coreNodes.length === 1 ? coreNodes[0] : null;
const ringNodes = [...new Set(core ? [...core.children, ...groups] : groups)].filter(n => n !== core);
for (const n of nodes) n.children.sort((a,b) => (a.name||a.id).localeCompare(b.name||b.id));

const weightMemo = new Map();
function weightOf(n){
  if (weightMemo.has(n)) return weightMemo.get(n);
  weightMemo.set(n, 1);                                  // placeholder, breaks cycles
  let w = 0;
  for (const c of n.children) w += weightOf(c);
  w = Math.max(1, w);
  weightMemo.set(n, w);
  return w;
}
/* Clusters take a share of the ring in proportion to what they need (below). */

const clusterAffinity = new Map(ringNodes.map(r => [r, new Map()]));
for (const e of relLinks){
  const a = e.source.group, b = e.target.group;
  if (a === b || !clusterAffinity.has(a) || !clusterAffinity.has(b)) continue;
  clusterAffinity.get(a).set(b, (clusterAffinity.get(a).get(b)||0) + 1);
  clusterAffinity.get(b).set(a, (clusterAffinity.get(b).get(a)||0) + 1);
}
const ordered = [];
{
  const rest = new Set(ringNodes);
  let seed = null, seedW = -1;
  for (const r of rest){ const w = weightOf(r); if (w > seedW){ seed = r; seedW = w; } }
  if (seed){ ordered.push(seed); rest.delete(seed); }
  while (rest.size){
    let best = null, bestScore = -1, bestW = -1;
    for (const c of rest){
      let s = 0;
      for (const p of ordered) s += (clusterAffinity.get(c).get(p) || 0);
      const w = weightOf(c);
      if (s > bestScore || (s === bestScore && w > bestW)){ best = c; bestScore = s; bestW = w; }
    }
    if (!best) break;
    ordered.push(best); rest.delete(best);
  }
}
const PAD_ANGLE = 0.05;                                   // slack between neighbouring clusters
const clusters = ordered.map(node => ({ node, mid:0, a0:0, a1:0, span:0, orbitR:110, wedge:null }));
const clusterOf = new Map();                              // node -> its cluster (for wedge highlighting)
let ORBIT_R = 320;

function sectorPath(a0, a1, r0, r1){
  const pt = (r,a) => (r*Math.cos(a)).toFixed(2)+','+(r*Math.sin(a)).toFixed(2);
  const big = (a1-a0) > Math.PI ? 1 : 0;
  return 'M'+pt(r0,a0)+'L'+pt(r1,a0)+'A'+r1+','+r1+' 0 '+big+' 1 '+pt(r1,a1)
       + 'L'+pt(r0,a1)+'A'+r0+','+r0+' 0 '+big+' 0 '+pt(r0,a0)+'Z';
}
/* A member orbit is wide enough to sit around its parent, not in a thin fan. */
const orbitRadiusFor = count => Math.max(84, Math.min(170, 48 + 13*Math.min(count,10)));
/* How much of the ring a cluster needs: its label, or the disc its members orbit in. */
function clusterAngleNeed(c, R){
  const label = (50 + (c.node.name||'').length*9) / R;
  const kids = c.node.children.length;
  const disc = kids ? 2*Math.asin(Math.min(0.42, (orbitRadiusFor(kids) + 34) / R)) : 0;
  return Math.max(label, disc, 0.07);
}

function orbitChildren(n, outAngle, wedge, depth, cluster){
  const kids = n.children;
  if (!kids.length) return;
  const baseR = orbitRadiusFor(kids.length) * (depth ? 0.85 : 1);
  const bands = Math.min(3, Math.ceil(kids.length/9));
  for (let b=0;b<bands;b++){
    const chunk = kids.slice(Math.floor(kids.length*b/bands), Math.floor(kids.length*(b+1)/bands));
    if (!chunk.length) continue;
    const rr = baseR * (1 + b*0.62);
    const span = Math.min(Math.PI*1.9, Math.max(Math.PI*0.7, wedge*1.1) + (chunk.length-1)*0.14);
    chunk.forEach((k,j) => {
      const t = outAngle - span/2 + span*(j+0.5)/chunk.length;
      k.ox = n.ox + Math.cos(t)*rr;
      k.oy = n.oy + Math.sin(t)*rr;
      if (cluster) clusterOf.set(k, cluster);
      orbitChildren(k, t, span/chunk.length, depth+1, cluster);
    });
  }
}

function computeOrbit(){
  const gap = clusters.length > 1 ? PAD_ANGLE : 0;
  const usable = 2*Math.PI - gap*clusters.length;
  for (let i=0;i<6;i++){                                  // grow the ring until every cluster fits
    const need = clusters.reduce((s,c) => s + clusterAngleNeed(c, ORBIT_R), 0);
    if (need <= usable) break;
    ORBIT_R *= need/usable;
  }
  for (let i=0;i<12;i++){                                 // and pull it in when the graph is sparse
    if (ORBIT_R <= 210) break;
    const need = clusters.reduce((s,c) => s + clusterAngleNeed(c, ORBIT_R), 0) + gap*clusters.length;
    if (need > usable*0.7) break;
    ORBIT_R = Math.max(210, ORBIT_R * need/(usable*0.7));
  }
  ORBIT_R = Math.max(ORBIT_R, 200);
  const needs = clusters.map(c => clusterAngleNeed(c, ORBIT_R));
  const total = needs.reduce((x,y) => x+y, 0) || 1;
  let a = -Math.PI/2;                                     // the first cluster opens at the top
  clusters.forEach((c,i) => {
    c.span = Math.max(0.14, usable * needs[i]/total);
    c.a0 = a + gap/2; c.a1 = a + c.span - gap/2; c.mid = (c.a0 + c.a1)/2;
    a += c.span + gap;
  });
  for (const c of clusters){
    c.node.ox = Math.cos(c.mid)*ORBIT_R;
    c.node.oy = Math.sin(c.mid)*ORBIT_R;
    c.orbitR = orbitRadiusFor(c.node.children.length);
    c.wedge = sectorPath(c.a0, c.a1, core ? core.r + 20 : ORBIT_R*0.52, ORBIT_R + c.orbitR + 26);
    clusterOf.set(c.node, c);
    orbitChildren(c.node, c.mid, c.span, 0, c);
  }
}

/* Ring rotation: dragging spins the orbit instead of displacing one node, so a
   cluster always stays intact. */
let ringRotation = 0;
function applyOrbit(){
  const s = Math.sin(ringRotation), c = Math.cos(ringRotation);
  for (const n of nodes){
    if (n === core){ n.tx = 0; n.ty = 0; n.angle = 0; continue; }
    if (n.ox == null){ n.ox = 0; n.oy = 0; }
    n.tx = n.ox*c - n.oy*s;
    n.ty = n.ox*s + n.oy*c;
    n.angle = Math.atan2(n.oy, n.ox) + ringRotation;
  }
  if (orbitLayer) orbitLayer.attr('transform', 'rotate(' + (ringRotation*180/Math.PI).toFixed(3) + ')');
}

/* ---------- SVG scaffolding ---------- */
const svg = d3.select('#graph');
const svgEl = svg.node();
const defs = svg.append('defs');
const root = svg.append('g').attr('class','root');
const orbitLayer = root.append('g').attr('id','orbit');
const edgeLayer = root.append('g');
const nodeLayer = root.append('g');

/* Orbit guides and cluster wedges (§6.5). Drawn in unrotated coordinates; the
   whole layer spins when the orbit is dragged. */
computeOrbit();
applyOrbit();
const ringGuide = orbitLayer.append('circle').attr('r', ORBIT_R);
if (core) orbitLayer.append('circle').attr('r', core.r + 20);
if (clusters.length > 1){                                  // small ticks mark the cluster boundaries
  for (const c of clusters){
    const t = c.a0 - PAD_ANGLE/2, ct = Math.cos(t), st = Math.sin(t);
    orbitLayer.append('line').attr('class','ray')
      .attr('x1', ct*(ORBIT_R-22)).attr('y1', st*(ORBIT_R-22))
      .attr('x2', ct*(ORBIT_R+22)).attr('y2', st*(ORBIT_R+22));
  }
}
const wedgeSel = orbitLayer.selectAll('path.wedge').data(clusters).join('path')
  .attr('class','wedge')
  .attr('d', c => c.wedge);

function markerId(rel){ return 'arrow-' + rel.replace(/[^a-zA-Z0-9_-]/g,'_'); }
for (const rel of relations){
  if (NO_ARROW.has(rel)) continue;            // contains and related_to have no arrow (§5)
  defs.append('marker')
    .attr('id', markerId(rel))
    .attr('viewBox','0 0 10 10')
    .attr('refX', 8.5).attr('refY', 5)
    .attr('markerWidth', 7).attr('markerHeight', 7)
    .attr('orient','auto-start-reverse')
    .append('path')
    .attr('d','M 0 0 L 10 5 L 0 10 z')
    .style('fill', relColor(rel));
}

/* ---------- edges ---------- */
const edgeSel = edgeLayer.selectAll('path.edge').data(edges).join('path')
  .attr('class','edge anim')
  .attr('fill','none')
  .style('stroke', e => relColor(e.relation))
  .style('stroke-width', e => relWidth(e.relation))
  .style('stroke-opacity', 0.8)
  .style('stroke-dasharray', e => relDash(e.relation))
  .attr('marker-end', e => NO_ARROW.has(e.relation) ? null : 'url(#'+markerId(e.relation)+')');

const edgeLabelSel = edgeLayer.selectAll('text.elabel').data(relLinks).join('text')
  .attr('class','elabel elabel-halo mono')
  .attr('text-anchor','middle')
  .style('font-size','11.5px').style('font-weight',500)
  .style('fill', e => relColor(e.relation))
  .text(e => e.relation);

/* ---------- nodes ---------- */
const nodeSel = nodeLayer.selectAll('g.node').data(nodes).join('g').attr('class','node');

nodeSel.each(function(n){
  const g = d3.select(this);
  const styled = !!TYPE_COLOR[n.type];
  g.append('path').attr('class','glyph-shape anim')
    .attr('d', shapeD(n.type, n.r))
    .style('fill', typeColor(n.type))
    .style('stroke','var(--color-base-100)')
    .style('stroke-width', (n.type==='file'||n.type==='project') ? '3px' : '2px')
    .style('stroke-linejoin','round');
  if (!styled) g.select('.glyph-shape').style('stroke-dasharray','3 2');   // unstyled type (§10)
  if (n.type === 'project')                                       // the core keeps an outer ring (§4)
    g.append('circle').attr('r', n.r + 5).attr('fill','none')
     .style('stroke', typeColor(n.type)).style('stroke-width','1.5px');
  const ringR = n.type==='project' ? n.r + 10 : (n.type==='file' ? 18 : n.r + 5);
  g.append('circle').attr('class','ring anim')
    .attr('r', ringR)
    .attr('fill','none')
    .style('stroke','var(--color-base-content)').style('stroke-width','2px')
    .style('opacity', 0);
});

nodeSel.each(function(n){
  const g = d3.select(this);
  const ls = labelStyle(n);
  const label = g.append('text')
    .attr('class','nlabel' + (isDense(n) ? ' lbl-dense' : ''))
    .attr('text-anchor','middle')
    .style('font-family', ls.font)
    .style('font-weight', ls.weight)
    .style('font-size', ls.size)
    .style('fill','var(--color-base-content)')
    .text(n.name || n.id);
  label.attr('y', typeof ls.dy === 'function' ? ls.dy(n) : ls.dy);
});

/* ---------- geometry ---------- */
function edgePath(e){
  const a = e.source, b = e.target;
  const dx = b.x-a.x, dy = b.y-a.y;
  const len = Math.hypot(dx,dy) || 1;
  const ux = dx/len, uy = dy/len;
  if (CONTAINS.has(e.relation)){
    const aR = a.r+2, bR = b.r+2;
    return 'M'+(a.x+ux*aR)+','+(a.y+uy*aR)+'L'+(b.x-ux*bR)+','+(b.y-uy*bR);
  }
  const px = -uy, py = ux;
  const off = 0.14*len;
  const mx = (a.x+b.x)/2 + px*off, my = (a.y+b.y)/2 + py*off;
  const aR = a.r+3, bR = b.r+3;
  return 'M'+(a.x+ux*aR)+','+(a.y+uy*aR)+'Q'+mx+','+my+' '+(b.x-ux*bR)+','+(b.y-uy*bR);
}
function edgeMid(e){
  const a = e.source, b = e.target;
  if (CONTAINS.has(e.relation)) return { x:(a.x+b.x)/2, y:(a.y+b.y)/2 };
  const dx=b.x-a.x, dy=b.y-a.y, len=Math.hypot(dx,dy)||1;
  const mx=(a.x+b.x)/2 + (-dy/len)*0.14*len, my=(a.y+b.y)/2 + (dx/len)*0.14*len;
  return { x:0.25*a.x+0.5*mx+0.25*b.x, y:0.25*a.y+0.5*my+0.25*b.y };
}
function draw(){
  edgeSel.attr('d', edgePath);
  edgeLabelSel.attr('x', e => edgeMid(e).x).attr('y', e => edgeMid(e).y - 4);
  nodeSel.attr('transform', n => 'translate('+n.x+','+n.y+')');
}
sim.on('tick', draw);
draw();

/* ---------- mode switching ---------- */
const reduceMotion = matchMedia('(prefers-reduced-motion: reduce)').matches;
let glideTimer = null;
/* Moves every node to its new home in one authored sweep, instead of teleporting. */
function glide(px, py, ms){
  if (glideTimer){ glideTimer.stop(); glideTimer = null; }
  sim.stop();
  if (!nodes.length) return;
  if (!ms || reduceMotion){
    for (const n of nodes){ n.x = px(n); n.y = py(n); }
    draw();
    return;
  }
  const from = nodes.map(n => ({ n, x:n.x, y:n.y }));
  glideTimer = d3.timer(elapsed => {
    const k = Math.min(1, elapsed/ms), e = 1 - Math.pow(1-k, 3);   // ease-out
    for (const f of from){ f.n.x = f.x + (px(f.n)-f.x)*e; f.n.y = f.y + (py(f.n)-f.y)*e; }
    draw();
    if (k >= 1){ glideTimer.stop(); glideTimer = null; }
  });
}

/* ---------- viewport: zoom / fit / label threshold (§7) ---------- */
let currentTransform = d3.zoomIdentity;
function updateLabelThreshold(){
  svgEl.classList.toggle('small-labels', currentTransform.k < 1.15);
}
const zoom = d3.zoom().scaleExtent([0.25,3])
  .on('zoom', ev => { currentTransform = ev.transform; root.attr('transform', ev.transform); updateLabelThreshold(); });
svg.call(zoom).on('dblclick.zoom', null);

function graphBounds(){
  if (!nodes.length) return null;
  const orbit = layoutMode === 'orbit';
  let minX=Infinity,minY=Infinity,maxX=-Infinity,maxY=-Infinity;
  for (const n of nodes){
    const x = orbit ? n.tx : n.x, y = orbit ? n.ty : n.y;   // frame the destination, not the flight
    minX=Math.min(minX,x); minY=Math.min(minY,y); maxX=Math.max(maxX,x); maxY=Math.max(maxY,y);
  }
  if (orbit){ minX=Math.min(minX,-ORBIT_R); minY=Math.min(minY,-ORBIT_R);
              maxX=Math.max(maxX, ORBIT_R); maxY=Math.max(maxY, ORBIT_R); }
  return { x:minX-50, y:minY-50, width:(maxX-minX)+100, height:(maxY-minY)+100 };
}
function fit(){
  const b = graphBounds(); if (!b) return;
  const vw = svgEl.clientWidth, vh = svgEl.clientHeight;
  const scale = Math.min(1.4, 0.9 / Math.max(b.width/vw, b.height/vh));
  const tx = (vw - b.width*scale)/2 - b.x*scale;
  const ty = (vh - b.height*scale)/2 - b.y*scale;
  svg.transition().duration(300).call(zoom.transform, d3.zoomIdentity.translate(tx,ty).scale(scale));
}
let drawerOpen = false;
function centerOn(n){
  const vw = svgEl.clientWidth, vh = svgEl.clientHeight;
  let cx = vw/2;
  if (drawerOpen && vw > 380) cx = (vw-380)/2;
  const k = Math.max(1.2, currentTransform.k);
  svg.transition().duration(450).call(zoom.transform,
    d3.zoomIdentity.translate(cx - n.x*k, vh/2 - n.y*k).scale(k));
}
document.getElementById('fitBtn').addEventListener('click', fit);
window.addEventListener('resize', fit);

/* ---------- layout modes: orbit (default) and free ---------- */
const HINT = { orbit:  'hover to trace · click to pin · drag to spin the orbit · esc to clear',
               free:   'hover to trace · click to pin · drag nodes · esc to clear' };
const hintEl = document.getElementById('hint');
const modeButtons = [...document.querySelectorAll('#layoutMode [data-mode]')];
let layoutMode = params.get('mode') === 'free' ? 'free' : 'orbit';
function setMode(mode, animate){
  if (mode !== 'orbit' && mode !== 'free') return;
  layoutMode = mode;
  for (const b of modeButtons) b.classList.toggle('btn-active', b.dataset.mode === mode);
  orbitLayer.style('display', mode === 'orbit' && nodes.length ? null : 'none');
  const orbitNote = document.getElementById('orbitNote');
  if (orbitNote) orbitNote.classList.toggle('hidden', mode !== 'orbit');
  hintEl.textContent = HINT[mode];
  if (mode === 'orbit'){ applyOrbit(); glide(n => n.tx, n => n.ty, animate ? 650 : 0); }
  else { glide(n => n.freeX, n => n.freeY, animate ? 650 : 0); }
  fit();
  updateLabelThreshold();
}
for (const b of modeButtons) b.addEventListener('click', () => setMode(b.dataset.mode, true));

/* ---------- interaction state (§8) ---------- */
let selectedNode = null, hoverNode = null;
let searchQuery = '', typeFilterValue = '';
const relationEnabled = new Map(relations.map(r => [r, true]));

function descendantsOf(n){
  const out = new Set(); const stack=[...n.children];
  while (stack.length){ const c=stack.pop(); if (out.has(c)) continue; out.add(c); stack.push(...c.children); }
  return out;
}
function computeFocus(n){
  const focus = new Set([n]);
  /* A project's descendants are the whole graph, so they stay out of the focus set;
     its files still come in through its own edges (§8). */
  if (isHub(n) && n.type !== 'project') for (const d of descendantsOf(n)) focus.add(d);
  const related = new Set(focus);
  if (n.parent) related.add(n.parent);
  for (const e of edges){
    if (!relationEnabled.get(e.relation)) continue;
    if (focus.has(e.source)) related.add(e.target);
    if (focus.has(e.target)) related.add(e.source);
  }
  return { focus, related };
}
function searchMatchSet(){
  const q = searchQuery.trim().toLowerCase();
  const set = new Set();
  if (!q) return set;
  for (const n of nodes){
    const hay = [n.id,n.name,n.summary,n.signature,n.detail,(n.aliases||[]).join(' ')].join(' ').toLowerCase();
    if (hay.includes(q)) set.add(n);
  }
  return set;
}

function applyState(){
  const active = hoverNode || selectedNode;
  let focus=null, related=null;
  if (active){ ({focus,related} = computeFocus(active)); }
  const matches = searchMatchSet();
  const q = searchQuery.trim().toLowerCase();

  nodeSel.each(function(n){
    const g = d3.select(this);
    let dim=false, hit=false, hot=false, sel=false;
    if (typeFilterValue && n.type !== typeFilterValue) dim = true;
    if (q){ if (matches.has(n)) hit = true; else dim = true; }
    if (related){ if (related.has(n)) hot = true; else dim = true; }
    if (n === selectedNode) sel = true;
    g.style('opacity', dim ? 0.13 : 1);
    g.select('text.nlabel').classed('hot',hot).classed('sel',sel).classed('hit',hit);
    const ring = g.select('.ring');
    if (sel) ring.style('opacity',1).style('stroke-dasharray',null);
    else if (hit) ring.style('opacity',0.45).style('stroke-dasharray','3 3');
    else ring.style('opacity',0);
  });

  edgeSel.each(function(e){
    const el = d3.select(this);
    let dim=false, highlight=false;
    if (!relationEnabled.get(e.relation)) dim = true;
    if (typeFilterValue && e.source.type!==typeFilterValue && e.target.type!==typeFilterValue) dim = true;
    if (q && !(matches.has(e.source) && matches.has(e.target))) dim = true;
    if (focus){
      if (focus.has(e.source) || focus.has(e.target)) highlight = true; else dim = true;
    }
    el.style('opacity', dim ? 0.06 : (highlight ? 1 : 0.8));
    el.style('stroke-width', highlight ? 2.6 : (CONTAINS.has(e.relation) ? 1.2 : 1.5));
  });

  const activeCluster = active ? clusterOf.get(active) : null;
  wedgeSel.style('fill-opacity', c => c === activeCluster ? 0.075 : 0);

  edgeLabelSel.each(function(e){
    const el = d3.select(this);
    let dim=false, show=false;
    if (!relationEnabled.get(e.relation)) dim = true;
    if (q && !(matches.has(e.source) && matches.has(e.target))) dim = true;
    if (focus){
      if (focus.has(e.source) || focus.has(e.target)) show = true; else dim = true;
    }
    el.classed('show', show && !dim);
    el.style('opacity', dim ? 0.06 : 1);
  });
}

/* ---------- selection + drawer ---------- */
const drawer = document.getElementById('drawer');
const drawerBody = document.getElementById('drawerBody');
function openDrawer(n){ drawerOpen = true; drawer.classList.add('open'); renderDrawer(n); }
function closeDrawer(){ drawerOpen = false; drawer.classList.remove('open'); }
function selectNode(n){
  if (selectedNode === n){ selectedNode = null; closeDrawer(); }
  else { selectedNode = n; openDrawer(n); centerOn(n); }
  applyState();
}
function sectionHtml(title, inner){
  return '<div class="py-3 border-b border-base-300"><div class="text-xs font-bold opacity-70 mb-1">'+title+'</div>'+inner+'</div>';
}
function linkSection(title, list){
  let h = '<div class="text-xs font-bold opacity-70 mb-1">'+title+' <span class="opacity-50">('+list.length+')</span></div><div class="flex flex-wrap gap-1">';
  for (const o of list) h += '<button class="badge badge-sm badge-outline cursor-pointer" data-goto="'+esc(o.id)+'">'+esc(o.name)+'</button>';
  return sectionHtml(title, h+'</div>');
}
function edgeSection(title, list, outgoing){
  let h = '<ul class="space-y-1">';
  for (const e of list){
    const other = outgoing ? e.target : e.source;
    h += '<li class="flex items-center gap-2 py-1 px-1 rounded cursor-pointer hover:bg-base-200" data-goto="'+esc(other.id)+'">'
       + '<span class="badge badge-sm" style="background:'+relColor(e.relation)+';color:var(--color-base-100);border:none">'+esc(e.relation)+'</span>'
       + '<span class="text-sm truncate">'+esc(other.name)+'</span>'
       + (e.provenance ? '<span class="mono text-xs opacity-50 ml-auto truncate max-w-[120px]">'+esc(e.provenance)+'</span>' : '')
       + '</li>';
  }
  return sectionHtml(title+' <span class="opacity-50">('+list.length+')</span>', h+'</ul>');
}
function renderDrawer(n){
  const statusBadge = n.status==='current'
    ? '<span class="badge badge-success badge-soft badge-sm">current</span>'
    : '<span class="badge badge-warning badge-soft badge-sm">'+esc(n.status||'—')+'</span>';
  let h = '<div class="p-4">'
    + '<div class="flex items-start justify-between gap-2">'
    +   '<div class="flex items-center gap-2">'
    +     typeIcon(n.type,14)
    +     '<span class="text-xs uppercase tracking-wide opacity-60">'+esc(n.type)+'</span>'+statusBadge
    +   '</div>'
    +   '<button id="drawerClose" class="btn btn-ghost btn-xs btn-square">✕</button>'
    + '</div>'
    + '<h2 class="text-2xl font-extrabold mt-2 break-words" style="font-family:'+(isMono(n)?'var(--font-mono)':'var(--font-sans)')+'">'+esc(n.name)+'</h2>'
    + '<div class="mono text-xs opacity-50 break-all mt-1">'+esc(n.id)+'</div>';
  if (n.summary) h += sectionHtml('Summary', '<div class="text-sm">'+esc(n.summary)+'</div>');
  if (n.signature) h += sectionHtml('Signature', '<pre class="mockup-code text-xs"><code>'+esc(n.signature)+'</code></pre>');
  if (n.detail) h += sectionHtml('Detail', '<div class="text-sm">'+esc(n.detail)+'</div>');
  if (n.aliases && n.aliases.length) h += sectionHtml('Aliases', '<div class="flex flex-wrap gap-1">'+n.aliases.map(a=>'<span class="badge badge-sm badge-outline mono">'+esc(a)+'</span>').join('')+'</div>');
  if (n.source || n.path) h += sectionHtml('Location', '<div class="grid grid-cols-2 gap-2 mono text-xs"><div><span class="opacity-50">source</span><br>'+esc(n.source||'—')+'</div><div><span class="opacity-50">note</span><br>'+esc(n.path||'—')+'</div></div>');
  if (n.parent) h += linkSection('Part of', [n.parent]);
  if (n.children.length) h += linkSection('Contains', n.children);
  if (n.alsoIn.length) h += linkSection('Also contained by', n.alsoIn);   // §6.1, §9.4
  const outgoing = edges.filter(e => e.source===n && relationEnabled.get(e.relation));
  const incoming = edges.filter(e => e.target===n && relationEnabled.get(e.relation));
  if (outgoing.length) h += edgeSection('Outgoing', outgoing, true);
  if (incoming.length) h += edgeSection('Incoming', incoming, false);
  h += '</div>';
  drawerBody.innerHTML = h;
  document.getElementById('drawerClose').addEventListener('click', () => { selectedNode=null; closeDrawer(); applyState(); });
  drawerBody.querySelectorAll('[data-goto]').forEach(el => {
    el.addEventListener('click', () => { const t = byId.get(el.dataset.goto); if (t){ selectedNode=t; openDrawer(t); centerOn(t); applyState(); } });
  });
}

/* ---------- hover card (§9.3) ---------- */
const hoverCard = document.getElementById('hoverCard');
function showHoverCard(n, x, y){
  const parentTxt = n.parent ? ' in '+esc(n.parent.name) : '';
  hoverCard.innerHTML =
      '<div class="flex items-center gap-2 mb-1">'
    +   typeIcon(n.type,12)
    +   '<span class="text-[11px] uppercase tracking-wide opacity-60">'+esc(n.type)+parentTxt+'</span>'
    + '</div>'
    + '<div class="'+(isMono(n)?'mono ':'')+'font-semibold text-sm break-words">'+esc(n.name)+'</div>'
    + (n.summary ? '<div class="text-xs opacity-75 mt-1">'+esc(n.summary)+'</div>' : '');
  hoverCard.classList.remove('hidden');
  positionHoverCard(x, y);
}
function positionHoverCard(x, y){
  const cw = hoverCard.offsetWidth, ch = hoverCard.offsetHeight;
  const limit = drawerOpen ? window.innerWidth - 380 - 8 : window.innerWidth - 8;
  let left = x + 16;
  if (left + cw > limit) left = x - 16 - cw;
  if (left < 8) left = 8;
  let top = y + 16;
  if (top + ch > window.innerHeight - 8) top = window.innerHeight - ch - 8;
  if (top < 8) top = 8;
  hoverCard.style.left = left+'px'; hoverCard.style.top = top+'px';
}
function hideHoverCard(){ hoverCard.classList.add('hidden'); }

nodeSel
  .on('mouseover', (ev, n) => { hoverNode = n; applyState(); showHoverCard(n, ev.clientX, ev.clientY); })
  .on('mousemove', (ev) => positionHoverCard(ev.clientX, ev.clientY))
  .on('mouseout', () => { hoverNode = null; applyState(); hideHoverCard(); });

/* ---------- drag + click-to-select (§6.4, §8) ---------- */
nodeSel.call(d3.drag()
  .on('start', (ev, n) => {
    n._moved = false; n._sx = ev.x; n._sy = ev.y;
    if (layoutMode === 'free'){ if (!ev.active) sim.alphaTarget(0.25).restart(); n.fx = n.x; n.fy = n.y; }
  })
  .on('drag',  (ev, n) => {
    if (Math.hypot(ev.x-n._sx, ev.y-n._sy) > 3) n._moved = true;
    if (layoutMode === 'orbit'){
      if (n === core) return;                       // the centre stays put
      ringRotation = Math.atan2(ev.y, ev.x) - Math.atan2(n.oy, n.ox);   // spin, don't displace
      applyOrbit();
      for (const m of nodes){ m.x = m.tx; m.y = m.ty; }
      draw();
    } else { n.fx = ev.x; n.fy = ev.y; }
  })
  .on('end',   (ev, n) => {
    if (layoutMode === 'free'){ if (!ev.active) sim.alphaTarget(0); n.fx = null; n.fy = null; }
    if (!n._moved) selectNode(n);
  })
);

/* ---------- search / type filter / relation toggle / clear (§8) ---------- */
const searchInput = document.getElementById('search');
searchInput.addEventListener('input', () => { searchQuery = searchInput.value; applyState(); });
searchInput.addEventListener('keydown', ev => {
  if (ev.key === 'Enter'){
    const matches = [...searchMatchSet()];
    if (matches.length){ selectedNode = matches[0]; openDrawer(matches[0]); centerOn(matches[0]); applyState(); }
  }
});

const typeFilterEl = document.getElementById('typeFilter');
const typeDropList = document.getElementById('typeDropList');
const typeDropLabel = document.getElementById('typeDropLabel');
const typeDropTrigger = document.getElementById('typeDropTrigger');
/* The join is wide with seven types, so under 1280px it becomes a dropdown (§9.1). */
for (const t of typesListed){
  const count = nodes.filter(n => n.type===t).length;
  const inner = typeIcon(t,12) + '<span>'+esc(t)+'</span> <span class="mono text-[10px] opacity-60">'+count+'</span>';
  const btn = document.createElement('button');
  btn.className = 'btn btn-sm join-item typebtn inline-flex items-center gap-1.5';
  btn.dataset.type = t;
  btn.innerHTML = inner;
  btn.addEventListener('click', () => setTypeFilter(typeFilterValue===t ? '' : t));
  typeFilterEl.appendChild(btn);
  const li = document.createElement('li');
  const dbtn = document.createElement('button');
  dbtn.className = 'typebtn inline-flex items-center gap-2';
  dbtn.dataset.type = t;
  dbtn.innerHTML = inner;
  dbtn.addEventListener('click', () => setTypeFilter(typeFilterValue===t ? '' : t));
  li.appendChild(dbtn); typeDropList.appendChild(li);
}
function setTypeFilter(t){
  typeFilterValue = t;
  for (const b of document.querySelectorAll('.typebtn')) b.classList.toggle('btn-active', b.dataset.type === typeFilterValue);
  if (typeDropTrigger) typeDropTrigger.classList.toggle('btn-active', !!typeFilterValue);
  if (typeDropLabel) typeDropLabel.textContent = typeFilterValue || 'Types';
  applyState();
}

const legendEl = document.getElementById('legend');
function buildLegend(){
  let h = '<div class="text-xs font-bold opacity-70 mb-2">How to read it</div>';
  for (const t of typesListed){
    const count = nodes.filter(n => n.type===t).length;
    h += '<div class="flex items-center gap-2 text-xs py-0.5">'+typeIcon(t,14)+'<span>'+esc(t)+'</span><span class="mono opacity-50 ml-auto">'+count+'</span></div>';
  }
  h += '<div class="divider my-2"></div><div class="text-xs font-bold opacity-70 mb-2">Relations</div>';
  for (const rel of relationsListed){                            // contains last (§9.2)
    const count = edges.filter(e => e.relation===rel).length;
    const color = relColor(rel);
    const dash = relDash(rel);
    const arrow = NO_ARROW.has(rel) ? '' : '<path d="M 21 2 L 27 5 L 21 8 Z" fill="'+color+'"/>';
    h += '<div class="flex items-center gap-2 text-xs py-0.5">'
       + '<input type="checkbox" class="checkbox checkbox-xs" data-rel="'+esc(rel)+'" '+(relationEnabled.get(rel)?'checked':'')+'>'
       + '<svg width="28" height="10" viewBox="0 0 28 10"><line x1="0" y1="5" x2="21" y2="5" stroke="'+color+'" stroke-width="'+relWidth(rel)+'"'
       + (dash ? ' stroke-dasharray="'+dash+'"' : '')+'/>'+arrow+'</svg>'
       + '<span>'+esc(rel)+'</span><span class="mono opacity-50 ml-auto">'+count+'</span></div>';
  }
  if (containLinks.length){
    h += '<div class="divider my-2"></div><div id="orbitNote" class="text-[11px] leading-snug opacity-60">'
       + 'Orbit rings: the centre is the container, the dashed ring holds what it contains, '
       + 'and each node\u2019s members orbit around it.</div>';
  }
  legendEl.innerHTML = h;
  const note = document.getElementById('orbitNote');
  if (note) note.classList.toggle('hidden', layoutMode !== 'orbit');
  legendEl.querySelectorAll('input[data-rel]').forEach(cb => {
    cb.addEventListener('change', () => { relationEnabled.set(cb.dataset.rel, cb.checked); applyState(); });
  });
}
buildLegend();

function clearAll(){
  selectedNode = null; closeDrawer();
  hoverNode = null; hideHoverCard();
  searchQuery = ''; searchInput.value = '';
  setTypeFilter('');
  applyState();
}
svg.on('click', ev => { if (!ev.target.closest('.node')) clearAll(); });
window.addEventListener('keydown', ev => {
  if (ev.key === 'Escape') clearAll();
  if (ev.key === '/' && document.activeElement !== searchInput){ ev.preventDefault(); searchInput.focus(); }
});

/* ---------- boot ---------- */
document.getElementById('stats').textContent = nodes.length + ' nodes · ' + edges.length + ' edges';
/* ?still=1 skips the entrance, for screenshots, embeds and printing. */
const animate = !reduceMotion && params.get('still') !== '1';
if (layoutMode === 'orbit' && animate && nodes.length){
  for (const n of nodes){ n.x = n.tx*0.16; n.y = n.ty*0.16; }   // gathered at the centre...
  draw();
}
requestAnimationFrame(() => setMode(layoutMode, animate));       // ...then out into orbit (§6.5)
/* ?select=<id> opens a node straight away: deep links from an answer or a note. */
const bootSelect = params.get('select');
if (bootSelect && byId.has(bootSelect)){
  setTimeout(() => { selectedNode = byId.get(bootSelect); openDrawer(selectedNode); centerOn(selectedNode); applyState(); }, 420);
}
</script>
</body>
</html>
"##;