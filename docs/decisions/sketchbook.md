# Decisions: sketchbook data, geometry, formats and painting

How a sketch is stored, shaped, saved and painted. The index is [DECISIONS.md](../DECISIONS.md).

## A dimension is one body: points with their constructions, followed in the writer (2026-12-16)

- **Status:** decided for `docs/PLANE.md` M12; built step by step from 12.1.
- **Decision:** Ludwig's dimensions and the pad's plain one (G4) are one body with a kind:
  - **Kinds.** Aligned (G4 is the aligned kind with its line on its points), linear (a fixed direction),
    angular, radius, diameter and arc length.
  - **Points.** Each kind is defined by up to three points and a placement (where its line or arc lies).
  - **Constructions.** A point may keep the snap construction that made it, its curves named by item and span. The
    coordinate is what a reader, an export and the agent read; the construction is metadata (the 2D research,
    S5).
  - **Following.** The writer follows: after a batch changes a path, `commit` locates the points of the
    dimensions that name it again, in the same undo step. A construction that no longer locates is dropped,
    and the dimension stays where it was.
  - **The number.** It is kept as text with how it was made: typed, the pad's readout ("3 000 mm") or a
    drawing's plain whole millimetres ("3000"). The writer measures a measured number again, in the same undo
    step, when its item or its sheet's scale changes. Typing over it makes it typed. G4's stored numbers read
    as typed, so old books look the same.
- **Why:**
  - One program, no code twice: the pad and Ludwig share the 2D section, so a dimension laid in either reads
    and follows the same way.
  - Following in the one writer keeps the file, the export and the agent on the same points as the screen, with
    one undo.
  - A measured number cannot go stale after a followed edit or a new scale, and the file, the export and the agent
    read the same text the screen paints.
- **Rejected:**
  - Resolving at paint, points or number: the file, the export and the agent would read stale ones.
  - A constraint solver: dimensions that drive geometry are a different feature that nobody asked for.
  - A dimension body for Ludwig alone: code twice.
- **Known limit:** a construction names a span by its index, and an edit that changes a path's span count (a trim,
  a fillet) may move it. Bound (12.2): such an edit lets that path's constructions go, so a point is never pulled
  onto the wrong span. Stable span ids come only if dimensions keep losing their curves in use.
- **Would reverse:** dimensions that drive geometry (parametric); the constructions then become constraints.

## The sketchbook stays one crate until the document and the pad have settled (V30, 2026-12-16)

- **Status:** decided by the owner; C3 (research the split) leaves the queue.
- **Decision:** `sketchbook` keeps the document (book, items, codec, edits) and the pad (session, gestures, tools,
  desk) in one crate. The split waits until both are ready and it is clear the two have little left to evolve
  together.
- **Why:** the two still change together: a new pad feature often adds an item field, an edit or a codec rule in
  the same step. A crate line now would turn each such step into a change across a public contract.
- **Cost:** the crate stays large (23.8 k of 56.7 k Rust lines). Today the document's modules (model, edit, format,
  json) name one pad type, `view::Home`, a sheet's saved view; keeping it that way keeps a later cut cheap.
- **Would reverse:** a stretch of pad work that leaves the document untouched, or a second user of the document
  (Ludwig 2D, MCP) that needs it without the pad.

## A section hatch is a hatch with a section fill and arc edges (2026-12-16)

- **Status:** built for `docs/PLANE.md` 11.4 (2026-12-16): the model, file and painting, then drafting's tool and call (`drafting::section`).
- **Decision:** one item kind, `hatch`. Its fill is either the pad's light pattern or a section: the material's
  catalogue name, its line families as laid, and how many sheet units one pattern unit spans. Its rings keep their
  vertices, with the spans that bend their edges beside them (D8), absent when every edge is straight. Area, the
  inside test and the check read the arcs exactly; the clip draws the marks to the arcs; the outline, a solid fill
  and a pick follow the arcs in short chords, which are only drawn.
- The families are kept, not looked up: a book draws the same after the catalogue changes, and a module without the
  catalogue (the pad) draws a section hatch with no table. The name is kept for a legend and for matching.
- The span is set when laid, from the paper: on a page, paper mm; on a sheet that is not paper (a view plane), the
  screen at the zoom it was laid, as the light hatch does, until a view knows its print scale. The density follows
  the area on that paper (`material::catalogue::Density`). A section hatch takes the pen's colour, opacity and
  outline, as the light hatch does.
- File: `"section": {"material", "families": [{"angle", "pitch", "origin"?, "shift"?, "dashes"?}], "unit"}` in
  place of `"pattern"`, and `"spans"`: one list per ring, outer first, `null` for a straight edge and
  `{"center", "ccw"}` for an arc. A book without them reads as before.
