# Backlog: owner requests for the sketchbook and the design

Every request the project owner has made since 2026-12-11, in our words, so none has to be written twice. The
verbatim messages are kept locally in `lab/research/owner-notes/verbatim.md`. An item leaves this list only as
**done** (with the commit or artifact), **dropped** (by the owner) or **deferred** (with the reason).

## How the work runs

- **Rust holds everything that must be exact:** taps and the pen latch, sheet frames and the viewport, outlines,
  hit tests, fills, moves, arrows, measuring. It lives in `crates/sketchbook`. The browser calls the same crate
  compiled to wasm. JavaScript only draws and forwards pointer events, so the prototype cannot drift from the
  tested logic. That drift is what made the double tap feel inconsistent.
- **Stages S1–S8 run in order.** Each ends with:
  - the gates green: CI's five (fmt, clippy, `-D warnings` tests, the wasm tests, `cargo deny`), and locally `node
    tools/pad-check.mjs` after a pad change, `node tools/web-check.mjs` after a preview change and the OCCT tests
    after an engine or kernel change (T10);
  - commits of up to about 400 changed lines, tests and goldens aside; a bigger step splits (T8);
  - a commit to main, pushed;
  - for UI stages, a published prototype. A test that drives the module pins the behaviour; screenshots check only
    the look (T3).
- **Every owner message is recorded before work on it starts:** verbatim in `lab/research/owner-notes/verbatim.md`,
  and each request in it as a row here, with a review stage. A message that arrives mid-turn is recorded first,
  then the work goes on.
- **A question for the owner gets its line, in full, under "Waiting on the owner" when it arises,** before the work
  goes on. Session notes do not survive a compressed context (T9).
- **Research comes first** for each new tool family: notes in `lab/research/`, decisions in `docs/DECISIONS.md`.
- **Work stops for the owner** only on:
  - a look or brand choice with no clear winner (options are shown, other stages go on);
  - a new dependency;
  - a change to a ground rule;
  - a gate that cannot be made green.

## Agreed with the owner (2026-12-12)

- Order: the design canvas draft 3 (D1–D4) first, then S1–S8.
- The run does not stop between stages: each stage is pushed and published as it finishes, and the owner reviews
  when they choose.
- A single tap or click stops the latched pen (default); stopping on a double tap is a setting.
- The wasm exports live in a new small crate, `crates/sketchbook-web`: export attributes only, no other unsafe
  code, no new dependency.
- Ludwig Pad is rewritten, not extended (owner, 2026-12-12): a clean modular architecture as part of the overall
  infrastructure, with methodical code and named design patterns. The plan is `docs/SKETCHBOOK.md`. P4 is reference
  only, and no P4 code is carried over unreviewed.

## Waiting on the owner

None open. Question 20 (P1, how the size pass wins its 3 KiB) was answered on 2026-12-16: size is not a goal,
performance is (V28); the measurements are in `lab/research/pad-size/README.md`, "P1". Questions 17–19 (the
critique V27) were answered on 2026-12-16: 17 pad features keep sharing the queue; 18 the agent build starts after
N11; 19 the docs stay as they are.
Questions 1–16 were answered on 2026-12-16 (V25; verbatim in the owner notes); each answer is in its
row: 1 plain names (D10, D11); 2 V selects, E erases (A14); 4 no quick measure beside the dimension (G4); 5 the
close key stays top right (L18); 6 zoom to fit keeps Ctrl 0 only (B21); 7 the value keys stay while values are set,
as built (C7); 8 match properties changes items only, as built (H6); 9 the instruments' handles, centres and sizes
(D15–D19); 10 the drink's light moves, a lens stops a stroke (D10, D11); 11 on touch only a press on a key wakes it
(B20); 12 the page may time showing keys (T2); 13–15 the agent hosts (N3, AGENT-MODEL "Hosts"); 16 Area keeps
nothing (DECISIONS "A reading row keeps nothing; the agent measures it").

## Stages

| Stage | Content | Items |
|---|---|---|
| S1 | Browser bridge: `crates/sketchbook-web` exports the crate to wasm; the page loads it; taps, latch, viewport, frames, outlines, hit, fill and edits go through it; book JSON in and out; a Node test runs the wasm; input-to-ink latency measured | A1 A2 A6 J2 J3 |
| S2 | Prototype 5 core: group buttons with flyouts and last used, the context bar, freehand and polyline, double tap for every tool, a fill tool whose patterns show only while it is active | A3 A4 A5 B1–B4 C1 H1 H4 |
| S3 | Select and arrange: select, move, Shift to copy, Tab through overlapping items, layers as a ruled notebook, sticky notes, text | A8 A9 F5 F6 H3 |
| S4 | Paper and scale: paper types and formats, trace opacity and edges, screen tones, scale bar, ‹ › scale steps, screen calibration, measure; layers as papers, hold and drag through a group, what you used last | A10 B9 B10 F1–F4 F7 G2 G3 |
| S5 | Instruments drawn properly: ruler, set squares, T-square, compass and beam compass, protractor, shaper template, drafting machine | D1–D6 |
| W0 | One base maths: the kernel's K0 values, exact predicates, angles and intervals under kernel, material and sketchbook; the duplicate vector types and angle modules go | O8 |
| W1 | One command table and lifecycle: `ops` rows hosted by both programs, spec 12's operator contract with operators, tools and aids, chrome state as a pure module; the pad's catalogue becomes rows plus a binding | O3 O5 O7 |
| R1 | Review of S2–S5 (owner, 2026-12-12): keys that stay pressed, the Sketch order, one pencil key, one fill key, lighter keys, Esc/Enter for instruments, scaling instruments, measure as a dimension, a drawn eraser, match properties, brush size and opacity on the paper, the group preview on hover, the tool's keys under its group key, keys that rest out of sight; the eraser's own group, a size wheel, the hatch icon | A11 B11–B18 C2 C3 D7 D8 E4 G4 H5–H7 |
| R2 | Second review (owner, 2026-12-12): a double tap resets a rotation or a size; two instruments of character, the round glasses (a magnifier) and the cocktail glass (a circle rim), fixed in size | D9–D11 |
| R3 | Third review (owner, 2026-12-12): a public test site to try both programs on a tablet; the file key top left; the close key and the PAD command; the pad tracing over Ludwig's views; an agent drawing beside the user | P1–P7 |
| R4 | Fourth review (owner, 2026-12-12): value keys only while their command runs, the colour key for a selection; a wheel that shows the line; smaller instruments; fill by circle and window; rectangular windows that take what they touch or what is inside | A12 C4 C5 D12 H8 |
| R5 | Fifth review (owner, 2026-12-12): the zoom key back under the layers key; a more detailed cross on the file key; keys that rest and wake in a set order (the file key last to rest and first back, the others back as the pointer nears them), with the times as settings and a calm default | B19 B20 L16 |
| R6 | Fault report (owner, 2026-12-12): nothing draws, or the eraser takes everything; check the wiring | F9 A12 |
| R7 | Seventh review (owner, 2026-12-12): complete the pad and consolidate the shared modules (text and fonts, plot, pop-ups, key bindings, the `.mies` format), then Ludwig in 2D, then a clean codebase and the base marked, then the kernel's compartments; a double tap that always works; hatch never called fill | A13 A14 B16 B19 B20 C2 C4 C5 C6 D10 D11 D12 F10–F14 H8 H9 L15–L19 N5 O4 O9–O11 K2 Q1 Q2 |
| R8 | Eighth review (owner, 2026-12-16): the open questions answered; instruments that drag anywhere, a full-size rotate grip, a centre the person places, the glasses at one size beside an A4 and their look; V and E; the wake on touch; the glass light and the lens | A14 B20 D10 D11 D15–D19 |
| S6 | Media: colour pencil, marker, chalk, pastel, watercolour, paper tape; media as data; paper grain renderer | E1–E3 |
| W2 | Underlay core and the pad host: import images and PDFs, place, calibrate by two points, crop, opacity, looks (mono, sepia, sketch); a PDF reader loaded only on import | O1 |
| W3 | Page core (formats, scale ladder, frames) and print at true scale, shared with produce | O2 O4 |
| W4 | The chat as a client of the command table, in both programs | O6 |
| W5 | Trace to model: paired commands turn a calibrated trace into a model proposal | O3 |
| S7 | Diagrams and annotation: bound and elbow arrows, labels, architectural arrow ends, leader with note, revision cloud, level/section/north marks, dimension tool, sketch packs | G3 I1 I2 K1 |
| S8 | Device pass and polish on every input device; prototype 5 final; the source copied to the lab | A7 J3 |
| D1–D4 | Design canvas draft 3: mark options, command icons, main view options, screen tone board | L1–L7 |
| D5 | Ludwig with the Pad's keys: round keys sized by importance, the floating mark that opens a row of pill keys, the command line as a typewriter platen, every command group placed to judge the clutter | L9 L10 L11 N1–N4 |

W0 is done: K0 is the base crate `crates/math` under material and the sketchbook (DECISIONS "K0 is the base
maths"). W1 is done: the command table and the lifecycle are the crate `crates/ops`, and the pad's catalogue binds
its rows (DECISIONS "The command table and its lifecycle are a crate"); A11, B11, B13 and B17 landed with it. W0
and W1 run before R1 (owner, 2026-12-12: the shared rewrite is accepted, "this is the process i trust"). A11 and
B13 are the lifecycle W1 defines, and E4 and H5 change rows of the table W1 creates. They follow the kernel's
method: seam first, then stages, each with a fixture both hosts pass (`lab/research/shared-modules`, DECISIONS
"Ludwig and the Pad share cores, not screens"). W2 runs after S6.4. W3–W5 run with produce and the agent.

The size pass ran before S6 and is done: 446 / 158 KB (the module had hit its 640/200 KB budget after S5).

### R7 in steps: the base

The owner's order (2026-12-12): complete the pad and consolidate the modules Ludwig will share, then a first Ludwig
in 2D on the pad's UI, then a clean codebase and the base marked complete, then the kernel's compartments, so the
2D and 3D commands are built on the right parts. Each step ends with the gates green, a push to main and the test
site updated. What the owner misses in daily use goes first.

Changed by Q4 (2026-12-13, the owner: "Command order as fits you best"): the kernel's 2D compartments (R7.8) and
Ludwig in 2D (R7.6) come next, command by command. Each shared module of R7.5 comes in with the first command that
needs it (key bindings with the first commands, text with text, plot with print). T4 and T11 go first.

| Step | Content | Items | State |
|---|---|---|---|
| R7.1 | Daily faults: the double tap that always works, the paper texture that scales, hatch never called fill, stand and landscape, the cross never black, the test drawings cleared | A13 F10 F11 F14 H9 L17 | done |
| R7.2 | The rail at rest and the mark: keys rest and wake in order with the times as settings, the zoom key under layers, the bigger file key, value keys only while their command runs, the wheel; the design canvas cleared; the provisional list of display settings both programs share | B16 B19 B20 C4 C5 L15 L16 L19 | done |
| R7.3 | Pop-ups: one template; Layers with an opacity slider and one EDIT key per sheet; the sheet's settings in a pop-up and the paper's edit mode (edges, corners, move) | F12 F13 L18 | done |
| R7.4 | Drawing: line opacity and flow as a value key, the value keys at the pointer on a two-finger click (first, asked 2026-12-12; done 1e76e20 but flow); then (asked after) the tool's keys under its key while it runs (B15), the hatch's outline with a fill and a stroke colour and a swap on X (H10), Shift and Alt on a drag decided (A9), the common design editors' shortcuts for the drawing values (A15); hatch by circle and by window, the round glasses and the cocktail glass, smaller instruments; the R1 remainder (the tool's keys under its group key, the eraser drawn as a thing, scaling instruments, measure as a dimension, match properties) | ~~C6 C7 B15 H10 A9 A15 H8 C2 D10 D11 D12 D7 D8 G4 H6~~ | done (flow waits for S6) |
| Retro | A retrospective and a critique of the work since 2026-12-11 (S6.1–S6.3, R1–R7.4; R7 most) in a fresh session, before any new work (owner, 2026-12-13); its findings become rows here | Q3 | done (T1–T10) |
| R7.5 | Shared modules: key bindings, text and fonts, plot, the `.mies` format; the rule that a program carries every module it uses | A14 O9 O4 O11 O10 K2 | each with the first command that needs it (Q4) |
| R7.6 | Ludwig in 2D on the pad's UI, sharing x and y and the data with the pad | N5 | next, with R7.8 (Q4) |
| R7.7 | Clean codebase; the base marked complete | Q1 | planned |
| R7.8 | The kernel's 2D compartments and the 2D commands one by one (Q4), then the 3D compartments for discussion (Q2); the steps are in `docs/PLANE.md` (Q6) | Q4 Q2 Q5 Q6 | started: M1 built (`crates/plane`, curves and their hits); M2 under way (snap targets, tracking, and D2: exact paths in the book), next the D5 research and 2.4 |

After the base: S6.4–S6.7 (the WebGL2 sheets, papers at true size, the swatch bench, tape, watercolour), S7
(diagrams and annotation), S8 (devices), W2 (underlays), W4–W5 (the chat, trace to model).

### S6 in steps

Research: `lab/research/sketch-media` (proposal and the renderer probe). Decisions: "Strokes are shaped in time,
not in samples" and "Ludwig Pad paints the sheets with WebGL2".

| Step | Content | Where | State |
|---|---|---|---|
| S6.1 | Smoothing, simulated pressure, speed and tapers in time, not samples | `outline.rs` | done (f7c1067) |
| S6.2 | Media as data: the Draw group's media, each with curves for width, opacity and grain depth by pressure and speed; colour kept apart from the medium; old books migrate (blue pen → pen in blue, ochre and red pencil → colour pencil) | crate: `pen.rs`, `media`, format | done: six media in one table, former names read (grain depth joins the record in S6.3–S6.4, where it is used) |
| S6.3 | Paper height field: integer hash and value noise in sheet mm, three octaves, per stock, seeded by the sheet; bits pinned native and wasm | crate: a `grain` module | done: one 1024² lattice with its levels and their variance, the zoom-out rule, a place per sheet (DECISIONS "Paper grain is one lattice texture"); relief per stock waits for the S6.5 bench, view and table sheets for the owner |
| S6.4 | WebGL2 sheets: strips from the scene, a shader per medium, once-per-stroke passes, stencil fills, text textures, paper from the S6.3 field, instruments on a 2D overlay; compact vertex layout; context loss rebuilds | `sketchbook-web`, `apps/pad/` | planned |
| S6.5 | Swatch bench: each medium over pressure × speed at three zooms, hatch and crossing rows; the recorder for `ludwig.input-trace/1`; merge order does not change the pixels | `bench/`, browser check | planned |
| S6.6 | Paper tape item, in the Notes group, yellowish (E3) | crate and client | planned |
| S6.7 | Watercolour: the colour wets the paper and spreads; dark edges, granulation in the paper's tooth (E5) | crate: a bleed derived per item; shader | research first |

R1 runs before S6.4: it fixes what the owner meets in daily use, and S6.4 then paints the rail it settles. Sheets
at true size, the desk round them and edges per paper (F8) are part of S6.4.

The speed term of the smoothing (1€ β) and pen prediction wait for recorded traces from the S8 devices.

## Ledger

### A. Input and gestures
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| A1 | Double tap starts the pen with no pressure and the hand can lift; a tap stops it; timing must feel consistent | Tap recognizer and latch in the crate (ed3ee77); a single press lifts by default | S1 | done |
| A2 | Mouse: the second click starts drawing and it keeps drawing until the next click | Latch on mouse, lift on the next press | S1 | done |
| A3 | The double tap works with almost every tool (ruler, compass, shaper, line, fill, eraser) | Tools take pen-down/up from the latch; each tool says whether it latches (`Tool::latching`) | S2 | done: the compass swings on hover after a tap instead |
| A4 | Polyline: a tap or click places a point, a double tap ends, a triple tap ends and closes | Tap counts from the recognizer; Enter keeps, Escape drops, Shift snaps the angle | S2 | done |
| A5 | Freehand stays the most expressive mode | Raw samples kept, outline derived | S2 | done |
| A6 | A drawn line is never lost ("pen lifted" dropped strokes) | A press that moved is a stroke, never dropped; a late second touch keeps the line | S1 | done |
| A7 | Works on phone, laptop trackpad, pen tablet, mouse in a browser, a Windows pen tablet | Device checklist with recorded traces | S8 | planned |
| A8 | Tab cycles through overlapping items at different depths | Hit list under the pointer, top first; Tab steps the candidate, the hint says "i of n" (`tool/select.rs`) | S3 | done |
| A9 | Select tool (hand): pick lines and shapes, move them, Shift to copy. Then (2026-12-12): "Shift + drag not sure, decide - which one moves and copies?" | As the common design editors do: a drag moves, Alt (Option) + drag copies, Shift adds (a tap, or the freehand loop of A12), Shift held while moving keeps 0°, 45° or 90° (`select::held`); a drag on empty paper lassoes; Delete removes; each move is one edit | S3, R7.4 | done |
| A10 | ‹ › buttons step the current scale | Keys `=` and `-` step the standard scales, 1:1 to 1:5000, where the sheet is to scale, and fixed zoom steps where it is not (`pad/zoom.rs`) | S4 | done |
| A11 | Esc ends the command and the instrument leaves the paper; Enter completes it and the instrument stays; choosing another tool mid-command keeps the instrument; a double tap on a lying instrument removes it | The `ops` lifecycle in the pad session, one rule for every instrument; Esc twice drops a line in progress, then the instrument | R1 | done (W1) |
| A12 | A window drawn with the pointer is a rectangle; with Shift it is a freehand loop. Dragged to the left it takes everything it touches; dragged to the right, only what lies wholly inside | One rule for every window (select, window eraser, window hatch), read from the drag's direction; touch-windows drawn dashed, inside-windows solid (`hit::Window`). The eraser never removes ink outside the window: dragged left it cuts at the edge, dragged right it takes the items wholly inside (R6) | R4 R6 | done |
| A13 | The double tap that starts drawing always works, slow or quick; it is still not consistent | The gap runs from the first release to the second press (500 ms, a setting from 250 to 1200 ms); timer ticks settle 120 ms late, so a queued press still pairs; a click that pairs with the stop click is part of the stop; the system's click count pairs what the rules miss. Replayed tests cover slow, quick, trackpad-tap, late-press and double-click-to-stop cases. Rhythm learning was rejected (DECISIONS) | R7.1 | done |
| A15 | The shortcuts users know from the common design editors, for consistency (2026-12-12) | X swaps the fill and stroke colours, D sets the defaults, `[` `]` step the size, the digits set the opacity (1 = 10 %, 0 = 100 %), `/` takes the outline off; never over a kept binding of the owner (A14). They are rows of the one command table, run with their chord. Two quick digits for an exact percent are not built. Tool letters are left out: H, L and T are already the owner's aliases for hatch, line and text | R7.4 | done |
| A14 | Keys, gestures, trackpad and mouse do what people expect from drawing programs; the owner's own gestures and aliases are never overridden; the bindings carry to Ludwig, some stay the pad's own | One binding table per program over the `ops` rows: shared defaults, program-only rows, the owner's set marked as kept; a test refuses a clash or an override of a kept binding | R7 | V selects and E erases (owner, 2026-12-16), built; `ops` test `the_owners_keys_are_kept`. The binding table per program planned |

### B. Group buttons
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| B1 | A few big group buttons float on one side; a click uses the last chosen; the group's tools open beside it | Superseded by B6 (owner, 2026-12-12): a hold opens the group, not a hover | S2 | done as B6 |
| B2 | Groups: **Sketch** (hand: select/move, free, polyline); **Draw** (pencil, pen, technical ink pen, brush, eraser, then colour pencil, marker, chalk, pastel, watercolour); **Tools** (ruler, compass, shaper, measure, dimension, tape); **Fill** (period tools: section liner, wash, screen tone); **Notes** (text, sticky note) | Group table as data (`tool/catalogue.rs`) | S2, S3, S5, S6 | Sketch, Draw (to marker), Fill, Notes and Tools done (S5); dimension and tape S7, chalk to watercolour S6 |
| B3 | Hatch patterns show only while the fill tool needs them, never on the toolbar | Each tool lists the controls it reads; the context bar shows those only | S2 | done |
| B4 | Shows the last used, which ends up the most useful | Last used, stable positions, no reordering by use (DECISIONS); the key's face shows it | S2 | done |
| B5 | Carry the group buttons, last used and double tap over to the main app; the round keys too, if they work | App-wide rule, applied when the shell UI starts; `tools/icons/` already draws in the Ludwig icon style | later | decided |
| B6 | Group buttons as free-standing round keys like an old typewriter's; a quick tap picks the pictured (last) tool; a short hold opens the group as a column of smaller round keys | Chrome rim, cream face, sketched icon; hold 350 ms opens, release over a key picks, release elsewhere leaves the column open; arrow keys work (`apps/pad/keys.js`) | S2 | done |
| B7 | Tool icons drawn the way Ludwig's are; a tool that is also a Ludwig command has the same icon | `tools/icons/pad.py` draws them with the draft-3 pen; shared icons use the Ludwig source, colour and seed | S2 | done |
| B8 | Rims half as thin; the colour fills the whole inner circle and keeps a textured, translucent paper feel; nuanced bright hues; a digital paper tablet look; no row of buttons at the bottom, everything fitted on the left | One rail on the left: tool keys, value keys, then undo, redo, layers and zoom at its foot (the file key heads it since P5); no top or bottom bar, the paper runs full bleed. 2.5 px rim; a grained wash per group (sky, amber, teal, coral, leaf); value keys show their value and open their choices beside the rail | S3 | done |
| B9 | A touch and hold on a group key opens its column, like a click and hold; dragging up or down while holding walks through the keys | `keys.js`: the drag walks one key per 28 px or onto the key under the finger, with a short vibration where available; the release picks; pen, mouse and touch alike | S4 | done |
| B10 | The interface stays in the background, unfolds in one direction when needed, and hands you what you used last instead of defaults | One settings record (`pad/prefs.rs`): last tool per group, style, lift, calibration, last paper per kind of sheet, last scale; the client keeps it between visits (DECISIONS) | S4 | done; each stage keeps to it |
| B11 | Sketch group order: free, line, hand, select | Catalogue order | R1 | done (W1) |
| B12 | Key colours lighter, less loud | Group washes lighter, rims kept | R1 | planned |
| B13 | Compass and straight-lines keys sometimes stay pressed | A key is pressed only while its tool is current: derived from the session, never kept in the page | R1 | done (W1) |
| B14 | A hover of 1 s on a group key shows its column at half size to the right; hovering the column brings it to full size | Hover preview in the rail; the hold (B6) and touch (B9) unchanged | R1 | done: `keys.js` (mouse and pen only; leaving key and column for 0.4 s closes it; a hold or another open column wins) |
| B15 | While a tool runs, its own keys (white circles) sit right under its group key and the other keys step aside; they come back when the command ends or the group key is pressed. Then (2026-12-12): "the white stroke buttons should appear right under the running command for as long as it runs, then at the bottom of the coloured buttons" | The rail lays out from the session's state: the running tool's controls under its group key; at rest (a selection's keys) under the last group key | R1, R7.4 | done; superseded by B22 (2026-12-13) |
| B16 | Keys rest out of sight when no pointer has come near for some seconds and come back smoothly on approach | Rest after idle, wake by proximity, focus or touch near the rail; no fade under reduced motion | R1 | done: by B20 |
| B17 | Straight lines key is not needed beside the rule | Removed; Shift draws on the quick rule as before | R1 | done (W1) |
| B18 | The eraser gets its own group key with its ways of erasing: the whole item (as now), what the cursor circle covers (its radius set like a stroke's size), and a window drawn on the paper that takes everything inside | Group `erase` with three entries on the one erase command; the circle and the window cut strokes and lines at their edge, a cut item splitting into pieces, one edit per gesture | R1 | done: `tool/eraser.rs`, `cut.rs` |
| B19 | The zoom key (the percentage or the scale) back under the layers key | The foot keys (undo, redo, layers, zoom) stay one block at the foot of the rail's first column; when the window is short the tool and value keys wrap, never the foot | R5 | done: `#foot` in `apps/pad/index.html` |
| B20 | Keys rest and wake in a set order, the times adjustable, the default a balanced clean screen: the file key rests last, 10 s after the last input, and is the first back on any input; the other keys come back when the pointer nears their place; a group of keys rests 6 s after the pointer last came near it (owner, 2026-12-12: "6 seconds for groups to hide") | One record of chrome timings among the settings (rest after idle, group rest, approach distance), defaults 10 s, 6 s and a key's width; touch, pen and keyboard wake the file key, focus wakes what it lands on; nothing fades under reduced motion. Refines B16 | R5 | done; on touch only a press on a key wakes it, a press near it draws (owner, 2026-12-16), built: a touch neither wakes by approach nor by a near press; `a_press_that_wakes_resting_keys_draws_nothing_and_on_touch_only_a_press_on_a_key_wakes_them`, checked in a browser |
| B21 | Holding the mark key (the file key) goes full screen, F too; Escape or F leaves it, no key in sight while it lasts (owner asked whether a double or triple click could leave it too) | `full_screen`, a shared instant on F (zoom fit keeps Ctrl 0); the pad keeps the flag, unkept between sessions; Escape leaves full screen before it puts the tool down; holding the mark key's place leaves it on a screen with no keyboard. Double and triple taps stay the pen's (A13), so they do not leave | R7 | done |
| B22 | (2026-12-13) "make buttons on the pad 15% smaller and put all the white buttons under the colourful ones permanently (they should auto hide after 5 seconds) and only appear if they are needed in the scene" | Every key 15% smaller (`--k` in `apps/pad/index.html`). The value keys sit under the last tool key always (`Chrome::values_under` removed); the keys a secondary click brings to the pointer (C7) stay. The plain keys (values, foot) rest 5 s after the pointer was last near them (`Rest::plain_s`; tool keys keep `group_s`, 6 s). Value keys show only for a tool that reads values or a selection; undo and redo only when there is something to take back or bring back; layers and zoom stay. To review: whether the foot should rise to sit right under the value keys | R7.2 | done |
| B23 | Floating icons, rounded-square keys, thinner white rings, lighter group colours and redo above undo | Idle faces clear. Hover reveals the lighter face and thin outline. Selected tools show one inner dark outline. Redo sits above undo. | Pad | built |
| B24 | Hold and move vertically to adjust numeric keys. Drag zoom horizontally to pan, double tap to fit, with Zoom to selection as a subcommand and a framed object icon. Show the real stroke width through the last wheel stop. | Zoom and pen-size keys use their direct gestures. Opacity's held choices follow vertical travel. Confirm the same gesture for any remaining numeric action as its control is built. Keep the 16× width replay and the zoom-menu behaviour checks. | Pad | Zoom, fit icon, pen-size wheel and opacity choices built |

