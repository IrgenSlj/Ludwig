# The session and its page

How a hand's movement becomes a change in the book, and what the page does. `crates/book` is the document, `crates/sketchbook` the session that writes it, `crates/drafting` the exact tools that plug
into it, `apps/pad` the page. Every rule that must be the same on every device lives once, in Rust, under test; the page forwards input and paints.

## Layers

Each uses only those above it. The first four are `book`, the rest `sketchbook`. The first lines of each crate list its modules.

| Layer | Owns | Shape |
|---|---|---|
| Values | Frames, views, pens, media, papers, scales, lengths, JSON | Values and pure functions |
| Model | The book: sheets, items, parts, layers, groups, blocks; merge stamps; the file's form | Plain data, the only thing stored |
| Derive | Outlines, hatch marks, dimensions, placed views, paper, hits and cuts, the issued page | Pure functions, cached by item and version |
| Change | Commit, undo and redo as new edits, merge | Every change is an `Edit` |
| Recognize | Taps, press or drag, pinch | State machines over timed events; no clock, no I/O |
| Aids | Constraints between input and tool; the instruments on the desk | Each a `Constraint`; an instrument is data (`Form`) |
| Tools | One state machine each, and the catalogue | Each implements `Tool`: it returns a draft and edits, and changes nothing |
| Session | `pad`: book, history, views, tool in hand, desk, what was used last | `handle(input)` and `command(cmd)` answer what changed |
| Scene | What painters need: outlines, grounds, draft, the keys' state | A read model, never stored |

```
pointer ─ input.js ─▶ Pad::handle ─▶ recognizers ─▶ aids ─▶ tool ─▶ draft, edits
                                                                      │ edit::commit
painter ◀─ next frame ◀─ Effects ◀─ scene ◀───────────────────────────┘
```

## Rules

- **Only the session commits.** Tools and aids read the book and hand back edits.
- **Time comes with each input,** in ms. The crate has no clock, so a session replays from its input log.
- **Coordinates turn once,** from screen px to the sheet's units. Painters apply the view's transform, so moving and zooming rebuild no geometry.
- **Raw samples are stored; widths and outlines are derived,** so a medium can be tuned later without rewriting books.
- **Input is shaped in time and length, never in samples:** a 240 Hz pen and a 60 Hz mouse draw the same line.
- **No rule in the page:** no tap timer, geometry, undo or tool state in JavaScript. It owns paint caches, the DOM and the browser's storage.
- **A new tool** is a row in `crates/ops`, a file under `tool/` (or in `drafting`, as a `Plug`), an entry in the catalogue, and its tests. Nothing else asks for a tool's id. Keys come from the row.
- **Budgets:** ink within one frame, 60 fps while moving a book of 10,000 strokes, input p99 under 1 ms, a book loaded within 1.5 s. A module's size has a guard, not a goal ([size](decisions/size.md)).
- One stable sort for every crate (`ludwig_math::sorted`), no `{:?}` in messages: both keep the module small.

## Across to the page

`crates/sketchbook-web` exports one `Pad` to wasm. Commands and the keys' state cross as JSON, the scene as little-endian records (`wire.rs`): each item has an `f64` origin and `f32` offsets from it, so a
drawing far from zero keeps its detail. Five modules: `drafting.wasm` (the session with all tools), and, loaded when first used or once all in sight stands, `analysis.wasm` (regions), `files.wasm`
(SVG, PDF, DXF, `.mies`), `solid.wasm` (3D) and `paint.wasm` (what chalk and water leave on a paper). The session asks for the analysis through the page and refuses a region by name until it is there.
In 3D the meshes of all parts lie in one buffer, and a view paints many places with a few calls, as a building repeats few parts at many places (`batch3d.js`).

The page is ES modules without a build step. The first lines of each file say what it is for; the main ones:

