# Decisions: sketchbook data, geometry, formats and painting

How a sketch is stored, shaped, saved and painted. The index is [DECISIONS.md](../DECISIONS.md).

## A dimension is one body: points with their constructions, followed in the writer (2026-12-16)

- **Status:** decided for `docs/PLANE.md` M12.
- **Decision:** Ludwig's dimensions and the pad's plain one (G4) are one body with a kind:
  - **Kinds.** Aligned (G4 is this kind with its line on its points), linear (a fixed direction), angular, radius, diameter, arc length.
  - **Points.** Up to three per kind, and a placement (where its line or arc lies).
  - **Constructions.** A point may keep the snap construction that made it, curves named by item and span. Readers, exports and the
    agent read the coordinate; the construction is metadata (the 2D research, S5).
  - **Following.** After a batch changes a path, `commit` locates the points of the dimensions that name it again, in the same undo step.
    A construction that no longer locates is dropped, and the dimension stays.
  - **The number.** Text with how it was made: typed, the pad's readout ("3 000 mm") or a drawing's whole millimetres ("3000").
    The writer re-measures a measured number, in the same undo step, when its item or its sheet's scale changes. Typing over it makes
    it typed. G4's stored numbers read as typed, so old books look the same.
- **Why:** no code twice between pad and Ludwig. Following in the one writer keeps file, export and agent on the same points and text
  as the screen, with one undo, and a measured number cannot go stale.
- **Rejected:**
  - Resolving at paint, points or number: file, export and agent would read stale ones.
  - A constraint solver: dimensions that drive geometry are a feature nobody asked for.
  - A dimension body for Ludwig alone: code twice.
- **Span names (PLAN L2).** Each span keeps its name through a cut (an index fails after a merge with a trimmed path). The path holds
  the names and the next one to give, so a lost name never comes back for another span. A span left in two fragments loses its name,
  and its constructions are unresolved. A path whose names are its order writes none, so old files keep their bytes.
- **Would reverse:** dimensions that drive geometry (parametric); the constructions then become constraints.

## The document is a crate of its own (V95, V30, 2026-12-22)

- **Status:** decided by the owner. It takes the place of "The sketchbook stays one crate until the document and the pad have settled" (V30).
- **Decision:** `book` holds the document: sheets and items, the file, edits with undo and merge, references, what is drawn
  from a book, and the issued page. `sketchbook` keeps the pad: session, gestures, tools, instruments, scene. `book`
  names no command, session or tool.
- **Why now:** the 3D engine reads parts from the book (PLAN L4) and must not import brushes and instruments to do so.
  A second user of the document was what V30 named as its reversal.
- **Evidence:** the document's modules named the pad in one place, a text height.
- **Cost:** a new item field changes two crates. Small derived functions (clone, compare) compile once in each, 7.5 KB gzip on the pad.
- **Open:** the one writer still lives in the pad's session, so a job without a window runs a pad with no input. Move
  proposal and commit down when the first job needs them.

## A section hatch is a hatch with a section fill and arc edges (2026-12-16)

- **Status:** built (`docs/PLANE.md` 11.4), with drafting's tool and call (`drafting::section`).
- **Decision:** one item kind, `hatch`. Its fill is the pad's light pattern or a section: the material's catalogue name, its line
  families as laid, and how many sheet units one pattern unit spans. Rings keep their vertices, with the spans that bend their edges
  beside them (D8), absent when all edges are straight. Area, inside test and check read the arcs exactly; the clip draws the marks to
  the arcs. Outline, solid fill and pick follow the arcs in short chords, which are only drawn.
- The families are kept, not looked up: a book draws the same after the catalogue changes, and the pad draws a section hatch with no
  catalogue. The name is kept for a legend and for matching.
- The span is set when laid, from the paper: paper mm on a page, the figure's own scale on a view plane (G3,
DECISIONS "An exact pen is as wide as its paper says"). Density follows the area on that paper (`material::catalogue::Density`). The hatch
  takes the pen's colour, opacity and outline, as the light hatch does.
- File: `"section": {"material", "families": [{"angle", "pitch", "origin"?, "shift"?, "dashes"?}], "unit"}` in
  place of `"pattern"`, and `"spans"`: one list per ring, outer first, `null` for a straight edge and
  `{"center", "ccw"}` for an arc. A book without them reads as before.
