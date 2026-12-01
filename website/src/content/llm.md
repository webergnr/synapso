# Synapso for LLMs and coding agents

Synapso is a native desktop app (Rust) for Markdown notes and JSON Canvas boards over a plain folder of files.
Everything it shows is a file you can write yourself: notes are `.md`, boards are `.canvas` (JSON).
This page tells an agent how to create and edit both so the app shows exactly what was meant.

- Describes Synapso **v0.1.2**. Source of truth: the code at <https://github.com/webergnr/synapso/tree/v0.1.2> (`crates/synapso-core/src/vault.rs` holds the file formats).
- The same text, as plain Markdown: `/llms.txt`.
- Every JSON example below is a complete `.canvas` file that loads in the app.

## 1. The vault

The vault is one folder. There is no database and no index file: the app reads the folder.

**Which folder.** The app picks the first of these that applies:

1. a folder given on the command line (`synapso ~/notes`) or opened with ⌘O in this session;
2. the `SYNAPSO_VAULT` environment variable;
3. the folder last opened with ⌘O or the command line (remembered in `~/Library/Application Support/synapso/vault` on macOS, `$XDG_CONFIG_HOME/synapso/vault` or `~/.config/synapso/vault` elsewhere);
4. `~/Synapso`.

The folder is created if it does not exist. If you are not told where the vault is, ask, or look for `~/Synapso`.

**What it reads.** Every `.md` (a note) and every `.canvas` (a board), in the folder and all subfolders. Folders show as a tree. It skips:

- any file or folder whose name starts with `.` (so `.git`, `.obsidian`, `.trash`);
- any folder named `node_modules`;
- folders that are symbolic links.

Other files (images, PDFs) are not listed, but notes and boards can show images from anywhere in the vault.

**Names.** A document is known by its path relative to the vault, with `/` separators: `launch/plan.md`. The *stem* is the file name without its extension (`plan`); `[[mentions]]` use it. The app shows the full file name (`plan.md`) as the title. Nothing inside the file is the title.

**Files the app writes inside the vault:**

| File | What it is | Agent rule |
| --- | --- | --- |
| `.synapso.json` | colours of notes, boards and folders; closed tabs; recently opened | edit only the `colors` key, keep the rest (see 2.6) |
| `.trash/` | deleted notes and boards, moved here instead of erased | leave it alone |
| `.<file>.<pid>.tmp` | temporary file during a save; renamed over the real file | ignore; never edit |
| `<name>-unsaved.md`, `<name>-unsaved.canvas` | the user's edit, kept aside because the file changed on disk under it (see 5) | do not delete; tell the user |

## 2. Notes

### 2.1 Create a note

Write a UTF-8 file ending in `.md` anywhere in the vault. That is all; no registration step.

- **File name.** Any name ending in `.md` is read. The app itself names files as lowercase slugs: `My Launch Plan` → `my-launch-plan.md` (accents folded, every run of other characters becomes one `-`). Use the same form so your files match the ones the app makes.
- **Title.** The file name is the title. A `# Heading` on the first line is optional and is just a heading.
- **Line endings.** LF. CRLF is read as LF.
- **Frontmatter.** Not used: no title, tag or colour comes from it, and the editor does not hide it. Leave it out unless the user wants it.
- Opening a note does not rewrite it. The file only changes when the user edits it.

### 2.2 The Markdown the editor understands

The editor edits the raw Markdown and draws it in place. These lines are recognised:

