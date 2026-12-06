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
  /* Graph color tokens, derived from daisyUI theme tokens (DESIGN.md §3.1). */
  [data-theme="wireframe"]{
    --g-fn: var(--color-info);
    --g-file: var(--color-warning);
    --g-concept: var(--color-success);
    --g-calls: var(--color-info);
    --g-uses: color-mix(in oklch, var(--color-base-content) 70%, transparent);
    --g-consumes: var(--color-warning);
    --g-implements: var(--color-success);
    --g-documents: color-mix(in oklch, var(--color-base-content) 42%, transparent);
    --g-contains: color-mix(in oklch, var(--color-base-content) 16%, transparent);
    --g-grid: color-mix(in oklch, var(--color-base-content) 9%, transparent);
    --g-x1: var(--color-error);
    --g-x2: var(--color-warning);
  }
  [data-theme="black"]{
    --g-fn: color-mix(in oklch, var(--color-info) 68%, white);
    --g-file: var(--color-warning);
    --g-concept: color-mix(in oklch, var(--color-success) 82%, white);
    --g-calls: color-mix(in oklch, var(--color-info) 68%, white);
    --g-uses: color-mix(in oklch, var(--color-base-content) 72%, transparent);
    /* Known-issue fix (DESIGN.md §3.1): in black, warning is bright yellow and
       would collide with file nodes, so consumes uses error instead. */
    --g-consumes: var(--color-error);
    --g-implements: color-mix(in oklch, var(--color-success) 82%, white);
    --g-documents: color-mix(in oklch, var(--color-base-content) 40%, transparent);
    --g-contains: color-mix(in oklch, var(--color-base-content) 18%, transparent);
    --g-grid: color-mix(in oklch, var(--color-base-content) 8%, transparent);
    --g-x1: var(--color-error);
    --g-x2: var(--color-warning);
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
  /* Function labels hidden below zoom 1.15 unless hot/sel/hit (§7). */
  .small-labels .lbl-function{display:none}
  .small-labels .lbl-function.hot,.small-labels .lbl-function.sel,.small-labels .lbl-function.hit{display:block}
  /* Edge relation labels hidden until highlighted (§5). */
  .elabel{display:none}
  .elabel.show{display:block}
  /* Drawer slide (§9.4). */
  #drawer{transform:translateX(100%);transition:transform .2s}
  #drawer.open{transform:translateX(0)}
  .node{cursor:pointer}
  svg{display:block}
  .typebtn .swatch{width:10px;height:10px;border-radius:3px;display:inline-block}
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
    <div id="typeFilter" class="join shrink-0"></div>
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

/* ---------- theme (§3) ---------- */
const themeToggle = document.getElementById('themeToggle');
function applyTheme(t){
  document.documentElement.setAttribute('data-theme', t);
  try { localStorage.setItem('shirube-theme', t); } catch(e){}
  themeToggle.checked = (t === 'black');
}
applyTheme((function(){
  try { const s = localStorage.getItem('shirube-theme'); if (s) return s; } catch(e){}
  return matchMedia('(prefers-color-scheme: dark)').matches ? 'black' : 'wireframe';
})());
themeToggle.addEventListener('change', () => applyTheme(themeToggle.checked ? 'black' : 'wireframe'));

/* ---------- color maps (§10) ---------- */
const TYPE_COLOR = { function:'--g-fn', file:'--g-file', concept:'--g-concept' };
const REL_COLOR  = { calls:'--g-calls', uses:'--g-uses', consumes:'--g-consumes',
                     implements:'--g-implements', documents:'--g-documents', contains:'--g-contains' };
const typeColor = t => 'var(' + (TYPE_COLOR[t] || '--g-x1') + ')';
const relColor  = r => 'var(' + (REL_COLOR[r]  || '--g-x2') + ')';
const CONTAINS  = new Set(['contains']);

/* ---------- data model ---------- */
const nodes = DATA.nodes.map(n => ({ ...n, degree:0, children:[], parent:null }));
const byId  = new Map(nodes.map(n => [n.id, n]));
const edges = [];
for (const e of DATA.edges){
  const s = byId.get(e.source), t = byId.get(e.target);
  if (!s || !t) continue;                       // drop missing endpoints (§10)
  edges.push({ relation:e.relation, provenance:e.provenance, source:s, target:t });
}
for (const e of edges) if (!CONTAINS.has(e.relation)){ e.source.degree++; e.target.degree++; }
for (const e of edges) if (CONTAINS.has(e.relation)){ e.source.children.push(e.target); e.target.parent = e.source; }
function groupOf(n){ let c=n; while(c.parent) c=c.parent; return c; }
for (const n of nodes) n.group = groupOf(n);
function radiusOf(n){
  if (n.type==='file') return 12;
  if (n.type==='concept') return 11;
  return 6 + Math.min(n.degree,4)*0.8;
}
for (const n of nodes) n.r = radiusOf(n);

const relations = [...new Set(edges.map(e => e.relation))];
const typesPresent = [...new Set(nodes.map(n => n.type))].sort();
const containLinks = edges.filter(e => CONTAINS.has(e.relation));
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
  n.x = (rankIndex.get(rank.get(n.group)) || 0) * 260 + (rnd()-.5)*120;
  n.y = (rnd()-.5)*360;
}

