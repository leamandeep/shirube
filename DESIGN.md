# shirube — Graph View Design Spec

This spec covers the graph view (`viz.html`), and is written for whoever implements it.
The reference build is `viz.html`. Revision 2 adds the orbit layout as the default view (§6.5), styling for the `class`, `decision`, `document` and `project` types, colors and dashes for the relations that weren't styled before, `used_by` normalization (§5.1), and generic hub handling (§6.1). Sections marked **(new)** or **(changed)** differ from v1.

---

## 1. Goals

1. **Calm by default.** On load you see files and how they connect. Function names appear only when you zoom in or hover.
2. **Structure before detail.** Each file is a hub node, and its functions, classes and concepts cluster around it.
3. **One interaction answers "what is this connected to?"** Hovering a node fades everything unrelated and labels each link with its relation.
4. **The graph gets the full screen.** Details open in a drawer only when you click a node.
5. **(new) Every type can be told apart by shape as well as color.** No two types share both.

---

## 2. Stack

| Piece | Version | Purpose |
|---|---|---|
| daisyUI | `5.8.2` (CDN: `daisyui.css` + `themes.css`) | Theme tokens and UI components |
| Tailwind | `@tailwindcss/browser@4.3.5` | Utility classes |
| D3 | `7.9.0` | Force layout, zoom, drag |
| Fonts | Google Fonts: **Archivo** (wdth 100–125, wght 400–800) and **JetBrains Mono** (400/500/600) | UI and code text |

```css
:root{
  --font-sans:"Archivo",ui-sans-serif,system-ui,sans-serif;
  --font-mono:"JetBrains Mono",ui-monospace,Menlo,Consolas,monospace;
}
```

---

## 3. Themes

There are exactly two themes: **`wireframe`** (light) and **`black`** (dark).

- Set the theme with `<html data-theme="…">`.
- The first load follows `prefers-color-scheme`. After that, the user's choice is saved in `localStorage["shirube-theme"]`.
- The toggle is a daisyUI `swap swap-rotate` button showing a sun or a moon, at the far right of the navbar.

### 3.1 Graph color tokens (changed)

Most graph colors are derived from daisyUI tokens. daisyUI's `primary`, `secondary` and `accent` are close to grey in both themes, so the four new types use fixed OKLCH hues instead. Each hue has a lighter version for `black`.

**Node tokens**

| Token | wireframe | black | Used for |
|---|---|---|---|
| `--g-fn` | `--color-info` | `info` mixed with 32% white | Function nodes |
| `--g-file` | `--color-warning` | `--color-warning` | File nodes |
| `--g-concept` | `--color-success` | `success` mixed with 18% white | Concept nodes |
| `--g-class` **(new)** | `oklch(55% .17 295)` violet | `oklch(76% .14 295)` | Class nodes |
| `--g-decision` **(new)** | `oklch(58% .18 350)` pink | `oklch(76% .15 350)` | Decision nodes |
| `--g-document` **(new)** | `base-content` at 55% | `base-content` at 60% | Document nodes |
| `--g-project` **(new)** | `--color-base-content` | `--color-base-content` | Project nodes |
| `--g-module` **(new)** | `oklch(58% .16 52)` orange | `oklch(78% .14 52)` | Module nodes |
| `--g-dataset` **(new)** | `oklch(58% .12 205)` cyan | `oklch(78% .11 205)` | Dataset nodes |
| `--g-milestone` **(new)** | `oklch(56% .14 122)` lime | `oklch(80% .13 122)` | Milestone nodes |

**Edge tokens**

