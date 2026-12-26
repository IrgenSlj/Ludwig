# Plane: the 2D kernel and Ludwig's 2D commands

The build plan for R7.8 with R7.6 (BACKLOG Q4, Q5, Q6). The research behind it is in
`lab/research/kernel-2d/`. This file records the next step and which acceptance checks passed locally.

**Now:** every step here is done (M10 was the last); [PLAN](../PLAN.md#now-and-next) names the next work. Line through Chamfer work by pointer and typed
proposal; `ludwig draft` reads saved books ([CLI and I/O](AGENT-MODEL.md#saved-2d-books-through-the-cli)). N11 has
one MCP run in `crates/cli/tests/cli/draft_mcp.rs` (snapped refs, a boundary with a hole, a dimension, commit, reopen,
`ludwig draft pdf` at 1:50) and one hand run in `tools/pad-check/drafting.mjs`. Use `edit_paper` to set the
format and scale in a single typed proposal, or the sheet panel to set them by hand.

## What we build

`crates/plane` (`ludwig-plane`) is the 2D kernel, built on `ludwig-math` alone. It holds exact lines, circular arcs,
pieces of ellipses and cubics in model millimetres, their intersections and nearest points, and snaps. It also holds
the arrangement of overlapping curves into regions, and constructions including offset, fillet, chamfer and tangents.
Each 2D command is a pure function there, tested against closed forms and the oracle. A host (Ludwig 2D, then the pad)
only collects picks and calls it.

It is not a second numeric model: points are K0's `Point2`, decisions go through K0's predicates and `Tol`, and the
transcendentals come from `ludwig_math::num`, so the bits are the same on wasm. It stores no
curve approximated by segments. A piece of an ellipse or a cubic is one kind of curve, `Free` (F3). An offset of one is
drawn with arcs within 0.01 mm of it (`biarc`), and so is a DXF file's spline with weights or of a higher degree (D3).

It is built for programs, not for one kind of user: typed, pure and deterministic functions with exact answers. Two
equal surfaces sit over it. The architect's hand works through tools, snaps and the pen; the agent works through
batches whose inputs are references and values, never screen points, and reads exact queries and checks back (D5).
A snap's construction is the reference both use.

## Guard rails: how we don't get lost

1. **One step at a time.** About 400 changed lines a commit (AGENTS.md "Steps and gates"), gates green before
   ticking it here.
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
    `fixtures/agent/` exists; a refusal it adds has a code ([AGENT-MODEL wiring](AGENT-HOSTS.md#hosts)).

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
| `edge` | edges of a path moved along their normals, arcs about their centres, the edges beside them following on their own lines and circles | L3, R5 |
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

Finished steps, one file per group; code cites a step as `docs/PLANE.md 3.2`.

- [M0–M3](plane/m0-m3.md): hygiene, curves and their hits, snaps, transforms.
- [M4–M8](plane/m4-m8.md): circle and arc, rectangle and polygon, trim and extend, fillet and chamfer, the
  arrangement.
- [M11–M14](plane/m11-m14.md): boundary, area and hatch, dimension, lettering, the issued page.

### M9 Offset and M10 Array (after the 2D acceptance)

- **M9 Offset:** one side by the pick; round, miter with a limit then bevel, or bevel joins; a closed loop goes through
  the arrangement and keeps the positive winding. A collapse is one result (O2). A loop may split into several (O3).
  Sharp corners never fail (O4).
- **M10 Array:** rectangular and polar; polar angles exact at quarter turns.

Steps (proposed at the 2026-12-21 sharpen; the owner confirmed them the same day):

- [x] **9.1 One span.** A segment offsets parallel, an arc to the concentric arc; a distance at or past an arc's
  radius on its inner side is a collapse (O2). Closed forms, reversal and sign of the side, equal to the bit on WASI.
  Done 2026-12-21: `offset::curve`, the distance to the left of travel. Each end moves along its own normal, so the
  arc is the same from both ends. A nearly whole arc whose ends meet is refused, not collapsed.
- [x] **9.2 An open path with joins.** Round, miter up to its limit and then bevel, or bevel, between neighbouring
  spans, tangent joins kept exact; a sharp corner (O4) and a span that vanishes test their own cases. The raw
  offset stays connected: inner corners are joined too, not trimmed first, because 9.3 needs its winding.
  Done 2026-12-21: `offset::raw`, for closed paths too. Neighbours that cross are cut at the crossing where it is plain,
  or else the path goes through the corner, and an arc past its radius goes through its centre (corrected at 9.3: a
  segment there left a false loop past a square's half width). 200,000 random
  paths are bit for bit the same run backwards, and none strays farther than its join allows.
- [x] **9.3 A closed loop.** The raw offset goes through the arrangement (`graph`); the faces of positive winding are
  the result: none is a collapse (O2), several a split (O3). Checked against the closed-form area and the oracle.
  `Graph` turns its input curves to one direction and keeps no winding, so first give each face its winding: from 0
  outside, each edge crossed adds the signed count of its sources. Tests: clockwise input, overlapping edges that
  cancel (a rectangle at half its width), a circle that stays one circle (D7), and a near-collapse, where `arrange`
  may answer `Crowded`: a named refusal, never a panic. An input that crosses itself is refused by name.
  Done 2026-12-21: `offset::closed`, on `Graph::windings` and `Graph::outline_of`. Eleven oracle cases, both ways
  round, match their closed forms within 1e-6 mm² (`fixtures/plane/offset.json`). A point is in the offset exactly
  when its own distance says so, over 60,000 random loops of 40 points each. An offset outwards that closes round a
  pocket returns the pocket too. Refused by name: 2 random loops in 30,000, whose own corner folds back on itself
  within the tolerance, and 14 nearly tangent joints in 60,000, in one narrow band of angles.
- [x] **9.3b An open path that meets itself.** Its raw offset is cut at its crossings, and the pieces nearer the
  path than the distance are dropped (`lab/research/kernel-2d`). Test: a U narrower than twice the distance.
  Done 2026-12-21: `offset::path` takes both kinds. The raw offset and the way back round the path's other side make
  one closed run; what the raw offset has on its outline is kept, so a bevel, always nearer than the distance, stays.
  Over 60,000 random paths the parts are all of the raw offset that is far enough, and nothing else.
- [x] **9.4 The command.** One row in the command table, by pick (the side from the cursor) and by call (side and
  distance as values), one undo, reopen; its call example and refusal codes (guard rail 10); the pad check.
  Done 2026-12-21: pick the path, then the side; the preview follows the pointer. Tab goes through sharp, round and
  bevelled corners; sharp comes first, and a corner under 29° is bevelled (a miter limit of 4). The call takes `item`, `side`
  (left or right along the path), `distance` and `join`. Each part becomes an item in the source's pen.
  In the page the analysis module answers it, as it does a region (11.4a), so the arrangement stays linked once: it
  is 57 KB gzip of its 64 KB, and the drafting module 304 KB of 384.
- [x] **10.1 Rectangular array** of a batch: rows, columns and spacings as values; copies under new names (D6).
  Done 2026-12-21: `array::grid` gives the motion from the original to each copy, so a spacing is multiplied, never
  added up. One row or one column alone follows a slanted spacing.
- [x] **10.2 Polar array:** count and angle about a referenced centre; quarter turns exact to the bit.
  Done 2026-12-21: `array::ring`. A full turn is shared evenly; a smaller one ends at its angle.
- [x] **10.3 The command**, by pick and by call, as 9.4; then the M9–M10 review line.
  Done 2026-12-21: by hand, a base point and the place of the next copy across and up, or the centre; Tab changes
  between the two, and two number fields hold the counts. The call takes `columns`, `rows` and `spacing`, or `base`,
  `count` and `degrees`. The original counts as one place, and an array makes at most 10,000 items. The copies are
  plain items: nothing ties them to the original afterwards.
- [x] **10.4 Places that rise** (OC15b, 2026-12-25): `array::climb` and `array::spiral` give the places of a solid's array where each
  stands higher than the one before. They may lie over each other, and whole turns, one or more, are shared evenly.
- [x] **10.5 A spiral of arcs** (OC15f, 2026-12-26): `spiral`. The radius grows by as much on every turn. Each even step of the angle is
  two arcs along the true curve at both ends, so the line is smooth and ends where it should. It tells how far the arcs stray: a
  spiral 7 m wide of three turns 0.46 mm with 16 arcs a turn, 0.013 mm with 48; twice the arcs, an eighth of it.

The R7.5 shared modules come in with the first command that needs them: the key bindings with 2.4, lettering with
M13, plot with M14.

## Decisions

| | Decision | When | Default |
|---|---|---|---|
| D1 | The crate's name and its layering edges | 1.1 | `ludwig-plane` on `ludwig-math`; `sketchbook`, `material` and the later `kernel` may depend on it |
| D2 | Where Ludwig's 2D entities live, and which wasm module carries them | 2.3 | Decided at 2.3: the book, as exact paths (`Body::Path` over `plane::path`). The pad's module links the curve checks (+2.7 KB gzip); the snaps and Ludwig's 2D tools go into a second module (DECISIONS "Ludwig draws its 2D in the book, as exact paths; its tools are a second module") |
| D3 | Imported ellipses and splines before K6 | M4 | First refused; from D2h (2026-12-22) read as arcs within 0.01 mm. Since F3 (2026-12-23) an ellipse and a spline up to degree 3 without weights are exact; only the others are arcs, and told |
| D4 | Drawing text: a font reader for outlines, or our own lettering | M13 | Decided 2026-12-15 by the owner: our own single-stroke lettering after ISO 3098 type B, no font reader (DECISIONS "Ludwig 2D goes the shortest way to an issued drawing"). Grid (13.1): d = h/10; centre lines 0.5d–9.5d; pitch k + 2d |
| D5 | How an agent drives the 2D commands (Q7) | M2 review | Decided at the M2 review as proposed: the same command rows as the hand's, each input a value or a reference resolved once, never a screen point, no persistent constraint yet; a batch runs dry by default, its proposal judges the checks sent with it, and the commit is a separate call. Built: references and the batch (2.4b), the hand equal to the batch to the bit (2.4c), the dry call and its commit, the hand equal to the call (3.2) (DECISIONS "An agent drives the 2D commands by references and batches, the hand by tools") |
| D6 | How a transform reaches a drafted path | 3.3 | Decided at 3.3 as proposed: the path's coordinates are rewritten through `place` with its place folded in, so a mirror is possible and the file holds the exact result; the pad's own drag keeps moving any item by its place (DECISIONS "A transform rewrites a drafted path's coordinates; the pad's drag moves any item by its place") |
| D7 | How a full circle is stored | 4.1b | An authored circle is one carrier with exact radius and centre. The path stores its two canonical half arcs and adds optional `circle_radius` to `ludwig.sketch/1`. The reader verifies that the two spans agree with the carrier. Older readers can draw the two spans. A path saved without the field still has two independent arc references. Trim (M6) uses span 0 as the full carrier and writes the result as an ordinary arc. Revisit for arrangement (M8) |
| D8 | How a hatch keeps arc edges | 11.3 | Each ring keeps its vertices; an optional list of spans beside it (K0's `Span`: line, or arc with centre and turn) bends its edges, absent meaning lines. Older readers draw the chords; no approximation is stored |

## Reviews

One entry per finished milestone, newest first; the longer entries (sizes, commits, what grew) are in git history.

- **M9 and M10, offset and array (2026-12-21).** Offset of a line, arc, open or closed path, with sharp, round or
  bevelled corners, and an array in rows and columns or round a centre; each is one row, by pick and by call, with
  one undo. What grew: a closed offset needed the winding of every face, and an open path that meets itself needed
  its own step (9.3b). What was cut: arrays that stay linked to their original. The drafting module is 307 KB gzip of
  its 384 and the analysis module 57 of 64. To try it on the test site: select a line, hold the Transform key and
  choose Array, pick the line's end, then a point up and to the right; Tab turns it into a ring. This finishes the 2D
  steps.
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
  existing browser check. The PDF reader runs in CI too (Q22, answered 2026-12-21).
- **V51.9, placed vectors on paper (2026-12-20).** A 1 mm path at an A4 edge issues at placement scale
  0.000002. At 0.0000005, both SVG and PDF name the path and its span and refuse before writing any file.
  Published build `d95af90` returns the same paper-resolution message to the File panel as the CLI.
  The A4 SVG and PDF goldens remain exact.
- **V51.3, dimension references (2026-12-20).** Trim the right edge of a rectangle from (20, 20) to (40, 40).
  The bottom midpoint stays at (30, 20) through undo, redo and reopen, though its span now lies last in the path. Trim the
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
  Each outer boundary is tested against the faces whose boxes hold its first vertex, the smallest first, and those are looked
  up by size and place (`graph/around.rs`, LC10, 2026-12-25); `Faces` is a guard no test reaches. `SameCarrier` was
  thought to be one until 9.3: raw offsets of nearly tangent joints reached it.
- **M3–M7 (2026-12-15, caught up).** Each command on both surfaces, native and WASI, with an OCCT 7.9.3 capture
  where a closed form needs one. M4 grew to six steps, and three commits of 1,000–1,300 lines set the 400-line rule.
- **M2, snaps and the first command (2026-12-13).** The hand and the batch meet to the bit (D5); 2.5's exact pick
  moved to M4 and M6.
- **M1, curves and their hits (2026-12-13).** `curve` and `hit`: the 33 fixture cases against the closed form and the
  oracle, 18 values pinned to the bit and equal on wasm; `serde_json` a test-only dependency.

