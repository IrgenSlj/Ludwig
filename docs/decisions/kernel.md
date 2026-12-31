# Decisions: kernel, base maths and materials

The kernel and its provenance, the base maths (K0), the numeric model, topology names and drawing
materials. The index is [DECISIONS.md](../DECISIONS.md).

## A reflection belongs to a place of a part (V358, 2026-12-29)

A left and a right wall share one outline and the same openings. Keep the plane of each place right-handed.
When the place is mirrored, reverse its local x axis and keep its depth direction. A change to the part now
reaches both walls. Each wall keeps its own place number and the same names for corresponding faces.

The first place determines where a cutter acts. When the next place takes over, carry the cutter through
the change of axes too. A cut through a reflected place reverses the order of its edges to keep the outside
and holes wound as before. The wall with an off-centre door in `engine/tests/engine/floor_plans.rs` checks both hands.

## G7, one way to write a curve between 2D and 3D: its receipt (V155, 2026-12-24)

- **Done:** a solid's outline is made of the 2D kernel's own curves (`plane::curve::Curve`), so a drawn path hands them over as they are.
  Gone are a second line and arc with crossings, distances and windings of their own (`Curve2`), the seam's form for a line of a view
  (`SeenCourse`, now the maths' `Span`) and the engine's for an edge of a cut (`EdgeKind`, now the seam's `CurveKind`).
- **New below:** `plane/src/gap.rs`, how far two curves are apart, held against a search of 3,000 random pairs.
- **Two forms kept, with the reason:** `math`'s `Span` is how a loop goes on, and `plane::path::Span` the same with the end it comes to.
  Only the elevation goes from one to the other, and paths are saved and sent to the page from the second.
- **What it opens:** a curve of a new kind (K6), or a profile with an ellipse in it, is added in one place and refused by name until a solid
  can take it. `crates/qualify/tests/qualify/curves.rs` lists every type about a centre.
- **Files a new command touches:** 11, as after G4: no command changed. **Lines:** 834 out and 658 in, tests counted in. **Speed:** an
  outline of 1,000 sides is made in 1.1 ms, 5.0 before; its clearance to another takes 4.0 ms, 146 before; one of 8 sides 4.2 µs, 2.0
  before. **Tests:** 179 s for the workspace, 260 s under wasm, other programs running beside them.

## Accepted: kernel provenance

- **Rule:** reference kernels may be read to understand algorithms, data
  models and failure modes. Each is summarised in our own words in the
  ignored `lab/kernel/`, citing the paper or book. Code is written from that
  note and the paper: never with a source file open, never by line-by-line
  translation, and with no code, comments or identifiers carried over.
- **Why:** code translated from a copyleft source is a derived work, and
  only ideas and algorithms are free to reuse. The rule also forces
  understanding over transcription.
- **Oracles:** other kernels run only as black-box test oracles that compare
  exact numbers on shared fixtures.

## Accepted direction: modeling kernel

- **Status:** our own Rust kernel, built in stages ([KERNEL](../KERNEL.md)).
  The owner confirmed on 2026-12-18 that comparison backends are temporary. Each capability earns its
  place in the product through independent tests. Follow the [retirement criteria](../KERNEL.md#retiring-the-comparison-backends).
- **Fixture:** `fixtures/modeling/frame-detail.md`.
- **Evidence required:** the kernel's checks (`docs/KERNEL.md`),
  run twice with identical numbers.
- **Recorded tradeoffs:** license and redistribution obligations, import
  fidelity, near-coincident cuts, open shells, section curves, peak memory,
  incremental meshing, build and packaging cost.

## The 2D kernel is a crate on K0 (D1, 2026-12-13)

- **Decision:** the 2D kernel is `crates/plane` (`ludwig-plane`), on `ludwig-math` alone. It holds exact segments,
  circular arcs and circles in model millimetres, then their hits, nearest points and snaps, the arrangement into
  regions and the 2D constructions; each 2D command is a pure function there (`docs/PLANE.md`). It sits beside the
  sketchbook and material, not inside the B-rep kernel's stages: their planar work will call it, never the reverse.
- **Representation:**
  - a segment by its two ends; an arc by its centre, both ends and its sense, with the radius taken from the start
    and the end on that circle within the tolerance; a circle by centre and radius;
  - ends are stored and returned exactly, so neighbours share them bit for bit;
  - a segment's or arc's parameter is the fraction of its length; a circle's is its angle in turns;
  - each function takes the caller's `Tol`; curves store none until the arrangement needs per-entity tolerances.
- **Criteria:** the same bits on native and wasm; no new dependency; the pad can link it without the B-rep kernel;
  each command testable alone against closed forms and the oracle.
- **Evidence:** `crates/plane/tests/plane/determinism.rs` pins an arc's sweep, length, points, tangent and box and a
  circle's points; the bits are equal on aarch64-apple-darwin and wasm32-wasip1, debug and release. Research:
  `lab/research/kernel-2d/`.
- **Rejected:** the 2D work inside the sketchbook (Ludwig's 2D needs it without the pad's tools and model); inside
  K0 (K0 stays the closed-form numeric base, with no validated curves); curves kept as polylines (areas, offsets and
  fillets need the exact arcs); an arc's parameter by angle (one meaning of `t` for every bounded curve).
- **Would reverse:** the pad's budget unable to hold the crate's share when it links it (D2, step 2.3); then the pad
  keeps its own sketch lines and Ludwig's 2D tools load as a second module.

## K0 is the base maths; sketch and material values are typed (2026-12-12)

- **Decision:** the kernel's stage K0 becomes the bottom crate `crates/math` (`ludwig-math`). Material and the
  sketchbook depend on it and never on the B-rep kernel; K1 onward starts `crates/kernel` on top of it. One set of
  values (`Point2`, `Vec2`, `Dir2`, `Point3`, `Vec3`), one angle module (`math::angle`), one polygon area and one
  even-odd test serve every crate. `geometry` and `engine` stay on their vector library until K2.
- **Type rules:**
  - a position is a `Point2`; an offset, extent or size is a `Vec2`; a computed unit direction is a `Dir2`;
  - a stored "unit" vector that is checked only to a tolerance (a template axis, a desk pose, a view turn) stays a
    `Vec2` in the record and becomes a `Dir2` where it is read, so files keep their bytes and nothing is
    normalised again on read;
  - no conversions from bare arrays: points are built with `Point2::new`.
- **Criteria:** one meaning per type (a point is not an offset); the same bits on native and wasm; files and
  pinned bits unchanged; the pad inside its budget; the crates the kernel stages will grow into already in place.
- **Evidence:** the sketchbook's wire bytes, outline bits and hatch bits, material's hatch bits and math's
  determinism pins are all unchanged, on native and wasm, without a re-pin. The pad grew 2.4 KB gzip to
  160.8 KB (3.0 KB under budget): math's `atan2` is the K0 one through the shared pure-Rust maths library, not
  the pad's old series, and lengths are scaled so huge or tiny vectors neither overflow nor underflow.
- **Rejected:** keeping the pad's own arctangent beside math's (two answers to one question); moving the
  sketchbook onto the B-rep kernel crate (it needs values, not topology); converting persisted vectors to
  directions on the wire (changes bytes for no gain).
- **Would reverse:** the pad's budget needing the 2.4 KB back; then the angle readouts (the only callers of
  `atan2` in the pad) move to a turn count with no arctangent, not to a second implementation.

## Materials crate, M1: section hatches as line families (2026-12-12)

- **Decision:** `crates/material` holds drawing materials, starting with
  section hatches. A pattern is a list of line families (angle, origin, shift
  along the line, pitch, dash list where 0 is a dot); no families means solid.
  It reads and writes the common hatch-pattern text format, adding two comment
  directives that older readers skip: `;%UNITS=MM|INCH` and
  `;%TYPE=DRAFTING|MODEL`. Drafting patterns are paper millimetres and scale
  with the drawing; model patterns are fixed in model millimetres.
- The clip is exact in f64 (even-odd, holes, half-open across each line so a
  line on an edge runs along it on the material side), anchored to a placement
  origin so neighbouring regions line up. Directions come from an exact table
  or a Taylor series, so results match on wasm; a test pins the bits.
- The catalogue is metric and follows DIN 1356-1 practice (masonry, stone,
  concrete plain/reinforced/precast/lightweight, plaster, sealant, metal,
  timber across the grain, wood panels, glass, ground, made ground, sand)
  with ISO 128 general rules: thin lines, 45° where possible, no two lines
  closer than 0.7 mm on paper (density clamps), hatch pen 0.35 mm at 1:50 and
  larger, 0.25 mm below. Pattern names and geometry are our own.
- Not line families, so deferred to M2: insulation (soft and rigid), timber
  along the grain, gravel (cells along a path or scattered), the damp-proof
  layer (a line style). National tables that differ (other EU or market
  conventions) come as remap profiles onto the same materials, not as new
  materials.
- **Rejected:** copying vendor pattern files or descriptions (only their text
  format is common ground); raster tiles (not exact, not measurable).
- **Would reverse:** a profile that needs geometry line families cannot express;
  then M2's cell patterns take it.

## Kernel numeric model (2026-12-11)

- **Decision:** the own kernel (K0 in `crates/math`) works in mm, `f64`, inside a
  model space of ±10 km around the local origin, with a resolution of
  1e-6 mm and a tolerance per entity (no global epsilon). Unbounded
  primitives are parallel when they do not meet inside model space, so no
  angular epsilon exists. Decisions on stored points use exact
  adaptive-precision predicates; decisions on constructed points compare a
  distance with the joined tolerance of the entities. Transcendentals come
  from one pure-Rust implementation, and angles in degrees are reduced
  exactly, so right angles are exact and every target gives the same bits.
  Details: `docs/KERNEL.md`, "Numbers".
- **Evidence:** at 10 km one ulp is 1.9e-9 mm, so the resolution is more
  than 500 ulps above rounding. `crates/math/tests/math/determinism.rs` pins
  the bits of results through sin, cos, atan2 and acos; they are equal on
  aarch64-apple-darwin and wasm32-wasip1, debug and release. The fixture's
  outer area and arch intersections come out of K0 to 1e-6 mm² and exactly.
- **Rejected:** a global epsilon (fails at both small and large scales);
  platform math libraries (differ in the last place between systems);
  a shared vector library (no point/vector distinction, platform `hypot`).
- **Reverses if:** a project needs more than ±10 km in one model; that is a
  second model with its own map conversion, not a larger extent.

## Curves that are neither straight nor round are one arm with a short list inside (F3, 2026-12-23)

- **Decision:** the plane gains one kind of curve, `Free` (in `ludwig-math`, so that areas and the 3D kernel have it too): a piece of an ellipse, by its centre, axes and angle, or a cubic with
  two control points. Both are kept exactly. A smooth curve through points is a chain of cubics whose ends are the points,
  with one direction and one curvature where two meet. A whole ellipse is two halves, as a whole circle is.
- **The parameter** stays linear when a piece is cut, so a place kept by its parameter is found on the piece. It is not
  the share of the length, as it is on a line or an arc.
- **Written once for the list:** a curve is halved into stretches that turn by less than 30 degrees and about keep their
  pace. Nearest points, lengths and meetings are found on those, so a later kind only says its point, its speed, its box
  and its cut.
- **Meetings** are found by one question put to the other curve: how far off is this point, and on which side. A bracket
  is trusted only when the other curve is one connected length near it and runs another way all along, so that they cross
  there once at most; anything else is halved. Looking at more places instead still missed one of two crossings where a
  curve passes close beside itself.
- **What is not of its kind:** an offset is drawn with arcs within 0.01 mm, a fillet with one is refused, and a cubic does
  not go on beyond its ends. In a solid arcs stand for it: "Arcs stand for a smooth curve in a solid", below.
- **By hand and by call** (2026-12-23): Ellipse takes its centre or one end of an axis, that axis's end, then how far it
  goes to the side. Smooth curve takes its points; Enter ends it and its first point closes it. The cubics are spaced by
  the root of the distance between points, so close points make no loops. Trim takes a whole ellipse as it takes a circle.
- **A snap** first asks a curve for a box it never leaves, without a search. Over 10,000 curves, a third of them free,
  that takes a snap from 24.0 to 0.19 ms, 0.48 ms at the 99th percentile; straight and round curves alone take 0.12 ms.
- **In files:** a page has them as cubics, exact for a cubic and within a ten-millionth of its axis for an ellipse. DXF
  has an ellipse as an ellipse and cubics as one spline, both exact.
- **Evidence:** 60,000 random curves a rule against a walk along each: nearest point, length, box, direction and cut.
  20,000 random pairs with lines, circles and each other, against a walk of 500 steps: every hit lies on both within
  the tolerance, none is missed, and either order finds as many. An ellipse of 5 and 3 has the length of its series to
  1e-11 mm.
- **Size:** pad 319,146 to 334,513 B gzip, drafting 517,048 to 534,669, solid 274,611 to 287,692, files 203,274 to
  221,607. The guards go to 344 KiB (900 KiB raw), 544, 288 and 224 KiB; the solid one to 304 KiB with the views at a slant (296,943), and to 320 with
  distances and the STEP writer (314,014).
- **Rejected:** one rational cubic for both: exact, but a cut bends its parameter, and the axes must be dug out of it. Arcs
  with the ellipse kept beside them as a name: snaps and trims would meet the arcs, up to 0.01 mm off.
- **Would reverse:** a file format or a machine that needs one form for all; `Free` can take that form as a further kind.

## The solids leave as one STEP file (K5c, 2026-12-23)

- **Decision:** the whole book leaves as one assembly: a part once, by its name, with an occurrence for each place. Our own writer,
  in the kernel crate, gives text; the page saves it and `ludwig draft step BOOK` prints it. A part without a solid is left out and
  named with its reason.
- **Why:** other programs then count six windows as one window six times, and a face keeps the name of the curve that made it.
- **Rejected:** a file for each part (the places are lost); triangles (no exact surface is left to measure).
- **Left:** colours, roles and properties are not in the file. Reading: the entry below.

## A STEP file is read whole or refused by its line (6.7, 2026-12-31)

- **Decision:** our own reader, in the kernel crate. Each part becomes a body that passes the same check as one we make; the first line
  that is not known, or a part that does not pass, stops the file, by number.
- **Why:** a part that lacks a face, or is mended unseen, would be measured and issued as if it were whole.
- **Rejected:** reading what can be read and leaving gaps; healing beyond the precision the file itself gives.
- **Others' files:** a seam is taken out and a face that goes right round becomes two, for no face of ours meets itself; a ball gets an
  axis clear of its edges. Units come from the file. Checked on 4,000 random cuts against volumes from a formula or the other kernel.
  A part more than 1 in 1,000 off the volume or area its file tells is refused.
- **Left:** fitted curves, and the command (what an opened part is in a book).

## Edges are rounded on the body itself (K5b, 2026-12-23)

- **Decision:** the kernel puts a face in place of the edge and shortens the faces beside it. It does not cut the body with a second one.
- **Why:** a round touches its two faces without crossing them, and that is where a cut between two bodies is least certain. Built in
  place, every new corner follows from the edge, the radius and the two faces, and each face keeps its name.
- **Rejected:** a cut with a shaped rod (touching faces everywhere); a layer in and out again (it rounds every edge or none).
- **Since 6.4 (2026-12-31):** a round may end on a slanting flat face and turn a sharp corner between flat faces: its edge is part of an ellipse there. Three rounds
  meet in a piece of a ball at any corner of three flat faces.
- **Left, refused by name:** edges of balls and rings, edges along a round side, a sharp corner beside a round side, two rounds that run down a third edge
  to different depths, and corners where more than three faces meet.

## A shell and eased rims are values of the part (K5a, K5b, 2026-12-23)

- **Decision:** a part keeps a wall thickness, the ends with no wall, and for each end a round or a cut of its rim. The engine makes
  the part's own solid, hollows it out, eases the rims, and only then joins it with others and splits it.
- **Why:** they follow every change of the drawing, one call changes or removes each, and no edge has to be named: an end is always
  there. All other edges stand on a corner of the outline, where Fillet and Chamfer already draw them. A door cut out of a hollow
  part goes through its walls because the wall comes first.
- **Names:** a face inside a wall is called after the face it runs along, a rim's face after the end and the side it lies between.
- **Rejected:** a list of picked edges on the part. Each would need a name that lives through every change of the outline; it can
  still be added beside this. Easing after the joins: the rim would change with every part that is cut out.
- **Refused before anything is made:** a round where the outline has a sharp corner beside an arc, a rim on a turned part, an open end on a part turned
  all the way round. What only the solid can tell, such as a wall thicker than the part, shows with the part in 3D.

## A corner is stored, a face keeps its plane (K1, 2026-12-21)

- **Decision:** a body stores each vertex's position once, with its tolerance, and each face's plane as its maker gave
  it. A motion moves both. Whether a vertex lies on a plane compares its distance with its tolerance. The faces round
  a vertex are its support; nothing else records it. Vertices nearer than their joined tolerance are a fault that names
  both. An operation that must merge several needs one point within every tolerance, or it refuses.
- **Evidence** (tolerance 1e-6 mm). After 100 motions at 8.5 km a stored corner is 2.5e-8 mm off its planes. All 10,520
  sections of a turned 40-floor tower and of the frame, many exactly at a floor, sill or head, close with the right
  area. In 3,000 cuts one after another, half within three tolerances of a corner, 11 are refused by name and no
  corner leaves its tolerance.
- **Rejected:** corners derived from three planes, with exact signs. Turned planes round to different values, so a cut
  along a cap went wrong in 759 of 10,520 sections until a tolerance merged the planes. Where more than three faces
  meet, as at the peak of a hipped roof, the planes share no point after a turn: two choices of three gave opposite
  sides in 169 of 300 turns. Between nearly parallel faces the derived corner lay up to 50 mm away. Merging corners in
  storage order: the number left depended on the order.
- **Would reverse:** an operation whose decisions on stored corners contradict each other inside the tolerance and
  cannot be refused; then that operation decides on planes, and storage stays.

## A cut is taken just above its plane (K2a, 2026-12-22)

- **Decision:** a section is the solid just above the plane, on the side its normal points to. A corner within its own
  tolerance of the plane counts as below. So a plane through a floor, a sill or a head has one meaning, and a face
  lying on it never appears twice or half. What only touches the plane is no section. The plane turned round gives the
  other side: the cut just below.
- **Evidence:** the frame cut at its base, sill, head and top, from both sides, gives what stands on the plane or hangs
  below it. Two slopes that meet in a corner on the plane part or join by the side taken. Slices between all corner
  heights of 256 turned prisms add up to their volumes.
- **Refused by name:** a plane past two joined corners of unlike tolerance that count as below and above while they lie
  the other way round. A plane that slants through a ring's face, or runs within 1 in 10,000 along a cylinder's axis.
- **With arcs (S1).** An arc with both ends on one side is cut twice or not at all, by the height of its top or lowest
  point. Two cuts nearer than the resolution are one point, so rounding cannot swap them. Edges that leave one corner
  are ordered by where each is a resolution higher up: two arcs may both start out level, and then slopes say nothing.
- **At a corner (S1).** A cut is the corner itself only when it is within the corner's tolerance of it. Near a corner
  where an edge starts out nearly level, height alone would move the cut far sideways: 0.07 mm on an arc of 5 m.
- **Rejected:** deciding each edge by itself, which leaves loops open at a corner on the plane. Moving the plane a
  little, which measures another section than the one asked for.
- **Would reverse:** a drawing rule that needs both sides of the plane at once. Then the caller takes both cuts.

## A solid's edge may be a part of an ellipse (F3b, 2026-12-23)

- **Decision:** an edge is straight, round or a part of an ellipse, and each answers the same questions: nearest point, box, reach,
  crossing, half way. The ellipse is kept by its centre, axis, long half axis and the length of the short one, and bounds flat faces
  and cylinders alone. Seen along the cylinder its angle is the angle round the axis, so unrolled it is one wave that only runs forward.
- **Why:** where an ellipse meets a plane, a cylinder, a cone, a ball or another edge is one equation of the second degree in the
  cosine and sine of that angle, so one solver answers all. Area and volume need no new formula: the wave is a side of the unrolled face.
- **Evidence:** [KERNEL](../KERNEL.md).
- **Price:** the 3D module grows from 354 to 368 KB gzipped; its limit goes from 352 to 376 KiB. Results of round bodies moved in their last bits.
- **Rejected:** arcs or cubics near the ellipse: the two faces would no longer lie on their edge, and the checks would need a looser limit.
- **Left:** two cylinders at an angle, but for equal ones ("Two equal cylinders cross in two ellipses"), and slanting cuts through cones, balls and rings. Their edges need the curve itself.

## An open cut of a cone is kept as cubics (F3b, 2026-12-23)

- **Decision:** a cone cut at a slant gives an ellipse by its own numbers, or a parabola or hyperbola as a chain of cubics through
  points of the curve with its own tangents: exact for a parabola, within 1e-6 mm for a hyperbola.
- **Why:** the 2D side, its snaps, DXF and PDF know cubics already. A conic arm of its own would touch each of them for a curve
  that is seen only in sections.
- **Evidence:** [KERNEL](../KERNEL.md). On a cone 300 wide a hyperbola takes 16 pieces when cut 100 from the axis and 74
  at a ten-thousandth of a mm.
- **Rejected:** one wide limit of a hundredth of a mm for fewer pieces: a dimension taken on the cut would show it.
- **Would reverse:** joins whose edge is such a curve (then the body needs the conic itself), or files that must keep it as one.

## Cones, balls and rings are one surface (K3b, 2026-12-23)

- **Decision:** a turned face lies on a line or an arc, its meridian, carried round an axis. The meridian runs with the solid on
  its left, so no mark says which side is solid. A face is one patch: two circles round the axis and two meridians, or one circle
  and a tip. Its loop is a rectangle in the angle and the way along the meridian. A whole turn is two halves.
- **Why:** where a level or an upright edge meets it is a question about two plane curves, already answered by the 2D rules, and
  one measure serves all, the cylinder too. Three kinds would each need their own check, measure and drawing.
- **Evidence:** [KERNEL](../KERNEL.md).
- **Price:** a cut that would leave a ring in another shape is refused by name; a ball and a cone may have any outline since 6.4. A tip has no angle of its own and is
  treated apart in the loop, the check and the drawing.

## A part says how it is made: its depth or its turn (K3b, 2026-12-23)

- **Decision:** a part has one `how`: the depth it goes, or the straight line it is turned about and by how many degrees, up to
  360 either way. The line is named by its item and span, so it may be drawn for the turn or be a side of the outline. The solid
  follows it as it follows the outline. Revolve is two picks, the outline and then the line, with the degrees typed.
- **Why:** one field with two shapes cannot hold a depth and a turn at once, and lofts and sweeps are further shapes of it. A book
  with depths keeps its bytes. An axis of numbers would stay behind when the drawing moves.
- **Price:** the list of parts gives a turned part no size yet.
- **Evidence:** `crates/engine/tests/engine/turned.rs`, `crates/drafting/tests/drafting/revolve.rs`, `tools/pad-check/revolve.mjs`.
- **Would reverse:** turned parts about a line that no figure holds.

## Where two bodies touch is decided once (S2, 2026-12-23)

- **Decision:** a union, a cut or a common part first decides, with the tolerances, every place where the two bodies
  touch: corners with corners first, then corners with edges and faces, then edges with edges and faces. Each place is one
  node, known by its part of each body. After that places are only sorted: edges and faces are split at the nodes, each
  piece stays or goes by where it lies to the other body, and the pieces of a face are joined again. `Body::new` judges
  the result, and what does not pass is a refusal that names the parts or the place.
- **Why:** the same question asked twice can get two answers, and a body made from both has a hole in it. One answer that
  is wrong gives a result the checks refuse, never a wrong solid.
- **Evidence:** blocks on a grid, whose cells say what must come out: 20,000 random chains each, as drawn and turned up to
  8.5 km out, give the volume of their cells and are refused only when the cells touch in an edge or a corner alone. The
  same moved by up to three millionths of a mm: never a wrong volume. Slanting bodies: |A∪B| + |A∩B| = |A| + |B|. The frame
  cut from a box has the swept one's edges, face by face and by name.
- **Known limit:** one face that would pass a corner twice is refused, though the solid is sound (3 of 21,000 joins).
- **Rejected:** a tiny shift to break ties: flush faces are the usual case in a building, and it leaves slivers there.
  Exact signs on the planes alone: a hipped roof turned by any angle has corners no plane passes exactly.
- **Round faces (S3, 2026-12-23).** The same holds for them: where an arc crosses or just touches an edge or a face is a node. A round
  face is sorted unrolled, where its edges are straight. Pieces that leave a node in one direction are told apart a little farther on, half
  way to the nearer end. Ellipses (F3b) needed nothing else: each contact is still a point. Two round faces at an angle are refused by name.
- **Would reverse:** a contact no point can stand for.

## An edge may be an arc, and no face goes right round (S1, 2026-12-22)

- **Decision:** a body keeps each arc once: its centre, axis and two end vertices, counter-clockwise about the axis. An
  edge is known by its two vertices and its arc, so a chord and its arc, or the two halves of a circle, are two edges.
  A face lies on a plane or on a cylinder, and a loop never goes right round a cylinder: a pin or a hole has two sides.
- **Why:** then every edge has two ends and every face an outline, as flat bodies have. A cylinder face is checked and
  measured unrolled, where its level arcs and upright edges are straight lines.
- **Evidence:** the arched frame measures as its fixture. 20,000 random cases each: turned prisms of lines and arcs
  measure as their profiles; a pin and a box, two upright bodies, and the sides of a wild profile meet exactly where an
  independent search says so.
- **Refused by name:** two cylinders at an angle whose boxes meet, and an arc in the box of a cylinder that lies another
  way (`Unjudged`). They could meet in a loop on their sides that no edge passes. A cut refuses them by name too (S3).
- **Rejected:** a seam, one face whose edge it uses twice: every walk round a loop needs a special case. A closed edge
  without a vertex: the same. Polygons for arcs: every measure is then an estimate.
- **Would reverse:** a face that must stay whole all the way round. The two halves already share their source's ring.

## Topology references are generative names (2026-12-09)

- **Decision:** selections, measurements and dimensions refer to a face by
  what generated it (`outer.<segment>`, `opening<id>.<side>`, `cap.start`,
  `cap.end`), an edge by its two faces, never by kernel enumeration order.
  **Amended 2026-12-19 (V51.7).** An adjacent face pair or a carrier surface alone can match several
  outputs. Require generating spans, bounded intervals and orientation where necessary. Preserve recorded
  splits and merges. [Identity contract](../ARCHITECTURE.md).
- **Evidence:** generic naming for sweeps (Capoyleas, Chen, Hoffmann 1994/96);
  production systems treat entity IDs as transient. `crates/cli/tests/cli/engine_occt.rs`
  `generative_names_survive_edits`: all 10 faces and 24 edges of the fixture
  get unique names, which follow the faces through a width edit, an opening
  edit and undo. Notes: `lab/research/picking-and-naming/`.
- **Counterexample.** Two openings sharing heads and sills defeat the preview's carrier match. Repeat
  this fixture at each kernel switch. Return unresolved when provenance cannot uniquely identify a target.
  **Closed 2026-12-22 (K2a)** on our own kernel, which says what made each face. The comparison kernels still match
  by surface and report such faces as ambiguous.
  Revisit the naming scheme when a new operation cannot express its history through the adapter.

## A corner between two great circles stays (X20, 2026-12-24)

- After a join, two pieces of an edge that run on along one curve become one again. Two arcs did so when their centres agreed. On a ball
  the equator and a meridian have one centre and are two circles, so a corner between them was lost and the arc left its ends.
- Now the arc made must pass the corner and the middle of the other piece, as an ellipse's already had to. The case found is refused still, for
  a face with more than four sides on a ball, which is a known limit (`a_corner_between_two_great_circles_stays`).
- **Would reverse:** nothing known. The hunt after it found two older refusals, X21 and X22, below.

## Parts a hair apart touch, where a join else has no answer (X19, 2026-12-24)

- Two parts touch when they are no farther apart than their tolerances together, 2 millionths of a mm as a rule. Where a join ends in a face
  without a side, or in a body whose parts lie nearer than that, it looks once more and takes parts up to 0.00001 mm farther
  apart as touching. The body made says so: its corner there is that loose. Every check of a body still judges it.
- A corner at any distance from a pin, 0.1 millionth of a mm to 0.1 mm, inside or outside, joins. Cut away within that hair, it may leave a body that
  touches itself in a line or a point: that is no solid, and is refused as such.
- **Rejected:** a narrow piece that takes the side of its neighbours (the plan's first idea, tried): the side was found, but the sliver itself
  is thinner than a body can hold, so the join was refused one step later. A looser tolerance for every join: it would close real gaps.
- **Would reverse:** a model at true size with parts meant to stand less than 0.00001 mm apart.

## Faces that cross at a small angle (X21 and X22, 2026-12-25)

- **Round one axis (X21).** A ball and a ring that bite 0.001 mm into each other were refused as touching twice. The check looked for a second
  meeting at a guessed place, half way between two corners or right across from them. One guess fell 0.00004 mm beside the common
  edge, where surfaces that cross at two degrees are both within tolerance. Two such surfaces meet in whole circles that are known,
  so now only places on those are asked, and only on a circle that both corners stand on: 40,000 random joins found the case where they stand on two.
- **Two flat faces (X22).** Where they cross at a hundredth of a degree near an edge of each, a strip of one lies within the other's tolerance and
  has no side. When a join finds no side for it, not even with a hair more, the strip counts as lying in the other face,
  the same way round or the opposite. The body's own check still judges what is made.
- **Known limit.** Nearer than 0.0001 degrees two half spaces join, or are refused by name, by how the corners fall.
- **Would reverse:** a join that comes out with a wrong volume: the random tests ask for the sum of union and common in each.

## Arcs stand for a smooth curve in a solid (B6, 2026-12-30)

- An outline, a hole or a path with a part of an ellipse or a cubic is made into arcs just before its solid is made, within 0.01 mm of the
  curve and running on from each other as smoothly as it does. An offset does the same already. The book keeps the curve itself.
- **Why:** every operation of a solid knows arcs: openings, joins, shells, rims, turned outlines, sweeps, STEP. An exact side for such a
  curve would have to be taught to each of them, and each pair of surfaces would need its own meeting. A building is not built to 0.01 mm.
- **To a person it is one curve.** Its faces carry the one name of the drawn curve, so a face picks whole; a view shows no line between them
  and joins the pieces of its foot and head; a hand finds no corner and no centre there. A plan cut shows the arcs.
- An ellipse is parted at the same angles in any piece of it, so two solids that follow one ellipse lie on the same arcs and touch.
- **Known limits:** an area or a volume is that of the arcs, some ten-thousandths of a percent off. Where an arc's centre would lie outside
  model space a straight piece stands in, and the side turns there by up to 0.002 degrees; a view takes that as smooth.
- **Rejected:** short straight pieces, which show as facets and shade as such; an exact ruled side for each kind of curve, above.
- **Would reverse:** a use that needs the exact curve on a solid, such as a tool path. No file changes then: only the solid is made anew.

## Two equal cylinders cross in two ellipses (6.5, 2026-12-31)

- **Decision:** two cylinders as wide as each other, whose axes meet, are cut in the two planes that halve the angles between the axes.
  The edge is the part of an ellipse we have; nothing new is stored. Whether two are equal and their axes meet is asked with
  the tolerance of the two faces, once: others that slant to each other are refused by name as before.
- **Where the two ellipses cross each other** the bodies touch, on the line square to both axes. No edge need pass there, so the join makes a
  corner there itself, and the check of a body looks at those two places too.
- **Near such a place** both surfaces lie within the tolerance of each other for some hundredths of a mm, and neither a distance nor a ray tells a
  side. The two planes do: a point of one cylinder is within the other when it lies between them. An edge meets the other cylinder where it meets a plane.
- **One without the other**, when it goes right through, is two pieces that touch in two points: refused, as that is no solid.
- **Evidence:** volume in common 16 r³ / (3 sin a) and its area, unions, pipes bored through, a groin of two vaults; 9,000 random pairs, and 1,500
  whose seam passes the touching place by 1e-8 to 10 degrees, where one pair in 1,500 is refused by name.
- **A body grows evenly:** its ellipses stay in their planes. A corner on a seam now stays in the seam's plane, so the seam stays straight.
- **Would reverse:** the fitted edge (6.11) for unequal ones; equal ones stay exact.

## A ball's face has any outline of circles (6.4, 2026-12-31)

- **Decision:** a flat face or another ball cuts a ball in a circle, whichever way it lies, and a circle is an edge we have: nothing new is stored. In
  the ball's own coordinates such a circle is a wave, as an ellipse is on an unrolled cylinder, and the same code splits and winds it.
- **A wave runs one way only** between the two places where the circle turns back round the ball's axis. There the join makes a corner itself, and the
  check of a body looks at those places too, as at those where equal cylinders touch.
- **Measured by the edges alone:** the area is what bends and corners leave of a whole turn (Gauss and Bonnet), the volume and its middle are integrals along
  the edges. No mesh, no sum over the face.
- **Drawn** from a projection that keeps circles circles: cut up there by the outline, then the longest side near by is halved until all are short enough.
  The corners lie evenly: a fifth of the triangles of halving all long sides at once (218,000 for 1,107,000 on one large ball), and no pole shows.
- **The pole.** A circle through the pole has no wave there. A whole ball is turned about its middle first, so its seam lies elsewhere. A ball that is already cut
  is refused by name when a face passes its pole within 0.0001 mm.
- **Evidence:** caps, a dome over a square room and two balls against their formulas; 12,000 random blocks and 12,000 chains of up to four cuts,
  their volumes, sections, seen lines and drawings.
- **Left:** a cylinder beside a ball's middle needs the fitted edge (6.11).
- **Would reverse:** nothing in the file knows of it. A ring's face with any outline needs another way, as its circles are few.

## A cone cut at a slant has edges that are ellipses (6.4, 2026-12-31)

- **Decision:** a flat face that leans less than a cone's side cuts it right round in one ellipse, an edge we have: nothing new is stored. Unrolled, the ellipse is a
  wave that runs one way, and the cone's lines to its tip stay straight, so the cylinder's drawing serves the cone. Area, volume and middle come from the edges alone.
- **Refused by name:** a face along the side or steeper cuts an open curve, which waits for the fitted edge (6.11); one within a ten-thousandth of that counts as such.
- **A short step along an ellipse** was found by crossing it with a small ball. Rounding could lose the near place and take one across the ellipse, in cut
  cylinders too. Now two places are twice the sine of half their angle apart, times the speed half way, which only grows up to the tightest bend.
- **Evidence:** tips and stumps against the formula of a cone over an ellipse, a tapered chimney through two slopes against an integral; 20,000 random pairs of
  cuts, with volumes, points, sections and drawings, and 4,000 seen from anywhere; the independent kernel reads the files back.
- **Would reverse:** nothing in the file knows of it.