- 2026-12-16 (11.5): a hatch of any fill lays at most 100,000 marks (`sketchbook::hatch::MAX_MARKS`), counted
  from its area, each family's spacing and dash period before any is laid. Past it the hatch is refused as too
  fine for its size, and one read from a file paints its outline alone. The caps on lines per family and on dash
  periods per line allowed millions of marks together: nine metres of concrete on a page laid 3.2 million, an
  80 ms hover. The hand's hover keeps the marks of the face under the pointer until it leaves the face, and the
  scene sends a draft only when it changes: the hover went from 0.8–1.0 ms to 0.3–0.4 ms p99 in the page.
- **Rejected:** a separate item kind (every pick, move, style and match would learn a second hatch); a section
  stored by name only (a catalogue change would redraw old drawings, and the pad would link the catalogue); arcs
  as chords in the file (D8).

## One hatch clip: the pad's hatch goes through the material crate (2026-12-16)

- **Status:** built: `sketchbook::hatch::marks` calls `material::hatch::hatch_rings`; the section hatch (PLANE
  11.4) builds on it.
- **Decision:** the sketchbook depends on `ludwig-material` and clips its light hatch with the material crate's
  clip, the one that keeps arc edges exact (D8). The seven pad patterns stay the sketch's own catalogue, written as
  material families in millimetres that grow with the zoom they were laid at. This is the reversal the light-hatch
  decision named: a book now holds section hatches, which the plain pad must draw with their arcs, so two clips
  would be one too many.
- The pad's hatch bits did not change: the material clip now multiplies `i · shift` in pattern units before the
  scale, one rounding fewer; the material golden moved instead. `math::angle::direction` reduces a turn with integer
  remainders, the same value, so no module links the float remainder's wide division (2.2 KB of code).
- **Cost:** pad +4,115 B gzip (177,446 B), drafting +2,917 B (251,662 B): the arc crossings and the exact
  orientation they need. The drafting module's ceiling follows the pad's V26 raise ("Ludwig Pad's module budget"),
  and the size pass P1 moves before N6 (dropped 2026-12-16 by the owner: size is not a goal, performance is).
