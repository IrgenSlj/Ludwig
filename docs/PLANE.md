# Plane: the 2D kernel and Ludwig's 2D commands

The build plan for R7.8 with R7.6 (BACKLOG Q4, Q5, Q6). The research behind it is in
`lab/research/kernel-2d/`. This file records the next step and which acceptance checks passed locally.

**Now:** [N3 in PLAN](../PLAN.md#now-and-next). M9 is the next 2D kernel step.
See [PLAN, Now and next](../PLAN.md#now-and-next). Line through Chamfer work by pointer and typed
proposal; `ludwig draft` reads saved books ([CLI and I/O](AGENT-MODEL.md#saved-2d-books-through-the-cli)). N11 has
one MCP run in `crates/cli/tests/draft_mcp.rs` (snapped refs, a boundary with a hole, a dimension, commit, reopen,
`ludwig draft pdf` at 1:50) and one hand run in `tools/pad-check/drafting.mjs`. Use `edit_paper` to set the
format and scale in a single typed proposal, or the sheet panel to set them by hand.

## What we build

`crates/plane` (`ludwig-plane`) is the 2D kernel, built on `ludwig-math` alone. It holds exact lines and circular arcs
in model millimetres, their intersections and nearest points, and snaps. It also holds the arrangement of
overlapping curves into regions and constructions including fillet, chamfer and tangents. Offset follows at M9. Each 2D command is a pure
function there, tested against closed forms and the oracle. A host (Ludwig 2D, then the pad) only collects picks and
calls it.

It is not a second numeric model: points are K0's `Point2`, decisions go through K0's predicates and `Tol`, and the
transcendentals come from `ludwig_math::num`, so the bits are the same on wasm. It holds no ellipses or splines (they
come at K6) and stores no curve approximated by segments.

It is built for programs, not for one kind of user: typed, pure and deterministic functions with exact answers. Two
equal surfaces sit over it. The architect's hand works through tools, snaps and the pen; the agent works through
batches whose inputs are references and values, never screen points, and reads exact queries and checks back (D5).
A snap's construction is the reference both use.

## Guard rails: how we don't get lost

1. **One step at a time.** Keep each implementation slice reviewable, aiming for about 400 changed lines per
   commit, tests and fixtures aside. Verify the gates for each slice before ticking it here.
2. **Only what the next command uses.** A compartment grows when a command needs it, never ahead. The spatial index
   waits until snapping over the 10,000-curve fixture takes more than 1 ms. Until then a linear scan does it.
3. **One working slice early.** The first command runs end to end in a browser (M2) before the hard compartment (the
   arrangement, M8) starts.
4. **The hard part is boxed.** The arrangement starts as an experiment on four fixed cases with a stop rule (M8).
5. **Decisions at fixed points.** Each open decision has a step where it is made, a default, and a record in
   `docs/decisions/` (see "Decisions" below). Nothing else waits on it.
6. **Plan two milestones ahead only.** The next two milestones are planned to the step; later ones are a line each and
   get their steps when they come up.
7. **A review after each milestone.** Five lines under "Reviews": what was built, what grew, what was cut, the wasm
   cost, and the next milestone's steps. If a step ran more than twice its size, the plan changes before the next
   step.
8. **No new dependency.** Drawing text is our own stroke lettering (D4), so none is expected.
9. **Tests carry the behaviour.** A closed form is checked exactly. The oracle is checked within tolerance, through
   areas, points, tangent points and membership, never topology counts. Properties are checked on random input. Every
   decided edge case has its own test.
10. **A call is an agent's tool.** A step that adds a row's call adds its example, and a scripted task once
    `fixtures/agent/` exists; a refusal it adds has a code ([AGENT-MODEL wiring](AGENT-MODEL.md#hosts)).

## The crate

| Module | Holds | Milestone |
|---|---|---|
| `curve` | `Seg`, `Arc`, `Circle`, `Curve`: validated construction, point and tangent at `t`, length, exact bounding box, reverse, nearest point, split | M1 |
| `hit` | curve against curve: crossings, tangent touches, overlaps as intervals; on K0's closed forms, filtered by the sweep | M1 |
| `snap` | snap targets near a cursor in priority then distance; tracking lines; each result keeps its construction | M2 |
| `place` | rigid motions with mirror and uniform scale of curves; arcs keep their sense under a mirror | M3 |
| `build` | constructions from points, including circles, arcs, rectangles and regular polygons | M4, M5 |
| `corner` | tangent fillets and linear chamfers between picked finite spans | M7 |
| `cut` | trim and extend against boundaries | M6 |
| `graph` | the arrangement: curves split at their hits, vertices merged, edges sorted around vertices, faces with holes | M8 |
| `region` | faces as regions: area, perimeter, centroid, booleans by overlay, offset of loops | M9, M11 |
| `letter` | single-stroke glyphs after ISO 3098 type B, each exact segments and arcs with its width | M13 |
| `index` | a static bounding-box tree, when the linear scan is measured too slow | when needed |

Representation (decided at 1.1):

- `Seg { a, b }`, refused when shorter than the tolerance.
- `Arc { center, start, end, ccw }` keeps both ends exactly, as K0's `area::Span::Arc` does: a neighbour shares the very
  same point. The radius is `|start − center|`, and `end` must lie on it within the tolerance. Equal ends are refused,
  because that shape is a `Circle { center, radius }`.
- Every bounded curve takes a parameter `t` in [0, 1], the fraction of its length. At `t = 0` and `t = 1` it returns its
  stored ends exactly. A circle's `t` is its angle from +x, counter-clockwise, in turns.
- Functions take a `Tol` as K0's do; curves store none until the arrangement needs per-entity tolerances (M8).

## Steps

### M0: hygiene before the kernel

- [x] **0.1 T4: the checks in CI.** `site.yml` runs `node tools/pad-check.mjs` and `node tools/web-check.mjs`
  after the builds, so a broken behaviour, a slow input or a module past its guard stops the publish.
- [x] **0.2 T11: the web client's matrices in f64.** The page's view maths (`apps/web/index.html`, between its "view
  maths" markers) composes in JavaScript numbers; the view keeps the eye at the origin, each model matrix holds its
  origin minus the eye, the clip plane and the section's points are moved the same way, and only then are f32 copies
  uploaded. `tools/web-check.mjs` runs that block with the GPU's f32 sums: a vertex of a part at 9 km lands within
  2.5e-5 mm of its f64 place, where f32 world coordinates miss by 0.6 mm.

### M1: curves and their hits (library only)

- [x] **1.1 The crate and `curve`, part one.** `crates/plane` on `ludwig-math`, the layering table and
  `docs/WORKSPACE.md`, the decision "The 2D kernel is a crate on K0". `Seg`, `Arc`, `Circle`, `Curve`: construction
  with its refusals, `at`, `tangent`, `length`, `bbox` (ends plus the quadrant points inside the sweep), `reversed`.
  Tests: closed-form values, ends returned exactly, bbox on all four quadrant crossings, wasm bits. Settled: `t`
  outside `[0, 1]` is clamped; an arc's inner points turn the start's radius (on its circle exactly to rounding); a
  circle reverses to itself (it has no ends).
- [x] **1.2 `curve`, part two.** `nearest(p) → (t, point)` (a segment's foot clamped to its ends; an arc's radial
  projection if inside the sweep, else the nearer end; the centre of a circle has no nearest point and says so, unlike
  the oracle's empty answer, O12), `split(t)` with the split point shared exactly by both pieces, `point_on(p, tol)`.
  Property tests: `at(nearest(p).t)` is the nearest point, and split pieces join and keep their length. Settled:
  `nearest` answers `None` from an arc's centre too; in an arc's gap a tie goes to the start; `split` refuses a piece
  no longer than the tolerance; a circle opens with `Circle::arc(from, to)` at two places, not `split(t)`; `t` is
  never −0.
- [x] **1.3 `hit`.** Segment–segment, segment–arc and arc–arc, with circles. The result is a list of `Cross { at, t1,
  t2 }`, `Touch { at, t1, t2 }` and `Overlap { at, t1: [a, b], t2: [c, d] }`. Lines and circles are decided by K0, and
  the hits are kept by their parameters inside each sweep (inside within the tolerance, so an end that lands on the
  other curve counts). `fixtures/plane/hit.json` holds the closed form and the oracle's values (33 cases); the
  oracle's tolerance zones (O10) become points. Settled: an overlap carries its two points too; two segments are on
  one line when either one's ends lie within the tolerance of the other's line (decided along the segments); a hit
  within the tolerance of an end that lies on both curves is that end, bit for bit; isolated shared ends of curves on
  one carrier are touches; a circle's overlap may pass `t` = 1 and keeps the other curve's `t2` continuous. The
  oracle throws on arcs of one circle that meet end to end (O13), splits overlaps at its seam (O14), and returns a
  touch as two zones that meet at it (O10, corrected), so the test reads a zone as one that holds our point.

### M2: snaps, and the first command end to end

- [x] **2.1 `snap`, the targets.** Given the cursor, an aperture in mm (the host converts pixels), the curves with
  their keys and the kinds turned on, it returns the best target. Kinds in priority order: end, intersection, middle,
  centre, quadrant, perpendicular, tangent (from the last point), nearest; grid last. The highest kind with a target
  inside the aperture wins, then the nearest. The result is `Snap { at, kind, on: keys and parameters }`, enough to
  rebuild the point later (dimensions follow it). That construction is also how an agent names a point: a click on an
  intersection and an agent's "where A meets B" store the same thing. Settled: the kind is read from `on`
  (`Snap::kind`); `On::locate` rebuilds the point from the curves, bit for bit while they are unchanged, following
  them when they move, `None` once they no longer make it; where a construction has several points (two crossings,
  two feet on a circle, two tangents) its parameter picks the one meant; a tie within a kind goes to the curve given
  first; a foot on a segment lies inside it (extensions: see 2.2); no tangent from a point on or inside the circle;
  the grid is square, an origin and a step. Speed: the centre kind asks every curve, the others only curves within
  the aperture, and the distance to an arc's circle rules most out before the exact test. Over 10,000 curves a snap
  takes 0.18 ms (p99 0.55 ms) natively and 0.21 ms (p99 0.25 ms) on wasm (`tests/snap_time.rs`, run by hand), so the
  spatial index waits.
- [x] **2.2 `snap`, tracking.** Ortho and polar rays from the last point (angle steps from `ludwig_math::angle`, exact
  at the 15° directions), horizontal and vertical lines through points the cursor rested on, and the crossings of those
  lines with each other and with curves. A one-shot kind (`Kinds::only`) overrides the set for one pick; with no target
  the host refuses the pick. Module `guide`: a guide is an unbounded line through a point at whole degrees
  (`Guide::polar` from the last point, a step that divides 180; `Guide::ortho` through a rested point); the host
  passes the guides in `Ask`, so an agent can name any guide too. Two kinds join the order: `Track` (guides crossing
  each other or a curve) after tangent, `Along` (the foot on a guide) after nearest, so targets on curves come first.
  A point on a horizontal guide keeps the guide's y exactly, on a vertical one its x: the crossing of the last
  point's horizontal with a rested point's vertical is the pair of coordinates, to the bit. Guides through one point
  do not snap to it. Ortho as a mode is the host asking `Along` alone over the 90° set. The extension of a segment
  beyond a rested end waits for trim and extend (M6): its angle is not a whole degree. `hit::line_hits` gives an
  unbounded line's hits with a curve. Speed with 18 guides is unchanged (0.18 ms natively, 0.22 ms on wasm).
- [x] **2.3 Decision D2 and the host.** The book holds Ludwig's 2D as `Body::Path`, segments and arcs end to end
  (`plane::path`: `Span`, `Path::new` naming a refused span, `spans` giving the data back unchanged), with an exact
  codec: its record keeps every bit, and a refused span is named when read. The pad paints a path in steps of at most
  3° without sine, hits it, and never cuts it. The snaps and Ludwig's tools go into a second module (DECISIONS "Ludwig draws its 2D in the
  book, as exact paths; its tools are a second module").
- [x] **2.4 Line and polyline in the host, with snaps:**
  - [x] **2.4a The session takes plugged tools.** The catalogue is a value the pad's session is made with: the pad's
    entries, and a host's entries, each replacing the pad's of its id or joining its group. A plugged kind is an id,
    a factory and the controls it reads. The pad behaves as before; a test plugs a tool and picks it. `Catalogue`
    (resolved once; `faults` for a host's tests), `Kind::Plug`, `Config.catalogue`.
  - [x] **2.4b References and the batch** (`crates/drafting`, over `sketchbook` and `plane`). A point is a value or
    a snap's construction naming the sheet's curves by item and span (`On::map` carries a construction to those
    names). The sheet's paths are read where their places put them and resolve a reference bit for bit. A list of
    references builds lines (a path per segment; a later reference may name a segment made before it) or a
    polyline (one path, closed on request); a zero-length segment and a reference to a curve gone are refused.
  - [x] **2.4c Line and polyline tools.** Picks come from `snap` over the sheet's paths and the tool's own segments,
    with polar guides every 15° from the last point, and mark the target's kind (a shape per kind, 5 px, with its
    guides). A pick keeps its construction when it names only the sheet's curves, its point when it names the line's
    own. Line keeps a path per segment as it goes; polyline one path at a double tap, closed by a pick on the start
    or a triple tap. A zero-length pick is not taken. The D5 experiment holds: four picks by hand and the typed batch
    of the same references build the same items, bit for bit, for line and closed polyline.
  - [x] **2.4d The second module on the test site.** The web crate's feature `drafting` builds `drafting.wasm`, which
    the pad's client loads on the page `?tools=drafting` with a book and settings of its own; the landing page links
    it. `pad-check` drives it: a line end to end, a polyline whose first pick snaps to the line's end to the bit and
    closes on its start, the target's mark, and hover over 1003 paths at a p99 of 0.15 ms.
- [x] **2.5 The pad's own tools on drafted paths.** A path is hit along the centreline the pad paints (exact on segments, 3° chords on arcs); the eraser takes
  a path whole. Ludwig's tools draw only segments so far, so an exact pick would change nothing yet; it moves to M6,
  where trim first needs a span and a side, and exact hits with arcs drawn to match move to M4. Built instead: tests
  that a drafted path is selected by a window, moved in one step, erased whole and brought back by one undo, and that
  a snap and a reference find it where it was moved.

### M3: transforms

Each command has both surfaces from its first commit (D5): a pure function in `plane`, a batch and a tool.

- [x] **3.1 `place`.** A `Motion` keeps one point fixed and works about it, `p ↦ about + L·(p − about) + by`, with
  `L` stored as numbers, never as an angle. It is made by a move, by a turn about a point (a `Dir2` from
  `ludwig_math::angle`, so quarter turns are exact), by a uniform scale above zero, or by a mirror across the line
  through two points, whose entries come as ratios (exact on the axes and at 45°). It applies to points, curves and
  paths, and a mirror turns arcs round. Settled:
  - a row that keeps its own coordinate keeps it to the bit, so the fixed point, every point on an axis mirror's
    line, and each coordinate a quarter turn or an axis mirror leaves alone stay exact;
  - about the origin, a quarter turn only swaps and negates;
  - a mapped curve is checked again, so a scale that shrinks a span below the tolerance, or a move out of model
    space, is refused and the span named;
  - a turn keeps distances, and a mirror applied twice comes back, within 1e-8 mm over 2·10⁶ mm (20,000 cases).

  No composition and no inverse: D6 (3.3) folds an item's place in as a motion of its own, then the command's.
- [x] **3.2 The batch as a call (D5).** The session takes a host's batch as one call. The call is dry by default and
  answers with a proposal: the new or changed items' names, their paths, exact lengths, and a verdict on each check
  sent with it. The commit is a second call on the proposal's base version. Line and polyline go through it first.
  - [x] 3.2a The plug. A plug's row takes a `Call`, its edits from JSON arguments. The session runs it dry: the edits
    are committed to a copy of the book, so a locked sheet or a refused edit shows in the proposal and not at the
    commit. The proposal names its base, the book's revision; any change to the book makes it stale. A check is an
    item's exact length, judged within the resolution. Only the drafting module exports the call and its commit, so
    the pad's module is unchanged. pad-check keeps the best of three rounds for the drafting hover's
    p99: on a loaded machine one round can stall, while a slow hover is slow in all three.
  - [x] 3.2b Line and polyline answer the call: their references as JSON, the proposal and commit equal to the
    hand's picks to the bit, ids, pens and scale included. A reference is `[x, y]` or `{"on": kind, ...}` with the
    snap's kinds and fields; a span left out is 0; no grid, as references resolve without one. A closed polyline
    takes three points in the batch too, as by hand. The revision moves only where the book changed, so an undo
    with nothing to undo leaves a proposal live. The client's `wasm.js` gains `call` and `commit`, and pad-check
    calls a line on the drafting module, commits it, and has a stale commit refused.
- [x] **3.3 Move and copy, and decision D6.** Each takes a base point and a target, both references or values. Copy
  keeps the originals and gives the copies new names. The tool works on the selection: two picks with snaps, with
  the items shown moved under the pointer.
  - [x] 3.3a D6, decided as proposed, and the batch. `transform::carry` takes items, a `Motion` and whether to
    copy. A drafted path is rewritten with its place folded in (`Motion::similar`), and `Edit::Reshape` stores it
    with the place back to identity; a move is exact, every point plus the vector. Any other item moves by its
    place (`Motion::as_similar`), and a mirror carries drafted paths only. A batch that would miss or break an
    item carries nothing, and the item is named.
  - [x] 3.3b The session hosts operators, which the pad did not: a host's plug may bind one, and it runs over the
    tool in hand with that tool's selection (`Tool::selection`, `Tool::hand`), taken before the tool is put down.
    It is refused while nothing is selected. Done by itself (`Outcome::done`), kept by Enter or dropped by Escape,
    it hands the selection back to the tool beneath; another operator takes its place, a tool ends it.
  - [x] 3.3c Move and copy on both surfaces: their rows as plugs with the operator (two picks with snaps, the
    selection shown moved under the pointer, `carry` with `Motion::moved`, then done) and the call
    (`{"items", "base", "target"}`). The proposal reports added items and any changed item records. Approval
    carries `{"base", "proposal"}`. Length checks index created paths in `made`. Failed checks block commit.
- [x] **3.4 Rotate.** Pick the pivot, then a counter-clockwise bearing from the sheet's positive x-axis with snaps
  and polar guides. The typed call takes `{"items", "base", "degrees"}`. Both use the same motion and path
  validation. A snapped quarter turn matches the typed quarter turn to the bit. Escape cancels the draft.
  Numeric UI entry is a separate step.
- [x] **3.5 Mirror and scale.**
  - Mirror takes `{"items", "base", "target", "copy": false}`. The two references define its axis. It replaces the
    selected paths in place by default. Keep originals (or Tab) switches the pointer tool to making copies. Each
    copy has a new item ID. The stored placement represents orientation-preserving similarities, so a selection
    containing sketch marks, notes, hatches or dimensions is refused as a batch. A reflected arc reverses direction.
  - Scale takes `{"items", "base", "factor"}`, or three picks for a pivot and the ends of the original and desired
    distances from that pivot. The factor must be finite and positive. One leaves the geometry as it was and is
    refused as a no-op. Drafted paths keep their drawing pen and item ID. Other marks scale through their placement.
    Axis-specific factors are refused until K6. Preview geometry uses the same item transform as the edit.
- [x] **3.6 Test-site build.** `pad-check` drives all five transforms in the drafting Wasm module and checks commit
  and undo. CLI and loopback capability tests cover the same catalogue.

### M4: circle and arc

- [x] **4.1a Circle constructors and D7.** `Circle::new` takes centre and radius. `build::circle_diameter` and
  `build::circle_through` take diameter endpoints or three points. The circumcentre is solved in local coordinates
  with the exact orientation sign, then checked against the three witnesses. The constructors refuse unresolved
  geometry and model-space overflow. Closed-form cases cover far origins, shallow arcs and collinearity; an OCCT
  7.9.3 probe agrees to the modelling tolerance. `build::circle_path` writes two counter-clockwise
  semicircles with shared endpoints through the existing path and file representation.
- [x] **4.1b Circle calls and pointer tool.** The pointer takes centre and point on the circumference, diameter
  endpoints, or three points; Tab or the mode button cycles them. Typed proposals take
  `{"center": ref, "radius": number}`, `{"diameter": [ref, ref]}`, or `{"through": [ref, ref, ref]}`. The hand and
  call share the constructors and agree bit for bit in the snapped fixtures. One edit adds the circle. Reopen, undo
  and transforms retain the exact carrier. A snap names it by item and span 0, with no endpoints. Existing two-arc
  paths keep their individual spans.
- [x] **4.2a Arc constructors.** `Arc::new` takes centre, start, end and sense. `build::arc_through` uses the robust
  orientation of the three witnesses to choose the sweep. `build::arc_radius` takes a start, an end, a radius and a
  side of the directed chord for a minor arc or semicircle. The kernel checks the witness and arc extent. The OCCT
  7.9.3 probe agrees on ordinary, major, shallow and translated three-point arcs.
- [x] **4.2b Arc calls and pointer tool.** Typed arguments are `{"through": [start, witness, end]}`,
  `{"start": ref, "center": ref, "end": ref, "ccw": bool}`, or
  `{"start": ref, "end": ref, "radius": number, "side": "left" | "right"}`. Side is the direction of the bow
  relative to the directed chord. The pointer cycles three points, centre CCW, centre CW, and chord and bow. In
  centre modes the last pick sets the ray and keeps an on-circle snap exactly. Chord mode uses signed bow height from
  the chord, up to a semicircle; its radius can also be typed. Both paths save one analytic span with end
  references.
- [x] **4.2c Tangent continuation.** Once the first polyline segment is placed, Tab or the **Tangent arc** button
  changes the next segment from a line to an arc. The outgoing direction of the previous segment, including an arc,
  is the new arc's start tangent. Collinear or unresolved endpoints leave the tool waiting for a valid pick. The
  typed call adds optional `tangent_ends`, strictly increasing zero-based end-vertex indices starting at 2 or later;
  a closed polyline's implicit closing vertex is at `refs.length`. Straight polylines keep the default. Open and
  closed analytic chains use one edit, with snapped preview, named spans, and exact endpoints after reopen. OCCT
  7.9.3 agreed on left turns and collinearity; its tangent overload returned a different sweep and swapped endpoint
  order on right turns. Ludwig pins endpoint order, initial direction and signed sweep to the analytic fixture for
  both senses.
- [x] **4.3a Tangent–tangent–radius kernel.** `tangent::tangent_radius` intersects the left and right offsets of a
  line or the internal and external offsets of a circle. It returns isolated circles and their two contacts in input
  order. It drops a concentric equal-radius branch with no unique contact and reports a family when two offset
  carriers coincide (OCCT reported zero isolated answers for the parallel family; Ludwig refuses it explicitly). The
  fixed-radius tests cover all eight solutions, enclosing circles, exact tangencies, no solution, and a model
  boundary; OCCT matched all isolated centres and contacts within 1e-6 mm, including a large translation. The solver
  accepts a bounded arc whose circular carrier extends outside model space; the caller still checks each contact
  against the arc's sweep.
- [x] **4.3b Tangent–tangent–radius in the drafting host.** Cycle Circle to **Two tangents and radius**. Pick two
  finite edges on the desired sides near the contacts. The cursor's distance to the first carrier sets the radius,
  or enter a radius in sheet units. Tap to place. The call accepts
  `{"tangent":[{"curve":{"item":"a","span":0},"near":[x,y]},{"curve":{"item":"b"},"near":[x,y]}],"radius":r}`.
  The construction rejects contacts beyond picked spans, checks orientation at each contact and refuses a tie within
  tolerance. The result is one analytic circle. Tests cover four side pairs, arc-endpoint contact, rejected
  extensions, and equality of the pointer and typed paths through undo and reopen.
- [x] **4.4a Three-tangent fixture.** [The case table](../fixtures/plane/tangent_three.json) covers all four
  line/circle combinations, a narrow strip, no solution, a family and a large translation. Native and WASI verify
  centre, radius, contact and perpendicularity residuals. OCCT 7.9.3 matched 22 candidates across the eight cases,
  but returned only two of the eight branches for three equal circles translated to `(8,500,000, −7,000,000)` mm; the
  six others satisfy the independent equations and translate from the local case. The repeated-line strip has a
  continuous family and no isolated solution. Derivations are in `lab/research/kernel-2d/tangent-three/`.
- [x] **4.4b Headless three-tangent solver.** Translate to a local origin. For each branch use signed line distance
  equations and subtract squared circle distance equations to get linear constraints on centre and radius. Solve the
  remaining quadratic on one-dimensional branches. Classify rank-deficient cases and check the original unsquared
  distances and contacts on all supports. The case table verifies isolated solutions, families, permutations and
  translation before the host is qualified.
- [x] **4.4c Drafting picks.** Circle's **Three tangents** mode previews the circle and its three contacts before
  the last pick commits. A typed `{"tangent": [pick, pick, pick]}` uses the same finite spans, picked sides, contact
  ranking and ambiguity refusal as the pointer. The radius form still takes two picks.
- [x] **4.5 Analytic drawing and picking.** The scene carries line and arc spans as f64 local offsets for both
  preview and committed items. Point selection and eraser sweeps use analytic spans. Exact centre, quadrant, tangent
  and perpendicular snaps remain enabled. The 25 m radius Chrome replay snaps where it paints the arc. The exact hit fixture exercises a rotated and scaled copy translated by millions
  of millimetres. Sketch hatch regions still use polygon rings until the arrangement and analytic hatch work in M8
  and M11.
- [x] **4.6 Test-site gate.** The Wasm replay checks three-tangent preview, commit and undo. The dense input
  fixture keeps all 1,000 candidate lines in one aperture, with the original snap tie order.

### M5 Rectangle and polygon

- [x] **5.1 Kernel.** Build rectangles from opposite corners or a side and a height witness. Build regular
  polygons from a centre and either a vertex or a side midpoint. Check closure, translation, model bounds and
  tolerances on native and WASI.
- [x] **5.2 Drafting.** Pointer picks and typed references use the same constructors and leave one exact path.
  Tab switches construction mode and Polygon accepts a side count. Verify preview, typed commit, undo, redo
  and reopen. The Pad retains its template for hand sketching.

| Typed command | Arguments |
|---|---|
| `rectangle` | `{"corners":[a,b]}` or `{"side_height":[a,b,witness]}` |
| `polygon` | `{"sides":6,"vertex":[centre,vertex]}` or `{"sides":6,"side_midpoint":[centre,midpoint]}` |

Each point is a reference or a model-space coordinate pair. The height witness sets the signed perpendicular
distance from the first side.

### M6 Trim and extend

- [x] **6.1 Kernel.** Trim removes the interval under the pick between the nearest interior hits or the span's
  ends. A circle needs two distinct cuts and becomes one arc. Extend takes a free end to the first forward hit
  on a finite boundary. It follows the original line or circle. A miss, overlap or ambiguous pick refuses the edit.
- [x] **6.2 Drafting.** Quick mode uses live exact spans on the active visible sheet. A typed call takes
  `{"pick":{"curve":{"item":"wall","span":0},"near":[250,0]}}` with optional `boundaries` (named item/span
  references). The witness is on the portion to remove for Trim, near the open end for Extend. Hover draws the
  retained or extended geometry. A split keeps the original item ID on the first surviving path and allocates an ID
  for the second; both keep the pen and commit in one undo step. Trimming a closed polyline joins the surviving
  spans into one open path. Scope follows the active sheet's coordinate frame. A typed proposal lists the preserved
  item in `changed` and any new fragment in `made`.
- [x] **6.3 Wasm gate.** The four commands run after transfer, including a split and an extension after reopen.

### M7 Fillet and chamfer

- [x] **7.1 Headless corner solver.** Pick the sides to retain on two intersecting finite segments or circular arc
  spans; pick order gives the same geometry. The fillet follows the local analytic offset branch through the sharp
  corner, and endpoint and offset tangency events bound the radius. A zero radius keeps a sharp intersection. An
  oversized radius returns the largest resolved radius on the picked branch. Chamfer setbacks run along the spans
  (arc length for arcs) and refuse lengths beyond either kept side. Tangent carriers refuse a positive-radius
  fillet. Use Extend first when the spans have a gap.
- [x] **7.2 Pointer and typed input.** Pick two adjacent spans of one path, including its closing seam, or the free
  corner ends of two paths. Preview and commit share the solver. The pointer tool takes a radius or a common setback
  in sheet units; the fillet preview shows the applied radius when it is reduced. Typed calls take `picks` (two
  `{curve:{item,span},near:[x,y]}` records) plus `radius` or `setbacks:[a,b]` in pick order. Units are millimetres
  on model sheets and paper millimetres on paper sheets. Untouched spans and pens are kept. Separate items get a new
  connector in the current pen. Proposals report reshaped items in `changed`, new connectors in `made`, and fully
  consumed items in `removed`. One undo restores the whole corner edit.
- [x] **7.3 Qualification.** Native and WASI test line–line, line–arc and arc–arc contacts, pick-order
  independence, finite end and offset limits, the sharp case, refusal, and a translated input at 8.5 km. Drafting
  tests cover preview equality, exact closure, preserved spans and reopen; the browser Wasm gate covers the typed
  radius limit, chamfer refusal, exact setbacks and undo/reopen.

### M8 The arrangement experiment

- [x] **8.1 Fix the acceptance cases.** [The arrangement fixture](../fixtures/plane/arrangement.json) records input
  spans, split topology, bounded face areas and holes. A tangent line splits at the contact and leaves a single disk
  face. Overlapping circular arcs contribute one shared edge. The medians of a triangle meet at one vertex and make
  six equal faces. The arched frame makes a face with one hole and a separate bounded face for the opening.
- [x] **8.2 Build the headless graph** in `plane::graph`, exact arc edges throughout.
  - [x] 8.2a Canonical input and splits. Order the curves by kind, then by their coordinates' bits (−0.0 folded
    to 0.0), and each curve's direction (a segment from its smaller end, an arc counter-clockwise), so nothing
    after depends on the input's order. Split every curve at its `hit` crossings, touches and overlap ends; an
    overlap becomes one edge that names all its sources. An edge whose two ends merge is dropped; a curve whose
    cuts all merge into one vertex (a whole circle, or a circle touched once) is cut at its middle as well. Built
    with the clustering of 8.2b: `arrange`, `Graph` (vertices, edges), `Edge` (exact piece, ends, sources), a
    cell grid one tolerance wide for the points.
  - [x] 8.2b Vertices and their order. A point joins the first cluster whose representative lies within `tol`,
    never by chaining; a point within `tol` of two representatives is a refusal naming both. A stored end wins
    over a computed hit as representative. Around a vertex, outgoing half-edges sort by tangent, then by signed
    curvature (left positive, a line 0). Two curves met by a `touch` are tangent by construction and compare by
    curvature; any other pair compares by the sign of the tangents' cross product, and a near-zero cross with no
    recorded touch is a refusal. Equal tangent and curvature is the same carrier, so an error. "Near zero" is
    measured where it matters: the cross times the shorter edge's length, and the curvature gap times half its
    square, each against `tol`.
  - [x] 8.2c Faces and holes. `next(e)` is the half-edge just clockwise of `twin(e)` at `e`'s head. A cycle of
    positive area is a bounded face. The least-area walk of each component belongs to the smallest face of
    another component that winds around any of its vertices (`math::area::loop_winding`). A walk with no enclosing
    face lies outside. Check `V − E + F = 2` per component, counting its outer walk. A bounded face's final rims keep
    edges whose two sides belong to different face walks. The graph retains every edge for picks and open ends.
  - Tests: the four fixture cases; every permutation and reversal of each case's inputs gives the same graph to
    the bit; the same bits on WASI.
- [x] **8.3 Compare the faces.** The closed forms and the Open CASCADE 7.9.3 planar face area capture agree to
  within `1e-6 mm²` on all four cases. The capture measures preassembled expected wires separately from Ludwig's
  graph; the fixture checks Ludwig's topology directly. Stop rule: if the face results still disagreed after three
  commits to the experiment, stop and re-plan with the cases that fail.

### M11 Boundary, area, measure, hatch

The face under a pick with its islands, from the arrangement; exact area, perimeter and centroid; gaps reported by
their ends; the hatch clip in `ludwig-material` takes arc edges. Steps set at the M8 review:

- [x] **11.1 The face under a pick.** `Graph::face_at(p)`: the face whose boundary winds round `p` and none of whose
  holes does; `Graph::outline` gives a cycle as K0's loop (vertices and spans). A pick in no face gets the gaps:
  `Graph::open_ends`, the free ends (vertices of one edge), nearest the pick first. Tests: the arched frame's
  face and its opening by pick; a ring's hole; a C's two ends.
- [x] **11.2 Area, perimeter and centroid.** `math::area::loop_moments`, the area and first moments of a loop of
  lines and arcs in closed form (a segment's triangle from a local origin, an arc's segment about its centre,
  `|w|² (w.y, −w.x) / 12` for the chord `w`); `Graph::measure`, a face's measures net of its holes. Tests: the
  fixture's faces, a half disc's centroid at `4r/3π`, the same 8.5 km away.
- [x] **11.3 The hatch clip on arcs.** `math::area::loop_crossings`, where a loop of lines and arcs crosses a line,
  half-open, with `loop_winding` on it, and `loop_extent` across it; `material::hatch_rings` takes rings (`Ring`)
  whose edges may be arcs (D8), plain rings giving the same bits as before. Tests: the hatch tests unchanged; a
  disc's dashes end on its circle; a ring's dashes skip its hole.
- [x] **11.4 The commands.** Boundary (a closed path per loop of the face), area and measure (a reading that keeps
  nothing) and Ludwig's section hatch, by pick and as calls, the hatch keeping its arcs (D8). Tests: the hand
  equal to the call to the bit; reopen; the arched frame through MCP. Boundary works natively (`drafting::region`,
  the row `boundary`, `{"at": ref}`): a pick or a call keeps one closed path per loop, outline first; a point in
  no face is refused with the two open ends nearest it; the arched frame's loops over MCP sum to its exact
  perimeter. In the page since 11.4a. Area reads the same face and keeps nothing (the row `area`, a reading):
  `Pad::measure` gives its area net of its holes, the length of all its loops and its centroid, the region's
  moments to the bit; by hand a hover shows the loops and, on a sheet to scale, the area at that scale beside the
  pointer. The agent reads it through its fifth tool, `measure`; the arched frame's area over MCP meets the closed
  form (`fixtures/mcp/area.txt`). A distance by hand stays the pad's measure, a dimension (G4). Decision: "A
  reading row keeps nothing; the agent measures it". The section hatch's sketch side is in: a hatch's fill is a
  light pattern or a section (its material's families as laid and their unit), its rings may carry arcs, and its
  area and inside test take the arcs exactly (decision "A section hatch is a hatch with a section fill and arc
  edges"). Drafting binds the shared `hatch` row to it (`drafting::section`, `{"at": ref, "material": name}`, the
  name from the catalogue's 15): a pick lays the hatch key's material, concrete until one is chosen (N5a); the pattern is spaced on
  the sheet's paper, its density from the face's area there. Done: hand equal to the call to the bit, reopened;
  dashes end on the opening's arc; the arched frame over MCP keeps its arch as an arc, coarse for its area
  (`fixtures/mcp/section.txt`); an unknown material is refused.
- [x] **11.4a The analysis module (from 11.5, moved ahead).** `graph` costs the drafting module about 30 KiB gzip
  (277 KiB against 246 KiB), about 10 KiB of it in sorts, maps and sets that one shared sort and plain vectors would
  remove. So the split comes first. `plane::region` answers the face under a point (loops and moments) from curves
  and writes the question and the answer as exact bytes. A third module, `analysis.wasm` (its own exports-only
  crate), runs it. The drafting module, built without drafting's `analysis` feature, asks through one import that
  the page fills when that module has loaded, after first paint; before then the tool says it is loading. Native
  hosts link the code directly. Tests: the page's boundary equals the native one to the bit; `analysis.wasm` under a
  ceiling of its own; the drafting module back under 246 KiB with no graph code; hover within the input gate. Done:
  the page's proposal for the arched frame equals the native bridge's (`fixtures/plane/boundary.json`) by call and
  by hand; `analysis.wasm` under 52 KiB; a boundary hover's p99 0.05 ms. Decision: "The page's region search is a third module, asked through the page".
- [x] **11.5 Qualification.** Native and WASI (`drafting/tests/faces.rs`): boundary, area and the section hatch give
  the same bits for any pick in a face and either drawing order; 8.5 km out they measure within 1e-9 and hatch
  inside the moved frame; an island in an opening is its own face; a point on an edge gets the band from every
  command; a 2 mm face hatches fine; nine metres of concrete is refused, masonry is laid. Found: a hover in a face
  repainted its hatch on every move (0.8–1.0 ms p99 in the page) and a large face laid millions of marks (80 ms).
  Fixed: the hand keeps a face's marks while the pointer stays in it, the scene sends a draft only when it changes,
  and a hatch lays at most 100,000 marks (DECISIONS "A section hatch is a hatch with a section fill and arc
  edges"); the hover is 0.3–0.4 ms p99 in the page, under the 1 ms gate. Sizes are guards since V28. Done
  2026-12-16.

### M12 Dimension

Linear, aligned, angular, radius, diameter and arc length, measured exactly, laid out after ISO 129-1, drawn in the
current pen (DECISIONS "Ludwig 2D goes the shortest way to an issued drawing"). Each dimension follows its snaps'
constructions after an edit. One body for Ludwig and the pad (DECISIONS "A dimension is one body: points with
their constructions, followed in the writer"). Steps:

- [x] **12.1 One body with kinds.** `Dimension` gains a kind (aligned, the pad's G4; linear along a unit
  direction), a placement `at` and how its number was made (`Number`: typed, readout, plain). With `at`, the
  layout follows ISO 129-1: extension lines from a gap of 0.3 em off each point to 0.6 em past the line. The
  writer measures a measured number again in the same undo step when its item or its sheet's scale changes
  (`edit::follow`); Retext makes it typed. Tests: a linear dimension at 1:100 reads `3000`, then `1500` at 1:50,
  one undo back; a readout follows a turn and a scale; a typed one stays; an earlier book's record reads typed;
  the goldens unchanged.
- [x] **12.2 Constructions kept and followed.** Each point may keep its snap construction (`On` curves named by
  item and span); `Ref`, `CurveRef` and `Curves` moved down from `drafting` to `sketchbook::refs`, with their JSON.
  After a batch that changes a path, `commit` locates the point again, in the same undo step. It lets the
  construction go when the curve is gone, when the path's span count changed (a trim or a fillet may move the
  span it names), when the dimension was moved alone, or when following would bring its points together. A kept
  construction names a curve: a grid node is refused. Tests: a stretch and a move followed, one undo back; each
  letting-go; the file round trip. The real trim and fillet are tested with the command in 12.3.
- [x] **12.3 Ludwig's command, linear and aligned,** in `drafting::dimension`. The call names two points and a
  point on the line (`a`, `b`, `line`, as references), `along` in whole degrees for a linear dimension (left out,
  it is aligned) and `text`. A point given by a snap on a curve keeps it. The number is plain whole millimetres
  at the sheet's scale; on a sheet not to scale the call needs `text`, and the hand opens the pad's number field
  for it. The hand picks the two points, then the line: it is level or plumb by where the line is, as on a
  drawing board, and Tab makes it aligned. A proposal now lists what follows its edits, so an agent sees a
  dimension move with its wall. Tests: the hand equals the call to the bit, linear and aligned; the typed number;
  points not apart; a trim and a fillet after it move the end and measure again, one undo back; an MCP fixture.
- [x] **12.4a Angular, radius, diameter and arc length, the body:** each kind measures from its points: a radius
  and a diameter from the centre `a` to a point `b` on the curve, an angle and an arc length from the centre over
  `b` and a third point `c`, counter-clockwise. An angle reads in degrees, two decimals at most, on any sheet; the
  rest in whole millimetres at the sheet's scale. The layout: a radius's line from its centre to an arrowhead on
  the curve, or out to its number past it, with `R` before the number; a diameter's across with a head at each
  end and `Ø`; an angle's and an arc length's an arc about the centre through the placement, a head at each end,
  an extension line along a radius where the arc does not reach its point, the arc length's sign drawn before its
  number. The file keeps the kind as `measures` and the third point as `c`, with its snap; an earlier book reads
  as before. Tests: each kind measures exactly; each layout lies in what it covers; a radius kept on its circle
  grows with it; the straight kinds draw as before to the bit.
- [x] **12.4b Their commands:** the call names the kind as `measures`, `a` the centre, `b` on the curve and `c` for
  an angle's second arm or an arc length's end, each counter-clockwise from `b`; `line` places it. By hand a pick
  on an arc or a circle measures its radius, Tab its diameter, then an arc's length, and the next pick places it;
  at points Tab steps linear, aligned, angle, an angle taking its vertex, a point on each arm, then its place, the
  angle the one its place lies in. An angle is measured on any sheet. Tests: the hand equals the call to the bit
  for each kind and both sides of an angle; the call's refusals.
- [x] **12.5 Qualification.** Native and WASI (`drafting/tests/dimension_kinds.rs`): each kind called on snapped
  points measures its closed form within 1e-12 and reads it at 1:100 (5000, 3000, 4000, 53.13°, 2500, 5000, 3142);
  it follows its curves through a scale, a turn and a move, and five undos bring all seven back; 8.5 km out each
  measures within 1e-9, reads the same, and its marks and number lie where the home ones lie, moved, within 1e-6.
  In the page, placing a linear dimension and an angle over a thousand lines takes 0.08 ms p99, under the 1 ms gate.
  Found: a plumb linear dimension kept its direction as (−0, 1), written `-0.0` in the file; the command now keeps
  0. Done 2026-12-16.

### M13 Lettering

Our own single-stroke lettering after ISO 3098 type B: each glyph is `plane` segments and arcs on the standard's
grid (line width h/10), so text is an exact vector on screen, in SVG and in PDF, and needs no font file (D4).
Digits, `. , - + ± × ° Ø R / ′ ″` and capitals first, for dimensions and the title block; the annotation (string,
height, anchor, angle) carries it. Steps:

- [x] **13.1 The grid, from the standard.** Read from the standard's sample pages (`lab/research/lettering/`):
  every glyph's centre line on a grid of pitch d = h/10, a capital's from 0.5d to 9.5d above the base, small
  letters 7d high with 3d tails; characters 2d apart between outlines (1d for pairs such as LA, TV), so a glyph of
  width k advances k + 2d; the widest, W, is 9d; B is 6d, its bowls half circles joined by straight bars. Heights
  1.8 to 20 mm in a √2 series; nine alignment points, decimals aligned on the sign. Ours: every other glyph's shape
  and width, and the thousands space, a glyph of no width. Found: the review's "about h/10" spacing was wrong; word
  and line spacing stay open for the title block (M14). Done 2026-12-16.
- [x] **13.2 The glyphs** (`plane::letter`, a new module): each glyph exact segments and arcs on the grid, in units
  of d (the height is 10), with its width and advance. In `plane` because the number's layout lives in `sketchbook::dimension`, which
  reaches `plane` and never `drafting`, and M14's writers reach it too. The set: digits, `. , - + ± × ° Ø R / ′ ″`,
  the thin space that groups thousands (an advance, no strokes), and capitals for the title block; small letters
  come with the notes, later. Tests: each glyph inside its box; strokes that do not meet keep at least a line width
  apart; a golden of the table, equal on WASI. Done 2026-12-17: every point on an eighth of the grid or a 3-4-5
  point of a 2.5d circle, so exact in binary; widths 1d (I) to 9d (W), most 6d; O 7d against the figure 0's 6d.
- [x] **13.3 A line of text:** `letter::set` lays a string out as segments and arcs at a height, from an anchor
  (start, centre or end), along a direction, with the grid's spacing, and gives its width; a character outside the
  table is refused and named. Tests: widths in closed form; a quarter turn exact; 8.5 km out as at home. Done
  2026-12-17: one similarity motion a glyph, from the anchor on the base line; a height not above zero, and a stroke
  under the tolerance or out of space, are refused too.
- [x] **13.4 Drawn on the sheet:** a dimension's number (with its `R` or `Ø`) is drawn in the lettering, line width
  h/10, in its pen's colour. The box is sized by `letter::set`'s width, not today's 0.56 em a figure, so box and
  strokes are one measure. The strokes reach the scene from Rust; the page only draws them, with no glyph table in
  JavaScript. Tests: the strokes lie in the slot and fill its length to within one spacing; the page's hover gate
  over a thousand dimensions. Whether the pad's numbers take the lettering too is BACKLOG Q21. Done 2026-12-17, in
  both (Q21's default): the lettering 0.7 em high, as tall as a capital in the hand's font; the box from the set's
  width; strokes run half a line in from each end, tested whichever way the number reads, after R, Ø or the arc
  sign, 8.5 km out. A number the lettering cannot set keeps the hand's font; a number being typed shows in the
  page's field.

### M14 The issued page

A sheet issued at true scale: SVG first, then PDF (points at 72/25.4 per millimetre, arcs as cubics of at most
22.5°, radial error 6.6e-8 of the radius). Each view on the PDF page carries a measurement viewport at its scale
(ISO 32000-2 §12.9: `/VP`, a rectilinear `/Measure`), so a reader's measure tool shows model millimetres. The
writers are our own: vector paths only, no fonts, the same bytes on wasm, in a module the client loads on first
export. Research: `lab/research/svg-page/` (SVG, V32) and `lab/research/pdf-io/` (PDF, V31). Steps:

- [x] **14.1 The page** (`sketchbook::page`): a sheet's drawing as a page in paper mm, y down from the top left of
  the sheet's rect: strokes (an exact path, or segments, with colour, opacity and width) and fills (rings, even-odd)
  from the painter's parts, dimension numbers in the lettering. What a page cannot carry (a note in the hand's font,
  an image) is left out and counted, and a sheet with no rect or no scale is refused and named. Tests: on an A4 at
  1:50 a 1,000 mm model line is 20 mm on the page; an arc keeps its centre and radius, its turn reversed by the y
  flip; 8.5 km out as at home. Done 2026-12-17: built from the painter's parts, so the page shows what the sheet
  shows; a dash's pattern in mm by the client's rule (`dash::stroked`); a picture left out too.
- [x] **14.2 SVG** (`page::svg`): `width="Wmm" height="Hmm" viewBox="0 0 W H"`, one unit one paper mm; each stroke a
  `<path>` with round caps and joins, arcs as `A` with their flags from the signed sweep, a full circle as
  `<circle>`, numbers as Rust's shortest round-trip decimals with -0 as 0. Tests: a golden of the A4 page, equal on
  WASI; our own reader takes every number back bit for bit; a counter-clockwise arc's sweep flag is 0. Done
  2026-12-17: dots as one group of circles, an opacity to a thousandth, a closed path ended by `Z`.
- [x] **14.3 Read by another:** `ludwig draft svg BOOK SHEET` writes the file, and `tools/page-check.mjs` opens it in
  the system's browser over its remote debugging protocol (no package): the page reads 210 × 297 mm, the line 20 mm
  to 1e-4 mm, and every stroke, the lettering's included, runs through each of its curves' middles and nowhere more
  than 1e-4 mm off them. It runs in the site job. Done 2026-12-17: the browser moved a 0.6 mm semicircle's centre
  1.5 µm, so an arc is written in pieces of at most a quarter turn; the CLI's bytes equal the golden; a flipped flag,
  a page in px and a line 1 µm long each fail it.
- [x] **14.4 Saved from the page:** Export SVG in the file panel, in Ludwig 2D and the pad, saves the open sheet;
  the module writes it (`Bridge::svg`, the export `pad_svg`) and the page only hands the bytes on. Tests: the pad
  check gets the CLI's bytes from both modules and the reason from an endless sheet. Done 2026-12-17: the writer
  lives in the modules, not one of its own: numbers take the JSON writer's shortest digits, laid out with no
  exponent, so no float printer is linked (3.8 KB gzip each); both programs, in the browser, saved the golden's
  bytes.
- [x] **14.5 PDF** (N10): the same page as PDF, with the `/VP` `/Measure` viewport; turned back into SVG by
  an independent PDF reader and measured by 14.3's check. Done 2026-12-17: `page::pdf` writes one page in points
  whose content draws in paper mm under one transform, so its numbers are the SVG's; an arc is cubics of at most a
  sixteenth of a turn (within 6.7e-8 of the radius); the viewport's measure is 1 mm = 50 mm, so 20 paper mm read
  1,000 mm. Our reader finds each object where the table says and replays each stroke onto its curves; Export PDF
  and `ludwig draft pdf` give the golden's bytes. `tools/page-check.mjs` reads both files: the PDF reader keeps
  points on a 1/256 pt grid, so the PDF's slack is 2 µm; it reads the line at 20.0009 mm, and a page 0.1% too large
  or one bent control point fails. The reader is on this machine, not yet in CI (BACKLOG Q22).

### M9 Offset and M10 Array (after the 2D acceptance)

- **M9 Offset:** one side by the pick; round, miter with a limit then bevel, or bevel joins; a closed loop goes through
  the arrangement and keeps the positive winding. A collapse is one result (O2). A loop may split into several (O3).
  Sharp corners never fail (O4).
- **M10 Array:** rectangular and polar; polar angles exact at quarter turns.

The R7.5 shared modules come in with the first command that needs them: the key bindings with 2.4, lettering with
M13, plot with M14.

## Decisions

| | Decision | When | Default |
|---|---|---|---|
| D1 | The crate's name and its layering edges | 1.1 | `ludwig-plane` on `ludwig-math`; `sketchbook`, `material` and the later `kernel` may depend on it |
| D2 | Where Ludwig's 2D entities live, and which wasm module carries them | 2.3 | Decided at 2.3: the book, as exact paths (`Body::Path` over `plane::path`). The pad's module links the curve checks (+2.7 KB gzip); the snaps and Ludwig's 2D tools go into a second module (DECISIONS "Ludwig draws its 2D in the book, as exact paths; its tools are a second module") |
| D3 | Imported ellipses and splines before K6 | M4 | Refused with a reason; no approximation stored |
| D4 | Drawing text: a font reader for outlines, or our own lettering | M13 | Decided 2026-12-15 by the owner: our own single-stroke lettering after ISO 3098 type B, no font reader (DECISIONS "Ludwig 2D goes the shortest way to an issued drawing"). Grid (13.1): d = h/10; centre lines 0.5d–9.5d; pitch k + 2d |
| D5 | How an agent drives the 2D commands (Q7) | M2 review | Decided at the M2 review as proposed: the same command rows as the hand's, each input a value or a reference resolved once, never a screen point, no persistent constraint yet; a batch runs dry by default, its proposal judges the checks sent with it, and the commit is a separate call. Built: references and the batch (2.4b), the hand equal to the batch to the bit (2.4c), the dry call and its commit, the hand equal to the call (3.2) (DECISIONS "An agent drives the 2D commands by references and batches, the hand by tools") |
| D6 | How a transform reaches a drafted path | 3.3 | Decided at 3.3 as proposed: the path's coordinates are rewritten through `place` with its place folded in, so a mirror is possible and the file holds the exact result; the pad's own drag keeps moving any item by its place (DECISIONS "A transform rewrites a drafted path's coordinates; the pad's drag moves any item by its place") |
| D7 | How a full circle is stored | 4.1b | An authored circle is one carrier with exact radius and centre. The path stores its two canonical half arcs and adds optional `circle_radius` to `ludwig.sketch/1`. The reader verifies that the two spans agree with the carrier. Older readers can draw the two spans. A path saved without the field still has two independent arc references. Trim (M6) uses span 0 as the full carrier and writes the result as an ordinary arc. Revisit for arrangement (M8) |
| D8 | How a hatch keeps arc edges | 11.3 | Each ring keeps its vertices; an optional list of spans beside it (K0's `Span`: line, or arc with centre and turn) bends its edges, absent meaning lines. Older readers draw the chords; no approximation is stored |

## Reviews

One entry per finished milestone, newest first; the longer entries (sizes, commits, what grew) are in git history.

- **V51.10, interactive regions (2026-12-21).** The analysis module keeps one arrangement for identical
  curve bytes and tolerance. Winding still decides the face. The 64, 256 and 1,024-circle warm pick p99s are
  0.0062, 0.0104 and 0.0246 ms. At 1,024 circles the cold median is 15.58 ms and peak Wasm linear memory is
  2,293,760 bytes. The dense test changes a radius and restores it, comparing replies with clean instances.
  To try it on the test site, use Boundary on a rectangle, add a circle inside it, and undo. The preview
  shows the added hole and then the original rectangle. This replay passed on published build `294feaa`.
- **N11, 2D acceptance (2026-12-20).** Set a fresh page to A4 at 1:50. Draw a 20 mm wide arch with a round
  4 mm radius opening. Dimension the bottom midpoint to the left corner and trim the right side. Reopen to
  find the original midpoint reference, a 500 mm dimension, a 20 mm right side and both closed rims. The
  published pointer replay (`e5354ce`) and MCP replay issue a PDF calibrated at 1,000 model mm per 20 paper mm.
- **N11, paper setup (2026-12-20).** A4 at 1:50 can be set from the sheet panel or in one `edit_paper` proposal.
  The proposal shows the new paper rectangle and scale before approval, and one undo restores both. A new
  paper extent is centred on the drawing origin for a typed call. An existing extent keeps its centre.
- **V51.8, PDF issue calibration (2026-12-20).** The page check reads the PDF viewport's bounds and conversion
  factors. On the A4, 20 paper mm measure 1,000 model mm. Changing the conversion factor tenfold leaves the shape
  and rendered page size intact and fails calibration at 10,000 mm. The viewport check runs in CI with the
  existing browser check. External PDF rendering still depends on the reader in BACKLOG Q22.
- **V51.9, placed vectors on paper (2026-12-20).** A 1 mm path at an A4 edge issues at placement scale
  0.000002. At 0.0000005, both SVG and PDF name the path and its span and refuse before writing any file.
  Published build `d95af90` returns the same paper-resolution message to the File panel as the CLI.
  The A4 SVG and PDF goldens remain exact.
- **V51.3, dimension references (2026-12-20).** Trim the right edge of a rectangle from (20, 20) to (40, 40).
  The bottom midpoint stays at (30, 20) through undo, redo and reopen, though its span moves from 0 to 3. Trim the
  middle out of an open path to see the old midpoint marked UNRESOLVED. Its untouched spans keep their dimensions
  even on the new item. MCP identifies the unresolved dimension at approval. Old books check each stored ordinal
  against its saved point. The rectangle replay passed against published build `e61dec9`.
  See [the edit contract](ARCHITECTURE.md#identity-across-edits).
- **V51.2, true region boundaries (2026-12-19).** A 10 mm square with a 3 mm spur and a loose stroke measuring
  √5 mm gives one outline, area 100 mm² and perimeter 40 mm. Its hatch dashes match the square alone. A divider
  gives two faces of 50 mm² and perimeter 30 mm each. A bridge to a 4 mm square hole leaves the band's real
  rims, area 84 mm² and perimeter 56 mm. On the test site, repeat the square case and check the outline and hatch.
- **V51.1, region construction (2026-12-19).** Arrangement can move both ends of a curve within its join
  tolerance. The region rechecks each output path at drawing resolution. With a 10 mm semicircle and a diameter
  shifted along itself by 0.0000008 mm, Boundary names the off-circle end in either order and direction. An exact
  diameter gives area `50π` and perimeter `20 + 10π`. Native, WASI and MCP agree. Test site build `47483a6`
  reports the same endpoint and can commit another line after the refusal.
- **V51.4, saved-book transactions (2026-12-19).** Two MCP clients propose from the same base. The acknowledged
  line alone survives reopen, and idle inspection sees it. A lost reply can be recovered by proposal ID. A
  competing first save in the native preview reports a conflict and leaves the other editor's work open.
- **M12, dimensions (2026-12-16).** One body of six kinds for Ludwig and the pad, each point kept on the curve its
  snap named and followed by the writer in the same undo step; by pick and by call, equal to the bit. 12.4 split
  into the body and the commands. Cut: nothing. Next: M13 planned to the step.
- **M8, the arrangement (2026-12-15).** `math::area::loop_winding` and `plane::graph`: the four fixture cases against
  the closed forms and the oracle within `1e-6 mm²`, 48 shuffled and reversed inputs per case equal to the bit, a
  golden of each graph equal on WASI. Holes are found by winding, as the leftmost vertex is wrong for a bulging arc.
  Open: holes are found by testing each outer boundary against every face, quadratic in the pieces, so a box
  prefilter comes when a drawing needs it; `SameCarrier` and `Faces` are guards no test reaches, as `hit` merges
  what they would catch.
- **M3–M7 (2026-12-15, caught up).** Each command on both surfaces, native and WASI, with an OCCT 7.9.3 capture
  where a closed form needs one. M4 grew to six steps, and three commits of 1,000–1,300 lines set the 400-line rule.
- **M2, snaps and the first command (2026-12-13).** The hand and the batch meet to the bit (D5); 2.5's exact pick
  moved to M4 and M6.
- **M1, curves and their hits (2026-12-13).** `curve` and `hit`: the 33 fixture cases against the closed form and the
  oracle, 18 values pinned to the bit and equal on wasm; `serde_json` a test-only dependency.

