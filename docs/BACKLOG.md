# Backlog: owner requests for the sketchbook and the design

Every request the project owner made in the design sessions of 2026-12-11 and
2026-12-12, in our words, so none has to be written twice. The verbatim
messages are kept locally in `lab/research/owner-notes/verbatim.md`. An item
leaves this list only as **done** (with the commit or artifact), **dropped**
(by the owner) or **deferred** (with the reason).

## How the work runs

- **Rust holds everything that must be exact:** taps and the pen latch,
  sheet frames and the viewport, outlines, hit tests, fills, moves, arrows,
  measuring. It lives in `crates/sketchbook`. The browser calls the same crate
  compiled to wasm. JavaScript only draws and forwards pointer events, so the
  prototype cannot drift from the tested logic. That drift is what made the
  double tap feel inconsistent. A probe on 2026-12-12 built the crate for the
  browser at 205 KB with no imports and no new dependency, about 10 ns a call.
- **Stages S1–S8 run in order.** Each ends with:
  - the gates green (`-D warnings` tests, clippy, fmt, wasm tests);
  - a commit to main, pushed;
  - for UI stages, a published prototype and screenshots checked against the
    items in that stage.
- **Research comes first** for each new tool family: notes in `lab/research/`,
  decisions in `docs/DECISIONS.md`.
- **Work stops for the owner** only on:
  - a look or brand choice with no clear winner (options are shown, other
    stages go on);
  - a new dependency;
  - a change to a ground rule;
  - a gate that cannot be made green.

## Agreed with the owner (2026-12-12)

- Order: the design canvas draft 3 (D1–D4) first, then S1–S8.
- The run does not stop between stages: each stage is pushed and published
  as it finishes, and the owner reviews when they choose.
- A single tap or click stops the latched pen (default); stopping on a double
  tap is a setting.
- The wasm exports live in a new small crate, `crates/sketchbook-web`: export
  attributes only, no other unsafe code, no new dependency.
- Ludwig Pad is rewritten, not extended (owner, 2026-12-12): a clean
  modular architecture as part of the overall infrastructure, with methodical
  code and named design patterns. The plan is `docs/SKETCHBOOK.md`. P4 is
  reference only, and no P4 code is carried over unreviewed.

## Stages

| Stage | Content | Items |
|---|---|---|
| S1 | Browser bridge: `crates/sketchbook-web` exports the crate to wasm; the page loads it; taps, latch, viewport, frames, outlines, hit, fill and edits go through it; book JSON in and out; a Node test runs the wasm; input-to-ink latency measured | A1 A2 A6 J2 J3 |
| S2 | Prototype 5 core: group buttons with flyouts and last used, the context bar, freehand and polyline, double tap for every tool, a fill tool whose patterns show only while it is active | A3 A4 A5 B1–B4 C1 H1 H4 |
| S3 | Select and arrange: select, move, Shift to copy, Tab through overlapping items, layers as a ruled notebook, sticky notes, text | A8 A9 F5 F6 H3 |
| S4 | Paper and scale: paper types and formats, trace opacity and edges, screen tones, scale bar, ‹ › scale steps, screen calibration, measure; layers as papers, hold and drag through a group, what you used last | A10 B9 B10 F1–F4 F7 G2 G3 |
| S5 | Instruments drawn properly: ruler, set squares, T-square, compass and beam compass, protractor, shaper template, drafting machine | D1–D6 |
| S6 | Media: colour pencil, marker, chalk, pastel, watercolour, paper tape; media as data; paper grain renderer | E1–E3 |
| S7 | Diagrams and annotation: bound and elbow arrows, labels, architectural arrow ends, leader with note, revision cloud, level/section/north marks, dimension tool, sketch packs | G3 I1 I2 K1 |
| S8 | Device pass and polish on every input device; prototype 5 final; the source copied to the lab | A7 J3 |

| D1–D4 | Design canvas draft 3: mark options, command icons, main view options, screen tone board | L1–L7 |

The size pass ran before S6 (after S5 the module was at its 640/200 KB
budget) and is done: 446 / 158 KB.

### S6 in steps