| Part | Files |
|---|---|
| Wiring | `app.js`, `wasm.js`, `input.js`, `scroll.js`, `scene.js` |
| Painting | `paint.js`, `ground.js`, `parts.js`, `dry.js` (chalk, washes and spray), `palette.js`, `desk.js`; 3D: `brush3d.js`, `lit3d.js` (how a face looks in a light), `matter3d.js` (what a material is like at a point, as `crates/material/src/recipe.rs` has it), `swatch.js` (the small picture of a material), `batch3d.js`, `ground3d.js`, `sky3d.js`, `pace3d.js`, `marks3d.js`, `picture3d.js`, `settle3d.js`, `sum3d.js` (many paintings added up) |
| Keys | `chrome.js`, `keys.js`, `tools.js`, `values.js`, `atpointer.js`, `modes.js`, `rest.js`, `fits.js`, `makesway.js` (the hint lets a passing pointer through); `icons.js` is written by `tools/icons/pad.py` |
| Windows at the corners | `panelframe.js`, `frames.js`, `tiles.js`, and in them `line.js`, `agent.js`, `sift.js`, `properties.js` |
| Lists and pop-ups | `lists.js` with `sheetlist.js` (and in it `recipes.js`) and `layerlist.js`, `popup.js` (the one template), `sheet.js`, `gridwindow.js` |
| 3D and its views | `solid.js`, `windows.js`, `pointer3d.js`, `trip.js`, `walks.js`, `sight.js`, `viewkey.js` with `viewdrag.js`, `live.js` |
| Storage and files | `autosave.js`, `projects.js`, `pictures.js`, `file.js`, `mies.js`, `import.js`, `filebook.js` |
| The agent | `beside.js`, `chat.js`, `talks.js`, `rules.js` |

Colours and sizes have their name in `tokens.css`; the other style files only use them.

## Keeping what was drawn

- The page saves 400 ms after a change of the document; a new view or a draft saves nothing. A book lives in the browser's database (`ludwig.books`), each save a version with the next number, the ones before it dropped in the same step. A number
  that is taken is refused: of two tabs on one book the first to save has it, and the other pauses and says so.
- On leaving, an unsaved book is also written at once to the settings' store; if it doesn't fit, the browser asks before it closes the page.
- A copy that can't be read is left as it is, can be downloaded, and pauses the saving of that tab.
- When the module that holds the drawing stops, the page saves no more, says what is saved and offers to open it again. The other modules hold nothing and are loaded anew.
- Pictures lie in the database under their SHA-256; the book holds the hash, the size and the place. A `.mies` file carries them, the autosave does not.
- `tools/pad-check/store.mjs` and `stopped.mjs` hold all this in a real browser.

## Where ink goes

Ink goes to the sheet in hand, also under a trace. For each stretch of a line, in this order (`route`):

1. an opaque paper above takes what falls on it, or stops it when locked;
2. the sheet in hand takes what lies on its own paper;
3. past its edge the topmost sheet there that takes ink does; a locked trace lets it through;
4. on the bare desk it stays with the sheet in hand.

A line is cut at the painted outlines, torn edges included. All its pieces are one edit. Each sheet keeps the whole movement and the stretches that lie on it (`Stroke::kept`), so smoothing, pressure and taper are worked out
once and are equal to the bit on both sides of a cut. The eraser shortens stretches and moves nothing. Exact lines and typed commands stay whole on their sheet.

**Chalk, pastel and charcoal** are strokes like the others: what is stored is the way of the hand and how hard it pressed; of a mouse, how fast it went. Its paint follows from that, from the paper's grain and from the strokes before it, and is never
stored (crate `paint`, decision A8). Strokes that follow each other on a sheet are one run, as a later one fills what an earlier one left bare; a pen line between them ends the run. The cells of its paint go with the zoom
it was drawn at, in steps of two. The same bits come out natively and in wasm, and an SVG
or PDF holds each run as a picture of the very cells that the screen shows, at their true size.
**The eraser rubs them as on paper**: it lays a stroke of its own over them (`rubs` in the file) that takes paint away and leaves a trace. It reaches all paint that lies
below it on its layer, under ink too; one pass over several layers leaves one such stroke on each that is not locked. What was drawn is all still there, so an undo brings it back, and nobody
can click on a rubber's stroke, as nobody sees it. A window eraser and Delete take it like any other. Strokes of two layers do not mix.