- A hatch of any fill lays at most 100,000 marks (`sketchbook::hatch::MAX_MARKS`), counted from area, spacing and dash period before
  any is laid. Past it the hatch is refused as too fine for its size, and one read from a file paints its outline alone. (Caps per
  family and per line alone allowed millions of marks and an 80 ms hover.) The hover keeps a face's marks until the pointer leaves it,
  and the scene sends a draft only when it changes.
- **Rejected:** a separate item kind (pick, move, style and match would learn a second hatch); a section stored by name only (a
  catalogue change would redraw old drawings, and the pad would link the catalogue); arcs as chords in the file (D8).

## One hatch clip: the pad's hatch goes through the material crate (2026-12-16)

- **Status:** built: `sketchbook::hatch::marks` calls `material::hatch::hatch_rings`.
- **Decision:** the sketchbook depends on `ludwig-material` and clips its light hatch with that crate's clip, which keeps arc edges
  exact (D8). The seven pad patterns stay the sketch's own catalogue, written as material families in millimetres that grow with the
  zoom they were laid at. The plain pad must draw a book's section hatches with their arcs, so two clips would be one too many. This is
  the reversal named in "Sketchbook: a few drawing aids, vector fills, its own light hatch".
- `math::angle::direction` reduces a turn with integer remainders, so no module links the float remainder's wide division (2.2 KB).
- **Cost:** about 4 KB gzip on the pad and 3 KB on drafting. Size is not a goal, performance is (owner).
- **Rejected:** two clips (one to test twice, and the pad would draw arcs as chords); drawing section hatches only in the drafting
  module (a book must look the same in every module).

## A reading row keeps nothing; the agent measures it (2026-12-16)

- **Status:** built (`docs/PLANE.md` 11.4): `catalogue::Run`, `Measure`, `Pad::measure`, drafting's row `area`, the agent's tool `measure`.
- **Decision:** a catalogue row's call either makes edits (`Call::new`), which the session proposes, or reads the sheet (`Call::read`)
  and gives exact named values (length, area or point, in sheet units). `Pad::measure` runs a reading and keeps nothing: book,
  revision and proposal stay. A reading is never proposed (`row_reads`), and a row that makes is never measured (`row_not_reading`).
  The agent's `rows` names the tool that runs each row; `measure` takes the scope inspected, as `propose` does, and answers each value
  with its units (`paper_mm`, `paper_mm^2`) and its method, `exact`. By hand, Area shows its reading as a draft (loops and a label at
  the note size), and a pick keeps nothing.
- **Why:** spec 15's `measure` is a read, so it must not take the proposal slot or a revision. One row serves hand and agent, so the
  two read the same bits.
- **Would reverse:** a room tag that follows its walls, which would make a note as well as read. The owner kept Area reading only.

## The page's region search is a third module, asked through the page (2026-12-16)

- **Status:** built (`docs/PLANE.md` 11.4a): `plane::region`, `crates/analysis-web`, drafting's feature `analysis`, sketchbook-web's
  imports, `apps/pad/wasm.js`'s `Analysis` and `Modules` (the solids' module is asked the same way, for the sections).