Research: `lab/research/sketch-media` (proposal and the renderer probe).
Decisions: "Strokes are shaped in time, not in samples" and "Ludwig Pad
paints the sheets with WebGL2".

| Step | Content | Where | State |
|---|---|---|---|
| S6.1 | Smoothing, simulated pressure, speed and tapers in time, not samples | `outline.rs` | done (f7c1067) |
| S6.2 | Media as data: the Draw group's media, each with curves for width, opacity and grain depth by pressure and speed; colour kept apart from the medium; old books migrate (blue pen → pen in blue, ochre and red pencil → colour pencil) | crate: `pen.rs`, `media`, format | done: six media in one table, former names read (grain depth joins the record in S6.3–S6.4, where it is used) |
| S6.3 | Paper height field: integer hash and value noise in sheet mm, three octaves, per stock, seeded by the sheet; bits pinned native and wasm | crate: a `grain` module | done: one 1024² lattice with its levels and their variance, the zoom-out rule, a place per sheet (DECISIONS "Paper grain is one lattice texture"); relief per stock waits for the S6.5 bench, view and table sheets for the owner |
| S6.4 | WebGL2 sheets: strips from the scene, a shader per medium, once-per-stroke passes, stencil fills, text textures, paper from the S6.3 field, instruments on a 2D overlay; compact vertex layout; context loss rebuilds | `sketchbook-web`, `apps/pad/` | planned |
| S6.5 | Swatch bench: each medium over pressure × speed at three zooms, hatch and crossing rows; the recorder for `ludwig.input-trace/1`; merge order does not change the pixels | `bench/`, browser check | planned |
| S6.6 | Paper tape item (E3) | crate and client | planned |

The speed term of the smoothing (1€ β) and pen prediction wait for recorded
traces from the S8 devices.

## Ledger

### A. Input and gestures
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| A1 | Double tap starts the pen with no pressure and the hand can lift; a tap stops it; timing must feel consistent | Tap recognizer and latch in the crate (ed3ee77); a single press lifts by default; called through wasm (S1) | S1 | done |
| A2 | Mouse: the second click starts drawing and it keeps drawing until the next click | Latch on mouse, lift on the next press; pad trace test and browser check (S1) | S1 | done |
| A3 | The double tap works with almost every tool (ruler, compass, shaper, line, fill, eraser) | Tools take pen-down/up from the latch, not from button state; each tool says whether it latches (`Tool::latching`) | S2 | done: a stroke held to an instrument edge latches like any pen stroke; the compass swings on hover after a tap instead |
| A4 | Polyline: a tap or click places a point, a double tap ends, a triple tap ends and closes | Tap counts from the recognizer; Enter keeps, Escape drops, Shift snaps the angle (`tests/tools.rs`) | S2 | done |
| A5 | Freehand stays the most expressive mode | Raw samples kept, outline derived | S2 | done |
| A6 | A drawn line is never lost ("pen lifted" dropped strokes) | A press that moved is a stroke, never dropped (taps tests); a late second touch keeps the line (pad test) | S1 | done |
| A7 | Works on phone, laptop trackpad, pen tablet, mouse in a browser, a Windows pen tablet | Device checklist with recorded traces | S8 | planned |
| A8 | Tab cycles through overlapping items at different depths | Hit list under the pointer, top first; Tab steps the candidate, the hint says "i of n" (`tool/select.rs`, `tests/arrange.rs`) | S3 | done |
| A9 | Select tool (hand): pick lines and shapes, move them, Shift to copy | Tap picks, Shift adds, a drag on empty paper lassoes; a drag moves, Alt drag copies (Shift stays for adding); Delete removes; each move is one edit, undone as a new version (`tool/select.rs`) | S3 | done |
| A10 | ‹ › buttons step the current scale | Closer and Farther (keys `=` and `-`) step the view through the standard scales, 1:1 to 1:5000, where the sheet is to scale, and through fixed zoom steps where it is not (`pad/zoom.rs`) | S4 | done |