**Ink wash and coffee** (7.4) are strokes that say when the brush came down (`began`, in ms since 1970; each of their points has its own time as before). Washes that follow each other on one layer are
one run: the water of each goes into the one before where that is still wet: paints that touch there bleed into each other. Near the hand nothing dries; after three seconds of rest the water goes, in some seconds, and leaves more paint at its rim. The clock has 60 steps a second. The page plays the run on, 100 ms behind
the hand, so that no touch comes after its time; a book that is opened plays its washes as fast as it can, and until they are there the page shows plain lines. A print plays them until all is dry. A wash
that is older than the one below it, as a copy is, is laid when all is dry. The eraser and a window eraser take a wash whole.

**Watercolour** (7.4) is a wash in a colour of its own, which the palette mixes (`palette.js`, `crates/paint/src/tray.rs`). A stroke keeps that one colour, so the book knows nothing of
the palette; the browser keeps what was mixed last in each slot. Paint is counted as the red, green and blue that it takes from the light: two paints add up, in a slot and on the sheet alike.

**Spray can** (7.2) is a stick without a stick: each point of its stroke has its time, and how much paint lies in a cell is how long the cloud stood over it, by a formula in closed form, not by drops
that fly (`crates/paint/src/cloud.rs`). So a slow hand and a still one give more: while the can is pressed the recognizer moves a resting contact on in time (`goes_on`). The width is that of the cloud; a
wider one is held farther off and thins out. A pen that is held over sprays an oval, longer on the far side: from 25 degrees on,
as a hand holds a pen so when it writes. Such a stroke keeps a sixth number with each point, which way the pen leans. A cell that is full takes no more, and what is left runs down the sheet. A line without a hand gets an even pace. Each press is a mark of its own.

**Oil and acrylic** (7.5) are laid by a tuft of strands across the brush's way (`crates/paint/src/tuft.rs`). What a strand still has is worked out from its number and the way gone, so nothing is kept
on the brush; a nearly dry one reaches only the paper's peaks. A cell has a thickness here, in thousandths of a mm, and the light falls on it. Oil mixes in the cells of the paper, each taking some of
the colour of the one behind it; acrylic covers. In the book such a stroke is as one of chalk: points, pressure and the medium's name.
**The palette knife** (`crates/paint/src/knife.rs`) is a blade across its way. It fills each cell up to its level, and what stands higher goes at once to a cell before the blade or beside it, where the blade
finds it again. So the sheet alone holds the paint, none is lost by scraping, and the ridge that a knife leaves comes by itself. Eight more slots of the palette are for thick paint.
**Ink brushes** (`crates/paint/src/hair.rs`) are a tuft without a thickness. Soft hair spreads with the pressure, so a hand without a pen is given one that comes and goes (`outline.rs`, `points`). A strand that runs dry touches
only what stands high enough on the paper, and then nothing.
**The light** on a sheet comes from its sun (`SheetHead.sun`, turn and height in degrees, stored only when it is not the usual one, upper left and half way up). The book works out the way to it once; the paint
module, a printed page and the hills of the paper (`ground.js`) take that. Another light draws the tiles again and lays no stroke anew (`crates/paint/src/light.rs`).

**Paper tape** is a strip with torn ends, a hatch of its own kind in its place in the order (`tape` in the file: `lies` or `off`). Lines, strokes and hatches drawn
after it on its layer keep off it from the start: ink is clipped there, paint leaves those cells alone. A tap with the tape tool, the eraser or Delete takes it off,
which adds a second strip that lies the same: the marks between the two stay off that place, those after it do not. With nothing drawn over it, it is simply deleted.
A **stencil** (7.2) is a tape of card, with the shape as its hole: the same in the file, in the order and when it is taken off.
A strip that is off shows nothing and cannot be clicked. Known limits: one of the marks that is moved alone, or brought to front after the tape is off, changes what was kept off it; a
view of a figure shows the lines whole.