| Token | wireframe | black | Used for |
|---|---|---|---|
| `--g-calls` | `--color-info` | `info` mixed with 32% white | `calls` |
| `--g-uses` | `base-content` at 70% | `base-content` at 72% | `uses` (and `used_by`, after it's flipped, see §5.1) |
| `--g-consumes` | `--color-warning` | **`--color-error`** | `consumes` |
| `--g-produces` **(new)** | `oklch(60% .12 190)` teal | `oklch(78% .11 190)` | `produces` |
| `--g-implements` | `--color-success` | `success` mixed with 18% white | `implements` |
| `--g-depends` **(new)** | `base-content` at 55% | `base-content` at 58% | `depends_on` |
| `--g-related` **(new)** | `base-content` at 30% | `base-content` at 32% | `related_to` |
| `--g-documents` | `base-content` at 42% | `base-content` at 40% | `documents` |
| `--g-contains` | `base-content` at 16% | `base-content` at 18% | `contains` spokes |

**Other tokens**

| Token | wireframe | black | Used for |
|---|---|---|---|
| `--g-grid` | `base-content` at 9% | `base-content` at 8% | Canvas dot grid |
| `--g-orbit` **(new)** | `base-content` at 20% | `base-content` at 26% | Orbit ring guide and cluster ticks (§6.5) |
| `--g-x1`, `--g-x2` | `error`, `warning` | `error`, `warning` | Fallbacks for unknown types and relations |

"At N%" means `color-mix(in oklch, var(--color-base-content) N%, transparent)`.

> In `black`, `--color-warning` is bright yellow, so `--g-consumes` is mapped to `--color-error` to keep it apart from file nodes. (This was the known issue in v1. It is now fixed.)

> Every type in the schema (§10 of the skill's `references/schema.md`) has its own hue and shape, so two types never share both. The fallback hues below are `error` and `warning`, which do collide with `decision` and `file` — that is deliberate for relations, but a recurring unstyled *node* type should be promoted to a row of its own instead.

```css
[data-theme="wireframe"]{
  --g-class:    oklch(55% .17 295);
  --g-decision: oklch(58% .18 350);
  --g-document: color-mix(in oklch, var(--color-base-content) 55%, transparent);
  --g-project:  var(--color-base-content);
  --g-module:   oklch(58% .16 52);
  --g-dataset:  oklch(58% .12 205);
  --g-milestone: oklch(56% .14 122);
  --g-produces: oklch(60% .12 190);
  --g-depends:  color-mix(in oklch, var(--color-base-content) 55%, transparent);
  --g-related:  color-mix(in oklch, var(--color-base-content) 30%, transparent);
}
[data-theme="black"]{
  --g-class:    oklch(76% .14 295);
  --g-decision: oklch(76% .15 350);
  --g-document: color-mix(in oklch, var(--color-base-content) 60%, transparent);
  --g-project:  var(--color-base-content);
  --g-module:   oklch(78% .14 52);
  --g-dataset:  oklch(78% .11 205);
  --g-milestone: oklch(80% .13 122);
  --g-produces: oklch(78% .11 190);
  --g-depends:  color-mix(in oklch, var(--color-base-content) 58%, transparent);
  --g-related:  color-mix(in oklch, var(--color-base-content) 32%, transparent);
}
```

### 3.2 Surfaces

- Page: `bg-base-100`. Canvas: `bg-base-200/40` with a 1px dot grid every 24px in `--g-grid`.
- Cards, drawer and navbar: `bg-base-100` with a `border-base-300` border.
- Text: `text-base-content`. Secondary text: `/70`. Tertiary text: `/50`.

---

## 4. Node design (changed)

| Type | Shape | r | Fill and stroke | Label |
|---|---|---|---|---|
| **project** | Circle, plus an unfilled outer ring at r + 5 (1.5px, `--g-project`) | **16** | `--g-project`, 3px `base-100` stroke | Archivo 750, 15px, always visible, 36px below |
| **module** **(new)** | Triangle, pointing up | **13** | `--g-module`, 3px `base-100` stroke | Archivo 650, 13.5px, always visible, r + 18 below |
| **file** (and any other hub, see §6.1) | Circle | **12** | `--g-file`, 3px `base-100` stroke | Archivo 650, 13.5px, always visible, 30px below |
| **class** | Square, side 2 × 0.85r | **9** | `--g-class`, 2px `base-100` stroke | JetBrains Mono 600, 12.5px, always visible, r + 16 below |
| **concept** | Diamond | **11** | `--g-concept`, 2px `base-100` stroke | Archivo 650, 13px, always visible, 28px below |
| **decision** | Flat hexagon | **10** | `--g-decision`, 2px `base-100` stroke | Archivo 650, 13px, always visible, r + 16 below |
| **document** | Page with a folded top-right corner | **10** | `--g-document`, 2px `base-100` stroke | Archivo 650, 13px, always visible, r + 16 below |
| **dataset** **(new)** | Pentagon | **10** | `--g-dataset`, 2px `base-100` stroke | JetBrains Mono 600, 12.5px, always visible, r + 16 below |
| **milestone** **(new)** | Four-point star | **10** | `--g-milestone`, 2px `base-100` stroke | Archivo 650, 13px, always visible, r + 16 below |
| **function** | Circle | **6 + min(degree, 4) × 0.8** (6–9.2) | `--g-fn`, 2px `base-100` stroke | JetBrains Mono 400, 12.5px, **hidden until zoom ≥ 1.15 or hover**, r + 15 below |
| other types | Circle like a function | like a function | Next fallback color | Same as function |

- `degree` counts every edge except `contains`.
- Every shape is drawn as one `<path>` from a single `shapeD(type, r)` function. The legend icons use the same function with r = 6, so the legend always matches the canvas.
- All strokes use `stroke-linejoin: round`.
- A **hub** whose type has no row here (§6.1) takes the file row's size, forces and label. So a `module` that contains files is drawn and labelled like a file, in the fallback hue.
- A type with no row at all draws a circle with a **dashed `base-100` outline**, which reads as "this type is not styled yet". Add it to `TYPE_COLOR`, `R` and `shapeD` to retire the dash.
- All strokes use `stroke-linejoin: round`.
- **Label halo:** `paint-order:stroke; stroke:var(--color-base-100); stroke-width:4px`. This keeps labels readable where they sit on top of edges.
- **Selection ring:** a circle at r + 5 (18 for files, 26 for projects, outside the project's own outer ring). It's a 2px stroke in `base-content`, solid when selected. Search hits get the same ring dashed `3 3` at 45% opacity.

```js
const R = { project:16, file:12, module:13, concept:11, class:9, decision:10, document:10,
            dataset:10, milestone:10 };
const radiusOf = n => isHub(n) && !R[n.type] ? 12
                    : R[n.type] ?? 6 + Math.min(n.degree, 4) * 0.8;

function shapeD(type, r){
  switch (type){
    case 'concept':  return `M0 ${-r}L${r} 0L0 ${r}L${-r} 0Z`;
    case 'class':  { const s = r*.85; return `M${-s} ${-s}H${s}V${s}H${-s}Z`; }
    case 'decision': return d3.range(6).map(i => { const a = Math.PI/3*i;
                       return (i?'L':'M') + r*Math.cos(a) + ' ' + r*Math.sin(a); }).join('') + 'Z';
    case 'document':{ const w = r*.75, h = r, f = r*.4;
                       return `M${-w} ${-h}H${w-f}L${w} ${-h+f}V${h}H${-w}Z`; }
    case 'module':  return `M0 ${-r}L${r*.9} ${r*.72}L${-r*.9} ${r*.72}Z`;
    case 'dataset':  return d3.range(5).map(i => { const a = Math.PI*2/5*i - Math.PI/2;
                       return (i?'L':'M') + r*Math.cos(a) + ' ' + r*Math.sin(a); }).join('') + 'Z';
    case 'milestone': return d3.range(8).map(i => { const a = Math.PI/4*i - Math.PI/2, rr = i%2 ? r*.42 : r;
                       return (i?'L':'M') + rr*Math.cos(a) + ' ' + rr*Math.sin(a); }).join('') + 'Z';
    default:         return `M${-r} 0A${r} ${r} 0 1 0 ${r} 0A${r} ${r} 0 1 0 ${-r} 0`;
  }
}
```

---

## 5. Edge design (changed)

| Relation | Stroke | Dash | Arrow |
|---|---|---|---|
| calls | `--g-calls` | — | Yes |
| uses | `--g-uses` | — | Yes |
| depends_on **(new)** | `--g-depends` | — | Yes |
| consumes | `--g-consumes` | — | Yes |
| produces **(new)** | `--g-produces` | — | Yes |
| implements | `--g-implements` | — | Yes |
| derived_from **(new)** | `--g-uses` | `6 3` | Yes |
| decided_because **(new)** | `--g-decision` | `5 4` | Yes |
| documents | `--g-documents` | `5 4` | Yes |
| related_to **(new)** | `--g-related` | `1 4` (dotted) | **No.** It has no direction |
| contains | `--g-contains` | `2 3` | **No.** Drawn as a straight spoke from parent to child |

- **Shape:** a quadratic curve. The control point is the midpoint offset perpendicular to the line by 0.14 × its length. Contains spokes are straight.
- **Ends:** each end is trimmed to the node's outline plus 3px, so arrows touch the edge of the node rather than its center.
- **Weight:** 1.5px at opacity 0.8 by default. Contains spokes are 1.2px. `related_to` is 1.2px.
- **Arrows:** one `<marker>` per relation that has an arrow, a 10×10 viewBox drawn at 7×7, filled with the relation's color.
- **Hover labels:** each highlighted edge shows its relation name at the curve's midpoint, 4px above the line. JetBrains Mono 500, 11.5px, in the relation's color, with a `base-100` halo.
- Edge colors match node colors in only one case: `decided_because` uses the decision color, because it always starts at a decision node. All other non-code relations stay grey, so edges don't compete with node colors.

### 5.1 Normalization before layout (new)

- `used_by` is the reverse of `uses`. Swap its source and target, rename it `uses`, then remove duplicates (same source, target and relation). The legend and the drawer show only `uses`.
- No relation needs to be drawn twice for one pair of nodes.

```js
for (const e of DATA.edges) if (e.relation === 'used_by'){
  [e.source, e.target] = [e.target, e.source]; e.relation = 'uses';
}
// then remove duplicates by `${source}|${target}|${relation}`
```

---

## 6. Layout

Two modes, switched from the navbar (§9.1). **Orbit** (§6.5) is the default; **Free** is the force layout described in §6.1–6.4. Both read the same containment model (§6.1), so switching modes never changes what the graph says.

### 6.1 Grouping and hubs (changed)

- An edge with `relation: "contains"` makes its target the **child** of its source.
- **Only the first `contains` edge counts.** A node has at most one parent. Later `contains` edges to the same target are ignored for layout, but they are still drawn and still listed in the drawer. This stops re-export files such as `root.zig` from taking classes away from the file that defines them.
  - Recommended change to the data: the generator should emit re-exports as a separate relation (for example `exports`, styled like `depends_on`) instead of `contains`.
- A **hub** is any node with children, plus every `file` and `project` node. Hubs get the file size and forces unless their type has its own entry in §4.
- A node's **group** is its highest ancestor **below a project**. This is normally its file. Projects are not a group, so each file is still its own cluster.
- Groups are ranked by dependency depth using longest-path layering over the group-level graph, excluding contains edges. A group with no incoming edges is moved to one rank before its nearest target.
- **Rank is used only to place nodes at the start.** No force holds nodes in columns.

```js
for (const e of edges) if (CONTAINS.has(e.relation) && !e.target.parent){
  e.source.children.push(e.target); e.target.parent = e.source;
}
const isHub = n => n.children.length > 0 || n.type === 'file' || n.type === 'project';
function groupOf(n){ let c = n; while (c.parent && c.parent.type !== 'project') c = c.parent; return c; }
```

### 6.2 Starting positions

The random source is seeded, so the layout is **the same on every load**:

```js
const rnd = d3.randomLcg(42);
n.x = rankIndex * 260 + (rnd() - .5) * 120;
n.y = (rnd() - .5) * 360;
```

Project nodes start at (0, 0).

### 6.3 Forces (changed)

| Force | Settings |
|---|---|
| `contain` link | distance **260** if the source is a project, else `70 + min(childCount, 12) × 7`. Strength **0.9** (**0.3** for project spokes, so files can spread out) |
| `rel` link (all non-contains edges) | distance **190**, strength **0.025** (weak, so links don't drag clusters together) |
| `charge` | project **−1600**, hub or concept **−1100**, class, decision or document **−600**, function **−220**. `distanceMax` 520 |
| `collide` | function `max(24, name.length × 4.3)`, class `max(30, name.length × 4.6)`, others `max(42, name.length × 5)`. Strength 1, 2 iterations |
| `x` / `y` | toward (0, 0), strength 0.025 / 0.04 |
| simulation | `alphaDecay(.02)`, `randomSource(rnd)`, **900 ticks run before the first draw** |

The collide radius grows with the label's length. This is what gives each function room to breathe.

### 6.4 Live behavior

- `sim.on("tick", draw)`.
- **Drag start:** `alphaTarget(.25).restart()` and pin the node with `fx`/`fy`.
- **Drag end:** set `alphaTarget(0)` and unpin. Neighbors follow the dragged node, then settle.

### 6.5 Orbit layout (new) — the default

Containment decides the rings, so the view answers "what belongs to what" without reading a single edge:

- **The centre** is the one `project` node, when there is exactly one. Everything else on the ring is what it contains, plus every other group (§6.1) — files, concepts, decisions, documents.
- **Members orbit their parent.** A node's children sit on a circle centred on the parent, not on a thin fan, so a file really does wear its functions. The radius is `max(84, min(170, 48 + 13 × min(children, 10)))`, or 72% of that one level deeper. More than 9 children add a second band (up to three).
- **The ring radius** starts at 320 and grows until every cluster fits, then pulls back to about 70% fill so a small graph is not floating in the middle of an empty circle. Never below 200.
- **Cluster order** is deterministic: a greedy seriation over the group graph (heaviest cluster first, then the one most connected to what is already placed), so linked clusters land side by side. There is no randomness in this layout.
- **Guides:** one dashed circle at the ring in `--g-orbit`, a second at the project's outer ring, and a short tick where each cluster ends. The cluster's own wedge fills to 7.5% `base-content` while it is focused, and is empty otherwise.
- **Drag spins the orbit.** Dragging any node rotates the ring so that node sits under the cursor; the cluster stays intact and the centre never moves. Clicking still selects (§8), and `Free` mode keeps the original node dragging (§6.4).
- **Mode changes glide.** Nodes travel to their new home over 650ms with an ease-out, and fit runs against the *destination* bounds, so the framing does not wobble mid-flight. Under `prefers-color-scheme: reduce` or `?still=1`, the move is instant.

---

## 7. Viewport

- `d3.zoom`, with scale limits **0.25–3**. Double-click zoom is turned off.
- **Fit:** scale = `min(1.4, 0.9 / max(bboxW / viewW, bboxH / viewH))`, centered. Runs on load, on window resize, from the "Fit" button and on every mode change. In orbit mode the bounds are the *destination* positions (and the ring), so the framing is stable while nodes glide.
- **Label threshold:** below scale **1.15**, the SVG gets the class `.small-labels`, which hides `.lbl-dense` labels — functions, and any leaf whose type has no row in §4 — except on nodes that are hovered or related (`.hot`), selected (`.sel`) or search hits (`.hit`). Every styled type — project, module, file, class, concept, decision, document, dataset, milestone — and every hub keeps its label visible at any zoom.
- **centerOn(node):** animates over 450ms to scale `max(1.2, current)`. While the drawer is open, it centers in the area left of the 380px drawer.

---

## 8. Interaction states

| State | Trigger | Effect |
|---|---|---|
| **Focus** | Hover a node, or a node is selected | The focus set is the node, plus all its descendants if it's a hub. The related set is the focus set, the parent, and every endpoint of an edge touching the focus set. Unrelated nodes drop to opacity **0.13** and unrelated edges to **0.06**. Related edges become 2.6px at full opacity and show their labels. Related function labels appear. |
| **Focus on a project** **(new)** | Hover or select a project | The project's descendants are **not** added to the focus set, because that would light up the whole graph. Only its files and direct edges are related. |
| **Selected** | Click a node (clicking it again unselects) | Same as focus, but it stays. Shows the solid ring and opens the drawer. |
| **Search** | Typing in the search box | Matches against `id, name, summary, signature, detail, aliases`. Non-matches dim. Edges dim unless both ends match. Matches get the dashed ring. **Enter** selects and centers the first match. |
| **Type filter** | Navbar type buttons (`join` group) | Only one type at a time. Clicking the active button clears it. Combines with search. |
| **Relation toggle** | Legend checkboxes | Hides that relation's edges. They also stop counting toward focus. |
| **Clear** | `Esc`, or clicking empty canvas | Clears search, filter and selection, and closes the drawer. |
| Shortcut | `/` | Focuses the search box. |

All opacity and stroke changes use a `transition: .15s`, which is turned off under `prefers-reduced-motion`.

---

## 9. UI components

### 9.1 Navbar (fixed, `h-14`)
From left to right:
- Wordmark "**shirube**" in Archivo 800 at stretch 115%, followed by "graph" at weight 500 in `/50`.
- Stats: "N nodes · M edges" in mono 12px, `/50`. The edge count is taken after normalization (§5.1).
- Spacer.
- `input input-sm w-72` with a search icon and `kbd kbd-xs` showing "/".
- Type filter: a `join` of `btn btn-sm join-item`. Each button has a **shape icon** (`shapeD(type, 5)` in the type's color), the type name and a mono count. The active one gets `btn-active`. With ten types the group is wide, so below 1280px wide it collapses into a `dropdown`.
- Layout mode: a `join` of two `btn btn-sm join-item`, **Orbit** (§6.5, active by default) and **Free** (§6.1–6.4).
- `btn btn-sm` "Fit".
- Theme swap.

### 9.2 Legend (`card card-sm`, fixed bottom-left, `w-60`)
- **"How to read it":** for each node type, its shape icon (`shapeD(type, 6)`), name and count. Types are listed in this order: project, module, file, class, function, concept, decision, document, dataset, milestone, then unknown types sorted A–Z.
- `divider`.
- **"Relations":** for each relation, a `checkbox checkbox-xs`, a 28px line sample (with an arrow unless the relation has none, and dashed or dotted as in §5), the name and the count. `contains` is listed last.

### 9.3 Hover card (`card card-sm`, `w-72`, `shadow-lg`, follows the cursor)
- Type shape icon with "type in parent".
- **Name**, in mono for functions and classes.
- Summary in `text-xs`, `/75`.
- Placed 16px right of the cursor. It flips to the left side near the window edge, or near the drawer when the drawer is open.

### 9.4 Detail drawer (fixed right, `w-[380px]`, `shadow-xl`)
- Hidden with `translate-x-full`. It slides in when a node is selected (`transition-transform duration-200`).
- Header: the type's shape icon and type, a status badge (`badge-success badge-soft` for `current`, `badge-warning badge-soft` otherwise), and a ✕ button (`btn-ghost btn-xs btn-square`). The name is Archivo 800 at 24px (mono for functions and classes), with the id below in mono 12px `/50`.
- Sections, each with a bold 12px title, an optional right-aligned count and a `border-base-300` divider. A section with no content is left out.
  1. Summary
  2. Signature, in a `mockup-code` block
  3. Detail
  4. Aliases, as `badge badge-sm badge-outline` in mono
  5. Location: `source` and `note` in a 2-column grid, mono
  6. Part of (the parent)
  7. Contains (the children)
  8. Also contained by **(new)**: extra `contains` sources that were ignored for layout (§6.1), as outline badges
  9. Outgoing: a `list`. Each row has a relation badge in the relation's color, the target's name and the provenance in `text-xs /50`.
  10. Incoming: the same layout.
- Clicking any row selects that node and centers it.

### 9.5 Hint
Bottom-right, mono 11px, `/40`, and it changes with the layout mode:

- **Orbit:** "hover to trace · click to pin · drag to spin the orbit · esc to clear"
- **Free:** "hover to trace · click to pin · drag nodes · esc to clear"

### 9.6 URL parameters (new)

The page reads four query parameters before it renders, so a saved view can be linked from a note or an answer:

| Parameter | Values | Effect |
|---|---|---|
| `?theme=` | `black`, `wireframe` | Pins the theme, overriding `localStorage` and `prefers-color-scheme` (§3) |
| `?mode=` | `orbit`, `free` | Opens in that layout mode (§6) |
| `?select=` | a node id | Selects and centers that node and opens the drawer, once the entrance has run |
| `?still=` | `1` | Skips the entrance glide and mode transitions, for screenshots, embeds and printing |

---

## 10. Data contract (unchanged)

```ts
type Node = {
  id: string; type: string; name: string;
  summary?: string; signature?: string; detail?: string;
  path?: string; source?: string; status?: string; aliases?: string[];
};
type Edge = { source: string; target: string; relation: string; provenance?: string };
const DATA: { nodes: Node[]; edges: Edge[] };
```

- Edges that point to a missing node are dropped.
- New node types and relations work automatically: a type outside `TYPE_COLOR` becomes a dashed-outline circle in the next fallback hue and is labelled like a function; an unknown relation takes the `--g-x2` hue with no dash and an arrow. To give them a fixed style, add them to `TYPE_COLOR`, `R` and `shapeD` (for types) or `REL_COLOR`, `DASH` and `NO_ARROW` (for relations).
- Which relations count as containment is set in `const CONTAINS = new Set(["contains"])`.

```js
const TYPE_COLOR = { project:'--g-project', file:'--g-file', module:'--g-module', class:'--g-class',
                     function:'--g-fn', concept:'--g-concept', decision:'--g-decision',
                     document:'--g-document', dataset:'--g-dataset', milestone:'--g-milestone' };
const REL_COLOR  = { calls:'--g-calls', uses:'--g-uses', depends_on:'--g-depends',
                     consumes:'--g-consumes', produces:'--g-produces',
                     implements:'--g-implements', derived_from:'--g-uses',
                     decided_because:'--g-decision', documents:'--g-documents',
                     related_to:'--g-related', contains:'--g-contains' };
const DASH       = { derived_from:'6 3', decided_because:'5 4', documents:'5 4',
                     related_to:'1 4', contains:'2 3' };
const NO_ARROW   = new Set(['related_to', 'contains']);
```

---

## 11. Escaping and safety

- All text from the data is passed through `esc()` before it goes into HTML strings. The SVG labels use D3's `.text()`.
- The page loads nothing remote except the CDN libraries and fonts listed in §2.

---

## 12. Open ideas (not built)

- Collapse a file into a single node, showing its function count as a badge.
- Show a convex hull around a file's cluster while it's focused.
- A minimap for graphs with more than 200 nodes.
- Turn on `.small-labels` for file labels too when zoomed out below 0.5.
- Hover tooltips on edges showing relation and provenance (as in the old view's `contains [EXTRACTED]` tooltip).