### B. Group buttons
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| B1 | A few big group buttons float on one side; a click uses the last chosen; the group's tools open beside it | Superseded by B6 (owner, 2026-12-12): a hold opens the group, not a hover | S2 | done as B6 |
| B2 | Groups: **Sketch** (hand: select/move, free, polyline); **Draw** (pencil, pen, technical ink pen, brush, eraser, then colour pencil, marker, chalk, pastel, watercolour); **Tools** (ruler, compass, shaper, measure, dimension, tape); **Fill** (period tools: section liner, wash, screen tone); **Notes** (text, sticky note) | Group table as data (`tool/catalogue.rs`) | S2, S3, S5, S6 | Sketch, Draw (to marker), Fill and Notes done; Tools done in S5 (rule, set squares, drafting head, protractor, template, compass, straight lines, measure); dimension and tape S7, chalk to watercolour S6 |
| B3 | Hatch patterns show only while the fill tool needs them, never on the toolbar | Each tool lists the controls it reads; the context bar shows those only | S2 | done |
| B4 | Shows the last used, which ends up the most useful | Last used, stable positions, no reordering by use (DECISIONS); the key's face shows it | S2 | done |
| B5 | Carry the group buttons, last used and double tap over to the main app; the round keys too, if they work | Recorded as an app-wide rule; applied when the shell UI starts; `tools/icons/` already draws in the Ludwig icon style | later | decided |
| B6 | Group buttons as free-standing round keys like an old typewriter's; a quick tap picks the pictured (last) tool; a short hold opens the group as a column of smaller round keys | Chrome rim, cream face, sketched icon; hold 350 ms opens, release over a key picks, release elsewhere leaves the column open; Arrow keys from the keyboard (`apps/pad/keys.js`) | S2 | done |
| B7 | Tool icons drawn the way Ludwig's are; a tool that is also a Ludwig command has the same icon | `tools/icons/pad.py` draws them with the draft-3 pen; shared icons use the Ludwig source, colour and seed | S2 | done |
| B8 | Rims half as thin; the colour fills the whole inner circle and keeps a textured, translucent paper feel; nuanced bright hues; a digital paper tablet look; no row of buttons at the bottom, everything fitted on the left | One rail on the left: tool keys, then value keys, then undo, redo, layers, book and zoom at its foot; no top or bottom bar, the paper runs full bleed. 2.5 px rim; a grained wash per group (sky, amber, teal, coral, leaf); value keys show their value and open their choices beside the rail; a fixed grain on the paper | S3 | done |
| B9 | A touch and hold on a group key opens its column, like a click and hold; dragging up or down while holding walks through the keys | `keys.js`: the hold opens the column at the pressed key; the drag walks one key per 28 px or onto the key under the finger, with a short vibration where the device has one; the release picks; pen, mouse and touch alike | S4 | done |
| B10 | The interface stays in the background, unfolds in one direction when needed, and hands you what you used last instead of defaults | One settings record (`pad/prefs.rs`): the last tool per group, style, lift, calibration, the last paper per kind of sheet and the last scale; the client keeps it between visits (DECISIONS) | S4 | done; each stage keeps to it |

### C. Context bar
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| C1 | Stroke size, stroke style (continuous, dashed, dotted, dash-dot), colour from the limited palette plus RGB entry | Size, dash and colour as data on the stroke (`pen.rs`, `dash.rs`); nine palette colours, the instrument's own colour, any RGB; shown as value keys on the rail (B8), the colour as a two-column grid | S2, S3 | done |