| Syntax | Notes |
| --- | --- |
| `# H1` … `###### H6` | `#`s, then a space |
| `- item`, `* item`, `+ item` | bullet. Nest with **2 spaces** per level |
| `1. item` | numbered; shown numbers count from 1 whatever you type |
| `- [ ] todo`, `- [x] done` | checklist item |
| `> quote` | `> ` with a space; `> > ` nests |
| ```` ``` ```` or `~~~` fence, optional language | code block |
| `---`, `***`, `___` | horizontal rule |
| `\| a \| b \|` rows | table: a header row, a divider row with the same number of cells, then rows. Every row starts and ends with `\|` |
| `![alt](path/to/picture.png)` | picture, alone on its line. Path is relative to the **vault root**, not to the note. A missing file shows the raw line |

Inline: `**bold**`, `__bold__`, `*italic*`, `_italic_` (not inside a word), `~~strike~~`, `` `code` ``, `[label](https://url)`.

### 2.3 Mentions (links between documents)

| Write | Opens |
| --- | --- |
| `[[plan]]` | the note whose stem is `plan` (any case) |
| `[[launch/plan]]` | a vault-relative path without extension; use it when two notes share a stem |
| `[[plan\|the plan]]` | same target, shows "the plan" |
| `[[plan#Risks]]` | note `plan`, at the heading `Risks` |
| `[[plan#^load-test]]` | note `plan`, at the line that ends with `^load-test` |
| `[[canvas: roadmap]]` | the board `roadmap.canvas` |
| `[[canvas: roadmap#id:3]]` | the node with id `3` on that board |
| `[[canvas: roadmap#Ship it]]` | the node on that board whose text is `Ship it` |

A mention must fit on one line. Mentions in notes are what the graph view and the backlinks are built from. Renaming a note in the app does **not** rewrite `[[mentions]]` to it; it does update `file` paths on boards.

### 2.4 Block ids

To make one line linkable, end it with a space and `^id`, where `id` is ASCII letters, digits and `-`:

```markdown
- [ ] Load test the signup flow ^load-test
```

`[[plan#^load-test]]` then lands on that line, and a board card with `"subpath": "#^load-test"` quotes it. A `^id` alone on its own line names nothing.

### 2.5 Pictures

Put the file in the vault (the app pastes into an `assets/` folder) and reference it by its vault-relative path: `![chart](launch/assets/chart.png)`.

### 2.6 Colours (`.synapso.json`)

A note, board or folder can have a colour, shown on its tab, in the tree and on board cards. It lives in the hidden sidecar, never in the note:

```text
{ "colors": { "launch/plan": 2, "roadmap.canvas": "#4FD08A", "launch/": 5, "old-note": null } }
```

- Keys: a note is its path **without** `.md`; a board keeps `.canvas`; a folder ends with `/`.
- Values: `0`–`7` (the app's palette: coral, amber, violet, cyan, orange, lime, blue, magenta), `"#RRGGBB"`, or `null` (explicitly neutral).
- With no key, a document wears its nearest folder's colour.
- Read the file, change only `colors`, write it back whole. Do not create it just to colour things nobody asked about.

## 3. Canvases

A canvas (the app calls it a board) is an infinite 2D surface saved as one `.canvas` file in **JSON Canvas 1.0** (<https://jsoncanvas.org>), the format Obsidian uses, plus a few optional Synapso keys. A new empty board is `{}`.

### 3.1 File shape and coordinates

```json
{
  "nodes": [
    { "id": "a", "type": "text", "x": 0, "y": 0, "width": 160, "height": 56, "text": "Hello" },
    { "id": "b", "type": "text", "x": 240, "y": 0, "width": 160, "height": 56, "text": "World" }
  ],
  "edges": [
    { "id": "a-b", "fromNode": "a", "fromSide": "right", "toNode": "b", "toSide": "left" }
  ]
}
```

- Units are pixels at 100% zoom. `x`, `y` are the node's **top-left corner**; **y grows downward**. The origin has no meaning: when a board opens, the app zooms to fit every node (zoom between 25% and 200%).
- Numbers may be fractional; the app rounds them to whole pixels when it saves.
- `id`s are any strings, **unique across nodes and edges together**. A duplicate makes the whole board refuse to load.
- **Z-order:** all edges are drawn under all nodes; nodes are drawn in array order, so later is on top. Put groups first.

### 3.2 Node fields

Required on every node: `id`, `type`, `x`, `y`, `width`, `height`. Missing one, the board does not load.

| Key | On | Value |
| --- | --- | --- |
| `type` | all | `"text"`, `"file"`, `"group"` (`"link"` is kept but drawn as an empty box: do not use it) |
| `text` | text | the caption. Plain text, **no Markdown** (`**x**` shows the asterisks). `\n` breaks lines |
| `file` | file | vault-relative path: `"launch/plan.md"`, `"roadmap.canvas"`, `"assets/chart.png"` |
| `subpath` | file | `"#Heading"` or `"#^blockid"`: the card quotes that section or line |
| `excerpt` | file | Synapso: a fixed quote shown on the card instead of the note's opening |
| `label` | group | the frame's title |
| `color` | all | `"1"`…`"6"` or `"#RRGGBB"` (see 3.4) |
| `shape` | text | Synapso: `"ellipse"`, `"triangle"`, `"label"`; absent = rounded rectangle (see 3.3) |
| `fontSize` | text | Synapso: caption size in px, 6–200. Default 11 |
| `fontWeight` | text, group | Synapso: `"bold"` (or a number ≥ 600) for bold |
| `align` | text | Synapso: `"left"`, `"center"`, `"right"` |
| `fontFamily` | text, group | Synapso: `"mono"` for JetBrains Mono. Default is the hand-drawn Excalifont |
| `strokeWidth` | text | Synapso: border width in px. Default 1.5; the app offers 1.5, 3, 5 |
| `rotation` | all | Synapso: degrees clockwise about the centre. Edges ignore it (see 3.7) |
| `draw` | text | Synapso: a freehand stroke, `[[x, y], …]` with each value 0–1 of the node's box. Give it a `"text"` too (other apps show it) |

Keys the app does not know are **kept** as they are when it saves, at the top level, on nodes and on edges. Obsidian ignores the Synapso keys and shows plain text nodes.

### 3.3 How each node looks

| You write | It draws | Text |
| --- | --- | --- |
| `type: text`, no `shape` | rounded rectangle, light fill, 1.5 px border, soft shadow | centred both ways, wraps at `width − 20`. **Not clipped**: text taller than the box spills out |
| `shape: "ellipse"` | ellipse filling the box | as the rectangle; the ellipse is narrower near its top and bottom, so keep it to one or two short lines |
| `shape: "triangle"` | apex at the top centre, base along the bottom | centred at 66% of the height; one short word |
| `shape: "label"` | no box: just text | top-left, left-aligned, clipped to the box. `color` is the text colour |
| `type: group` | translucent rounded rectangle, dashed 1 px border | `label` above the top-left corner, one line, muted |
| `type: file`, a note or board | card: file name (and ` #section`), its folder, a `doc`/`board` tag, then the note's opening text as plain text (headings skipped, other Markdown shown as typed) or the section | the stripe on the left wears the **note's** colour from `.synapso.json`; the node's own `color` is not drawn |
| `type: file`, a picture | the picture, **stretched to the box**: give the box the picture's aspect ratio | `.png .jpg .jpeg .gif .webp .bmp`; a missing file shows a hatched placeholder |
| `shape: "point"` | nothing: a loose arrow end. 12×12, text `"·"` | — |

There is no diamond, cylinder or star. Unknown `shape` values draw as rectangles.

Text is drawn at 11 px by default. When the board is zoomed out so far that text would be under 4.5 px on screen, it is not drawn at all. Keep diagrams compact (see 4).

### 3.4 Colours on a board

- `"1"` red `#E5484D`, `"2"` orange `#E8913B`, `"3"` yellow `#E3B341`, `"4"` green `#4FD08A`, `"5"` cyan `#56C8D8`, `"6"` purple `#A78BFA`. Same in light and dark themes.
- Or any `"#RRGGBB"` (`"#RGB"` works too). The app itself writes hex.
- Anything else (`"7"`, `"red"`) is ignored: the default look.
- On a shape, the colour is the border and a faint tint of the fill. On a label, the text. On a group, the dashed border. On an edge, the line, the arrowheads and the label.

### 3.5 Edge fields

Required: `id`, `fromNode`, `toNode`. An edge whose `fromNode` or `toNode` is not a node id is not drawn.

| Key | Value |
| --- | --- |
| `fromSide`, `toSide` | `"top"`, `"right"`, `"bottom"`, `"left"`. Absent: the side facing the other node, recomputed every time it is drawn. Any other value reads as `"bottom"` |
| `fromAt`, `toAt` | Synapso: 0–1 along that side from its top or left end (default 0.5). Only with a side |
| `toEnd` | absent or `"arrow"`: arrowhead at the target. `"none"`: no head (a plain line) |
| `fromEnd` | `"arrow"`: a second head at the source |
| `label` | text drawn at the middle of the line (of the longest leg, on an elbow) at 10 px, **one line**, on a small background chip |
| `color` | as nodes |
| `route` | Synapso: absent = curve, `"straight"`, `"elbow"` (right angles) |
| `dash` | Synapso: `true` for a dashed line |
| `strokeWidth` | Synapso: line width in px, default 1.5. The arrowhead grows with it |
| `bend` | Synapso: `[dx, dy]` px; the line passes through the midpoint of its ends moved by this |
| `fontFamily` | Synapso: `"mono"` for the label |

### 3.6 Style sampler

Every node look and edge style in one file. Copy what you need.

```json
{
  "nodes": [
    { "id": "frame", "type": "group", "x": -20, "y": -20, "width": 960, "height": 400, "label": "group (frame)", "color": "5" },
    { "id": "rect", "type": "text", "x": 0, "y": 20, "width": 160, "height": 56, "text": "rectangle" },
    { "id": "oval", "type": "text", "x": 240, "y": 20, "width": 180, "height": 64, "text": "ellipse", "shape": "ellipse", "color": "4" },
    { "id": "tri", "type": "text", "x": 500, "y": 0, "width": 120, "height": 96, "text": "triangle", "shape": "triangle", "color": "2" },
    { "id": "words", "type": "text", "x": 720, "y": 30, "width": 180, "height": 40, "text": "a bare label,\nleft-aligned", "shape": "label" },
    { "id": "bold", "type": "text", "x": 0, "y": 200, "width": 160, "height": 64, "text": "bold, 15 px,\nthick border", "fontWeight": "bold", "fontSize": 15, "strokeWidth": 3, "color": "#56C8D8" },
    { "id": "mono", "type": "text", "x": 240, "y": 200, "width": 180, "height": 56, "text": "mono, right", "fontFamily": "mono", "align": "right", "color": "6" },
    { "id": "turned", "type": "text", "x": 720, "y": 210, "width": 120, "height": 48, "text": "rotated 10°", "rotation": 10, "color": "1" },
    { "id": "pen", "type": "text", "x": 480, "y": 190, "width": 160, "height": 80, "text": "(drawing)", "draw": [[0.05, 0.8], [0.3, 0.2], [0.55, 0.85], [0.95, 0.25]], "strokeWidth": 3, "color": "3" }
  ],
  "edges": [
    { "id": "e1", "fromNode": "rect", "fromSide": "right", "toNode": "oval", "toSide": "left", "label": "curve" },
    { "id": "e2", "fromNode": "tri", "fromSide": "bottom", "toNode": "pen", "toSide": "top", "route": "straight", "toEnd": "none", "label": "straight, no head" },
    { "id": "e3", "fromNode": "rect", "fromSide": "bottom", "toNode": "mono", "toSide": "top", "route": "elbow", "dash": true, "label": "elbow, dashed" },
    { "id": "e4", "fromNode": "bold", "fromSide": "right", "toNode": "mono", "toSide": "left", "fromEnd": "arrow", "strokeWidth": 3, "color": "4", "label": "two heads" }
  ]
}
```

### 3.7 Limits to know

- A group does not own anything. Nodes are "in" it only because they sit inside its box; moving the group in the app moves only the group. Make the group's box cover its contents.
- Edges attach to the node's **unrotated** box. Do not rotate nodes that have edges.
- Edges attach to the middle of a side of the box. For an ellipse that is on the outline; for a triangle only `top` (the apex) and `bottom` touch the shape.
- Captions and labels are plain text. Long edge labels do not wrap.

## 4. Layout rules

Follow these mechanically and the result is readable without looking at it.

**Sizes** (11 px text, about 6 px per character, 14 px per line):

- Box node: `width = max(120, 6 × longest_line_chars + 24)`, at most 280; break longer text with `\n`. `height = max(56, 14 × lines + 28)`.
- Ellipse: 1.25 × that width, one or two lines.
- Group: 40 px padding around its contents on every side. Leave 24 px free **above** it for the group label.
- File card for a note: 240 × 120 (taller shows more text). Picture: keep the image's aspect ratio, about 320 wide.
- Bigger text: scale the per-character and per-line numbers by `fontSize / 11`.

**Grid:**

- Put nodes on a grid. Column pitch = widest node in the column + 80. Row pitch = tallest node in the row + 60.
- A labelled edge needs `6 × label_chars + 40` px (at least 80) of empty line between the two nodes, and the label must not sit on a group's border.
- Keep the whole board within about 1600 × 1000 px, or text disappears when the board is fitted to the window. Split bigger diagrams into several boards and link them with file cards.

**Edges:**

- Pin both sides. Flow top-to-bottom: `bottom` → `top`. Left-to-right: `right` → `left`. A side branch: `right` → `left`.
- Use `"route": "straight"` when the two sides face each other on one axis. Use `"route": "elbow"` for turns and loop-backs. Leave the default curve for mind maps.
- An edge must not cross a node. When a loop-back would, route it around the outside with an elbow from a side that faces empty space.
- Give every edge a different pair of sides on the same node where possible, so lines do not overlap.

**Overlaps:** before writing, check that no two node boxes (except a group and the nodes inside it) intersect, counting a 20 px margin.

## 5. Rules for agents

**Writing:**

- Write the whole file at once: write a temporary file in the same folder, then rename it over the target. The app does the same.
- Pretty-printed or compact JSON both load. The app rewrites the file pretty-printed in its own key order, but only when the user edits the board or renames a file it points at.
- Touch only the files the task needs. Never edit `.trash/`, temporary files or `-unsaved` files. Edit `.synapso.json` only to set colours.

**When the app is open:**

- The app has no file watcher. It reads a note or board when it opens it, and does not notice your write while it is open.
- It never overwrites a file that changed on disk after it read it: if the user then edits the same note or board, their version is saved beside yours as `<name>-unsaved.md` or `<name>-unsaved.canvas`, and the app says so.
- So: prefer files the user does not have open, and tell the user what you changed so they reopen it.
- A board that fails to load opens empty and **read-only**, and the app never saves over it. Fix the file and reopen it.

**Ids:** use short readable ids (`start`, `check`, `e-yes`). When you add to an existing board, read every node and edge id first and pick new ones that are not taken by either.

**Validate a canvas before saving:**

1. The file is valid JSON; the top level is an object.
2. `nodes` and `edges` are arrays.
3. Every node has `id`, `type`, `x`, `y`, `width`, `height`; `type` is `text`, `file` or `group`; every text node has `text`.
4. All ids are unique across nodes **and** edges.
5. Every edge has `id`, `fromNode`, `toNode`, and both point at existing node ids.
6. Sides are `top`/`right`/`bottom`/`left`; colours are `"1"`–`"6"` or `#RRGGBB`.
7. Every `file` path exists in the vault (or the card shows as missing).
8. Groups come before other nodes in `nodes`.
9. No two non-group boxes overlap; every caption fits its box by the sizes in section 4.

## 6. Recipes

### 6.1 Flowchart

Start and end are ellipses, steps are rectangles, a decision is a yellow rectangle whose text is a question (there is no diamond). Yes goes down, no goes right, and the loop comes back into the side of an earlier step.

```json
{
  "nodes": [
    { "id": "start", "type": "text", "x": 0, "y": 0, "width": 160, "height": 56, "text": "Order received", "shape": "ellipse" },
    { "id": "read", "type": "text", "x": 0, "y": 116, "width": 160, "height": 56, "text": "Check the stock" },
    { "id": "check", "type": "text", "x": 0, "y": 232, "width": 160, "height": 56, "text": "In stock?", "color": "3", "fontWeight": "bold" },
    { "id": "ship", "type": "text", "x": 0, "y": 348, "width": 160, "height": 56, "text": "Ship the order" },
    { "id": "done", "type": "text", "x": 0, "y": 464, "width": 160, "height": 56, "text": "Done", "shape": "ellipse" },
    { "id": "wait", "type": "text", "x": 280, "y": 232, "width": 160, "height": 56, "text": "Wait one day" }
  ],
  "edges": [
    { "id": "e1", "fromNode": "start", "fromSide": "bottom", "toNode": "read", "toSide": "top", "route": "straight" },
    { "id": "e2", "fromNode": "read", "fromSide": "bottom", "toNode": "check", "toSide": "top", "route": "straight" },
    { "id": "e-yes", "fromNode": "check", "fromSide": "bottom", "toNode": "ship", "toSide": "top", "route": "straight", "label": "yes" },
    { "id": "e-no", "fromNode": "check", "fromSide": "right", "toNode": "wait", "toSide": "left", "route": "straight", "label": "no" },
    { "id": "e-loop", "fromNode": "wait", "fromSide": "top", "toNode": "read", "toSide": "right", "route": "elbow" },
    { "id": "e3", "fromNode": "ship", "fromSide": "bottom", "toNode": "done", "toSide": "top", "route": "straight" }
  ]
}
```

### 6.2 Mind map

The topic in the middle as a bold ellipse, branches left and right, one colour per branch, default curves with sides left free so they follow the nodes.

```json
{
  "nodes": [
    { "id": "root", "type": "text", "x": -100, "y": -36, "width": 200, "height": 72, "text": "Product launch", "shape": "ellipse", "fontSize": 15, "fontWeight": "bold" },
    { "id": "mkt", "type": "text", "x": 220, "y": -150, "width": 150, "height": 48, "text": "Marketing", "color": "1" },
    { "id": "eng", "type": "text", "x": 220, "y": 102, "width": 150, "height": 48, "text": "Engineering", "color": "4" },
    { "id": "money", "type": "text", "x": -370, "y": -150, "width": 150, "height": 48, "text": "Budget", "color": "3" },
    { "id": "time", "type": "text", "x": -370, "y": 102, "width": 150, "height": 48, "text": "Timeline", "color": "6" },
    { "id": "blog", "type": "text", "x": 450, "y": -210, "width": 140, "height": 44, "text": "Blog post", "color": "1" },
    { "id": "mail", "type": "text", "x": 450, "y": -130, "width": 140, "height": 44, "text": "Newsletter", "color": "1" },
    { "id": "freeze", "type": "text", "x": 450, "y": 62, "width": 140, "height": 44, "text": "Feature freeze", "color": "4" },
    { "id": "load", "type": "text", "x": 450, "y": 142, "width": 140, "height": 44, "text": "Load test", "color": "4" },
    { "id": "ads", "type": "text", "x": -590, "y": -148, "width": 140, "height": 44, "text": "Ads: $5k", "color": "3" },
    { "id": "may", "type": "text", "x": -590, "y": 104, "width": 140, "height": 44, "text": "Ship by May 1", "color": "6" }
  ],
  "edges": [
    { "id": "r-mkt", "fromNode": "root", "toNode": "mkt", "toEnd": "none", "color": "1" },
    { "id": "r-eng", "fromNode": "root", "toNode": "eng", "toEnd": "none", "color": "4" },
    { "id": "r-money", "fromNode": "root", "toNode": "money", "toEnd": "none", "color": "3" },
    { "id": "r-time", "fromNode": "root", "toNode": "time", "toEnd": "none", "color": "6" },
    { "id": "m-blog", "fromNode": "mkt", "toNode": "blog", "toEnd": "none", "color": "1" },
    { "id": "m-mail", "fromNode": "mkt", "toNode": "mail", "toEnd": "none", "color": "1" },
    { "id": "e-freeze", "fromNode": "eng", "toNode": "freeze", "toEnd": "none", "color": "4" },
    { "id": "e-load", "fromNode": "eng", "toNode": "load", "toEnd": "none", "color": "4" },
    { "id": "b-ads", "fromNode": "money", "toNode": "ads", "toEnd": "none", "color": "3" },
    { "id": "t-may", "fromNode": "time", "toNode": "may", "toEnd": "none", "color": "6" }
  ]
}
```

### 6.3 Architecture diagram with a group

Services inside a group, the client outside it, data stores as ellipses. The group is first in `nodes` so it is drawn behind; elbows go around the boxes instead of through them.

```json
{
  "nodes": [
    { "id": "backend", "type": "group", "x": 220, "y": -20, "width": 740, "height": 300, "label": "backend (one VPS)", "color": "5" },
    { "id": "client", "type": "text", "x": -40, "y": 40, "width": 140, "height": 56, "text": "Web app" },
    { "id": "api", "type": "text", "x": 260, "y": 40, "width": 160, "height": 56, "text": "API server", "fontWeight": "bold" },
    { "id": "queue", "type": "text", "x": 510, "y": 36, "width": 170, "height": 64, "text": "Redis queue", "shape": "ellipse" },
    { "id": "worker", "type": "text", "x": 770, "y": 40, "width": 150, "height": 56, "text": "Job worker" },
    { "id": "db", "type": "text", "x": 510, "y": 176, "width": 170, "height": 64, "text": "Postgres", "shape": "ellipse", "color": "4" }
  ],
  "edges": [
    { "id": "c-api", "fromNode": "client", "fromSide": "right", "toNode": "api", "toSide": "left", "route": "straight", "label": "HTTPS" },
    { "id": "api-q", "fromNode": "api", "fromSide": "right", "toNode": "queue", "toSide": "left", "route": "straight", "label": "enqueue" },
    { "id": "q-w", "fromNode": "queue", "fromSide": "right", "toNode": "worker", "toSide": "left", "route": "straight", "label": "consume" },
    { "id": "api-db", "fromNode": "api", "fromSide": "bottom", "toNode": "db", "toSide": "left", "route": "elbow", "label": "read/write" },
    { "id": "w-db", "fromNode": "worker", "fromSide": "bottom", "toNode": "db", "toSide": "right", "route": "elbow", "label": "write", "dash": true }
  ]
}
```

### 6.4 A board that links notes

File cards show live content from notes: the whole note, one section (`subpath`), or a picture. Say the vault has these two notes and a picture at `assets/board.png` (1440 × 900):

```markdown
# Launch plan

We ship the beta to the waiting list first. Costs are in [[budget]].

## Risks

- [ ] Load test the signup flow ^load-test
- [ ] Legal review of the terms
```

That is `launch/plan.md`. And `launch/budget.md`:

```markdown
# Budget

| item    | cost |
| ------- | ---- |
| Ads     | 5000 |
| Hosting | 300  |
```

The board, `launch/launch.canvas`. Note that `file` paths are relative to the vault, not to the board:

```json
{
  "nodes": [
    { "id": "title", "type": "text", "x": 0, "y": -60, "width": 420, "height": 32, "text": "Launch: working board", "shape": "label", "fontSize": 20, "fontWeight": "bold" },
    { "id": "plan", "type": "file", "x": 0, "y": 0, "width": 260, "height": 140, "file": "launch/plan.md" },
    { "id": "risks", "type": "file", "x": 340, "y": 0, "width": 260, "height": 140, "file": "launch/plan.md", "subpath": "#Risks" },
    { "id": "ask", "type": "text", "x": 680, "y": 30, "width": 170, "height": 80, "text": "Ask finance\nabout Q3", "color": "3" },
    { "id": "budget", "type": "file", "x": 0, "y": 220, "width": 260, "height": 140, "file": "launch/budget.md" },
    { "id": "shot", "type": "file", "x": 340, "y": 220, "width": 320, "height": 200, "file": "assets/board.png" }
  ],
  "edges": [
    { "id": "e-risks", "fromNode": "plan", "fromSide": "right", "toNode": "risks", "toSide": "left", "route": "straight", "label": "section" },
    { "id": "e-costs", "fromNode": "plan", "fromSide": "bottom", "toNode": "budget", "toSide": "top", "route": "straight", "label": "costs" },
    { "id": "e-ask", "fromNode": "ask", "fromSide": "left", "toNode": "risks", "toSide": "right", "route": "straight", "dash": true, "toEnd": "none", "color": "3" }
  ]
}
```

To quote a single line instead of a section, use `"subpath": "#^load-test"`. To point at another board, use `"file": "roadmap.canvas"`.
