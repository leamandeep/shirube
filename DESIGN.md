# shirube — Graph View Design Spec

This spec covers the redesigned graph view (`viz.html`), and is written for whoever implements it.
The reference build is `shirube-viz-v5.html`. Every number below is taken from that file.

---

## 1. Goals

1. **Calm by default.** On load you see files and how they connect. Function names appear only when you zoom in or hover.
2. **Structure before detail.** Each file is a hub node, and its functions cluster around it.
3. **One interaction answers "what is this connected to?"** Hovering a node fades everything unrelated and labels each link with its relation.
4. **The graph gets the full screen.** Details open in a drawer only when you click a node.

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

### 3.1 Graph color tokens

All graph colors are derived from daisyUI tokens. In `black`, daisyUI's `info` and `success` are too dark on `#000`, so they are lightened slightly.

| Token | wireframe | black | Used for |
|---|---|---|---|
| `--g-fn` | `--color-info` | `info` mixed with 32% white | Function nodes |
| `--g-file` | `--color-warning` | `--color-warning` | File nodes |
| `--g-concept` | `--color-success` | `success` mixed with 18% white | Concept nodes |
| `--g-calls` | `--color-info` | `info` mixed with 32% white | `calls` edges |
| `--g-uses` | `base-content` at 70% | `base-content` at 72% | `uses` edges |
| `--g-consumes` | `--color-warning` | `--color-warning` | `consumes` edges |
| `--g-implements` | `--color-success` | `success` mixed with 18% white | `implements` edges |
| `--g-documents` | `base-content` at 42% | `base-content` at 40% | `documents` edges |
| `--g-contains` | `base-content` at 16% | `base-content` at 18% | `contains` spokes |
| `--g-grid` | `base-content` at 9% | `base-content` at 8% | Canvas dot grid |
| `--g-x1`, `--g-x2` | `error`, `warning` | `error`, `warning` | Fallbacks for unknown types and relations |

"At N%" means `color-mix(in oklch, var(--color-base-content) N%, transparent)`.

> **Known issue:** in `black`, `--color-warning` is bright yellow, so file nodes and `consumes` edges share a color. If that's a problem, map `--g-consumes` to `--color-error` in `black`.

### 3.2 Surfaces

- Page: `bg-base-100`. Canvas: `bg-base-200/40` with a 1px dot grid every 24px in `--g-grid`.
- Cards, drawer and navbar: `bg-base-100` with a `border-base-300` border.
- Text: `text-base-content`. Secondary text: `/70`. Tertiary text: `/50`.

---

## 4. Node design

| Type | Shape | Size | Fill | Label |
|---|---|---|---|---|
| **file** (or any node with children) | Circle | r = **12** | `--g-file` with a 3px `base-100` stroke | Archivo 650, 13.5px, **always visible**, centered 30px below |
| **function** | Circle | r = **6 + min(degree, 4) × 0.8** (6–9.2) | `--g-fn` with a 2px `base-100` stroke | JetBrains Mono, 12.5px, **hidden until zoom ≥ 1.15 or hover**, centered `r + 15` below |
| **concept** | Diamond (16px square rotated 45°) | — | `--g-concept` with a 2px `base-100` stroke | Archivo 650, 13px, always visible, 28px below |
| other types | Circle like a function | — | Next fallback color | Same as function |

- `degree` counts every edge except `contains`.
- **Label halo:** `paint-order:stroke; stroke:var(--color-base-100); stroke-width:4px`. This keeps labels readable where they sit on top of edges.
- **Selection ring:** a circle at r + 5 (r = 18 for files), 2px stroke in `base-content`, solid when selected. Search hits get the same ring dashed `3 3` at 45% opacity.

---

## 5. Edge design

| Relation | Stroke | Dash | Arrow |
|---|---|---|---|
| calls | `--g-calls` | — | Yes |
| uses | `--g-uses` | — | Yes |
| consumes | `--g-consumes` | — | Yes |
| implements | `--g-implements` | — | Yes |
| documents | `--g-documents` | `5 4` | Yes |
| contains | `--g-contains` | `2 3` | **No.** Drawn as a straight spoke from file to function |

- **Shape:** a quadratic curve. The control point is the midpoint offset perpendicular to the line by 0.14 × its length. Contains spokes are straight.
- **Ends:** each end is trimmed to the node's outline plus 3px, so arrows touch the edge of the node rather than its center.
- **Weight:** 1.5px at opacity 0.8 by default. Contains spokes are 1.2px.
- **Arrows:** one `<marker>` per relation, a 10×10 viewBox drawn at 7×7, filled with the relation's color.
- **Hover labels:** each highlighted edge shows its relation name at the curve's midpoint, 4px above the line. JetBrains Mono 500, 11.5px, in the relation's color, with a `base-100` halo.

---

## 6. Layout (D3 force)

### 6.1 Grouping