Known limits: a stretch ends round under the edge that cuts it, so a wide marker at a slant leaves a small notch; the dot of a dotted line belongs to the paper its centre is on.

A sketch lies on any paper: tracing paper, or smooth, watercolour, brown or grey card, blueprint and the others that drawings lie on. On an
opaque paper the drawing under it still shows its lines, light ones on dark paper; "Under it" at nothing hides them, and "Paper" thins the
paper itself. The next new sketch is on tracing paper again.

An opacity belongs to a sheet's paper; marks have their own. A sketch's opacity fades its marks too, as one, and "Under it" says how strong
what lies below shows where the sketch lies. Both are full in a new sketch; "Move both together" links their sliders. Hiding a sheet hides both. A sketch over the model stays with the place it was looked at from, and a sketch over a drawing with the drawing.
Its background, the picture kept behind it, says "older" once a solid changed after it; **Anew** keeps the model as it is now in its place.

## Assist

Ctrl 4 opens Assist. The choices stay with the person across books and modes.

- F8 switches Ortho. A line follows the nearer horizontal or vertical axis. Shift reverses this
  while drawing in 2D. In space the nearest visible axis wins, including up where the tool allows it.
  An explicit lock takes precedence.
- F10 switches angle steps. Choose 5°, 10°, 15°, 30°, 45° or 90°. Lines start with 15° guides.
  Instruments start free. Shift reverses stepping for a turn with the grip or two fingers.
  For fine adjustment, move farther from the pivot. A free turn catches level or plumb within three pixels.
- F3 switches snaps without losing the individual choices. In 3D the choices for ends, middles,
  centres and nearest points also apply to solid picks.
- A click in 3D picks the whole solid and marks it whole: blue edges, and a light tint through which its own colour is still told. What a command has in hand is filled.
- A line, a hatch, a text or a line of the grid is picked in 3D as on its drawing (V410): the nearest to the eye first, a line before the face it
  lies on, never one that a solid hides; one more click there, or Tab, takes the next. A window takes lines and solids alike.
- The menu of a view keeps to what is set often: how the window is split, the look, the light, where one looks from, the drawings. Adjust opens
  the shadows and the sun, Camera the lens and the format. Its foot names the scene that stands, with the one before and after; the name opens all
  of them. Which layers a view leaves out is switched in the window of the layers alone.
- Every view made from solids has the one list of looks, flat or in 3D: to show, Model and White; to model, X-ray and By element; in the menu of the view or
  typed, as `look white`. A drawing begins in Drawing, its own lines alone; in the others the solids lie under its lines.
- X-ray has three sliders (V620): how much there is of the faces, how white they are, and how much thinner and fainter what lies farther off is. With no faces it is
  the full wireframe, every line as strong as any other at that distance; `look wireframe` or `wireframe` goes there. Files and calls that say `paper`, `see-through` or
  `lines` are read as Model, X-ray and the wireframe.
- A press by mouse on a small picture of the menu counts as it goes down; the view shows a look that is only pointed at once the pointer rests on it.
- Lines, in the menu of a view of 3D, says how wide the lines round the solids and within them are, and is kept with the view.
- A phone or tablet shows a view that is kept in the sun in soft light, until one presses Sun there. Neither changes the view: a computer, and what is exported or plotted, have the sun.
- In the wireframe a face stops no click (V448): the solid whose line is under the pointer comes first, then those whose faces lie there, the nearest first;
  one more click there, or Tab, goes one deeper, and a window touches a solid by its lines (`engine/src/view/pick.rs`).
- In every other look a click stays on the solid in front, and **Tab goes on to those it hides** (V511), the nearest first, and after the last to the first again; Shift Tab goes
  back, here as on a drawing. The one it takes shows through what covers it, and the hint says its name and "2 of 5". What was added with Shift before stays picked.
- **One selection.** Lines and solids are held in one set (`tool/things.rs`), in every view: Shift adds either kind, and what is picked stays
  picked when another view is taken in hand, and through an undo and a redo, less what those take away. The page keeps no list of its own.
  Picks for a command that waits end with Enter or a right click, in 3D as on a drawing.