### D. Instruments
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| D1 | Ruler: keep the behaviour (ortho with Shift); a realistic acrylic look | Drawn to real proportions, mm ticks | S5 | done: 300 mm acrylic rule, its mm scale reads the drawing at the sheet's scale; Shift or straight lines draw on the quick rule |
| D2 | Compass: keep the behaviour; redesign the instrument in our design language, metal and realistic | Bow compass; a beam compass for large radii | S5 | done: bow compass in steel and brass to 140 mm radius, beam compass beyond, a rose under the needle |
| D3 | Shaper: draw all kinds of shapes, interactive like ruler and compass, the first classic template look made realistic | Translucent template with cut-outs (circles, squares, ellipses, arcs) | S5 | done: shape template (circles, squares, ellipses with centre marks); a stroke started by a hole runs round it |
| D4 | Realistic set squares, T-square, drafting machine | Same drawing method | S5 | done: 45° and 30/60° set squares, drafting head; the rule's parallel motion does the T-square's job |
| D5 | Period drafting tools with a retro feel, but abstract and functional | Material and wear, without decoration | S5 | looks done (clear acrylic with a lit bevel, brushed steel, brass, engraving); wear not drawn |
| D6 | Bring back the instrument graphics of the earlier prototypes: ruler, compass, protractor, set square, shape template, drafting machine (owner's reference pictures: a drafting machine, a shape template with a protractor, a pencil study of compass, protractor, ruler and paper roll) | Research note on prototypes 2–4 and the real instruments first; then drawn from that note | S5 | done: research note lab/research/instruments, then drawn from it |

### E. Media
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| E1 | Pencil, pen, ink pen, brush, eraser; add chalk, pastel, watercolour (plus colour pencil, marker) | Media as data curves (width, opacity, grain by pressure and speed) | S6 | partly built in prototypes |
| E2 | Media must be controlled and satisfying to use | Rust centreline shaped in time (S6.1), a shader per medium, grain anchored to the paper (lab `sketch-media`, renderer probe) | S6 | S6.1 done; renderer decided |
| E3 | Paper tape tool, for realism | Tape strip item, torn ends, holds a sheet corner | S6 | planned |

### F. Paper, layers, notes
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| F1 | Paper types: neutral tracing with rough edges, matte/satin/gloss white, yellow detail tracing, blueprint, blackboard | Seven stocks as data (`paper.rs`: tone, tooth, sheen, dark); the ground is derived (`ground.rs`) and painted with a cached tooth tile (`ground.js`) | S4 | done |
| F2 | Industry standard sizes | ISO A4–A0 upright or across, rolls 297–914 mm wide (1200 mm cut), or endless | S4 | done |
| F3 | Opacity per tracing sheet; edge effects that can be switched | Veil per trace sheet; edge cut (soft shadow), torn (both ends, seeded by the sheet) or taped (four strips); set in the Layers panel | S4 | done |
| F4 | Screen tones: not too yellow, white not too white, cooler but human, not flat; separate from the brand palette; 3 tones getting lighter as sheets stack; a lab bench for continuous tests | Set A neutral-cool ships: matte #FBFCFE, tracing veil #F2F5F8 at 0.45, which over matte gives set A's first ground #F7F9FB; the bench is `lab/screen/` (ignored), for trials on real screens | S4 | done |
| F5 | Layers as a pop-up on the left that looks like a small ruled notebook: add, rename, hide, lock, reorder, opacity | Layers are the book's sheets: the Layers key (the notebook until S4) opens them beside the rail, top sheet first; rename in place, hide, lock (a locked sheet takes no marks), up and down, remove, veil for trace sheets; each is a pad command and an edit | S3 | done |
| F6 | Sticky notes | Note item: text and sticky note tools; four sticky papers; typed in place, measured by the client, kept by the pad; moved and copied with select | S3 | done |
| F7 | The tracing papers are the layers: textured, old-school sketching papers, with texture, colour and transparency as each layer's attributes | Every sheet has a paper stock; the notebook became the Layers panel (paper, size, edge, veil, scale per sheet) (DECISIONS) | S4 | done |

### G. Scale and measurement
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| G1 | A sketch over a scaled 2D view stays on scale; the camera is saved with it | Sheet frame stored, screen derived, home saved (ed3ee77) | — | done |
| G2 | Adjustable scale bar at the bottom; real scale shown on different screens | A page carries 1:N or not to scale; the bar shows the longest round length that fits (1, 2, 5 × 10ⁿ); screen calibrated against an ID-1 card or a 50 mm ruler, kept between visits | S4 | done |
| G3 | Measuring and dimension tools | Measure (Tools group) reads real lengths where a scale exists and is refused on "not to scale" (`tool/measure.rs`); the dimension item follows in S7 | S4, S7 | measure done; dimension S7 |

### H. Fills and hatches
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| H1 | Basic hatches and solid fills with good UI | Crate fill and hatch (4a161fb); the Fill group and its pattern keys | S2 | done |
| H2 | Metric/EU standards first; the common hatch text format | `crates/material` M1 (aabe8bc) | — | done |
| H3 | Fill applied at the wrong depth among overlapping regions | Tab steps through the nested regions under the pointer before filling, holes kept (`tool/filler.rs`) | S3 | done |
| H4 | The hatch tool should be more useful and inspiring | Period tools in the Fill group (section liner, wash, screen tone); a tap fills the smallest closed region around it, holes kept; a drag lays a lasso | S2 | done; live preview on the region in S3 |

### I. Diagrams and annotation
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| I1 | Arrows for architecture diagrams and annotations | Ends bound to items (target, focus, gap), right-angle routing on a sparse grid, labels on arrows, tool lock, number keys, seeded roughness | S7 | researched |
| I2 | Architecture's own marks | Arrow ends (dot, open, closed, oblique tick), leader with note, revision cloud, level/section/north marks | S7 | planned |

### J. Coordinates and efficiency
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| J1 | Rebuild the coordinate engine cleanly | Frames, viewport, home (ed3ee77) | — | done |
| J2 | One engine, no duplicate logic in the browser | `crates/sketchbook-web` and the thin client Ludwig Pad, `apps/pad/`; layers and rules in `docs/SKETCHBOOK.md` | S1 | done |
| J3 | Fast and light | Budgets: input p99 < 1 ms (0.43 measured); wasm ≤ 512 KB raw / 160 KB gzip (446 / 158 after the size pass: the crate's own JSON codec, DECISIONS "Ludwig Pad reads and writes its JSON itself"); 60 fps panning a 10 000-stroke book checked in S8 | S1, S8 | size pass done; 60 fps check in S8 |
| J4 | A clean module, usable in other projects | No workspace dependency (layering test) | — | rule |

### K. Extension
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| K1 | The community can add custom tools and share them | Sketch packs as data only (media, papers, templates, stamps, hatches), `ludwig.sketch-pack/1`; code plug-ins deferred for safety | S7 | planned |

### L. Design canvas (brand and UI)
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| L1 | Column mark: shown alone, more abstract; no dashed lines, no dots behind the Ls, no outer beige boxes; one clay colour, no line weights. Options: no grey outline; outer outline only; outer outline + black Ls; black Ls only. Smaller sizes get more abstract and may change colour | Board "Column mark, reduced": three ring families × six options, size ladder 240→18 px, small sizes in five colours | D1 | done (canvas draft 3) |
| L2 | Wordmark in the display font, bold italic, the column section in place of the square dot, carefully refined | Draft 2 base | D1 | in progress |
| L3 | Palette extended; pencil, ink and blue pen for different roles | Draft 2 | D1 | done in draft 2 |
| L4 | Command icons as large as their frame allows, with weight or fills and sparse colour for group, kit or action; hand-sketched and unique | Icons draft 3: drawings fit to 21.6 of 24 units, heavier pen per size, fills on the acted-on part, colour by kind of action (look, draw, make, change, file) | D2 | done (canvas draft 3) |
| L5 | Main view: simple, but new and intriguing, not standard | Three options on canvas draft 3: A sheet on the table (title block as status bar), B cut first (level ruler, live section strip), C one line (tools, command and stage in one bar) | D3 | options drawn, owner picks |
| L6 | Ideas kept: radial "weapon wheel" for a general choice (not tools); tools tied to design stage | Ideas board | — | kept |
| L7 | Terminal and chat combined at the bottom centre, collapsible | One command field at the bottom centre in all three view options: `/` command, `?` ask, values typed straight in | D3 | done (canvas draft 3) |
| L8 | Name the sketchpad officially Ludwig Pad | App, page title and docs (02de3f6) | — | done |

### M. Materials
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| M1 | Generate material textures and hatches internally and efficiently; imports possible later | `crates/material`; M2 cell patterns next, then seeded textures (lab `materials-synthesis`) | after S8 | M1 done |
