# Sketchbook architecture

The sketchbook is one module: light, fast, and usable outside Ludwig. Its browser app is **Ludwig Pad**
(`apps/pad/`). Ludwig is one program, and the pad is its sketch supermode: the same page serves Ludwig 2D and the
pad, which opens in front of Ludwig in a frame of the same page, and a standalone pad is exported from this
repository (decision "Ludwig is one program; the pad is its sketch supermode"). Every rule that must behave the same on every device lives once, in Rust, under test. The browser
forwards input and paints. Prototype 4 kept tap timing, tools, undo and geometry in one script, so its double tap
behaved differently from the tested recognizer. Prototype 5 is a rewrite on this plan, not an extension of P4. P4
stays in the lab as reference only.

## Layers

Each layer uses only the layers above it in this table. Values, Model, Derive and Change are the crate `book`, the
document (`crates/book`); from Recognize on it is the pad, `crates/sketchbook` (decision "The document is a crate of its
own"). `book` names no command, session or tool.

| Layer | Modules | Owns | Shape |
|---|---|---|---|
| Values | `ludwig-math` (points, vectors, directions, angles), `within`, `json`, `frame`, `view`, `pen`, `media`, `paper`, `scale` | Tolerance comparisons; sheet frames, viewport and home; pen medium, size, dash and colour; one record per medium (width curve, smoothing, ink, opacity); paper stocks and formats; drawing scales, zoom steps, scale bar, lengths | Value types, pure functions |
| Model | `model`, `part`, `order`, `format`, `record`, `refs` | Book, sheets (paper, edge, veil, opacity, hidden, locked; a sheet covers what lies under it only when it is paper at full opacity, `SheetHead::covers`), items (strokes, lines, exact paths, hatches, notes, dimensions with their points' constructions, kept pictures, placed views of a figure and copies of a block), merge stamps, `ludwig.sketch/1` | Plain data, the only thing stored; tagged choices are read as flat records |
| Derive | `outline`, `hatch`, `dimension`, `hit`, `cut`, `dash`, `paint`, `placed`, `page`, `ground`, `grain` | Outlines, hatch marks, a dimension's marks and number, the issued page (a paper sheet's ink in mm from its top left, y down, arcs exact) and its SVG and PDF, hit tests, windows and loops (`hit::Window`: dragged right takes what is inside, left what it touches), cuts at a convex region's edge (the eraser's circle and leftward window), dash pieces, ink colours; each sheet's ground (tone, tooth, sheen, shadow, outline, tape); the paper's height field (lattice, levels, variance per level, each sheet's place on it) ; a placed view's lines and hatches, read from its figure at 1:N with paper widths and spacing | Pure functions of model data, cached by item id and version, a view by its figure's state too |
| Change | `edit` | Commit, undo and redo as new edits, merge | Command: every change is an `Edit` |
| Recognize | `taps`, `gesture` | Multi-tap, pen latch, press vs drag, pinch | State machines over timed events; no clock, no I/O |
| Aids | `aid`, `instrument` | Constraints chained between input and tool (angle snap, guides); the desk: rule, set squares 45° and 30/60°, drafting head, protractor, shape template, round glasses and a cocktail glass as data (body rings, edges, scales, grip, size knob, lenses), laid, moved, turned and (protractor, template) resized; a stroke that starts by an edge is held to it, and stops at a lens; the quick rule; the compass and quick-rule figures | Each aid is a `Constraint`; an instrument is a `Form`, built into coats in a look (acrylic, metal, engrave, mark, lens, liquid) the painter knows; a lens is filled by drawing again what lies beneath it, enlarged, and a liquid's light drifts |
| Tools | `tool`, `tool/*` | One state machine per tool (select, freehand, polyline, eraser, hatcher, writer, dimensioner, compass, edit paper); regions; tools drawn as things at the pointer (`tool/look.rs`: the eraser's rubber block); the catalogue of entries and the controls each reads; each entry binds a `ludwig-ops` row (`Entry.cmd`, `docs/COMMANDS.md`) and either makes a tool or puts an aid out on the desk (`Kind::Desk`) and keeps the tool in hand; an entry with an id of its own is a variant of its command's kind (the eraser's item, circle and window), never a colour or a pattern; the rail's groups are the mode's (`ludwig_ops::modes`, `pad/mode.rs`); a session is made with a `Catalogue`: the pad's entries with a host's (Ludwig's 2D tools), its kind a `Plug` (the host's factory); in Sketch a row takes the pad's entries, in Design the host's, and the pad's for a row the host lacks | Each implements `Tool`; returns a draft and edits, never mutates; reports a status (selection, candidate, note being typed); shows what it draws with nothing in progress through `refresh`; may take presses before the desk (`before_desk`) and preview the paper's frame (`framing`) |
| Session | `pad` | The single writer: book, history, viewports, recognizers, latch, active tool; sheet, paper and zoom commands, the sheet worked on and what keeps a tool off a sheet that would not show its drawing (`pad/sheets.rs`, `pad/paper.rs`, `pad/zoom.rs`); the desk's input routing, capture and what it sends (`pad/desk.rs`); what you used last, the desk included (`pad/prefs.rs`); the `ludwig-ops` lifecycle carried out, and the instant commands it hosts (`pad/life.rs`); size and opacity by Alt + drag on the paper (`pad/tune.rs`); a host's row called with arguments, dry, its edits committed to a copy of the book, and the proposal committed on its base (`pad/call.rs`) | Facade; `handle(input)` and `command(cmd)` return what changed; a command arrives as one flat record (`pad/envelope.rs`) |
| Scene | `scene` | What painters need: per-item outlines in sheet units, each sheet's ground with its opacity and the shift a paper being moved shows (`scene::Framing`), the draft, chrome state | Read model, updated from edits; never stored |

Outside the two crates:

- `crates/sketchbook-web` exports one `Pad` to wasm. It holds the export attributes only. Built with its feature
  `drafting`, the same exports run Ludwig's 2D drafting tools on top of the pad's: the second module, which the
  pad loads on its first Design, and Ludwig 2D (the site's root, or `?program=ludwig`, with a book of its own) from the start;
  only it exports the call and its commit. It
  finds no region itself: it asks the page through two imports (`modules.ask`, `modules.take`), and the page
  carries the question's bytes to a third module, `analysis.wasm` (`crates/analysis-web`), loaded after first
  paint; until then Boundary is refused as not loaded. Commands and chrome state cross as JSON. Scene changes
  cross as little-endian records: each item carries an `f64` origin and its points as `f32` offsets from it, so
  far-from-zero frames keep sub-mm detail. Further records carry each sheet's ground (bottom first), an
  instrument kind's body once as coats in its own mm, each instrument's pose with every change, and the figures
  drawn above the desk (the compass, the quick rule, an edge's reading). A metal part whose first run has four
  points is a bar, shaded across; any other is lit as a round.
- `apps/pad/` is the browser client: ES modules, no build step, no third-party code.
  - `wasm.js` loads the module and wraps the exports; `Pad.swap` moves a pad into another module, a fresh session.
  - `scene.js` decodes the scene records; it touches no DOM, so Node tests use it too.
  - `input.js` turns pointer events, coalesced samples and pressure into inputs.
  - `paint.js` draws the scene to a canvas: one `Path2D` per item version and one transform per frame. A paper
    ground below full opacity is drawn on a scratch canvas. After the paper and tape pass, the same canvas
    composites ink in sheet order and masks lower ink inside opaque footprints. A shifted sheet uses its own
    transform.
  - `ground.js` paints each sheet's ground under its marks: a cached tooth tile per tone and grain, laid at the
    sheet's origin; sheen, shadow and outline from the record.
  - `parts.js` builds and draws the parts both marks and instruments are made of.
  - `desk.js` paints the desk above the sheets: each body built once per kind and drawn through its pose; acrylic
    with a lit bevel and a shadow only outside the body, metal shaded across, engraving in the ink the scope gives.
  - `chrome.js` builds one rail of round keys on the left, headed by the file key (the mark), and renders the
    chrome state into it. There is no top or bottom bar. It delegates to:
    - `modes.js`: the mode keys beside the mark, words as the program names them; a key whose mode needs its
      module first, or that opens another program, goes back to `app.js`.
    - `keys.js`: the round key, its tap and hold binding, and the column of smaller keys a key opens beside the
      rail (a 350 ms hold, or a tap on a value key). Still holding, a drag walks the column one key per 28 px, or
      onto the key under the finger; the release picks it, by mouse, pen or touch alike.
    - `tools.js`: one key per group, washed in the group's hue and showing its last tool. An aid out on the desk
      keeps its key lit and puts a small jewel on its group's key. Only the current command's key shows pressed
      (`chrome.current`).
    - `values.js`: one key per control the active tool reads (`chrome.controls`), showing its value: nib, line,
      pattern, colour, note paper.
    - `panel.js`: a panel beside the rail (toggle, place, Escape closes).
    - `popup.js`: the one pop-up template (L18): a title, a close key, rows of controls bound to commands, one
      spacing scale; a pop-up is described as rows and drawn by this one renderer.
    - `fits.js`: the keys that fit what is chosen, where the right button or two fingers were pressed (`pad/fitting.rs` tries each).
    - `drawings.js`: the sheets, top first, one row each: name, opacity slider, eye, lock, up, down, Edit. Ludwig
      lists them in two sections: Model, what lies in the modelling space, and Sheets, the pages it is shown on.
    - `layerwindow.js`: Ludwig alone: the project's layers in their systems, each with how much lies on it, an eye (shown,
      faded, hidden) and a lock. A tap picks the layer for what is drawn and lays the selection on it. `layersettings.js`: what is
      set of one (kind, weight, line, colour, system), and how it goes: with what lies on it, after a yes.
    - `tokens.css`: every colour and size of the design system, by its name there; the other style files only use them.
    - `panelframe.js`, `frames.js`, `tiles.js`: the windows beside the keys at the bottom right (Properties, the chat, the
      command line). Each is one line in the row of its key; the pointer or its key opens it, a press on its name keeps it
      open, its title drags it away and home. `tiles.js` is only sums: who folds, how wide and how high each one is.
    - `facts.js`: the line about the parts at the foot of a 3D view. It goes after 6 s and stays when a part did not pass.
    - `properties.js`: Ludwig alone: what is chosen, told as one thing by the book, each row with the call that sets it (G6b).
    - `sheet.js`: a sheet's settings in a pop-up beside the layers: tone, paper and size, stand or landscape,
      edge, scale, the title block's words, edit paper, remove.
    - `family.js`: a block's named values and types as a table in those settings, and the type and numbers beside a picked copy.
    - `import.js`: a DXF file, picked with Open file or dropped, in a pop-up: what the row `import_dxf` says it would make, a
      name, a unit, a line weight for each colour the file gives none, Import.
    - `calibrate.js`: screen calibration against a card held to the glass.
    - `file.js`: the file key's panel: save, open, export an image or the open sheet as SVG, PDF or DXF, copy and
      paste the book, and the way to the settings. The files module (`files.wasm`, `crates/files-web`) writes the
      sheet's file from the book's text and says what it left out, and reads a DXF file into a drawing to import; it loads after first paint.
    - `settings.js`: the pen latch, the double tap's gap, when the keys rest, and the way to the screen size.
    - `rest.js`: the keys at rest (B20), by the display settings the chrome carries (`chrome.display.rest`). A
      group (the mode switch, tools, values, foot) fades after the pointer was last within `near` key widths of it,
      the switch and the tools `group_s` and the plain keys under them `plain_s` (B22), and comes back as it nears
      (a touch does not) or, for the switch, on a press on the file key (V47); the file key fades
      `idle_s` after the last input and only once the groups rest, and any input brings it back. A press carries
      where it lands among the resting keys (clear, near, on a key) to the pad session, which decides: one on a key,
      or near a group but for a touch, wakes them and draws nothing until it lifts (effect bit 32); focus wakes the
      group it lands on. The page opens on the file key alone, the others follow, and a group rests only once the
      person is in the flow of the work (B26). Nothing
      rests while a column, panel or note is open, while presenting, under reduced motion, or at a time of 0. It
      only adds and removes `rest-<group>` classes on the body.
    - `full.js`: full screen (B21) and presenting (V130), as the pad keeps them (`chrome.full`, `chrome.presenting`). A hold on
      the mark key goes full screen, its keys as they are. Three taps on it present: the `presenting` class on the body hides
      every key, and three taps or a hold on the mark's unseen place bring them back. Both ask for the browser's own full
      screen where it allows, and leaving that leaves them.
    - `solid.js`: the parts as solids beside the sheet, in Ludwig's 3D: it fetches `solid.wasm` when 3D is first
      opened, lays the views and passes the pointer on. `brush3d.js` paints one view of them, and `gridspace.js` the
      names of the building's grid on its ground, which are pressed and dragged there as `gridnames.js` has them on a plan.
    - `beside.js`: the program on this computer that opened the page: it carries that program's questions to the pad
      and the pad's answers back ([the page's side](AGENT-HOSTS.md#hosts)).
    - `filebook.js`: the book in that program's file, in place of the browser's autosave: one write at a time, tried
      again when it fails, stopped when the file or the drawing is another's.
    - `stopped.js`: the window for when the module that holds the drawing has stopped (LC9): what is saved of it, and to open
      it again.
    - `host.js`: the program that opened the pad (`?host=<name>`), and the close that hands back to it: a message
      to the parent frame (`{ludwig: 'pad', event: 'close'}`), or back in history.
    - `front.js`: the pad in front of Ludwig. Ludwig's launch key opens the pad's page in a same-origin frame over
      the window and Ludwig sleeps; the pad's close hides the frame, which keeps the pad, asleep, for the next
      launch. The host tells the pad `{ludwig: 'host', event: 'sleep' | 'wake'}`; the messages carry no data. A
      program asleep draws no frames, runs no timers and leaves resizes until it wakes.
    - `writer.js`: the field a note is typed in, placed from the view; it measures lines and sends the text; the
      pad keeps the note.
    - `dom.js`: element helpers.
  - `icons.js` is generated by `python3 -I tools/icons/pad.py`. Never edit it by hand. The generator uses the
    Ludwig command-icon pen: sketched filled outlines, colour by kind of action, filled arrowheads, solid dots.
    Each icon is fitted to its face: the smallest circle round its ink reaches 0.80 of a round key's radius (0.92
    of a square tile's half side), and the pen is a fixed share of the face, so every key draws the same line.
    `keyIcon(id)` fills a key (`svg.fit`, sized in `keys.css`); `icon(id, px)` is for panel rows.
    `--sheet OUT.svg` writes the review sheet of both fits. A tool that is also a Ludwig command (pan, polyline,
    delete, undo, zoom fit, import, export) uses that command's drawing and seed.
  - `app.js` wires them together and keeps the book and the settings record (`ludwig.prefs/1`) in browser storage.
    The pad starts on its own module, or on the drafting module when the record was left in Design; the first
    Design loads that module, then hands it the book and the record. The undo history and the view start afresh.
- `tools/pad.sh` builds the module; `node tools/pad-check.mjs` runs it headless against the budgets below.

## Flow

```
pointer event ─ input.js ─▶ Pad::handle(Input)
                              │ screen px → sheet units (viewport, once)
                              ▼
                       recognizers (taps, latch, gesture)
                              ▼
                       aids (constraints, in order)
                              ▼
                       active tool ─▶ Outcome { draft, edits }
                              ▼
                       edit::commit ─▶ scene update ─▶ Effects
                                                         ▼
                              paint.js on the next animation frame
```

## Rules

- **Only the pad commits.** Tools and aids read the book and return edits. Nothing else changes it.
- **Time arrives with each input,** in milliseconds. The crate has no clock, so a session replays exactly from its
  input log. Tests record traces and check the book and the scene they produce.
- **Coordinates convert once,** in the pad, from screen px to sheet units. Tools, aids and the scene work in sheet
  units only. The scene holds geometry in sheet units, and the painter applies the view transform, so panning and
  zooming never rebuild geometry.
- **Derived geometry is cached by item id and version** and never stored.
- **Input is shaped in time and length, never in samples.** Smoothing, simulated pressure and tapers use time
  constants, so a 240 Hz pen and a 60 Hz mouse draw the same line from the same hand (checked on a swept curve at
  60, 120 and 240 Hz).
- **Adding a tool:** a row in `crates/ops` (or an existing one), one file under `tool/`, one catalogue entry, its
  tests. A host's tool is a `Plug` in its own crate and an entry in the catalogue it makes the session with. No
  code outside the catalogue switches on tool ids. Keys come from the row: the client binds the chord strings the
  chrome sends and holds no keymap of its own.
- **No rule in the client.** No tap timers, geometry, undo or tool state in JavaScript. The client owns paint
  caches, DOM state and browser storage.
- **Budgets:** input to ink within one frame; 60 fps while panning a 10 000-stroke book; input p99 under 1 ms; a book
  loaded within 1.5 s. The wasm size only has guards against unusual growth, 768 KiB raw and 288 KiB gzip (owner,
  2026-12-16: size is not a goal, performance is; DECISIONS, "Ludwig Pad's module budget" and "Ludwig Pad reads
  and writes its JSON itself").
- **Size:** one stable sort for every 2D crate (`ludwig_math::sorted::sort_by`, positions sorted through one
  non-generic function, already-sorted input left in one pass; `clippy.toml` bans the standard sorts outside
  tests); no `{:?}` in messages and no slicing that can panic, so the module carries no debug formatting or bounds
  panics it does not need.
- Source files stay under ~600 lines. The crate's workspace dependencies are `ludwig-math` and `ludwig-ops`, and
  it uses no platform maths, so results match on wasm.

## Browser copy and file recovery

The session distinguishes a book change from a scene redraw. The browser autosaves on committed document changes.
Restoring the local copy, changing the viewport and painting a draft leave that copy alone. An unreadable copy remains
downloadable in the file window and pauses autosave for that tab. Save file keeps the current book. A storage error is
shown in the file window and the pending write can retry.

A book lives in the browser's database (`ludwig.books`), each save a new version with a number of its own, the ones
before it dropped in the same transaction (`apps/pad/autosave.js`). A number that is taken is refused, so of two tabs on
one book the first to save has it and the other pauses and says so. The settings' store, where a book lived before, holds
about 5.2 million characters for the whole site: about 577 one-second pen strokes. An earlier copy there opens, and goes
once a book has read back from the database. The database does not finish a large write for a page that is gone, so on
leaving, an unsaved book is also written there at once; if it does not fit, the browser asks before it closes the page.
It carries the number its version would have: one more than a save still being written, which may land after the page.
`tools/pad-check/store.mjs` checks all of this in a real browser.

A fault inside a module leaves it unusable, so the page watches every call (`watched` in `apps/pad/wasm.js`). When the module
that holds the drawing stops, the page saves no more, says what is saved (all of it, or not the last change: a save comes 400 ms
after one) and offers to open it again, or a copy as a file; nothing else on the page takes a press. The analysis, files and 3D
modules hold nothing of their own: they are loaded anew, and the drawing goes on. `tools/pad-check/stopped.mjs` checks it.

When a drawing workflow needs callouts, start with one leader anchored to a persistent item or view reference. Test
the anchor after move, delete, undo and reopen before adding elbow routing. Keep symbols and templates as
sketch-pack data and qualify them with a physical-scale print test. A pointer used during review is transient.

## Drawing against instruments

The scale rule exposes all four sides. The set squares expose their outside and window edges, and the shaper
exposes its perimeter, rounded corners and cut-outs. The drafting head has both sides and ends of its rules. The
protractor's centre still guides a ray. Start a freehand stroke near an edge to hold it for the stroke.

Under **Settings → Ink against instrument edges**, **Outer** lays the ink on the clear side of the edge, into a
template opening where applicable. **Centerline** straddles the edge. **Inner** lays the ink on the instrument
side. The stroke records the boundary and alignment it used. Pressure, tilt and taper determine the width before
the offset is applied to the live and saved ink. Inside a small radius or cut-out, the derived nib is limited to
the width the offset can accommodate.

An instrument has no move key: a drag anywhere on its body moves it, outside the drawing strip inside its edges.
The ring arrow at the grip turns it, and a double tap there levels it. Turning and sizing go about the centre mark,
a small cross in a circle that starts on the pivot. With Select the mark drags anywhere, on or off the instrument;
a double tap on it puts it back. A drawing tool draws over the mark. Two fingers still turn and move.

The size knob drags freely in the supported range, with Alt for the standard sizes. Settings shows a percentage
field while the shaper or protractor is out. Their ranges are 75–200% and 66⅔–200%, respectively. The knob's
double tap returns to 100%. Centre marks, instrument sizes and edge alignment are preferences. The book keeps
each stroke's own alignment.

The drawing target continues 6 CSS px inside the top instrument with mouse or pen and 12 px with touch. The clear
side has 12 px and 24 px respectively. The middle of the instrument still moves it, and an explicit control takes
priority. The stroke keeps the boundary caught at contact.

## Stroke stabilization

**Settings → Stroke stabilization** sets the response of the next freehand stroke. **Raw** (0%) uses the recorded
positions directly. Higher percentages reduce jitter while drawing. **By medium** uses the original response of
each pen. A stroke keeps its chosen setting and original samples. Width still follows the medium, pressure and
tilt. Instrument edges and the compass use their own geometry.

The assist runs in Rust on timestamped samples. It filters position more at slow speeds, limits preview lag to six
CSS pixels at 100%, and puts the committed endpoint at the final sample. On the synthetic 7 Hz tremor test, 100%
reduced RMS jitter from 0.596 px to 0.213–0.230 px at 60–240 Hz. This tests the algorithm on repeatable input. Pen
and touch recordings still need a lab pass. The live modes of a painting program and the 1€ paper informed the speed response and the
decision to keep sensor response independent. [1€ Filter paper and data](https://gery.casiez.net/1euro/)

Ludwig can use the same assist in sketch mode. Fitting an editable model curve is a separate command on a selected
stroke or sample path. A fit would propose new geometry with a tolerance in model units, retain the source stroke,
and report maximum deviation, the corners and endpoints it kept, and which joins are tangent. Try a line or
circular arc first when it satisfies the tolerance. Keep general spline fitting with the K6 curve work. Compare
piecewise cubic fits against exact fixtures and validate the space between samples before certifying a tolerance.
[Schneider's piecewise cubic fitting paper](https://lhf.impa.br/cursos/tmg/Schneider-1990.pdf)

## Screen layer

**Share screen** sits beside **New trace**. While sharing, Layers shows **Screen** below the sheets with a
Hide/Show control. The Pad has a small floating **Stop sharing** button. Screen belongs to the host view and stays
fixed to the viewport. Paper and trace keep their existing order, opacity and drawing coordinates. To trace a live
view in the browser, choose **Share screen**, then add a trace sheet and hide or fade any opaque sheets that cover
it. A trace moves with the drawing when you pan or zoom. Use the same framing while tracing a screen reference.

A normal web page can composite a live capture selected by the user. It cannot reveal other windows under its own
window. The browser asks for a source on each share, and offers tabs, windows or displays according to the browser
and OS. Use another tab or window, or a second display, to avoid capturing the Pad itself. The Pad fits the
captured frame without stretching it. Browser zoom, window resizing and capture scaling can change the alignment. [MDN screen capture guide](https://developer.mozilla.org/en-US/docs/Web/API/Screen_Capture_API/Using_the_Screen_Capture_API)

The browser puts the video below its transparent drawing canvas. The video clock is independent of ink redraws.
Closing the source, stopping sharing or leaving the page releases the stream. The Pad requests that focus stay
where it is when the browser supports Conditional Focus. The browser owns its capture indicator and its window
layout. Live pixels and source details stay outside the book, autosave, PNG exports, CLI, server and agent read
surfaces. Plot view uses the visible frame at print time. [Chrome Conditional Focus](https://developer.chrome.com/docs/web-platform/conditional-focus)

Ludwig shows the same kind of share in a part of its window (`apps/pad/live.js`, PLAN OC16a): **Live** in the list under a view's name. Both
stand on `Share` in `apps/pad/screen.js`. The live view takes the picture alone and leaves the sound where it runs; it is in one part at
most and never the only one; nothing of it goes into the book. It runs on unseen while its set-up is a double tap away, and ends when
another view takes its place. After a reload it waits for a press, for a page can't begin a share by itself. A program can name it `live`
among the views, but only a person starts it.

Stopping a share keeps its last frame (N6c). The page stores the frame's bytes under their SHA-256 and sends
`keep` with the hash, the size in pixels and where the screen showed it (its top left and width in screen px).
The pad lays it by the current view, where the live frame showed, on a new endless sheet directly under the sheet
we draw on, so the latest frame is the one traced; the sheet we draw on stays active. The book holds the hash, the
size and the place, never the pixels (`Body::Image`; the wire's part kind 9). One undo removes the sheet and the
picture. The bytes live in the browser's database (`pictures.js`, `ludwig.pictures`), decoded once into bitmaps;
a picture whose bytes are not here yet shows as a dashed outline. Leaving the page keeps no frame. Save file
carries those the book names (the chrome's `pictures`, from `Book::pictures`) as parts of the `.mies` file, and opening
one checks each against its hash, stores it, then loads the book (O11, `ludwig_book::file`). The form before it, one text
with the pictures as base64, still opens. The autosave and Copy carry the book alone.

**Share Ludwig** sits beside **Share screen** when the pad is in front of Ludwig (V42). It needs no picker: the pad
copies Ludwig's canvas, at the shape it shows, into a stream of its own and plays it in the same video. Ludwig
sleeps while the pad is in front, so the copy holds still; stopping it keeps the frame like any share. One share
runs at a time: starting one stops the other, which keeps its frame.

For the Ludwig model viewport, put the Pad overlay in the same viewport rectangle. The host owns the camera and
gives the Pad the matching projection and view revision. Drawings attached to a model plane keep their model
coordinates. A perspective sketch that is tied to a camera keeps that camera binding. This route needs no browser
capture picker.

For exact desktop tracing, prototype a transparent native overlay on macOS at the desktop host milestone. The OS
composites it over the windows underneath. Draw mode takes pointer input and a pass-through mode gives it back to
the desktop, with an explicit way to reclaim it. Verify scale and registration on displays with different pixel
densities, after moving the overlay and after switching modes. Check the target window backend separately on
Windows and Linux before offering the same mode there. [AppKit `NSWindow`](https://developer.apple.com/documentation/appkit/nswindow)

## Sheet appearance and plot

The layer slider changes the paper ground, edge and tape. Marks retain their own opacity, including marks on
sheets below a trace or translucent paper. An opaque paper conceals lower marks inside its outline. Trace stock has
its own veil even at 100%: **Opacity** in its Edit window sets it, beside the key that turns a trace into paper and a
paper into a trace. Hiding a sheet hides its ground and ink, and the session keeps drawing off it.

The ink opacity control sets the alpha of strokes, outline strokes, text and solid fills. The medium controls nib
behavior and its default color. A patterned hatch lays down its actual lines and dots at the same opacity. Saved
marks use their existing opacity field.

**File → Plot view** sends the visible viewport composition to the browser's print dialog. It uses the same painter
for paper texture, trace veil, ink, the displayed Screen frame and visible layers. Settings includes desk
instruments by default. Move and rotate controls, live guides and selection previews stay on the drawing screen.
The current snapshot is raster and the print dialog controls physical scale, margins and colour management. W3
covers true-scale vector sheets.

## View controls

The zoom key takes a vertical drag for continuous zoom or a horizontal drag for pan. It keeps the dominant axis
chosen at the start of the drag. Double tap fits the selected drawing or returns to the sheet's home framing. The
zoom key menu has separate **Show selection or all** (with nothing selected, all that is on the sheet) and **Home framing** commands;
in Ludwig it has **All**, **Selection**, **Window** and **Home**, as Z and a letter do. The size wheel fits the whole size
ladder with a single scale for its wedge. The floating sample shows the actual nominal stroke width at every stop,
including 16×, and follows the dash and ink opacity. The wheel follows the hand through every size and rests lightly on
those worth finding again; its Fine key, or Shift, turns it ten times finer. The wheel's gestures and stops are shared across
the browser hosts.

## Layers, references and recent projects

An opaque paper above the active sheet blocks a press only inside its painted footprint, including the torn edge.
A view of the model is never blocked so: while it is worked on, the next view that would hide it does not show (W2b).
The Pad uses the painter's paired paper edges for this test. Hidden paper leaves the surface below writable.

Ink goes to the selected sheet, also under a trace (owner, 2026-12-22). `route` holds the rule, for each stretch of a
line in this order: an opaque paper above the selected sheet takes what falls on it, or stops it when locked; the
selected sheet takes what lies on its own paper; past its edge the topmost sheet there that takes ink does, and a
locked trace lets the ink through; on the bare desk the ink stays with the selected sheet. A line is cut at the
painted outlines, torn edges included, and both sides of a cut share one point. All its pieces are one edit, so one
undo, and while it is drawn each paper shows its own piece. A hidden or deleted sheet takes nothing. A drawing begins
where the selected sheet shows; once begun it may go on over any paper that is not locked. Built for the
pens, the compass and the pad's line (command `line`; Sketch has no key for it). The exact lines of Design and typed
commands stay whole on their sheet.

A stroke that crosses papers is one item on each sheet it reaches. Each keeps the whole hand movement, its samples
untouched, and the stretches of it that lie there (`Stroke::kept`, places along the finished centreline). So
stabilization, pressure, taper and an instrument's edge are worked out once for the whole stroke, and place and width
are equal to the bit on both sides of a cut. A dash goes on over the cut in the rhythm of the whole stroke. The
stretches on one sheet are one fill: see-through ink is no darker where they cross. Ink stops at the painted edge of
its own paper, unless part of the stroke lies on the desk beside it. The eraser shortens or splits stretches and
moves nothing. A stroke in stretches bounds no region for a fill.

Known limits: a stretch ends round under the edge that cuts it, so a wide marker that crosses an edge at a slant
leaves a small notch on the outside of the slant. A dot of a dotted line belongs whole to the paper its centre is on.
A line's pieces are lines of their own, so its dashes start again at each cut.

W2 uses a common placed raster asset for imported images, rendered PDF pages and a frozen Screen frame. Give each a
stable asset ID, dimensions, preview resolution, artboard transform and source metadata. Use the same stack
controls for live and frozen views and keep the layer ID, artboard, visibility, order, lock and opacity when
stopping capture. Place a new capture below the visible stack where possible, or immediately below the lowest
suitable translucent working layer if opaque paper would otherwise hide it. Confirm the fully opaque case in UI
tests before changing paper state automatically. A visible live frame is transient. Stopping capture produces the
attachment once, and the document can load it offline. Test source ending, quota and a failed snapshot before
switching the shared Screen row to the asset workflow.

The file window (`file.js`) lists the projects of this browser (`projects.js`): a name, a small picture, the time and the
file it was saved to, if any. The open one lives in the autosave slot as before; it goes to the list when another is opened,
and nothing leaves the slot until the list has it. An unreadable one is left as it is. Still open: removing one from the list.

## Extension

Sketch packs are data: media, papers, templates, stamps and hatches, loaded into the catalogues
(`ludwig.sketch-pack/1`). A pack cannot add code. Loadable code tools are deferred until there is a sandbox story.