- An edge with `relation: "contains"` makes its target the **child** of its source.
- A node's **group** is its top-level ancestor, usually its file.
- Groups are ranked by dependency depth using longest-path layering over the group-level graph, excluding contains edges. A group with no incoming edges is moved to one rank before its nearest target.
- **Rank is used only to place nodes at the start.** No force holds nodes in columns.

### 6.2 Starting positions

The random source is seeded, so the layout is **the same on every load**:

```js
const rnd = d3.randomLcg(42);
n.x = rankIndex * 260 + (rnd() - .5) * 120;
n.y = (rnd() - .5) * 360;
```

### 6.3 Forces

| Force | Settings |
|---|---|
| `contain` link | distance `70 + min(childCount, 12) × 7`, strength **0.9** |
| `rel` link (all non-contains edges) | distance **190**, strength **0.025** (weak, so links don't drag clusters together) |
| `charge` | function **−220**, file or concept **−1100**, `distanceMax` 520 |
| `collide` | function `max(24, name.length × 4.3)`, others `max(42, name.length × 5)`, strength 1, 2 iterations |
| `x` / `y` | toward (0, 0), strength 0.025 / 0.04 |
| simulation | `alphaDecay(.02)`, `randomSource(rnd)`, **900 ticks run before the first draw** |

The collide radius grows with the label's length. This is what gives each function room to breathe.

### 6.4 Live behavior

- `sim.on("tick", draw)`.
- **Drag start:** `alphaTarget(.25).restart()` and pin the node with `fx`/`fy`.
- **Drag end:** set `alphaTarget(0)` and unpin. Neighbors follow the dragged node, then settle.

---

## 7. Viewport

- `d3.zoom`, with scale limits **0.25–3**. Double-click zoom is turned off.
- **Fit:** scale = `min(1.4, 0.9 / max(bboxW / viewW, bboxH / viewH))`, centered. Runs on load, on window resize and from the "Fit" button.
- **Label threshold:** below scale **1.15**, the SVG gets the class `.small-labels`, which hides function labels except on nodes that are hovered or related (`.hot`), selected (`.sel`) or search hits (`.hit`).
- **centerOn(node):** animates over 450ms to scale `max(1.2, current)`. While the drawer is open, it centers in the area left of the 380px drawer.

---

## 8. Interaction states

| State | Trigger | Effect |
|---|---|---|
| **Focus** | Hover a node, or a node is selected | The focus set is the node, plus all its descendants if it's a file. The related set is the focus set, the parent, and every endpoint of an edge touching the focus set. Unrelated nodes drop to opacity **0.13** and unrelated edges to **0.06**. Related edges become 2.6px at full opacity and show their labels. Related function labels appear. |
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
- Stats: "28 nodes · 34 edges" in mono 12px, `/50`.
- Spacer.
- `input input-sm w-72` with a search icon and `kbd kbd-xs` showing "/".
- Type filter: a `join` of `btn btn-sm join-item`. Each button has a color square, the type name and a mono count. The active one gets `btn-active`.
- `btn btn-sm` "Fit".
- Theme swap.

### 9.2 Legend (`card card-sm`, fixed bottom-left, `w-60`)
- **"How to read it":** for each node type, its shape icon, name and count.
- `divider`.
- **"Relations":** for each relation, a `checkbox checkbox-xs`, a 28px line sample (with an arrow, dashed where the relation is dashed), the name and the count.

### 9.3 Hover card (`card card-sm`, `w-72`, `shadow-lg`, follows the cursor)
- Type square with "type in parent".
- **Name**, in mono for functions.
- Summary in `text-xs`, `/75`.
- Placed 16px right of the cursor. It flips to the left side near the window edge, or near the drawer when the drawer is open.

### 9.4 Detail drawer (fixed right, `w-[380px]`, `shadow-xl`)
- Hidden with `translate-x-full`. It slides in when a node is selected (`transition-transform duration-200`).
- Header: type square and type, a status badge (`badge-success badge-soft` for `current`, `badge-warning badge-soft` otherwise), and a ✕ button (`btn-ghost btn-xs btn-square`). The name is Archivo 800 at 24px (mono for functions), with the id below in mono 12px `/50`.
- Sections, each with a bold 12px title, an optional right-aligned count and a `border-base-300` divider. A section with no content is left out.
  1. Summary
  2. Signature, in a `mockup-code` block
  3. Detail
  4. Aliases, as `badge badge-sm badge-outline` in mono
  5. Location: `source` and `note` in a 2-column grid, mono
  6. Part of (the parent)
  7. Contains (the children)
  8. Outgoing: a `list`. Each row has a relation badge in the relation's color, the target's name and the provenance in `text-xs /50`.
  9. Incoming: the same layout.
- Clicking any row selects that node and centers it.

### 9.5 Hint
Bottom-right, mono 11px, `/40`: "hover to trace · click to pin · drag nodes · esc to clear".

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
- New node types and relations work automatically: they get the next fallback color. To give them a fixed color, add them to the `TYPE_COLOR` and `REL_COLOR` maps.
- Which relations count as containment is set in `const CONTAINS = new Set(["contains"])`.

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