### C. Context bar
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| C1 | Stroke size, stroke style (continuous, dashed, dotted, dash-dot), colour from the limited palette plus RGB entry | Size, dash and colour as data on the stroke (`pen.rs`, `dash.rs`); nine palette colours, the instrument's own colour, any RGB; value keys on the rail (B8) | S2, S3 | done |
| C2 | More range and control over stroke size, opacity and texture; drag on the paper to set size and opacity, as in the common photo editors | Size 0.1–40 mm, opacity 5–100 %; Alt+drag on the paper (right larger, down more opaque, one axis at a time), `[` `]` and Shift+`[` `]` step; one style change per drag, Esc restores; texture is the paper relief, a key on the rail (lab `brush-controls`) | R1, S6.4 | done but texture (with S6.4): `pad/tune.rs` (DECISIONS "Size and opacity by Alt + drag") |
| C3 | Every size on a sliding wheel instead of three size keys, which limit too much | The size key turns a wheel (hold and slide, drag, scroll or arrow keys) through quarter-octave stops from 1/8 to 16 times the tool's own size; the stored size is a number, the three old sizes read as theirs; the key reads mm on the paper | R1 | done: `pen::Size`, `apps/pad/wheel.js` |
| C4 | The size wheel shows the line getting thinner or thicker; otherwise drop it and keep only the changing dot by the key. Then (2026-12-12): "remove the wheel graphically and keep the rest (line thickening and red central indicator" | The roller is gone: the column shows the line as a wedge at the widths of its stops, a red hairline at the stop in use; beside it a sample of the line at its width, dash and colour | R4 | done |
| C5 | A value key shows only while a command that reads it runs: the hatch pattern with the fill, the line and the colour with the tools that draw; the colour also while items are selected, to change theirs | A tool runs until Esc with nothing in progress, a tap on its pressed key, or another tool; then the pad rests in select and the rail shows no value keys. A selection brings the colour key; a pick recolours the selection as one edit | R4 | done: `ludwig_ops::life` (`REST`, `Input::Again`), select's `Act::Recolour` |
| C6 | Line transparency and flow. Then (2026-12-12): the stroke's opacity and flow as a key among the line and colour keys | Opacity (how see-through the line is) and flow (how much one pass lays down, so passes build up) are style values beside size, set by one value key and by a drag on the paper (C2) | R7.4 | opacity done: `pen::Opacity` (10–100 %), a selection takes it as one edit; flow waits for the S6 strip painter |
| C7 | A click with two fingers on the screen or the trackpad brings the active command's value keys (colour, line, opacity and flow) up next to the pointer, as in the common photo editors | The secondary click (two-finger click, right button, two-finger tap on glass) opens the value keys the tool in hand reads as a ring or column at the pointer; a pick sets the value, a press outside or Esc closes it; never a menu of commands | R7.4 | done: `Gesture::Values`, `pad/near.rs`, `chrome.values_at`; the press that sends them home draws nothing |