- **Rejected:** keeping two clips (one to test twice, and the pad would draw a section hatch's arcs as chords);
  drawing section hatches only in the drafting module (a book must look the same in every module).

## A reading row keeps nothing; the agent measures it (2026-12-16)

- **Status:** built at `docs/PLANE.md` step 11.4: `catalogue::Run`, `Measure`, `Pad::measure`, drafting's row
  `area`, the agent's tool `measure`.
- **Decision:** a catalogue row's call either makes edits (`Call::new`), which the session proposes, or reads the
  sheet (`Call::read`) and gives exact values: a name and a length, an area or a point, in the sheet's units.
  `Pad::measure` runs a reading on the same context as a call and keeps nothing: the book, the revision and any
  proposal stay. A reading is never proposed (`row_reads`), and a row that makes is never measured
  (`row_not_reading`). The agent's `rows` names the tool that runs each row; `measure` takes the scope inspected,
  as `propose` does, and answers each value with its units (`paper_mm`, `paper_mm^2`) and its method, `exact`.
  By hand, Area shows its reading as a draft, the loops and a label at the note size, and a pick keeps nothing.
- **Why:** spec 15's `measure` is a read, not an edit, so it must not take the proposal slot or a revision. One
  row serves the hand and the agent, as every drawing row does, so the two read the same bits.
- **Size:** with Area the drafting module was 251,849 B gzip here and 251,915 B on CI's newer zlib, 11 B over its
  ceiling, so the test site kept Boundary alone. One sort for the 2D crates brought it to 247,774 B, 4.0 KiB under.
- **Would reverse:** a room tag that follows its walls, which would make a note as well as read. The owner kept
  Area reading only (2026-12-16, BACKLOG question 16).

## The page's region search is a third module, asked through the page (2026-12-16)

- **Status:** built at `docs/PLANE.md` step 11.4a: `plane::region`, `crates/analysis-web`, drafting's feature
  `analysis`, sketchbook-web's imports, `apps/pad/wasm.js`'s `Analysis`.
- **Decision:** the arrangement (`plane::graph`) and the region search over it live in `analysis.wasm`, a module
  with one buffer and one export, loaded after the drafting module's first paint. The drafting module, built
  without drafting's default feature `analysis`, asks through two imports: `analysis.ask(question, len)` returns
  the answer's length, or -1 while the module is not loaded; `analysis.take(at)` copies the answer in. Two calls,
  so neither module calls back into the other. The question carries the sheet's curves as stored and the answer
  the loops and moments, both as versioned little-endian bytes (`plane::region::ask`, `serve`, `answer`), so the
  page's answer equals the native one to the bit; a version or shape it cannot read is refused as "reload the
  page". Native hosts link the search directly.
- **Ceilings:** the drafting module stays at 246 KiB gzip (250,837 B with Boundary); `analysis.wasm` gets 52 KiB
  (50,271 B). The page holds only bytes in transit: no rule in JavaScript.
- **Why:** the arrangement cost the drafting module about 30 KiB gzip, 277 KiB against its 246 KiB ceiling, and
  the next 2D analyses (area, measure, section hatch) need the same code. A separate module keeps first paint
  where it was and gives later analyses a home without another raise.
- **Would reverse:** a drafting module that fits the arrangement under its ceiling, or wasm component linking in
  every browser the pad supports.

## A transform rewrites a drafted path's coordinates; the pad's drag moves any item by its place (D6, 2026-12-13)

- **Status:** accepted at `docs/PLANE.md` step 3.3 as proposed. Built: `drafting::transform::carry`, `Edit::Reshape`,
  `plane::place::Motion::similar` and `as_similar`.
- **Decision:** Ludwig's move, copy, rotate, mirror and scale carry a drafted path by rewriting its coordinates
  through a `Motion`. The item's place is folded in first, then goes back to identity, so the file holds the exact
  result and a reference reads the stored values.
  - A move adds the same vector to every point: shared ends stay shared and level or plumb segments stay so.
  - A copy is a new item with the carried path, the same pen and scale. It leaves the original.
  - Any other item, a stroke or a note, moves by its place, as the pad's own drag moves every item, a path
    included. A mirror, which no place makes, carries drafted paths only until step 3.5 decides the rest.
  - No composition and no inverse of motions: a place is folded in as a motion of its own, then the command's.
- **Rejected:** carrying a drafted path by its place alone. A place cannot mirror, and the file would hold the
  path's old coordinates with a similarity whose products round each time they are read.

## Ludwig draws its 2D in the book, as exact paths; its tools are a second module (D2, 2026-12-13)

- **Status:** accepted (`docs/PLANE.md` step 2.3). Built: `plane::path`, `Body::Path`, its record and its painting.
- **Decision:** the book is the 2D document of both programs (N5, O2). Ludwig's 2D tools draw items on its sheets,
  on a sheet over a plan view in model mm from the view's origin (`docs/COMMANDS.md` "Coordinates"). Versions,
  undo, merge, sheets and the file are the pad's own.
  - The body is `Body::Path`: segments and arcs end to end (`ludwig_plane::path::Path`). Each span is checked as
    a curve when made and again when read, to the model's resolution (1e-6 mm). A span starts at the stored end
    of the span before it, so the ends are shared bit for bit. A path is closed when its last span ends at its
    start.
  - Its record is `{"kind": "path", "start": [x, y], "spans": [{"to": [x, y]}, {"to": [x, y], "center": [x, y],
    "ccw": true}], "scale": s}`. Floats are written as the shortest text that reads back ("JSON floats round-trip
    exactly"), so a file keeps every bit. A refused span is named, as `spans[2]: its end is off its circle`.
  - The pad reads every body. It paints a path as a line of the medium's width, arcs in steps of at most 3° by
    K0's turn bisection (no sine), and hits it along that centreline. It moves a path by its place, like any
    item, and Ludwig's tools read the curves through that place. The pad's eraser never cuts a path, as it never
    cuts a fill or a note: it takes a path whole (tested at step 2.5), and cutting exact curves is trim's (M6).
  - The pad's module links only the curve checks: +2.7 KB gzip, to 442,904 B raw and 157,692 B gzip, 6.1 KB under
    its 160 KB. The snaps, guides and Ludwig's 2D tools go into a second module, built from the same session with
    them added. The pad's module never links them: curves with snaps and guides add 16.7 KB gzip, more than it
    has left. Direction for 2.4: a crate of Ludwig's 2D tools over `sketchbook` and `plane`, whose catalogue
    entries the session takes beside the pad's.
  - A full circle is no span: it comes with its command.
- **Rejected:**
  - Ludwig's 2D in the engine's document: a second store the pad could not read without the engine.
  - A polyline with bulges: a bulge's centre is computed, so a centre snap would not be the stored value.
  - Each curve stored whole: every shared end twice in the file, free to differ.
  - Arcs painted with `Arc::at`: it links sine and cosine into the pad (4.5 KB raw) for no gain.
- **Would reverse:** a size pass on the pad that frees room for the snaps (then one module), or the pad editing
  exact paths itself.

## Sketchbook: raw samples, whole-item versions, undo as new edits (2026-12-12)

- **Decision:** a stroke stores the device's raw samples (position, pressure, tilt, time) and the sheet units per
  screen pixel it was drawn at. Widths and outlines are derived, so a medium can be retuned without rewriting
  books. Without real pressure (mouse, trackpad) the stroke says so and weight comes from speed.
- Each sheet head and item carries an id, a version, a random tie-break, a tombstone flag and an order key (base-62
  fraction). A change writes the whole item with the version bumped. Merging keeps the higher version, then the
  lower tie-break, then the smaller JSON, so every copy converges in any order (property-tested).
- Undo and redo write the earlier state back as a new version: a peer sees them as ordinary edits, and remote
  changes never enter local history.
- Geometry uses only `+ − × ÷ √`; a test pins the outline bits on native and wasm.
- **Rejected:** storing rendered widths (locks the look in); per-field deltas (strokes are immutable, so whole-item
  writes are small and simpler to merge); shape recognition while drawing (ink stays ink; reading a sketch is an
  explicit agent action).
- **Would reverse:** live co-drawing on one sheet at a rate where whole-item writes cost too much bandwidth.

## Sketchbook: a few drawing aids, vector fills, its own light hatch (2026-12-12)

- **Decision:** besides freehand strokes the sketchbook has straight lines (tapped vertices, open or closed), fills
  (a boundary with holes and one of seven patterns: solid, diagonal, cross, horizontal, grid, dashed diagonal, dots)
  and a guide tag on a stroke (hand, ruler edge, compass centre and radius). Samples stay the record; the guide
  says what the hand followed.
- A fill is a vector boundary, never a raster flood: it is taken from a closed line, a full circle, a closed
  freehand loop, a room of the plan below, or a drawn loop. Hatch pitch is paper millimetres at the zoom it was
  laid, the size buttons give three densities, and lines are anchored to the sheet origin so neighbouring fills line
  up. Directions are fixed unit vectors, so no platform maths runs and a test pins the hatch bits on native and
  wasm.
- A hatch keeps its tone at any zoom. A line that would be finer than the 0.6 px hairline is drawn at the hairline
  and fainter by the same ratio, so the ink per length stays its own (owner's screenshot, 2026-12-12: a hatch laid
  at 400% went dark grey at 43%, its lines held at the hairline while they closed up). Measured on a 45° hatch:
  grey 220 from 400% to 43%, where it had fallen to 135. Dot tones still darken slightly below 20% (226 to 206);
  exact cover for dots comes with the WebGL2 sheets (S6.4).
- The sketchbook clips its own hatch (even-odd, holes, dashes, dots) and keeps no workspace dependency but the base
  maths, so it can be lifted into another project (reversed 2026-12-16: "One hatch clip"). Drawing hatches with material tables, scales, pens and pattern
  files belong to a separate materials crate; the sketch catalogue is not a material table.
- Trace sheets carry an opacity (0 to 0.9), an edge (cut, torn, taped) and an extent that grows as one draws past
  it. Screen surface tones are tested in the lab and kept apart from the brand palette.
- **Rejected:** shape tools (a closed line covers them), raster flood fill (the engine could not read or measure
  it), stamps and symbols (they belong to the model), an eyedropper (eight media are enough), a layers panel (trace
  sheets are the layers).
- **Would reverse:** fills needing a material's real hatch in a sketch; then the sketch would name a material and
  draw it through the materials crate.

## Sketch coordinates: a sheet stores its frame, the screen is derived (2026-12-12)

- **Decision:** a sheet never stores screen coordinates. Its anchor says what its units are. Over a 2D view (plan,
  section, elevation) the anchor carries the view plane as the engine framed it (origin and unit axes in model
  coordinates), and one sheet unit is one model mm on that plane. Over a perspective view it carries the camera
  (eye, forward, up, image half height at unit distance), and sheet units are image-plane units with no scale. A
  page is paper mm with an optional 1:N; a drawing sheet is paper mm at 1:1.
- On screen a sheet is mapped by a viewport (centre, screen point, px per unit, rotation as a unit vector), which
  is never stored. Over a view, the host's viewport is the pad's, so a trace stays on what it traces, on scale, at
  any zoom. The shown scale is real mm per screen mm, from px per mm (nominal 96 per inch until a screen is
  calibrated).
- A sheet may keep a home: centre, screen mm per sheet unit and rotation. It restores the composition on any screen
  and never decides geometry.
- Frame origins sit near the work, so sheet coordinates stay small enough for f32 display buffers. Measuring is
  refused where nothing is to scale.
- **Rejected:** screen x,y as pad coordinates (they change with pan, zoom, window and device, and lose the scale);
  storing the camera as the authority for a 2D sketch (the view plane is enough and survives a re-zoom).
- **Would reverse:** sketches that must follow a view the engine later moves; then the anchor would hold the view's
  persistent id and the stored frame would only detect drift.

## Sketchbook: interaction lives in the crate, the browser only paints (2026-12-12)

- **Decision:** Ludwig Pad (the sketchpad) is rewritten on the layers in `docs/SKETCHBOOK.md`. Recognizers, aids,
  tools and one session (`pad`, the single writer) join the existing values, model, derive and change layers in
  `crates/sketchbook`. A scene read model holds geometry in sheet units for the painter. `crates/sketchbook-web`
  exports the pad to wasm and holds the export attributes only: its `#[unsafe(no_mangle)]` items are the one
  `unsafe` outside `crates/geometry-occt`. There is no other unsafe code and no new dependency. `apps/pad/` paints
  and forwards input, and holds no rule.
- **Why:** prototype 4 duplicated tap timing, tools and undo in script, and its double tap drifted from the tested
  recognizer. A probe on 2026-12-12 built the crate for the browser at 205 KB with no imports and no dependency, at
  about 10 ns a call.
- **Rejected:**
  - Logic kept in both script and Rust: the two drift.
  - A web framework or a wasm binding generator: new dependencies, for a few dozen functions.
  - Painting to a pixel buffer in wasm: it copies every frame and is larger. Canvas paths with a cached `Path2D`
    per item are faster for vector ink (until S6: "Ludwig Pad paints the sheets with WebGL2").
- **Would reverse:** the input-to-ink budget missed because of the call boundary, or the module over its raw or
  gzip ceiling without a way to split it.
- **Module budget (amendments 2026-12-12 to 2026-12-16):** the probe's 205 KB had no serde; the pad reads and
  writes `ludwig.sketch/1` and takes JSON commands, which cost about 200 KB of a 480 KB module (S1: 512 KB raw and
  160 KB gzip, checked by `tools/pad-check.mjs`, input p99 0.5 ms). Paper, scale, measure and prefs took it
  from S3 to 553 KB raw (175 KB gzip) at S4, and the ceiling was raised to 640 KB / 200 KB through S8; "Ludwig Pad
  reads and writes its JSON itself" below brought it back under 512 KB / 160 KB. Size optimisation "s" is larger
  than "z" (594 KB). The ceilings since, all with the 512 KiB raw ceiling and the input gates (p99 under
  1 ms) kept:
  - 2026-12-14 (deployed Pad): the Ubuntu Pages build measured 164,545 B gzip and 431,221 B raw (macOS: 163,567 B
    gzip) after the instrument and view changes; the shared Pad ceiling became 162 KiB, 1,343 B above the deployed
    build. Check local and CI results before budgeting further changes.
  - 2026-12-15 (analytic drafting): about 168 KiB gzip for Pad and 218 KiB for drafting after analytic path strokes
    and picks, dense snap culling and the three-tangent construction; ceilings 170 KiB (Pad) and 222 KiB
    (drafting). Analytic paths are preserved when a drawing moves between hosts. The dense snap gate checks input
    time separately from the transfer ceilings.
  - 2026-12-15 (M5–M6): Pad 171,680 B gzip, drafting 235,564 B; drafting ceiling 234 KiB, for the four precision
    commands.
  - 2026-12-15 (M7): drafting about 242 KiB gzip with the analytic corner solver, preview and proposal bindings;
    ceiling 246 KiB. Pad stays under 170 KiB.
  - 2026-12-16 (one measure): gzip budgets are measured at level 9 with the system zlib, through Python
    (`tools/gzip.mjs`). Node's bundled zlib on the Pages runner measured the drafting module 1,585 B larger than
    standard zlib did on macOS, so the same build passed locally and failed in CI.
  - 2026-12-16 (V26, temporary): Pad 173,331 B gzip, 749 B under 170 KiB. The ceiling rises to 177 KiB
    (181,248 B, 7,917 B of room) for the pad work queued before the size pass: N6's modes on the pad's side
    (the mode in the session, groups by profile, the switch and its JSON, each `ops` row's modes) about 3 KiB;
    two rounds of the owner's pad reviews at R8's rate (eight features, +1,651 B) about 3.3 KiB; 1 KiB for the
    runner's zlib. The size map (`node tools/wasm-size.mjs pad`) gave the base: of 419 KB of code, 60.5 % is
    `ludwig_sketchbook` (pad 11.9 %, tools 9.7 %, instruments 9.2 %, JSON 7.7 %), and 21.9 % is `Vec` and iterator
    code from `alloc` and `core`, generic code built once per type it is used with. The size pass P1 starts there.
    Pad features not in the queue (S6.4 onward, S7) get room when they are queued, from P1's measured base.
  - 2026-12-16 (one hatch clip, temporary): the clip cost the pad 4,115 B (177,446 B) and the drafting module
    2,917 B (251,662 B, 242 B under 246 KiB). The drafting module carries the pad's whole base, so V26's raise
    applies to it too: 253 KiB (259,072 B) until P1. The section hatch takes part of the room V26 set aside for
    N6, so P1 moves before N6.
  - 2026-12-16 (section hatch, temporary): the material catalogue and the tool cost the drafting module 4,042 B
    (259,359 B, 287 B over 253 KiB); the build is already at its smallest settings, so 254 KiB (260,096 B) until
    P1, which comes next. The pad's module grew 3 B.
  - 2026-12-16 (owner, V28): size is not a goal; performance is. Kilobytes matter only through speed or when the
    module is unusually large. The input gate (p99 under 1 ms) and the load gate (1.5 s) bind; the size ceilings
    become guards against unusual growth, set about half again above the modules: pad 256 KiB gzip and 768 KiB
    raw (181,150 B and 476,598 B now), drafting 384 KiB (259,359 B), analysis 64 KiB (44,382 B). A guard is
    raised when a feature needs it and the gates still pass, with a line here; no size pass is planned. P1 found
    the build at its smallest settings and no lever worth its cost (`lab/research/pad-size/README.md`, "P1").

## JSON floats round-trip exactly (2026-12-12)

- **Decision:** `serde_json` is built with `float_roundtrip` in the sketchbook and the engine.
- **Why:** the default parser can be one unit in the last place off. A saved book reloaded differently from the one
  in memory, so merge and replay diverged. A property test (`samples_round_trip_exactly`) fails without the feature
  and passes with it.
- **Cost:** slower float parsing (a 3 MB book of 1000 strokes loads in about 40 ms in wasm) and about 20 KB of wasm.
- **Amended 2026-12-12:** the sketchbook no longer uses `serde_json` (next entry). Its reader parses numbers with
  the standard library's correctly rounded parser, and its writer prints the shortest form that reads back to the
  same bits. `samples_round_trip_exactly` still holds, and a test checks 20 000 bit patterns both ways. The engine
  keeps `float_roundtrip`.
- **Amended 2026-12-13 (G4):** the reader parses numbers itself (`json::decimal`), saving 11.5 KB gzip of the pad's
  module (the standard parser's table of powers of ten was 10.4 KB). Up to 19 digits with a power of ten within
  ±22 it is exact (digits up to 2^53 are one rounding; more are corrected against the midpoints in 128-bit
  integers); any other number is estimated from its leading bits and corrected with exact whole numbers. Tests
  compare it bit for bit with the standard parser (20 000 floats
  in shortest and long forms, 20 000 random decimals, integers, the known hard cases) and check that a midpoint goes
  to the even neighbour. `tools/pad-check.mjs` refuses a module that links the standard parser. Cost: a common
  number takes 49 ns natively against 13 ns, and the check's 3 MB book loads in 85 ms in wasm against 56 ms.

## Ludwig Pad reads and writes its JSON itself (2026-12-12)

- **Decision:** `crates/sketchbook` drops `serde` and `serde_json` for its own module `json`: a strict reader into
  a value tree with errors that name the path (`a[1].b: expected a number, found a string`), a writer straight into
  a string, and `ToJson`/`FromJson` beside each type. Records refuse a field given twice and ignore unknown ones.
  Defaults are skipped on write and taken when absent. Unit enums get their names from one macro, which refuses a
  name given twice at compile time. Floats are written by `zmij` (MIT, no dependencies), the shortest-round-trip
  printer `serde_json` already used, so the bytes are the ones serde wrote: the golden book and chrome files did not
  change, and the golden test now runs on wasm too.
- **Why:** serde was 296 KB raw / 85 KB gzip of the 639 KB module (measured by building with JSON stubbed out:
  343 KB / 119 KB), mostly per-type generated code. With the codec the module is 446 KB raw / 158 KB gzip. The S1
  objection, a second format to keep in step, no longer applies: serde is gone, so the codec is the only
  description of `ludwig.sketch/1`, and the golden bytes pin it.
- **Also in the pass:** `f64::clamp` linked the float printer through its bounds message (17 KB), so a crate helper
  (`Within`) replaces it; maps keyed by a closed enum became positional tables; the scene and the duplicate-id
  check sort or sweep instead of hashing. Each removed tree type was 5 to 12 KB of wasm.
- **Amendment (R7.3, 2026-12-12):** the module reached 165.9 KB gzip with sheet opacity and edit paper. Six
  `sort_by` call sites each grew a copy of the standard sort; one crate sort (`sorted::sort_by`: positions merged
  through one non-generic function, then applied by swaps; sorted input is left after one pass) replaced them, with
  `{:?}` in messages and slicing that can panic. The module is 430 KB raw / 158.7 KB gzip. On 20 000 random entries
  the crate sort takes 3.8 ms against the standard's 2.6 ms, and 0.19 ms when already sorted, the usual case for a
  book read back.
- **Amendment (2026-12-16):** the sort moved to `ludwig-math` for every 2D crate. The 2D kernel's own sorts had
  cost the drafting module 4.0 KiB gzip; the root `clippy.toml` bans the standard sorts outside tests, so a new one
  fails the lint gate.
- **Rejected:** a post-link optimiser (a native tool in the build, and not needed); another derive-based JSON crate
  (still a dependency and still per-type generated code, for a format we pin byte for byte anyway).
- **Would reverse:** a second client that needs the full serde data model, or a format change that the
  hand-written readers make error-prone. Every record has a read-back test, so neither should go unnoticed.

## Strokes are shaped in time, not in samples (2026-12-12)

- **Decision:** the stroke's centreline smoothing, the simulated pressure and the brush's speed are first-order
  low-passes with time constants (ms), and a stroke without real pressure swells in over 67 ms and tapers out over
  83 ms. Each step moves `dt / (dt + τ)` of the way, the backward-Euler step: no transcendental function, and a
  steady stroke trails the pen by exactly τ at any rate.
- **Why:** each was a fixed share per sample, so its cutoff rose with the device's event rate (graphite: 29 Hz on a
  60 Hz mouse, 115 Hz on a 240 Hz pen) and the taper's length was five samples. On a swept curve the 60 and 240 Hz
  lines were 1.1 px apart (brush) and 6 px apart in width (marker); now 0.36 px and 0.44 px. The time constants are
  the former shares at 60 Hz, so a 60 Hz mouse draws the same path (within 0.19 px). The end taper is one sample
  shorter there, since the raw tip and the last node share an instant.
- **Rejected:** speed-adaptive smoothing (the 1€ filter's β) before a bench with recorded traces shows that it
  helps: slow, deliberate lines should not cut their corners; `pointerrawupdate`: moves already arrive once a frame
  just before it is drawn, with every sample coalesced, so it adds events without bringing ink into an earlier
  frame.
- **Would reverse:** recorded traces showing jitter at slow speed that the fixed time constants keep.

## Ludwig Pad paints the sheets with WebGL2 (2026-12-12)

- **Decision:** S6 moves the sheets (desk, papers, marks, tape, the live stroke) from canvas paths to one WebGL2
  canvas. A 2D canvas stacked above it in the page keeps the instruments, selection frames and the caret. The crate
  sends strokes as strips (centreline nodes with radius, pressure and speed) beside the outlines it keeps for hits
  and export. Each medium is a fragment shader. Grain comes from the paper's height field in sheet mm, so ink skips
  the same pits the paper shows and crossing hatches share them. A stroke covers a pixel once: its full-coverage
  core writes depth (later strokes nearer) and its anti-aliased rim is depth-tested without writing. Strokes
  multiply, so the picture does not depend on draw or merge order. Fills use stencil-then-cover (even-odd for
  rings); note text is drawn by the browser into a texture and laid in its sheet's order.
- **Why:** a lab probe panned 10 000 strokes on the reference laptop (120 Hz screen, under heavy unrelated load).
  With the whole book on screen, the `Path2D` painter took 25–42 ms a frame (8.6–17 ms on the main thread). The
  strip renderer with grain held 8.4 ms in every run (0.1 ms on the main thread). Paths also cannot vary grain with
  pressure along a stroke: pressure-banded patterns band, and per-pixel shading is the medium's look. The
  once-per-stroke passes removed the darkening where a translucent loop crosses itself and the seam where a strip
  folds, at no measurable cost.
- **Rejected:**
  - Grain as canvas patterns, one per pressure band: it bands and it splits strokes.
  - Flattening each stroke in its own target before multiplying: a pass per stroke.
  - Drawing GL layers into the 2D canvas: the copies cost more than they save (frame p50 up to 25 ms).
  - Raster tiles cached in canvas: they fix panning but not the look, and every zoom step re-rasters.
  - WebGPU first: this load does not need it. The shaders are kept portable.
- **Before it ships:** a compact layout (the probe used 36 B a vertex, 66 MB for the book); vertex data written by
  the wasm per item version into a per-sheet arena; rebuild from a scene reset on context loss; the 60 fps pan check
  on the S8 devices.
- **Would reverse:** WebGL2 missing or unstable on a device the pad must support, or the pan check failing there.

## Media are a table; a colour is not a medium (2026-12-12)

- **Decision:** six media (pencil, pen, technical pen, brush, colour pencil, marker), each one record in `media`:
  the width curve and smoothing, the ink when the pen has no colour, the opacity. Tracing and painting read the
  record and never branch on the medium. Blue pen, ochre and red pencil were colours of a medium, so they became the
  pen (blue by default) and the colour pencil (clay red by default; ochre is a preset with a colour).
  `ludwig.sketch/1` keeps its name: a reader takes the former names (`graphite`, `fineliner`, `blue_pen`, `ochre`,
  `red_pencil`) as the medium and colour they drew, and a book is written back under the current names.
- **Why:** a medium is how a line answers the hand; a colour is a choice on any medium. Two media that differ only
  in ink double every table the renderer will need per medium (shader, grain depth). The outline bits are unchanged
  for every former medium, and a book from before reads as the same book (pinned in
  `tests/golden/book-before-media.json`).
- **Rejected:** a format version bump: the change is a rename that a reader absorbs, and an old reader fails loudly
  on a new name rather than drawing the wrong line.
- **Would reverse:** a medium whose look depends on its colour (a reason to key a record by both).

## Paper grain is one lattice texture; zooming out widens the threshold (2026-12-12)

- **Decision:** the paper's height is three octaves of eased value noise (scales 1, 2.3, 5.1; weights .5, .3, .2;
  the finer two turned by the 3-4-5 and 5-12-13 triangles and shifted) over one 1024² lattice of hashed bytes, a
  cell of 0.6 paper mm, so the field repeats after 614 mm. `grain` makes the bytes, averages its own mip levels and
  gives the variance of the eased field at each level, all pinned on native and wasm. A renderer samples each octave
  with one explicit-level fetch: the coordinate is moved by the smoothstep of its fraction so bilinear filtering
  gives the eased weights, and the level comes from the unmoved footprint. A mark covers where the height is above
  its pressure threshold; when zoomed out, the threshold's soft edge widens by the variance the levels removed
  (`grain::removed`), so a light line keeps its tone. Each sheet has its own place on the lattice, from its id.
- **Why:** in the lab probe (`lab/research/sketch-media`, findings §6) the covered fraction held within 0.072–0.083
  at a light pressure (0.402–0.413 at half, 0.837–0.847 hard) from 1/8× to 16×, with no repeat above 0.013 out to
  320 mm. A full band at 8× drew in 0.56 ms against 0.73–0.82 ms for noise hashed in the shader (0.19 ms with no
  grain).
- **Rejected:** hashing in the shader (slower, a second copy of the hash to keep equal, and no known variance per
  level, so no tone rule); an eased 512² tile (repeats at 38.4 mm, visible at 2×); fading to the expected coverage
  when cells go under a pixel (erases the grain from 3× out); mip levels made by the graphics API (it leaves the
  filter to the implementation, so the variance table would not hold).
- **Open:** a sheet over a model view or a table has no paper mm, so it has no grain until the owner decides what
  its paper size is (`grain::of` returns `None`). Relief per stock is tuned on the S6.5 bench, not guessed.
- **Would reverse:** a target GPU slow with explicit-level fetches, or the base octave's 614 mm period seen on a
  sheet from A1 up.
- **Until the WebGL2 sheets (S6.4), F10:** the Canvas 2D tooth (fibre and formation tiles in `apps/pad/ground.js`)
  lies on the paper: it moves, turns and scales with it, a cell 0.13 paper mm. It is drawn in two octaves, each
  growing to twice its size while the next finer one fades in, so the tiles are never magnified past 2× or shrunk
  below ½. The fibre is light and dark specks over a plain tone, so the cross-fade never changes how opaque a trace
  sheet lies. Measured on this Mac: 8.3 ms median frame while zooming.

## Pad layers are sheets of paper; the ground is derived (2026-12-12)

- **Decision:** every layer of a sketch is a sheet with a paper stock: matte, satin, gloss, blueprint, blackboard,
  tracing or yellow detail tracing. A stock is data (`paper.rs`): tone, tooth, sheen and dark. It is the only thing
  stored, beside a format (ISO A4–A0 or a roll width, upright or across, or endless), an edge (cut, torn, taped)
  and, on trace, a veil. The ground a painter fills (tone, tooth, sheen, shadow, outline, tape strips) is derived in
  `ground.rs` and sent in the scene's layers record; the client only rasterises it. Torn ends are seeded by the
  sheet id, so they do not change between visits. Tones come from screen tone set A (neutral-cool), with no brand
  colour on any surface.
- **Why:** the owner's direction that the tracing papers are the layers, with texture, colour and transparency as
  their attributes. A stored ground would be a second source of truth and would be wrong on another screen.
- **Rejected:** separate layer and paper concepts; paper bitmaps (size, and tooth that scales with zoom).
- **Would reverse:** a printed or exported sheet that must match the screen ground; then the ground moves to a
  shared renderer.

## Scale is a page property; the screen is calibrated, not guessed (2026-12-12)

- **Decision:** a page carries 1:N or "not to scale". Scale steps walk the standard stops (1:1 to 1:5000); zoom on
  a page that is not to scale walks fixed fractions of paper size. The shown scale is sheet mm per real screen mm,
  rounded to seven significant digits by `scale::tidy` (multiplication, no logarithm). The scale bar picks the
  longest 1, 2 or 5 × 10ⁿ length that fits. Screen px per mm defaults to 96 per inch and is calibrated against an
  ID-1 card (85.60 × 53.98 mm). Measure reads in real mm and is refused where nothing is to scale.
- **Why:** browsers report a nominal CSS mm, not the physical one, so the only honest scale on screen is one the
  user has measured.
- **Would reverse:** a platform API that reports the physical pixel pitch.