- In 3D a finger sees what it picked, as nothing hovers for it: the first corner of a solid is marked, and a size once typed has the key Done.
  A place or a height is taken as the finger lifts; where something goes waits for the key that says how far.
  A tap where a key rests wakes that key and draws nothing. A tool taken while a page or a sketch is open turns to the first flat, free drawing,
  or begins one (V385). 3D put beside an empty page does the same at once; a page with something on it stays (V390).
- F9 switches points (V442). The one thing that is picked shows small blue squares at its ends, corners, middles and centre; a smooth curve
  shows the points it was drawn by, a solid the corners that the view sees. They keep one size at any zoom, never print, and where two
  would touch none shows. Drawings show them at first; a sketch and 3D wait until they are asked. 3D shows all corners of a solid, those
  behind it too. On a drawing a point of a line can be dragged: an end or a corner goes alone, the middle of a side takes that side, as
  Stretch does it; the centre of a circle and the middle of a single line take all of it, as Move does. Alt still copies. The nearest word wins: of the thing
  (Properties), of the view (its menu), of all (Assist). The last is kept with the person, the other two while the project is open.
  Typed: `points off`, `points all`, `points here off`, `points always`, `points as view`.
- Values at pointer is on at first: one small line beside a mouse or a pen says length and angle, or the two sides of a box, and what is typed in
  their place. A finger has none, and 3D has its marks.
- Line weights is off at first: a drawing of the model shows every line one pixel wide at any zoom, whatever it prints. On, it shows how
  thick they print. A page, a print and an export always do. The marks of a hatch are no wider than a pixel there either, and finer where they print finer.
  Dashes, dimensions and the sketch's pens stay as they are (V396).

Typed coordinates and calls keep their own positions.

## Instruments

- A stroke that begins near an edge is held to it: all sides of the rule, the outer and inner edges of the set squares, the shape template's outlines, both rules of the drafting head. The protractor's centre guides a ray. It is caught 6 px inside an edge and 12 px outside with
  a mouse or a pen, 12 and 24 with a finger.
- The line goes on round a corner once the hand is 10 px along the next edge, 14 with a finger, and nearer to it. It stays one line and one undo.
- **Ink against the edge** (Settings): on the clear side, astride, or on the instrument's side. The stroke keeps which; width comes from pressure and tilt before it is laid against the edge.
- The body moves it, the ring arrow turns it, the slanting arrow sizes it, all about the small cross. With Select that cross can be dragged anywhere; held with a drawing tool it asks whether to draw or to move it. Two fingers move, turn and size.
- It is laid out over 90 % of the view until a person sizes it. The glasses and the shape template have sizes of their own.

## Smoothing

**Settings → Stroke stabilization**, for the next freehand stroke. 0 % takes the positions as they came; more steadies a slow hand more than a fast one, trails by 6 px at the most, and ends where the hand ended. **By medium** is each pen's own. The stroke keeps the setting
and its samples. The method follows the [1€ filter](https://gery.casiez.net/1euro/).

## A live picture

**Share screen** lays another tab, window or display under the sheets, to be traced. **Live** (under a view's name) shows one in a part of the window. The browser asks each time, only a person starts it, and nothing of it goes into the book, a file or to an agent. Stopping a share in sight keeps its last
picture as the background of the sketch in hand; one undo takes it away again. The live picture stands still on the glass while a trace moves with the drawing, so keep the view while tracing.

## Printing

**Plot this view**, in the file window, sends what is on the screen, with paper and ink, to the browser's print dialog, which decides the size. It is painted anew for that, 4,772 px along its longer side: 300 to the inch on A3, more on a
smaller sheet. **Image** asks how wide it is, in px or in mm on paper, for 150, 300 or 600 px to the inch, which its file then says too, and in 3D whether paper or nothing is behind the solids. Both are in full
definition on any device, with a word of how far they are and a key that stops them. A page at true scale goes out as PDF, SVG or DXF.