### D. Instruments
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| D1 | Ruler: keep the behaviour (ortho with Shift); a realistic acrylic look | Drawn to real proportions, mm ticks | S5 | done: 300 mm acrylic rule, its mm scale reads the drawing at the sheet's scale |
| D2 | Compass: keep the behaviour; redesign the instrument in our design language, metal and realistic | Bow compass; a beam compass for large radii | S5 | done: steel and brass bow compass to 140 mm radius, beam compass beyond, a rose under the needle |
| D3 | Shaper: draw all kinds of shapes, interactive like ruler and compass, the first classic template look made realistic | Translucent template with cut-outs (circles, squares, ellipses, arcs) | S5 | done: a stroke started by a hole runs round it |
| D4 | Realistic set squares, T-square, drafting machine | Same drawing method | S5 | done: 45° and 30/60° set squares, drafting head; the rule's parallel motion does the T-square's job |
| D5 | Period drafting tools with a retro feel, but abstract and functional | Material and wear, without decoration | S5 | looks done (acrylic with a lit bevel, brushed steel, brass, engraving); wear not drawn |
| D6 | Bring back the instrument graphics of the earlier prototypes: ruler, compass, protractor, set square, shape template, drafting machine (owner's reference pictures: a drafting machine, a shape template with a protractor, a pencil study of compass, protractor, ruler and paper roll) | Research note on prototypes 2–4 and the real instruments first; then drawn from that note | S5 | done: `lab/research/instruments` |
| D7 | Tools drawn as things, the eraser first | The eraser shows a rubber block under the pointer at its true width | R1 | eraser done: `tool/look.rs`, as wide as what the item eraser (12 px) or the circle eraser (its circle) takes; none for the window eraser, none where a finger lifts; the pens next |
| D8 | Controlled scaling: the protractor's radius, the shape template's size | A scale handle beside the rotate handle; steps of the standard sizes, free with Alt | R1 | done: a square size knob beside the grip (`instrument/size.rs`); protractor 100–300 mm across, template 0.75–2 times, Alt free, a double tap back to standard; remade, not magnified, so lettering keeps its height |
| D9 | A double tap or click on a tool's rotation handle brings it back to its default | A double tap on an instrument's grip turns it back level about its pivot (`Desk::level`); on the size wheel, the default size (`chrome.wheel.default`); on the body, the instrument goes away | R2 | done |
| D10 | Round glasses after a famous architect's, as real as the other instruments: they magnify the sketch below and their outline can be drawn | A desk instrument of fixed size: two round lenses that enlarge what lies under them, rims whose edges hold a stroke; not scalable | R2 | done: black rims round 46 mm lenses at 1.6 times, the arched bridge as grip (`instrument/glass.rs`, `Geom::Lens`); a stroke stops at a lens (owner, 2026-12-16), built: cut where it first enters a lens's disc (`Desk::lens_cut`), void when begun on one, a stroke held to the lens's own rim exempt; `a_stroke_stops_where_it_meets_a_lens_and_one_begun_on_a_lens_is_void`, checked in a browser |
| D11 | A cocktail glass seen from above with an olive on a pick, after a famous architect's favourite drink, with a simple liquid effect; its rim draws circles | A desk instrument of fixed size: a round glass whose rim holds a stroke to a circle, the liquid shown with a slow light; not scalable | R2 | done: 110 mm rim, the drink a lens at 1.1 times under a straw tint, the olive on its pick as grip; the light moves slowly (owner, 2026-12-16), built: the drink a liquid lens (`Look::Liquid`), its glint and a warm light drifting once round in 14 s, drawn again 15 times a second only while it lies on the desk, still under reduced motion; `the_drink_is_a_liquid_whose_light_moves_and_the_glasses_lenses_are_still_glass`, checked in a browser |
| D12 | The rule a bit smaller, and some of the other instruments | The next standard size down for the rule and the larger instruments, still true size through the calibration | R4 | done: rule 200 mm, 45° square 200 mm, 30/60° square 250 mm, head 200 and 150 mm; they lie whole on a 13-inch laptop's drawing area (`instrument/form.rs`, DECISIONS) |
| D13 | Draw on the inner and outer instrument edges with stroke-width alignment. Reposition the move and rotate controls. Enter custom instrument sizes | [Drawing against instruments](SKETCHBOOK.md#drawing-against-instruments). Revisit the Outer, Centre and Inner alignment choices when a 3D tool first draws against a supported edge and can define its side in a working plane. | Pad, then 3D tooling | Pad built |
| D14 | A forgiving touch target inside instrument edges | [Drawing against instruments](SKETCHBOOK.md#drawing-against-instruments) reserves a strip inside the body for guided drawing | Pad | built |
| D15 | No move key on an instrument: press anywhere on it and drag | The move icon goes; a drag on the body moves it, except in the drawing strip inside its edges (D14) | R8 | built: `select_drags_the_centre_mark_and_a_double_tap_puts_it_back`, checked in a browser |
| D16 | The rotate handle back to its size, without the plus; the size square is good | The rotate grip drawn at the size knob's weight | R8 | built: a ring arrow at 1.15 px, `the_turn_ring_and_the_mark_are_drawn_at_the_knobs_weight` |
| D17 | Rotate and scale about a centre the person places; keep two-finger size and rotation on touch ("amazing") | A centre mark that drags; rotation and size turn about it; the two-finger gesture unchanged | R8 | built: `the_centre_mark_drags_alone_and_a_turn_keeps_it_still`, `the_knob_sizes_about_the_mark_which_keeps_its_place_on_the_dial` |
| D18 | The cocktail glass and the round glasses keep one size, fitting beside an A4 | No size knob or two-finger size on them; their true sizes checked against an A4 sheet | R8 | built: neither had a knob or a two-finger size; read as the view zoom seeming to scale them, so both are now sized on the paper; `the_glasses_and_the_drink_keep_their_size_on_the_paper_and_fit_beside_an_a4` |
| D19 | The round glasses: the small parts should match the round rims; the lens thicker and more distorting | Bridge, hinges and pads redrawn at the rims' weight; a stronger lens with a thick glass edge | R8 | built: bridge and rounded end pieces 5 mm thick like the rims, rivets on the end pieces (no pads: an acetate frame has none); lenses 2× inside a 4 mm glass edge that shows 0.7×; `the_glasses_small_parts_are_as_thick_as_the_rims_and_meet_them`, checked in a browser |

### E. Media
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| E1 | Pencil, pen, ink pen, brush, eraser; add chalk, pastel, watercolour (plus colour pencil, marker) | Media as data curves (width, opacity, grain by pressure and speed) | S6 | partly built in prototypes |
| E2 | Media must be controlled and satisfying to use | Rust centreline shaped in time (S6.1), a shader per medium, grain anchored to the paper (lab `sketch-media`, renderer probe) | S6 | S6.1 done; renderer decided |
| E3 | Paper tape tool, for realism; in the Notes group, yellowish | Tape strip item, torn ends, holds a sheet corner | S6.6 | planned |
| E4 | One pencil key for every colour | Colour pencil folds into the pencil; the colour key picks graphite or a colour; old books read the colour pencil as a coloured pencil | R1 | done: red and ochre fold in too; the colour stays when the medium changes |
| E5 | Watercolour: the colour wets the paper and spreads like spilled ink | Our own bleed, derived per item and repeatable: a wet edge that darkens, granulation in the paper's tooth (lab `sketch-media`) | S6.7 | research first |
| E6 | A range from raw freehand to smoothed ink, with a way to turn drawn intent into a design curve | [Stroke stabilization](SKETCHBOOK.md#stroke-stabilization) keeps the raw samples and sets ink feel. Model fitting takes a selected source and a tolerance in model units | Pad, then K6 | Pad range built. Fit workflow planned. |

### F. Paper, layers, notes
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| F1 | Paper types: neutral tracing with rough edges, matte/satin/gloss white, yellow detail tracing, blueprint, blackboard | Seven stocks as data (`paper.rs`); the ground is derived (`ground.rs`) and painted with a cached tooth tile (`ground.js`) | S4 | done |
| F2 | Industry standard sizes | ISO A4–A0 stand or landscape, rolls 297–914 mm wide (1200 mm cut), or endless | S4 | done |
| F3 | Opacity per tracing sheet; edge effects that can be switched | Veil per trace sheet; edge cut (soft shadow), torn (both ends, seeded by the sheet) or taped (four strips); set in the Layers panel | S4 | done |
| F4 | Screen tones: not too yellow, white not too white, cooler but human, not flat; separate from the brand palette; 3 tones getting lighter as sheets stack; a lab bench for continuous tests | Set A neutral-cool ships: matte #FBFCFE, tracing veil #F2F5F8 at 0.45, which over matte gives set A's first ground #F7F9FB; the bench is `lab/screen/` (ignored), for trials on real screens | S4 | done |
| F5 | Layers as a pop-up on the left that looks like a small ruled notebook: add, rename, hide, lock, reorder, opacity | Layers are the book's sheets, top first: rename, hide, lock (a locked sheet takes no marks), up and down, remove, veil for trace sheets; each is a pad command and an edit | S3 | done |
| F6 | Sticky notes | Note item: text and sticky note tools; four sticky papers; typed in place, moved and copied with select | S3 | done |
| F7 | The tracing papers are the layers: textured, old-school sketching papers, with texture, colour and transparency as each layer's attributes | Every sheet has a paper stock; the Layers panel holds paper, size, edge, veil and scale per sheet (DECISIONS) | S4 | done |
| F9 | Nothing draws, or the eraser takes everything (fault, 2026-12-12) | Cause: a reload put the pad on the bottom sheet, under opaque paper. After a load the pad works on the topmost sheet that shows; a press where a paper sheet above would hide the drawing is refused with a notice ("Sheet 1 is under Sheet 2") | R6 | done |
| F10 | The paper texture does not scale with the paper | The tooth is anchored to the sheet in mm and moves, turns and scales with it, in two cross-faded octaves (DECISIONS "Paper grain", until S6.4) | R7.1 | done |
| F11 | Clear the owner's test drawings | The 73 test items were cleared on the site (2026-12-12); the old book is kept in the browser under `ludwig.sketch/1.before-clean-2026-12-12` | R7.1 | done |
| F12 | An opacity slider in the Layers window | Every sheet row has a slider for its opacity (0.1 to 1); a faded sheet draws its ground and marks at that opacity, and covers the sheets below only at full opacity | R7.3 | done |
| F13 | Each layer row has one EDIT key that opens the sheet's settings in a pop-up, so the rows are smaller and more show at once; while editing, the paper's edges and corners drag to resize and a drag inside the paper moves it | Sheet settings (paper, size, stand or landscape, edge, scale, opacity) in the pop-up template (L18); an edit mode with edge, corner and move handles, one edit per drag | R7.3 | done: the handles take a press before an instrument over them and go on Esc. Then (2026-12-12): "moving the paper moves it's elements drawings indeed": every sheet's paper moves with its drawing | 
| F14 | Always "stand" and "landscape", never "upright" and "across" | A wording rule for every text and name the user reads (DECISIONS "Words the user reads"); the paper's keys say Stand and Landscape | R7.1 | done |
| F8 | Papers at true size (A4, A3…), zoom out past their edges, edges drawn per paper | The sheet sits on a desk when zoomed out; edge per stock (tracing rough, cartridge cut, blueprint trimmed) | S6.4 | planned |

### G. Scale and measurement
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| G1 | A sketch over a scaled 2D view stays on scale; the camera is saved with it | Sheet frame stored, screen derived, home saved (ed3ee77) | — | done |
| G2 | Adjustable scale bar at the bottom; real scale shown on different screens | A page carries 1:N or not to scale; the bar shows the longest round length that fits (1, 2, 5 × 10ⁿ); screen calibrated against an ID-1 card or a 50 mm ruler, kept between visits | S4 | done |
| G3 | Measuring and dimension tools | Measure reads real lengths where a scale exists; G4 made it the plain dimension (`tool/dimensioner.rs`); chained, angular and bound dimensions follow in S7 | S4, S7, R7.4 | plain dimension done (G4); the rest S7 |
| G4 | Measure is a plain dimension; where there is no scale its number is left empty to type | Dimension item with extension lines and a text slot; the length fills it where a scale exists. A drag lays it and keeps it; without a scale its number is empty and opens to be typed; a tap opens it again; Enter keeps it; the marks in the pen, the number at the note size; the measure row is Ludwig only | R1, R7.4 | done: `Body::Dimension`, `dimension`, `tool/dimensioner.rs` |

### H. Fills and hatches
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| H1 | Basic hatches and solid fills with good UI | Crate fill and hatch (4a161fb); the Fill group and its pattern keys | S2 | done |
| H2 | Metric/EU standards first; the common hatch text format | `crates/material` M1 (aabe8bc) | — | done |
| H3 | Fill applied at the wrong depth among overlapping regions | Tab steps through the nested regions under the pointer, holes kept (`tool/filler.rs`) | S3 | done |
| H4 | The hatch tool should be more useful and inspiring | Period tools in the Fill group (section liner, wash, screen tone); a tap fills the smallest closed region around it, holes kept; a drag lays a lasso | S2 | done; live preview on the region in S3 |
| H5 | Three fill keys are unclear | One fill key; the pattern (lines, solid, dots, the catalogue's hatches) is a value, like the pencil's colour | R1 | done |
| H6 | Match properties | A tool: a tap on an item takes its style, then taps on others give it to them, one edit each. The pen goes over whole, but a size only between notes or between marks (a note's size is its lettering), and only a hatch keeps the outline; a hatch gives a hatch its pattern; a tap on empty paper or on the source, or Esc, lets the style go; the source is framed while held. It changes the marks only, not the pen in hand | R7.4 | done |
| H7 | The hatch icon reads as a shaper: draw it as 45° parallel lines inside a thin dashed outline | Icon redrawn in `tools/icons/pad.py` | R1 | done |
| H8 | Fill ways like the eraser's: fill whatever the circle touches, and fill by drawing a window | Circle hatch and window hatch on the one hatch command; every closed region the circle sweeps over, or the window takes (A12), is hatched with its holes kept, one edit per gesture. Regions are read once as the contact begins, nested ones tiling, each hatched whole, never clipped; the circle takes the circle eraser's radius | R4, R7.4 | done: `tool/sweeper.rs`, `Region::all` |
| H10 | The hatch has an outline stroke too: two colour keys, one for the fill and one for the stroke, and a double arrow beside them that swaps them (X) (2026-12-12) | A hatch keeps an outline (none, or a colour) drawn on its boundary at the pen's size; keys: pattern, size, opacity, fill colour, stroke colour with the swap key on it; X swaps, `/` sets the stroke to none. Only a hatch keeps the outline; a new hatch is outlined in its medium's colour; the outline key is a ring in its colour (struck through for none), with a small swap key under it; a selection takes X, D and the outline as one edit | R7.4 | done |
| H9 | The hatch command is called hatch, never fill | One shared command `hatch` (alias H) in both programs; the pad's group, key, entry, item kind, module and notices say hatch; books and settings that say fill are read as hatch | R7.1 | done |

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
| J3 | Fast and light | Budgets: input p99 < 1 ms (0.43 measured) and a book loaded within 1.5 s bind; Wasm size only guarded against unusual growth, 768 KiB raw / 256 KiB gzip (V28); 60 fps panning a 10 000-stroke book checked in S8 | S1, S8 | size guards set (V28); 60 fps check in S8 |
| J4 | A clean module, usable in other projects | No workspace dependency (layering test) | — | rule |

### K. Extension
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| K1 | The community can add custom tools and share them | Sketch packs as data only (media, papers, templates, stamps, hatches), `ludwig.sketch-pack/1`; code plug-ins deferred for safety | S7 | planned |
| K2 | Avoid dependencies: rewrite cleanly only the features we need; if one is needed, it is open source under a licence that lets a commercial business run on top of the open product | `deny.toml` licence list; a new dependency is recorded in DECISIONS with its licence | R7 | rule |

### L. Design canvas (brand and UI)
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| L1 | Column mark: shown alone, more abstract; no dashed lines, no dots behind the Ls, no outer beige boxes; one clay colour, no line weights. Options: no grey outline; outer outline only; outer outline + black Ls; black Ls only. Smaller sizes get more abstract and may change colour | Board "Column mark, reduced": three ring families × six options, size ladder 240→18 px | D1 | superseded by L9: the reduced mark had flared tips |
| L2 | Wordmark in the display font, bold italic, the column section in place of the square dot, carefully refined | Draft 2 base | D1 | in progress |
| L3 | Palette extended; pencil, ink and blue pen for different roles | Draft 2 | D1 | done in draft 2 |
| L4 | Command icons as large as their frame allows, with weight or fills and sparse colour for group, kit or action; hand-sketched and unique | Icons draft 3: drawings fit to 21.6 of 24 units, fills on the acted-on part, colour by kind of action (look, draw, make, change, file) | D2 | done (canvas draft 3) |
| L5 | Main view: simple, but new and intriguing, not standard | Three options on canvas draft 3: A sheet on the table (title block as status bar), B cut first (level ruler, live section strip), C one line (tools and command in one bar; its stage field dropped by L13) | D3 | options drawn; draft 4 restyles the window in the Pad's keys (L14) |
| L6 | Ideas kept: radial "weapon wheel" for a general choice (not tools); tools tied to design stage | Ideas board; the stage part is L13 | — | kept |
| L7 | Terminal and chat combined at the bottom centre, collapsible | One command field at the bottom centre in all three view options: `/` command, `?` ask, values typed straight in | D3 | done (canvas draft 3) |
| L8 | Name the sketchpad officially Ludwig Pad | App, page title and docs (02de3f6) | — | done |
| L9 | Retrace the column as built: four steel angles, the sheet cladding round them, grey Ts carrying it, a cover strip over each joint; no flared ends. Variants: full; angles and cladding; angles; angles and Ts; cladding; solid | Parametric trace checked against the drawing by difference; board "Column mark, retraced" | D5 | done (canvas draft 3) |
| L10 | Icons tested in the rectangular tiles and in the round keys, each as large and clear as the outline allows: thicker lines, arrows as filled triangles, gestures that show the action plainly, larger dots | Icons draft 4: each icon fitted to its face (the smallest circle round its ink at 0.80 of a round key's radius, its box at 0.92 of a square tile), the pen a fixed share of the face (6.2% on group keys, 7.4% on the rest); arrowheads are filled triangles, dots solid and larger, the polyline shows its vertices; hatch and dot pitch follow the pen. Review sheet: `python3 -I tools/icons/pad.py --sheet OUT.svg` | D5 | done (draft 4) |
| L11 | Symbols print either as drawn by hand (the default, the house style) or as plain CAD lines for formal sets and permits: level marks, section marks, grid bubbles, north, and the icons | One symbol definition, two renditions (`hand`, `plain`); the sheet or print set picks one; plain follows the standard symbol shapes. Decision "A symbol is drawn once and rendered hand or plain" | D5, S7 | decided; icons first |
| L12 | The cross is never black: mostly red, sometimes blue, white on dark grounds. Large and alone: no ground. Large with the name: the badge on the left, with its fill. Small after the name, like a dot: the angles in red, or a red badge with the angles in white | Decision "The mark: never black"; tab icons a red badge with white angles; canvas brand boards redrawn to the rule | D5 | done: `tools/icons/mark.py`, canvas board "Mark: colour and ground" |
| L13 | Design stages (feasibility, concept, …) are presets that set Ludwig up for each stage; the user changes them or makes new ones; the choice is not on the main screen, since a project stays in a stage for months | Decision "A design stage is a preset of the project": data naming `ops` command ids, precision, styles, rendition, checks; chosen in project settings or at a gate | shell | decided |
| L14 | Transfer the Pad's exact key style and colour grouping to Ludwig's design board, one design across both programs | Canvas board "Main window, draft 4: the Pad's keys": the Pad's key CSS read from its page, Ludwig's seven groups on the rail, three washes only Ludwig uses; decision "One key and one wash per group, in both programs" | D5 | done on the canvas; Ludwig's client follows with its rail |
| L15 | Clear the Ludwig design canvas of old design elements; keep only the latest drafts, concise | Superseded boards leave the canvas (their versions stay in its history); boards showing the variations of a decided part stay (owner, 2026-12-12: "keep variations of decided parts"); one board per subject | D5 | done: Window draft 3 left (draft 4 rebuilds it); views A–C stay as open layouts with a note that their keys are draft 3's; Command icons draft 3 renamed Ludwig's (draft 4 drew the Pad's) |
| L16 | The file key shows the cross mark bigger and with more detail than the angles alone; the owner picked form 2, angles and cladding | The `lc` form from `tools/icons/mark.py` in red, drawn heavier so it holds at key size, filling more of a larger file key | R5 R7 | done |
| L17 | The cross is never associated with black | No rendering of the mark in black anywhere: keys, icons, tab icons, the canvas, the site, plots; mostly red, sometimes blue, white on dark; `mark.py --check` refuses a black mark | R7.1 | done: the repo (`allowed`, checked by the site build) and the canvas redrawn red; Keys and Tones say Hatch, not Fill (H9) |
| L18 | One pop-up window design for both programs, simple and efficient, in the design language | A pop-up template: a title, a close key, rows of controls bound to commands, one spacing scale, the keys' rim and paper; a panel described as data and drawn by one renderer in each client | R7.3 | done in the pad (`apps/pad/popup.js`); Ludwig's client takes it in R7.6 |
| L19 | A design style manager for the keys, reserved for later: every key monochrome or in colour, their size scaled together or per category; a provisional list of display settings shared by both programs | One display-settings record both programs read (key style, key scale overall and per group, the rest and wake times of B20, reduced motion, ink contrast), listed now with its defaults; the manager that edits it comes later | R7 | the list done (R7.2), the manager later |

### M. Materials
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| M1 | Generate material textures and hatches internally and efficiently; imports possible later | `crates/material`; M2 cell patterns next, then seeded textures (lab `materials-synthesis`) | after S8 | M1 done |

### N. Ludwig with the Pad's keys
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| N1 | Bring the Pad's round keys to Ludwig: lightly coloured or black and white, sized by importance, moving aside or resting while another command runs | Board on the design canvas, then the shell (B5) | D5 | planned |
| N2 | The Ludwig+ mark floats top left; a click opens a row of pill keys (rounded rectangles with the round keys' rim) | Same board | D5 | planned |
| N3 | The command line and chat at the bottom drawn as a typewriter's platen rolling the paper | Same board | D5 | planned |
| N4 | Place every command group's keys round the screen to see the clutter, then decide what to fold | Same board, every group from the command list | D5 | planned |
| N5 | A first version of Ludwig in 2D: x and y only, sharing coordinates and data with the pad; the pad's UI and graphics and canvas draft 3 (floating keys, the mark's row of pill keys, the platen) | A 2D client over the engine's plan view: the pad's rail and keys, the file key, the command line as the platen; the pad opens over it on the same sheet frame (O2) | R7 | planned |

### O. Shared modules (Ludwig and the Pad)
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| O1 | Import images and PDFs into the pad to trace them; few image commands: transform, crop, opacity, black and white, sepia, as sketch; the same module in Ludwig | Underlay core: two-point calibration, non-destructive looks as shaders, bytes by content hash, PDF raster on import | W2 | planned (PDF reader: hayro, `Apache-2.0 OR MIT`, approved 2026-12-12 if it stays unavoidable; record it in DECISIONS with its licence when W2 adds it) |
| O1a | Live Screen layer beneath the sheets, with the option to trace over other content | [Host Screen layer](SKETCHBOOK.md#screen-layer), then same-viewport Ludwig compositing and a native transparent window trial | Pad, then desktop host | Browser capture implemented. Model and desktop overlays planned |
| O1b | File menu import for images and PDF pages. Manage live Screen as a layer and freeze it on stop | [Placed assets and layer handoff](SKETCHBOOK.md#layers-references-and-recent-projects). Preserve layer identity, order, opacity, artboard, lock and visibility on stop. Reopen the last frame offline. | W2 | Share controls and Hide/Show built. Placed assets planned. |
| O1c | Draw across visible papers and split ink by destination while keeping opacity per mark | [Visible sheet routing](SKETCHBOOK.md#layers-references-and-recent-projects) | Pad document | Paper-only opacity and painted footprint hit test built. Multi-sheet routing planned. |
| O2 | Same x,y coordinates in both programs; the pad has no vertical axis | A sheet stores the view plane (origin, u, v in model mm): sheet x,y are model x,y on that plane, z comes from the plane. `Frame` moves to the page core | W3 | answered (COMMANDS.md) |
| O3 | An overview of the basic commands: shared, Ludwig only, pad only | `docs/COMMANDS.md`: shared, paired, Ludwig only, pad only | W1 | done; the table in code is `crates/ops` |
| O4 | One PLOT module for both programs | Page core (sizes, stand or landscape, margins, frames, scale ladder) and plot at true scale to PDF and SVG with our own writers; the pad and produce call the same module | W3 R7 | planned |
| O4a | Plot the Pad viewport with visible papers, textures, ink and optional instruments | [Sheet appearance and plot](SKETCHBOOK.md#sheet-appearance-and-plot) | Pad | Raster viewport built. Vector page output is W3. |
| O5 | Command icons and behaviour shared | One `CommandSpec` row per command (icon, keys, lifecycle); chrome state as a pure module both programs paint | W1 | built in the pad (rows, keys, lifecycle, current command); Ludwig binds the same rows in W4 |
| O6 | The chat window in the pad once finished | The agent is a client of the command table (spec 15 §2); the platen panel (N3) hosted in both | W4 | planned |
| O7 | Research the patterns and do the abstractions properly, rewriting where needed | `lab/research/shared-modules`: operator contract, declared commands with per-surface bindings, ports and adapters with a pure core | W1 | done |
| O8 | Coordinate with the kernel's step-by-step plan | Modules are built like kernel stages (seam, stages, fixtures, checks); K0 becomes the one base maths; K4 views are what sheets lie on and produce prints | W0 | K0 as the base maths done (W0); K4 views wait for the kernel |
| O9 | A text service module shared by both: the basic text keys and font management, with fonts built in: hand-drawn (the default), Confu, a drafting face like CAD lettering, a plain generic face | A crate with the font registry, text items' model and layout; a single-stroke drafting face of our own as data (plots need no font file); outline faces drawn by the client. The owner approved the OFL faces (2026-12-12): Architects Daughter (hand-drawn), Hanken Grotesk (plain), Atkinson Hyperlegible Next (UI), downloaded into `apps/fonts/` each beside its unchanged licence (`lab/research/fonts-and-type`); loading them is R7.5 | R7 | planned (fonts downloaded) |
| O10 | Modules are built once and shared or not; each program carries every module it uses: the pad alone carries all it needs, and the pad taken out of Ludwig keeps its modules | A rule and a manifest per program; the layering test checks that a program's modules close over their dependencies | R7 | planned |
| O11 | The `.mies` file format: one file both programs read and write; it holds a model, a pad book or both, saved and opened together or apart | A container with a manifest and named parts (model, books, media by hash); a program keeps the parts it does not read when it saves (research first) | R7 | research first |

### Q. Base and kernel
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| Q1 | Clean the codebase of old and extra code and mark the base complete | Remove what nothing uses and what a later module replaced; one commit marks the base | R7 | planned |
| Q2 | Discuss the kernel's modules and compartments, so the 2D and then the 3D commands are built right | A paper for the owner: the kernel stages, the 2D compartments the commands need, the order | R7 | after Q1 |
| Q3 | Start the next session fresh with a retrospective and a critique, so the engineering improves | PLAN.md Status lists the measured inputs; findings go here or into "How the work runs"; a ground rule changes only with the owner | R7 | done (T1–T10) |
| Q4 | Start the kernel's research and development; write the commands one by one, most important first; the 2D part (x, y) first, which shares commands and features with the pad; clean room from the lab's studies, only the parts we need (owner, 2026-12-13) | The 2D compartments on K0 (curves, arrangement, regions, constructions, snaps) as the floor of K2–K4; commands ranked by dependency, then by use; a lab note per compartment from the papers; a de-risk experiment on the arrangement first; Q2's paper first | R7.6, R7.8 | accepted; planned below |
| Q5 | Coordinates precise to a millimetre at least; a strong snapping system; the vector depth the industry needs; each 2D command in Rust with the fewest dependencies, open source only; each tool's behaviour taken from the oracle first; the command order ours (owner, 2026-12-13) | Research in `lab/research/kernel-2d/` (done 2026-12-13). The model is f64 in mm: one step is 1.9e-9 mm at the ±10 km edge, decisions at 1e-6 mm; site coordinates stay a map conversion; only the screen's f32 is short (T11). Geometry is exact lines and circular arcs first, ellipses and splines at K6. A crate `plane` on `ludwig-math` alone (curves, intersections, index, arrangement, regions, constructions, snaps), no new dependency until text outlines. Snaps after snap-dragging: exact targets from the kernel, classes in priority then distance, tracking lines, each point keeps its construction. Before each command a black-box probe of the oracle into `fixtures/plane/`; tests compare areas, points and membership, never topology counts; the oracle's faults (fillet side by argument order, silent empty chamfers, collapse three ways, sharp miters that fail, crossings as zones) are decided our way. Order: `plane` P1–P3; line, polyline, erase with the core snaps; move, copy, rotate, mirror, scale; circle and arc; rectangle and polygon; trim and extend; fillet and chamfer; the arrangement experiment; offset; array; boundary, area, measure, hatch; dimension; text | R7.6, R7.8 | planned |
| Q6 | A good, detailed plan, then development and implementation; make sure we don't get lost in the complexity (owner, 2026-12-13) | `docs/PLANE.md`: the crate's modules, guard rails (one step per commit, only what the next command uses, a working slice before the arrangement, the hard part boxed with a stop rule, decisions at fixed steps, two milestones planned ahead, a review per milestone), the steps of M0–M2 and a line for each later milestone | R7.8 | planned; the work follows the file |
| Q7 | Old kernels' engineering is decades old: how Rust and today's technology change how their logic is built; agents may reach the kernel better than through command lists; yet Ludwig is for architects who realise their visions precisely with an agent, so their own hand on the 2D/3D model matters as much (owner, 2026-12-13) | The kernel is built for programs: typed, pure, deterministic functions with exact answers. Two equal surfaces sit over it: the architect's hand (tools, snaps, the pen) and the agent (batches whose inputs are references and values, never screen points; exact queries; checks; proposals with a diff). A snap's construction is the reference both use. `docs/PLANE.md` D5 at the M2 review, the experiment at step 2.4, research in `lab/research/agent-access/` | R7.8 | D5 decided at the M2 review (DECISIONS "An agent drives the 2D commands by references and batches, the hand by tools"); the dry call is PLANE 3.2 |

### T. Engineering (retrospective, 2026-12-13)

Kept, as measured: the exact rules in Rust behind a thin client (259 tests in `ludwig-sketchbook`, goldens, a
budget check that drives the module as the client does); one writer (the client only stores what `pad.book()`
returns); steps pushed one by one (R7: 23 commits, median 346 changed lines, against 2,800–4,200 for each of
S1–S5); undo as new edits; the own JSON reader and float parser (the module went from 639 to 435 KB raw).

| Id | Finding | Change | Stage | State |
|---|---|---|---|---|
| T1 | The sketchbook's inner layers are a rule with no test, and have drifted: 9 imports run against the table in `docs/SKETCHBOOK.md` (`model` uses `dimension` and `hatch`; `pen` uses `model` and `paint`; `view` uses `model`; `paper` uses `ground`; `pad`, `tool` and `tool/framer` use `scene`), and 5 modules sit in no layer (`cache`, `json`, `keyed`, `table`, `wire`; `sorted` moved to `ludwig-math`) | Give each module its layer; move the types that sit a layer too low, or correct the table where its order is wrong; then a test in the crate checks every `crate::` use against the table, as `crates/qualify/tests/layering.rs` does for crates | R7.7 | planned |
| T2 | Rules in the client: `keys.js` holds the hold, peek and leave timers and `full.js` reuses the hold; `rest.js` decides which keys rest, in what order, and that a press near resting keys wakes them and draws nothing | The press that wakes keys and draws nothing moves into the pad session, since it decides input; the timers wait on the owner (question 12) | R7.7 | decided 2026-12-16: the page may keep timers that only show and hide keys, their times from the display settings; the press that wakes keys moves into the session; built: each press carries `Resting` (clear, near, on), `Pad::wakes` decides, `rest.js` only shows and hides |
| T3 | Behaviour in the browser was checked by screenshots. The client's 3,259 lines of JavaScript have no test, and a scripted mouse drag cannot draw without the pen latch, so some behaviour (a stroke held to the glasses' rim) is pinned only by a Rust test | Replay scripted pen sessions (press, drag, latch, wake, rim) through the wasm bridge in Node, as `tools/pad-check.mjs` already drives it, and check the scene | R7.7 | planned |
| T4 | The budget checks run nowhere in CI: `site.yml` builds both modules but never runs `node tools/pad-check.mjs` or `node tools/web-check.mjs`, so a module over budget can be published | Run both in `site.yml` after the builds, so a broken budget stops the publish; measure the timing limits on the runner first | first | done: both run in `site.yml` and stop the publish, timings included: two runs sat under half of every timing budget (`docs/PLANE.md` 0.1) |
| T5 | 5 KB of headroom (155.0 of 160 KB gzip). Five commits bought bytes back, two of them inside features (17fb29a, e46fcbf). S6.4 paints sheets with WebGL2 in the client, which adds JavaScript that no budget counts | Before S6.4: the budget check also counts the client's JavaScript (gzip); what does not fit loads on first use (a second module, such as the desk's instruments), chosen by measurement, not trimmed inside feature commits | before S6.4 | planned |
| T6 | Files over the ~600-line rule: `crates/geometry/src/profile.rs` (791) and `docs/DECISIONS.md` (1,141, read whole by every agent) | Split `profile.rs` by concern; split DECISIONS by area (kernel, sketchbook and pad, application) behind an index | R7.7 | done: `profile/` is `mod.rs` (448), `curve.rs` (213), `intersect.rs` (158), public paths unchanged; DECISIONS.md is a 76-line index over `docs/decisions/` kernel (125), application (296), sketchbook (353), pad (369) |
| T7 | One public library function returns a `String` error, `ludwig_geometry::kernel::DisplayMesh::check`; every other library error is an enum | An error enum for it | R7.7 | planned |
| T8 | Pace: 84 commits in three days, 66 on 2026-12-12; 13 commits changed 1,000 lines or more (S1–S5, K0, the JSON codec, the contracts), too large to review | Commits of up to about 400 lines ("How the work runs") | — | done |
| T9 | Owner questions lost: 11 wait, and five of six parked in session notes were lost when the context was compressed | Each question gets its line under "Waiting on the owner" when it arises ("How the work runs") | — | done |
| T10 | The gates named neither `cargo deny` nor the budget checks, and no workflow ran the tests until 044a20f | The gates named in full ("How the work runs"); CI runs fmt, clippy, the tests and `cargo deny` | — | done (044a20f) |
| T11 | The web client multiplies view and model matrices in `Float32Array` (`apps/web/index.html`, `mul`, `lookAt`, `modelOf`). The eye and each instance's origin pass through f32, whose step is 1 mm at 10 km, so a part far from the origin jumps by up to 1 mm when zoomed in; the model itself is f64 (Q5) | Compose view × model in JavaScript numbers (f64) and upload one f32 matrix, which puts the eye at the origin (relative to the eye); a check in `tools/web-check.mjs` with a part at 9 km | after T4 | done: 2.5e-5 mm off at 9 km, against 0.6 mm before (`docs/PLANE.md` 0.2) |

### P. Hosting, the file key and the agent
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| P1 | Ludwig and the pad on a public test site under the owner's GitHub Pages, to try on a tablet before they are ready | `.github/workflows/site.yml` builds the pad's module and `tools/site.mjs` the site on every push to main; each file carries the build id so a device never mixes two builds; Ludwig runs its engine in the page on the test kernel (`crates/preview-web`, `apps/web/engine.js`) | R3 | done |
| P2 | A round key with an X at the very bottom closes the pad and goes back to Ludwig, or to whichever program opened it; standalone there is no X | A host opens the pad with `?host=<name>`; only then is there a close key, at the very bottom under the rail. In a frame it posts `{ludwig:'pad', event:'close'}` to the host; opened as a page it goes back (`apps/pad/host.js`) | R3 | done |
| P3 | A key in Ludwig opens the pad; its command is PAD | Ludwig-only row `pad`, alias PAD (in the table, planned); opens the pad over the current view | R3 | row in; key planned |
| P4 | With Ludwig, the pad traces over the current view, with a key to reach any of Ludwig's sheets, plots and views | The pad's sheet takes the view's frame (O2); a key lists Ludwig's views to trace over | R3 | planned |
| P5 | A round key top left with the cross mark and no name is the file key: save, import, export; Settings (gear) inside it opens the settings; the book key at the foot goes | The file key heads the rail with the mark's red angles (from `tools/icons/mark.py`); its panel saves, opens, copies, pastes and exports an image, and its Settings row opens the settings (the pen latch, the screen size). The book key is gone. Import joins with W2 | R3 | done |
| P6 | Let the agent and the user work on the same drawing and see each other's changes | One document writer. The agent makes a dry proposal tied to a revision, the host approves that proposal, and a later hand edit makes the old proposal stale. The native 2D scaffold serves this through U11. Full native and MCP coverage follows Ludwig's basic 3D. | U11, then after basic 3D | 2D document port built |
| P7 | Rewrite the main README | What Ludwig is, how to try it, where it stands, how to build it (65862bf) | R3 | done |
| P8 | Recent projects with names and preview tiles in the File menu | [Project records, previews and autosave migration](SKETCHBOOK.md#layers-references-and-recent-projects) | Pad document | planned |

### U. Model, drawing and agent

The [2D-first plan](AGENT-MODEL.md) describes the contracts and acceptance tests. The existing command sequence in
[PLANE](PLANE.md) remains the implementation order. Work from the review enters the crate or host that can
reproduce it.

| ID | Work | Order |
| --- | --- | --- |
| U1 | Bind approval to the actual proposal and require requested checks. Exercise same-revision supersession and stale commit across WASM. | Built with PLANE 3.3c |
| U2 | Protect Pad recovery and surface browser save failures. Validate historical books and physical print. Use atomic storage when simultaneous writers become a supported workflow. Keep standalone release after shared Ludwig 2D. | Restore, quota/retry and sequential stale-tab behavior verified in both browser modules. Atomic writes and print remain queued |
| U3 | Fix tangent residual, bounded plane intersection and large-origin profile cancellation. Add reproducible fixtures including disjoint section outers and nested loops. | 2D circle regression fixed. Remaining cases before affected operations qualify |
| U4 | Durable saved revision and identity migration, stable grid occurrences under array edits, and exclusive native save with an intervening-edit check. | Preview 0 now preserves allocated IDs across undo, redo, branch and reopen. The full 200-edit history boundary passes. Remaining work precedes linked drawings and shared writers. |
| U5 | Invalidate GPU geometry by content generation, separate shape validity from measurement quality, surface backend-specific capabilities, add reopen on the public preview and exercise each in a browser. | Before using Preview 0 as a comparison host |
| U6 | Durable subentity lineage, deliberate profile handoff, associative sheets, driving vs measured dimensions, vector SVG/PDF with a physical-scale test and curve-aware hatch error. Pilot numeric input, close snaps and real pen/touch recovery. | Shared 2D, followed by derived 3D sections |
| U7 | Phase-specific typed assertions and lineage for concept refinement, anchored markup and the native host beyond U11. Compare live provider and MCP workflows against resulting state with scoped access and budgets. | After shared 2D and basic 3D |
| U8 | Public conformance packets, pinned oracle CI, independent STEP analysis and reopen, clean second build and timing/memory profiles. Cover native and WASM smoke tests before merge. Budget hosted/packaged graphs and page transfer, improve resolved layering checks, run a differential JSON compatibility corpus, measure dense snap and avoid duplicate geometry builds when justified. | Incrementally at each host and operation gate |
| U9 | Revision-linked vector issue, exact and qualified quantities and external IDs with map conversion. Verify a modest IFC/BCF exchange and run a human handoff pilot before expanding integrations. | After the first qualified 3D workflow |
| U10 | Ground inspection in saved sheet frames, stable IDs and the current command catalogue. | Saved-book CLI, loopback and scoped live inspection share the reader. Placed line and path measurements pass. |
| U11 | Small native 2D harness over the shared catalogue and writer, scored by scripted tasks on the final book. | Re-planned 2026-12-15 (V6, V7): one tool table in `ludwig-agent` served over stdio MCP first (PLAN N2), the direct loop and the owner's agent host drafted over it (N3). The scoped Line fixture and its refusals pass in Ludwig. |

### Session follow-through (2026-12-15)

- **Pad ink and instruments.** D13–D14: all usable edges, width-aware Outer/Centre/Inner alignment, movable
  handles, custom sizing and the touch band. B23–B24: key shape and states, redo, zoom and the full-width sample.
  E6: the raw-to-assisted range and the later model curve-fit command. O1c and O4a: authored opacity, visible-sheet
  drawing and faithful viewport Plot. The first open routing case is a line over three papers followed by one undo
  and reopen. A freehand split must preserve samples, pressure and taper across internal boundaries.
- **Screen, files and projects.** O1a–O1b: the red Share screen key, black stop state, floating Pad stop control,
  and browser-managed capture and focus. The attachment work still owns import, stacking, artboard, lock and
  freezing on stop. The same-viewport Ludwig overlay and a transparent desktop window have separate host tests. P8
  owns project names, preview tiles and migration of the single-slot autosave; the existing book must reopen before
  migration removes its old slot.
- **Product and engineering.** Q4–Q7 and [PLANE](PLANE.md) own clean-room 2D commands and oracle evidence.
  [WORKSPACE](WORKSPACE.md) keeps the shared Pad/Ludwig crate boundaries. U4–U11 and the [agent/model
  plan](AGENT-MODEL.md) own stable IDs, phase-specific labels and lineage, scoped inspection, checked edits,
  revision-bound vector sheets and driving edits from 2D. The 2D tools reach agents over stdio MCP first (PLAN N2);
  basic 3D follows the 2D acceptance. CAD, BIM and CNC enter as workflow modules. Pad standalone packaging follows
  Ludwig 2D.
- **Research and delivery.** The repo review, 2D oracle, agent, Sculta and Excalidraw studies live at
  `lab/research/INDEX.md`. The shipped design decisions live in the tracked plans and tests. P1 and T4 cover the
  test site, checked on a fresh build ID after pushing.

### V. Plan review and the long session (2026-12-15)

The owner's message and answers are in `lab/research/owner-notes/verbatim.md`; the review, research and sharpening
in `lab/research/plan-review-2026-12-15/`. The order is [PLAN](../PLAN.md#now-and-next).

| ID | Work | Order |
| --- | --- | --- |
| V1 | Critique and restructure the draft plan: one owner of order, dead anchors, missing reviews, commit size | Done 2026-12-15 (PLAN N1) |
| V2 | Research the plan's open and weak points | Done 2026-12-15 (`plan-review-2026-12-15`) |
| V3 | Ask the owner's questions | Done 2026-12-15: Q-A to Q-D answered (V6–V10) |
| V4 | Sharpen the conclusions; update the plan and its files | Done 2026-12-15 (PLAN, PLANE, AGENT-MODEL, MASTERPLAN, DECISIONS) |
| V5 | Build autonomously from the plan, compacting often, sharpening before a big task closes, researching at a new talk; own code over dependencies | Running: PLAN N2 onward |
| V6 | Build the MCP adapter to a high standard | PLAN N2 |
| V7 | Draft the architecture for direct API-model inference and for native control by the owner's agent host | PLAN N3: drafted 2026-12-15 (AGENT-MODEL "Hosts", DECISIONS "Proposed: the direct loop…"); questions 13–15 |
| V8 | Order after M8: the shortest way to an issued drawing | M8 → M11 → M12 → M13 → M14 → acceptance, then M9, M10 |
| V9 | Our own stroke lettering for drawing text | PLANE M13 (D4) |
| V10 | A dimension takes the current pen | PLANE M12 |
| V11 | Mode buttons beside the app logo, top left, in Ludwig and the pad: Sketch and Design, more later | Built 2026-12-16 (N6): the keys beside the mark; Design loads its module on the first switch. Icons next |
| V12 | A first split of the commands per mode. Sketch: hand-drawn lines and compositions, the instruments drawn as themselves, few minimal buttons. Design: the advanced 2D commands with snap, Ludwig's core 2D | Built in the engine 2026-12-16 (`ludwig_ops::modes`, the pad follows its mode); the page next (N6) |
| V13 | More mode profiles later; custom ones imported and exported | After PLAN N11, with V16 |
| V14 | Ludwig's 2D view drops the pad's sketch mode, sketch tools and instruments, and looks like a 2D/3D modeller's 2D viewport | Built 2026-12-16 (N6): Ludwig 2D shows only the Design groups; its Sketch key opens the pad |
| V15 | Keep the minimalist language: grouped command buttons that hide when not needed | Rule for V11–V17 |
| V16 | Arrange all on-screen commands once 2D is complete | After PLAN N11, M9 and M10 |
| V17 | A 3D mode button, inactive until 3D is built | Built 2026-12-16 (N6): faint, does nothing |
| V18 | Check the deployment: the owner saw no change in the browser preview | Done 2026-12-15: the site builds green; M8 and M11 are kernel-only, so nothing shows yet |
| V19 | Work efficiently and methodically; ask in few words | Standing |
| V20 | Record every idea and comment of the session | Standing: this section and `verbatim.md` |
| V21 | Pause and stop orders | Done 2026-12-15: autonomous work stopped |
| V22 | `/clean`: compact the docs and agent instructions | Done 2026-12-16: agent instructions (V24), then the docs, 576,579 to 556,105 B |
| V23 | Push to main often | Standing |
| V24 | One compact `AGENTS.md` for every agent tool, with the shared rules of all the owner's repositories; `CLAUDE.md` only imports it | Done 2026-12-16; second version of the shared rules the same day |
| V25 | Ask me all the open questions | Asked 2026-12-16: "Waiting on the owner" and PLAN's open choices, in rounds |
| V26 | Raise the pad's gzip ceiling to fit the planned pad features, the estimate in "Ludwig Pad's module budget"; a size pass after the last pad feature, then the ceiling lowered to the measured size (agora, 2026-12-16) | Done 2026-12-16: 177 KiB, from the size map (`tools/wasm-size.mjs`); the size pass is PLAN P1, after N6 |
| V27 | Critique the project, put the fixes in the plan, ask what is needed, go on with the queue | Critique done 2026-12-16 (`plan-review-2026-12-16`); fixes in PLAN (C1–C4); questions 17–19 answered |
| V28 | Download size in kilobytes is not a goal unless it affects performance; the app's size matters only when unusually large | Done 2026-12-16: P1 dropped; the ceilings are guards (pad 256 KiB gzip and 768 KiB raw, drafting 384 KiB, analysis 64 KiB); the input and load gates bind |
| V29 | The material key (N5a): list B, a grid by group; the icons as drawn, comments later. How many steps until 2D is done and 3D starts | Done 2026-12-16 (N5a); the count answered in chat from PLAN "Now and next" |
| V30 | Don't split the pad (C3: `sketchbook` into the document and the pad) until both are ready and it is clear the two have little left to evolve together | Done 2026-12-16: C3 out of the queue; decision "The sketchbook stays one crate until the document and the pad have settled" |
| V31 | Research an open-source PDF tool the owner named (the name is in `lab/research/`), for PDF import and export | Done 2026-12-16 (lab `pdf-io`): our own writer for export, plus a measure viewport at the sheet scale (PLANE M14, N10); import stays on the reader approved for W2 (O1) |
| V32 | Saving as SVG is not settled: research it further when the step comes | Open: N9 starts with research |
| V33 | The plan is good; go on with it (the modes board, draft 1) | Building 2026-12-16 (N6): first read as A, word keys; corrected by V34 to B |
| V34 | The mode keys: the board's B, one switch whose inked thumb slides to the chosen mode | Built 2026-12-16 (N6); to review on the site |
| V35 | Modify's key looks like trim: Modify gets an icon of its own | Built 2026-12-16 (N6); to review on the site |
| V36 | Design's Inquire group is called Area | Built 2026-12-16 (N6); to review on the site |
| V37 | A key that does nothing in a mode does not appear; nothing shows greyed out (3D's key waits for the 3D work) | Built 2026-12-16 (N6); to review on the site |
| V38 | A key shared by modes looks the same in each, and shows where it is relevant | Built 2026-12-16 (N6); to review on the site |
| V39 | Ludwig is one program: 2D, 3D and the pad. One codebase until the 2D and 3D kernels and views are done; no double code | Building 2026-12-16: decision "Ludwig is one program; the pad is its sketch supermode" |
| V40 | The preview is one Ludwig site: it opens in Ludwig 2D, with the pad's launch key at the bottom left | Built 2026-12-16 (N6b); to review on the site |
| V41 | The pad opens in front of Ludwig on a blank infinite sheet, in Sketch | Built 2026-12-16 (N6b); to review on the site |
| V42 | "Share Ludwig" in the pad's layers, beside share screen: what Ludwig shows, live in the pad, to trace | Built 2026-12-16 (N6c.2); to review on the site |
| V43 | Stopping either share keeps its last frame as an image on an infinite-sheet layer, to go on tracing | Built 2026-12-16 (N6c.2), in the browser; the saved file carries them next (N6c.3) |
| V44 | The one in front runs, the one behind idles: the pad is Ludwig's sketch supermode, Ludwig its own; they share the 2D section | Built 2026-12-16 (N6b): the one behind runs no frames, timers or resize work |
| V45 | Later: pick Ludwig's sheets and views to trace in the pad, and more such links | Deferred: after N11 |
| V46 | The standalone pad is exported from this codebase, never forked; make the direction clear in every doc | Done 2026-12-16 (c1dc180): AGENTS, PLAN, MASTERPLAN, SKETCHBOOK, decisions |
| V47 | The mode switch (Design / 2D) hides with the other keys, and comes back when the cursor nears it or the main key is pressed | Built 2026-12-16; to review on the site |