/* ---------- force simulation (§6.3) ---------- */
const sim = d3.forceSimulation(nodes)
  .randomSource(rnd)
  .alphaDecay(0.02)
  .force('contain', d3.forceLink(containLinks).distance(e => 70 + Math.min(e.source.children.length,12)*7).strength(0.9))
  .force('rel', d3.forceLink(relLinks).distance(190).strength(0.025))
  .force('charge', d3.forceManyBody().distanceMax(520).strength(n => (n.type==='file'||n.type==='concept') ? -1100 : -220))
  .force('collide', d3.forceCollide().radius(n => n.type==='function' ? Math.max(24, n.name.length*4.3) : Math.max(42, n.name.length*5)).strength(1).iterations(2))
  .force('x', d3.forceX(0).strength(0.025))
  .force('y', d3.forceY(0).strength(0.04));
sim.stop();
if (nodes.length) sim.tick(900);              // settle before first draw

/* ---------- SVG scaffolding ---------- */
const svg = d3.select('#graph');
const svgEl = svg.node();
const defs = svg.append('defs');
const root = svg.append('g').attr('class','root');
const edgeLayer = root.append('g');
const nodeLayer = root.append('g');

function markerId(rel){ return 'arrow-' + rel.replace(/[^a-zA-Z0-9_-]/g,'_'); }
for (const rel of relations){
  if (CONTAINS.has(rel)) continue;            // contains spokes have no arrow (§5)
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

function dashFor(rel){
  if (rel === 'documents') return '5 4';
  if (CONTAINS.has(rel)) return '2 3';
  return null;
}

/* ---------- edges ---------- */
const edgeSel = edgeLayer.selectAll('path.edge').data(edges).join('path')
  .attr('class','edge anim')
  .attr('fill','none')
  .style('stroke', e => relColor(e.relation))
  .style('stroke-width', e => CONTAINS.has(e.relation) ? 1.2 : 1.5)
  .style('stroke-opacity', 0.8)
  .style('stroke-dasharray', e => dashFor(e.relation))
  .attr('marker-end', e => CONTAINS.has(e.relation) ? null : 'url(#'+markerId(e.relation)+')');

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
  if (n.type === 'concept'){
    const s = 11.3;                            // 16px square rotated 45° (§4)
    g.append('path').attr('class','anim')
      .attr('d', 'M 0 '+(-s)+' L '+s+' 0 L 0 '+s+' L '+(-s)+' 0 Z')
      .style('fill', typeColor(n.type))
      .style('stroke','var(--color-base-100)').style('stroke-width','2px');
  } else {
    g.append('circle').attr('class','anim')
      .attr('r', n.r)
      .style('fill', typeColor(n.type))
      .style('stroke','var(--color-base-100)')
      .style('stroke-width', n.type==='file' ? '3px' : '2px');
  }
  g.append('circle').attr('class','ring anim')
    .attr('r', n.type==='file' ? 18 : n.r + 5)
    .attr('fill','none')
    .style('stroke','var(--color-base-content)').style('stroke-width','2px')
    .style('opacity', 0);
});