- **Decision:** the arrangement (`plane::graph`) and the region search live in `analysis.wasm` (one buffer, one export), loaded after the drafting
  module's first paint. The drafting module, built without drafting's default feature `analysis`, asks through two imports:
  `modules.ask(module, question, len)` returns the answer's length, or -1 while the module is not loaded, and `modules.take(at)` copies it in, so
  neither module calls back into the other. Question (the sheet's curves as stored) and answer (loops and moments) are versioned little-endian bytes
  (`plane::region::ask`, `serve`, `answer`), so the page's answer equals the native one to the bit; a version or shape it cannot read is refused as
  "reload the page". Native hosts link the search directly.
- **Ceilings:** drafting stays at 246 KiB gzip; `analysis.wasm` gets 52 KiB. The page holds only bytes in transit: no rule in JavaScript.
- **Why:** the arrangement costs about 30 KiB gzip, over drafting's ceiling, and later 2D analyses need the same code. A separate
  module keeps first paint where it was.
- **Would reverse:** a drafting module that fits the arrangement under its ceiling, or wasm component linking in every browser the pad supports.

## A transform rewrites a drafted path's coordinates; the pad's drag moves any item by its place (D6, 2026-12-13)

- **Status:** accepted (`docs/PLANE.md` 3.3). Built: `drafting::transform::carry`, `Edit::Reshape`, `plane::place::Motion::similar`, `as_similar`.
- **Decision:** Ludwig's move, copy, rotate, mirror and scale carry a drafted path by rewriting its coordinates through a `Motion`.
  The item's place is folded in first, as a motion of its own (no composition or inverse), then goes back to identity, so the file
  holds the exact result and a reference reads the stored values.
  - A move adds the same vector to every point: shared ends stay shared and level or plumb segments stay so.
  - A copy is a new item with the carried path, same pen and scale; the original stays.
  - Any other item moves by its place, as the pad's drag moves every item, paths included. A mirror, which no place makes, carries
    drafted paths only until step 3.5 decides the rest.
- **Rejected:** carrying a drafted path by its place alone. A place cannot mirror, and the file would hold old coordinates with a
  similarity whose products round each time they are read.

## Ludwig draws its 2D in the book, as exact paths; its tools are a second module (D2, 2026-12-13)

- **Status:** accepted (`docs/PLANE.md`). Built: `plane::path`, `Body::Path`, its record and its painting.
- **Decision:** the book is the 2D document of both programs (N5, O2), with the pad's own versions, undo, merge, sheets and file.
  Ludwig's 2D tools draw items on its sheets, over a plan view in model mm from the view's origin (`docs/COMMANDS.md` "Coordinates").
  - The body is `Body::Path`: segments and arcs end to end (`ludwig_plane::path::Path`). Each span is checked as a curve when made and
    when read, to the model's resolution (1e-6 mm). A span starts at the stored end of the one before, so ends are shared bit for bit.
    A path is closed when its last span ends at its start.
  - Record: `{"kind": "path", "start": [x, y], "spans": [{"to": [x, y]}, {"to": [x, y], "center": [x, y], "ccw": true}], "scale": s}`.
    Floats read back to the same bits. A refused span is named, as `spans[2]: its end is off its circle`.
  - The pad reads every body. It paints a path at the medium's width, arcs in steps of at most 3° by K0's turn bisection (no sine),
    hits it along that centreline and moves it by its place; Ludwig's tools read the curves through that place. The pad's eraser takes
    a path whole, as a fill or a note; cutting exact curves is trim's (M6).
  - The pad's module links only the curve checks. Snaps, guides and Ludwig's 2D tools go into a second module, the same session with
    them added: they did not fit the pad's 160 KB.
  - A full circle is no span: it comes with its command.
- **Rejected:**
  - Ludwig's 2D in the engine's document: a second store the pad could not read without the engine.
  - A polyline with bulges: a bulge's centre is computed, so a centre snap would not be the stored value.
  - Each curve stored whole: every shared end twice in the file, free to differ.
  - Arcs painted with `Arc::at`: it links sine and cosine into the pad (4.5 KB raw) for no gain.
- **Would reverse:** a size pass on the pad that frees room for the snaps (then one module), or the pad editing exact paths itself.

## Sketchbook: raw samples, whole-item versions, undo as new edits (2026-12-12)

- **Decision:** a stroke stores the device's raw samples (position, pressure, tilt, time) and the sheet units per screen pixel it was
  drawn at. Widths and outlines are derived, so a medium can be retuned without rewriting books. Without real pressure (mouse,
  trackpad) the stroke says so and weight comes from speed.
- Each sheet head and item carries an id, a version, a random tie-break, a tombstone flag and an order key (base-62 fraction). A change
  writes the whole item with the version bumped. Merging keeps the higher version, then the lower tie-break, then the smaller JSON, so
  every copy converges in any order (property-tested).
- Undo and redo write the earlier state back as a new version: a peer sees ordinary edits, and remote changes never enter local history.
- Geometry uses only `+ − × ÷ √`; a test pins the outline bits on native and wasm.
- **Rejected:** storing rendered widths (locks the look in); per-field deltas (strokes are immutable, so whole-item writes are small and
  simpler to merge); shape recognition while drawing (ink stays ink; reading a sketch is an explicit agent action).
- **Would reverse:** live co-drawing on one sheet at a rate where whole-item writes cost too much bandwidth.

## Sketchbook: a few drawing aids, vector fills, its own light hatch (2026-12-12)

- **Decision:** besides freehand strokes: straight lines (tapped vertices, open or closed), fills (a boundary with holes and one of
  seven patterns: solid, diagonal, cross, horizontal, grid, dashed diagonal, dots) and a guide tag on a stroke (hand, ruler edge,
  compass centre and radius). Samples stay the record; the guide says what the hand followed.
- A fill is a vector boundary, never a raster flood, taken from a closed line, full circle, closed freehand loop, room of the plan
  below, or drawn loop. Hatch pitch is paper mm at the zoom it was laid, the size buttons give three densities, and lines are anchored
  to the sheet origin so neighbouring fills line up. Directions are fixed unit vectors (no platform maths); a test pins the hatch bits.
- A hatch keeps its tone at any zoom: a line finer than the 0.6 px hairline is drawn at the hairline, fainter by the same ratio. Dot
  tones darken slightly below 20%; exact dot cover comes with the WebGL2 sheets (S6.4). A drawn line is no hatch: it stays at the
  hairline in full ink, or it all but vanishes when far out (V392).
- **Length and angle stand in one small line beside the pointer (V368, V400, 2026-12-31),** not in boxes and not along the line: it
  covers least. It says what could be typed, in the same form, to a tenth of a mm, so one sees that a length is not whole. It is off
  for a finger, which would lie on it, and has a switch in Assist.
- **In a drawing of the model every line shows one pixel wide until the switch Line weights (V396, 2026-12-30).** There one works on
  where things are; print thickness is seen on the page. Thick lines hide the corner one aims at. Rejected: thickness at first, and a
  switch for each drawing, which is one more thing to look after. A hatch follows (2027-01-02): a cut has one scale for all of the
  drawing, so in a model of 200 m its marks were 240 mm wide and covered the detail one zoomed in on.
- The sketchbook clips its own hatch (even-odd, holes, dashes, dots) and depends only on the base maths (reversed: "One hatch clip").
  Drawing hatches with material tables, scales, pens and pattern files belong to a materials crate; the sketch catalogue is not a
  material table.
- Trace sheets carry an opacity (0 to 0.9), an edge (cut, torn, taped) and an extent that grows as one draws past it. Screen surface
  tones are tested in the lab and kept apart from the brand palette.
- **Rejected:** shape tools (a closed line covers them), raster flood fill (the engine could not read or measure it), stamps and symbols
  (they belong to the model), an eyedropper (eight media are enough), a layers panel (trace sheets are the layers).
- **Would reverse:** fills needing a material's real hatch; the sketch would then name a material and draw it through the materials crate.

## Sketch coordinates: a sheet stores its frame, the screen is derived (2026-12-12)

- **Decision:** a sheet never stores screen coordinates. Its anchor says what its units are:
  - over a 2D view (plan, section, elevation): the view plane as the engine framed it (origin and unit axes in model coordinates), one
    sheet unit being one model mm on it;
  - over a perspective view: the camera (eye, forward, up, image half height at unit distance), in image-plane units with no scale;
  - a page: paper mm with an optional 1:N; a drawing sheet: paper mm at 1:1.
- A viewport (centre, screen point, px per unit, rotation as a unit vector) maps a sheet to the screen and is never stored. Over a
  view, the host's viewport is the pad's, so a trace stays on what it traces, on scale, at any zoom. The shown scale is real mm per
  screen mm, from px per mm (nominal 96 per inch until calibrated).
- A sheet may keep a home (centre, screen mm per sheet unit, rotation). It restores the composition and never decides geometry.
- Frame origins sit near the work, so sheet coordinates suit f32 display buffers. Measuring is refused where nothing is to scale.
- **Rejected:** screen x,y as pad coordinates (they change with pan, zoom, window and device, and lose the scale); the camera as the
  authority for a 2D sketch (the view plane is enough and survives a re-zoom).
- **Would reverse:** sketches that must follow a view the engine later moves; the anchor would then hold the view's persistent id and
  the stored frame would only detect drift.

## Sketchbook: interaction lives in the crate, the browser only paints (2026-12-12)

- **Decision:** Ludwig Pad (the sketchpad) is rewritten on the layers in `docs/SKETCHBOOK.md`. Recognizers, aids, tools and one session
  (`pad`, the single writer) join the values, model, derive and change layers in `crates/sketchbook`. A scene read model holds geometry
  in sheet units for the painter. `crates/sketchbook-web` exports the pad to wasm and holds the export attributes only: its
  `#[unsafe(no_mangle)]` items are the one `unsafe` outside `crates/geometry-occt`. No other unsafe code and no new dependency.
  `apps/pad/` paints and forwards input, and holds no rule.
- **Why:** a script prototype duplicated tap timing, tools and undo, and its double tap drifted from the tested recognizer. Calls into
  the crate cost about 10 ns.
- **Rejected:**
  - Logic kept in both script and Rust: the two drift.
  - A web framework or a wasm binding generator: new dependencies, for a few dozen functions.
  - Painting to a pixel buffer in wasm: it copies every frame and is larger. Canvas paths with a cached `Path2D` per item are faster
    for vector ink (until S6: "Ludwig Pad paints the sheets with WebGL2").
- **Would reverse:** the input-to-ink budget missed because of the call boundary, or the module over its raw or gzip ceiling without a way to split
  it.
- **Module budget:** [size.md](size.md).

## Ludwig Pad reads and writes its JSON itself, and floats round-trip exactly (2026-12-12)

- **Decision:** `crates/sketchbook` has its own module `json` in place of `serde`: a strict reader into a value tree with errors that
  name the path (`a[1].b: expected a number, found a string`), a writer straight into a string, and `ToJson`/`FromJson` beside each
  type. Records refuse a field given twice and ignore unknown ones;
  defaults are skipped on write. The codec is the only description of
  `ludwig.sketch/1`, and golden bytes pin it, on wasm too.
- **Floats:** every number reads back to the same bits, or merge and replay diverge. `zmij` (MIT, no dependencies) writes the shortest
  form. The reader (`json::decimal`) is exact up to 19 digits with a power of ten within ±22, and corrects any other number with whole
  numbers. Tests compare it bit for bit with the standard parser (`samples_round_trip_exactly`). The engine keeps `serde_json` with
  `float_roundtrip`.
- **Why:** serde and the standard float parser were 95 KB gzip of a 200 KB module. Cost: slower loading (a 3 MB book in 85 ms, not 56 ms).
- **Guards:** `tools/pad-check.mjs` refuses a module that links the standard parser. `f64::clamp` links the float printer, so `Within`
  replaces it. One sort, `ludwig_math::sorted::sort_by`, serves every 2D crate (each `sort_by` call grew its own copy); the root
  `clippy.toml` bans the standard sorts outside tests.
- **Rejected:** a post-link optimiser (a native tool in the build, and not needed); another derive-based JSON crate (a dependency, and code per type
  again).
- **Would reverse:** a second client that needs the full serde data model, or a format change that the hand-written readers make
  error-prone. Every record has a read-back test, so neither should go unnoticed.

## Strokes are shaped in time, not in samples (2026-12-12)

- **Decision:** centreline smoothing, simulated pressure and the brush's speed are first-order low-passes with time constants (ms), and
  a stroke without real pressure swells in over 67 ms and tapers out over 83 ms. Each step moves `dt / (dt + τ)` of the way
  (backward Euler): no transcendental function, and a steady stroke trails the pen by exactly τ at any rate.
- **Why:** with a fixed share per sample the cutoff rose with the device's event rate, so 60 and 240 Hz input drew visibly different
  lines. The time constants are the former shares at 60 Hz, so a 60 Hz mouse draws the same path.
- **Rejected:** speed-adaptive smoothing (the 1€ filter's β) before a bench with recorded traces shows it helps (slow, deliberate lines
  should not cut their corners); `pointerrawupdate` (moves already arrive once a frame with every sample coalesced, so it brings no ink
  into an earlier frame).
- **Would reverse:** recorded traces showing jitter at slow speed that the fixed time constants keep.

## A pen's line is round between its nodes (2027-01-02)

- **Decision:** the piece from one node of an ink line to the next is a curve that leaves a node the way the one before came in (`bends.rs`).
  Its parts stay within 0.05 px of it. Where the way through a node would leave the piece before or after it by more than about 37 degrees the
  corner stays: a long piece beside a short one would swing out, and back over where it came from. So do the corners of an
  instrument. Nothing of it is stored: the file keeps the samples, and the places of `kept` count the nodes as before.
- **Why:** a tablet on battery gives few samples. In a quick bend they lie far apart, and straight pieces between them showed as corners
  (the owner's tablet, 2 January). Eight nodes round a circle of 50 px lay 3.8 px off it, and now less than 0.1.
- **Cost:** only where nodes lie far apart: a slow line, a straight one and a pen with many samples get no node more.
- **Not yet:** washes, sticks and the can. What they left must not change while they are drawn, and here the last piece changes when the
  next node comes.
- **Rejected:** rounding the samples before they are smoothed: each place the eraser kept in a file would count something else.

## Ludwig Pad paints the sheets with WebGL2 (2026-12-12)

- **Decision:** S6 moves the sheets (desk, papers, marks, tape, live stroke) from canvas paths to one WebGL2 canvas. A 2D canvas above it keeps
  instruments, selection frames and caret. The crate sends strokes as strips (centreline nodes with radius, pressure, speed) beside the outlines it
  keeps for hits and export. Each medium is a fragment shader. Grain comes from the paper's height field in sheet mm, so ink skips the pits the paper
  shows and crossing hatches share them. A stroke covers a pixel once, by depth test. Strokes multiply, so the picture does not depend on draw or
  merge order. Fills use stencil-then-cover (even-odd for rings); note text is a browser-drawn texture in its sheet's order.
- **Why:** with 10 000 strokes on screen the `Path2D` painter took 25–42 ms a frame, the strip renderer with grain 8.4 ms. Paths also
  cannot vary grain with pressure along a stroke, and per-pixel shading is the medium's look. Covering once removes the darkening where
  a translucent loop crosses itself and the seam where a strip folds.
- **Rejected:**
  - Grain as canvas patterns, one per pressure band: it bands and it splits strokes.
  - Flattening each stroke in its own target before multiplying: a pass per stroke.
  - Drawing GL layers into the 2D canvas: the copies cost more than they save.
  - Raster tiles cached in canvas: they fix panning but not the look, and every zoom step re-rasters.
  - WebGPU first: this load does not need it. The shaders are kept portable.
- **Before it ships:** a compact layout (the probe used 36 B a vertex, 66 MB for the book); vertex data written by the wasm per item
  version into a per-sheet arena; rebuild from a scene reset on context loss; the 60 fps pan check on the S8 devices.
- **Would reverse:** WebGL2 missing or unstable on a device the pad must support, or the pan check failing there.

## Media are a table; a colour is not a medium (2026-12-12)

- **Decision:** six media (pencil, pen, technical pen, brush, colour pencil, marker), each one record in `media`: width curve and
  smoothing, ink when the pen has no colour, opacity. Tracing and painting read the record and never branch on the medium. Blue pen is
  the pen (blue by default); ochre and red pencil are the colour pencil (clay red by default; ochre a preset with a colour).
  `ludwig.sketch/1` keeps its name: a reader takes the former names (`graphite`, `fineliner`, `blue_pen`, `ochre`, `red_pencil`) as
  the medium and colour they drew, and a book is written back under the current names.
- **Why:** a medium is how a line answers the hand; a colour is a choice on any medium. Media that differ only in ink double every
  per-medium table (shader, grain depth). Former media keep their outline bits, and an older book reads as the same book
  (`crates/book/tests/golden/book-before-media.json`).
- **Rejected:** a format version bump: a reader absorbs the rename, and an old reader fails loudly on a new name rather than drawing the wrong line.
- **Would reverse:** a medium whose look depends on its colour (a reason to key a record by both).

## Paper grain is one lattice texture; zooming out widens the threshold (2026-12-12)

- **Decision:** the paper's height is three octaves of eased value noise (scales 1, 2.3, 5.1; weights .5, .3, .2; the finer two turned
  by the 3-4-5 and 5-12-13 triangles and shifted) over one 1024² lattice of hashed bytes, a cell of 0.6 paper mm, so it repeats after
  614 mm. `grain` makes the bytes, averages its own mip levels and gives the eased field's variance at each, all pinned on native and
  wasm. A renderer samples each octave with one explicit-level fetch. A mark covers where height is above its pressure threshold; zoomed
  out, the threshold's soft edge widens by the variance the levels removed (`grain::removed`), so a light line keeps its tone. Each
  sheet has its own place on the lattice, from its id.
- **Why:** in a lab probe (`lab/research/sketch-media`, findings §6) coverage held steady from 1/8× to 16×, and it drew faster than shader-hashed
  noise.
- **Rejected:** hashing in the shader (slower, a second copy of the hash to keep equal, no known variance per level, so no tone rule);
  an eased 512² tile (repeats at 38.4 mm, visible at 2×); fading to the expected coverage when cells go under a pixel (erases the grain
  from 3× out); mip levels made by the graphics API (its filter is up to the implementation, so the variance table would not hold).
- **Open:** a sheet over a model view or a table has no paper mm, so no grain until the owner decides its paper size (`grain::of`
  returns `None`). Relief per stock is tuned on the S6.5 bench, not guessed.
- **Would reverse:** a target GPU slow with explicit-level fetches, or the 614 mm period seen on a sheet from A1 up.
- **Until the WebGL2 sheets (S6.4), F10:** the Canvas 2D tooth (fibre and formation tiles in `apps/pad/ground.js`) lies on the paper: it
  moves, turns and scales with it, a cell 0.13 paper mm. Two octaves, each growing to twice its size while the next finer one fades in,
  so tiles are never magnified past 2× or shrunk below ½. The fibre is light and dark specks over a plain tone, so the cross-fade never
  changes how opaque a trace sheet lies.

## Pad layers are sheets of paper; the ground is derived (2026-12-12)

- **Decision:** every layer of a sketch is a sheet with a paper stock: matte, satin, gloss, blueprint, blackboard, tracing or yellow
  detail tracing. A stock is data (`paper.rs`): tone, tooth, sheen, dark. It is the only thing stored, beside a format (ISO A4–A0 or a
  roll width, upright or across, or endless), an edge (cut, torn, taped) and, on trace, a veil. The ground a painter fills (tone, tooth,
  sheen, shadow, outline, tape strips) is derived in `ground.rs` and sent in the scene's layers record; the client only rasterises it.
  Torn ends are seeded by the sheet id, so they do not change between visits. Tones come from screen tone set A (neutral-cool), with no
  brand colour on any surface.
- **Since 7.6 (2027-01-01):** smooth sketch paper, watercolour paper, brown card and grey card are stocks too. A sketch takes any stock, a
  drawing only opaque ones. Each stock has a grain, one field of heights (`paint::grain`, by `sketchbook::relief`): the page lights its hills
  where they are high enough to be seen, and a dry medium will lie on the same hills.
- **Why:** the owner: tracing papers are the layers, with texture, colour and transparency as attributes. A stored ground would be a
  second source of truth and wrong on another screen.
- **Rejected:** separate layer and paper concepts; paper bitmaps (size, and tooth that scales with zoom).
- **Would reverse:** a printed or exported sheet that must match the screen ground; then the ground moves to a shared renderer.

## Scale is a page property; the screen is calibrated, not guessed (2026-12-12)

- **Decision:** a page carries 1:N or "not to scale". Scale steps walk the standard stops (1:1 to 1:5000); zoom on a page not to scale
  walks fixed fractions of paper size. The shown scale is sheet mm per real screen mm, rounded to seven significant digits by
  `scale::tidy` (multiplication, no logarithm). The scale bar picks the longest 1, 2 or 5 × 10ⁿ length that fits. In Ludwig it is a
  key (V285), whose window says how it looks (blocks, a line or none) and how long it is (half or twice that) (`scalebar.js`); the
  browser keeps it, as it is no part of the drawing. Screen px per mm defaults to 96 per inch and is calibrated against an ID-1 card
  (85.60 × 53.98 mm). Measure reads in real mm and is refused where nothing is to scale.
- **Why:** browsers report a nominal CSS mm, not the physical one, so the only honest scale is one the user has measured.
- **Would reverse:** a platform API that reports the physical pixel pitch.