nodeSel.each(function(n){
  const g = d3.select(this);
  const isFile = n.type==='file', isConcept = n.type==='concept';
  const label = g.append('text')
    .attr('class','nlabel' + (n.type==='function' ? ' lbl-function' : ''))
    .attr('text-anchor','middle')
    .style('font-family', (isFile||isConcept) ? 'var(--font-sans)' : 'var(--font-mono)')
    .style('font-weight', (isFile||isConcept) ? 650 : 400)
    .style('font-size', isFile ? '13.5px' : (isConcept ? '13px' : '12.5px'))
    .style('fill','var(--color-base-content)')
    .text(n.name || n.id);
  label.attr('y', isFile ? 30 : (isConcept ? 28 : n.r + 15));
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
  let minX=Infinity,minY=Infinity,maxX=-Infinity,maxY=-Infinity;
  for (const n of nodes){ minX=Math.min(minX,n.x); minY=Math.min(minY,n.y); maxX=Math.max(maxX,n.x); maxY=Math.max(maxY,n.y); }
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
  if (n.children.length) for (const d of descendantsOf(n)) focus.add(d);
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
    +     '<span class="inline-block w-3.5 h-3.5 rounded-sm" style="background:'+typeColor(n.type)+'"></span>'
    +     '<span class="text-xs uppercase tracking-wide opacity-60">'+esc(n.type)+'</span>'+statusBadge
    +   '</div>'
    +   '<button id="drawerClose" class="btn btn-ghost btn-xs btn-square">✕</button>'
    + '</div>'
    + '<h2 class="text-2xl font-extrabold mt-2 break-words" style="font-family:'+(n.type==='function'?'var(--font-mono)':'var(--font-sans)')+'">'+esc(n.name)+'</h2>'
    + '<div class="mono text-xs opacity-50 break-all mt-1">'+esc(n.id)+'</div>';
  if (n.summary) h += sectionHtml('Summary', '<div class="text-sm">'+esc(n.summary)+'</div>');
  if (n.signature) h += sectionHtml('Signature', '<pre class="mockup-code text-xs"><code>'+esc(n.signature)+'</code></pre>');
  if (n.detail) h += sectionHtml('Detail', '<div class="text-sm">'+esc(n.detail)+'</div>');
  if (n.aliases && n.aliases.length) h += sectionHtml('Aliases', '<div class="flex flex-wrap gap-1">'+n.aliases.map(a=>'<span class="badge badge-sm badge-outline mono">'+esc(a)+'</span>').join('')+'</div>');
  if (n.source || n.path) h += sectionHtml('Location', '<div class="grid grid-cols-2 gap-2 mono text-xs"><div><span class="opacity-50">source</span><br>'+esc(n.source||'—')+'</div><div><span class="opacity-50">note</span><br>'+esc(n.path||'—')+'</div></div>');
  if (n.parent) h += linkSection('Part of', [n.parent]);
  if (n.children.length) h += linkSection('Contains', n.children);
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
    +   '<span class="inline-block w-3 h-3 rounded-sm" style="background:'+typeColor(n.type)+'"></span>'
    +   '<span class="text-[11px] uppercase tracking-wide opacity-60">'+esc(n.type)+parentTxt+'</span>'
    + '</div>'
    + '<div class="'+(n.type==='function'?'mono ':'')+'font-semibold text-sm break-words">'+esc(n.name)+'</div>'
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
  .on('start', (ev, n) => { n._moved=false; n._sx=ev.x; n._sy=ev.y; if (!ev.active) sim.alphaTarget(0.25).restart(); n.fx=n.x; n.fy=n.y; })
  .on('drag',  (ev, n) => { if (Math.hypot(ev.x-n._sx, ev.y-n._sy) > 3) n._moved=true; n.fx=ev.x; n.fy=ev.y; })
  .on('end',   (ev, n) => { if (!ev.active) sim.alphaTarget(0); n.fx=null; n.fy=null; if (!n._moved) selectNode(n); })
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
for (const t of typesPresent){
  const count = nodes.filter(n => n.type===t).length;
  const btn = document.createElement('button');
  btn.className = 'btn btn-sm join-item typebtn';
  btn.dataset.type = t;
  btn.innerHTML = '<span class="swatch" style="background:'+typeColor(t)+'"></span> '+esc(t)+' <span class="mono text-[10px] opacity-60">'+count+'</span>';
  btn.addEventListener('click', () => { typeFilterValue = (typeFilterValue===t) ? '' : t; updateTypeButtons(); applyState(); });
  typeFilterEl.appendChild(btn);
}
function updateTypeButtons(){
  for (const b of typeFilterEl.children) b.classList.toggle('btn-active', b.dataset.type === typeFilterValue);
}

const legendEl = document.getElementById('legend');
function buildLegend(){
  let h = '<div class="text-xs font-bold opacity-70 mb-2">How to read it</div>';
  for (const t of typesPresent){
    const count = nodes.filter(n => n.type===t).length;
    const icon = t==='concept'
      ? '<svg width="14" height="14" viewBox="-8 -8 16 16"><path d="M 0 -6 L 6 0 L 0 6 L -6 0 Z" fill="'+typeColor(t)+'"/></svg>'
      : '<svg width="14" height="14" viewBox="-8 -8 16 16"><circle r="6" fill="'+typeColor(t)+'"/></svg>';
    h += '<div class="flex items-center gap-2 text-xs py-0.5">'+icon+'<span>'+esc(t)+'</span><span class="mono opacity-50 ml-auto">'+count+'</span></div>';
  }
  h += '<div class="divider my-2"></div><div class="text-xs font-bold opacity-70 mb-2">Relations</div>';
  for (const rel of relations){
    const count = edges.filter(e => e.relation===rel).length;
    const color = relColor(rel);
    const dashed = rel==='documents' ? ' stroke-dasharray="5 4"' : (CONTAINS.has(rel) ? ' stroke-dasharray="2 3"' : '');
    const arrow = CONTAINS.has(rel) ? '' : '<path d="M 21 2 L 27 5 L 21 8 Z" fill="'+color+'"/>';
    h += '<div class="flex items-center gap-2 text-xs py-0.5">'
       + '<input type="checkbox" class="checkbox checkbox-xs" data-rel="'+esc(rel)+'" '+(relationEnabled.get(rel)?'checked':'')+'>'
       + '<svg width="28" height="10" viewBox="0 0 28 10"><line x1="0" y1="5" x2="21" y2="5" stroke="'+color+'" stroke-width="1.5"'+dashed+'/>'+arrow+'</svg>'
       + '<span>'+esc(rel)+'</span><span class="mono opacity-50 ml-auto">'+count+'</span></div>';
  }
  legendEl.innerHTML = h;
  legendEl.querySelectorAll('input[data-rel]').forEach(cb => {
    cb.addEventListener('change', () => { relationEnabled.set(cb.dataset.rel, cb.checked); applyState(); });
  });
}
buildLegend();

function clearAll(){
  selectedNode = null; closeDrawer();
  hoverNode = null; hideHoverCard();
  searchQuery = ''; searchInput.value = '';
  typeFilterValue = ''; updateTypeButtons();
  applyState();
}
svg.on('click', ev => { if (!ev.target.closest('.node')) clearAll(); });
window.addEventListener('keydown', ev => {
  if (ev.key === 'Escape') clearAll();
  if (ev.key === '/' && document.activeElement !== searchInput){ ev.preventDefault(); searchInput.focus(); }
});

/* ---------- boot ---------- */
document.getElementById('stats').textContent = nodes.length + ' nodes · ' + edges.length + ' edges';
requestAnimationFrame(() => { fit(); updateLabelThreshold(); });
</script>
</body>
</html>
"##;