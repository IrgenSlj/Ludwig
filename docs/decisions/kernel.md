# Decisions: kernel, base maths and materials

The kernel and its provenance, the base maths (K0), the numeric model, topology names and drawing
materials. The index is [DECISIONS.md](../DECISIONS.md).

## A reflection belongs to a place of a part (V358, 2026-12-29)

A left and a right wall share one outline and openings. Keep each place's plane right-handed: to mirror a place, reverse its local x axis
and keep its depth direction. A change to the part then reaches both walls, and each keeps its place number and face names.

The first place determines where a cutter acts. When the next place takes over, carry the cutter through the change of axes too. A cut through
a reflected place reverses its edge order, keeping the outside and holes wound as before. The off-centre door wall in
`engine/tests/engine/floor_plans.rs` checks both hands.

## G7, one way to write a curve between 2D and 3D: its receipt (V155, 2026-12-24)

- **Done:** a solid's outline is made of the 2D kernel's own curves (`plane::curve::Curve`), so a drawn path hands them over as they are.
  The second line and arc (`Curve2`), `SeenCourse` (now the maths' `Span`) and `EdgeKind` (now the seam's `CurveKind`) are gone.
- **New below:** `plane/src/gap.rs`, how far two curves are apart, held against a search of 3,000 random pairs.
- **Two forms kept, with the reason:** `math`'s `Span` is how a loop goes on, and `plane::path::Span` the same with the end it comes to.
  Only the elevation goes from one to the other, and paths are saved and sent to the page from the second.
- **What it opens:** a curve of a new kind (K6), or a profile with an ellipse in it, is added in one place and refused by name until a solid
  can take it. `crates/qualify/tests/qualify/curves.rs` lists every type about a centre.
- **Speed:** an outline of 1,000 sides is made in 1.1 ms (5.0 before).

## Accepted: kernel provenance

- **Rule:** reference kernels may be read to understand algorithms, data models and failure modes. Each is summarised in our own words in the
  ignored `lab/kernel/`, citing the paper or book. Code is written from that note and the paper: never with a source file open, never by
  line-by-line translation, and with no code, comments or identifiers carried over.
- **Why:** code translated from a copyleft source is a derived work, and only ideas and algorithms are free to reuse. The rule also forces
  understanding over transcription.
- **Oracles:** other kernels run only as black-box test oracles that compare exact numbers on shared fixtures.

## Accepted direction: modeling kernel

- **Status:** our own Rust kernel, built in stages ([KERNEL](../KERNEL.md)). Comparison backends are temporary (owner, 2026-12-18). Each
  capability earns its place through independent tests ([retirement criteria](../KERNEL.md#retiring-the-comparison-backends)).
- **Fixture:** `fixtures/modeling/frame-detail.md`.
- **Evidence required:** the kernel's checks (`docs/KERNEL.md`), run twice with identical numbers.
- **Recorded tradeoffs:** license and redistribution obligations, import fidelity, near-coincident cuts, open shells, section curves,
  peak memory, incremental meshing, build and packaging cost.

## The 2D kernel is a crate on K0 (D1, 2026-12-13)

- **Decision:** the 2D kernel is `crates/plane` (`ludwig-plane`), on `ludwig-math` alone: exact segments, arcs and circles in model mm, hits,
  snaps, regions and constructions, each 2D command a pure function (`docs/PLANE.md`). It sits beside the sketchbook and material, outside the
  B-rep kernel's stages: their planar work calls it, never the reverse.
- **Representation:**
  - a segment by its two ends; an arc by its centre, both ends and its sense, with the radius taken from the start and the end on that
    circle within the tolerance; a circle by centre and radius;
  - ends are stored and returned exactly, so neighbours share them bit for bit;
  - a segment's or arc's parameter is the fraction of its length; a circle's is its angle in turns;
  - each function takes the caller's `Tol`; curves store none until the arrangement needs per-entity tolerances.
- **Criteria:** the same bits on native and wasm; no new dependency; the pad can link it without the B-rep kernel; each command testable
  alone against closed forms and the oracle.
- **Evidence:** `crates/plane/tests/plane/determinism.rs` pins the bits, equal on native and wasm. Research: `lab/research/kernel-2d/`.
- **Rejected:** the 2D work inside the sketchbook (Ludwig's 2D needs it without the pad's tools and model); inside K0 (K0 stays the
  closed-form numeric base, with no validated curves); curves kept as polylines (areas, offsets and fillets need the exact arcs);
  an arc's parameter by angle (one meaning of `t` for every bounded curve).
- **Would reverse:** the pad's budget unable to hold the crate's share when it links it (D2, step 2.3); then the pad keeps its own sketch
  lines and Ludwig's 2D tools load as a second module.

## K0 is the base maths; sketch and material values are typed (2026-12-12)

- **Decision:** K0 is the bottom crate `crates/math` (`ludwig-math`). Material and sketchbook depend on it, never on the B-rep kernel; K1 onward
  is `crates/kernel` on top. One set of values (`Point2`, `Vec2`, `Dir2`, `Point3`, `Vec3`), one angle module (`math::angle`), one polygon area
  and even-odd test serve every crate. `geometry` and `engine` stay on their vector library until K2.
- **Type rules:**
  - a position is a `Point2`; an offset, extent or size is a `Vec2`; a computed unit direction is a `Dir2`;
  - a stored "unit" vector that is checked only to a tolerance (a template axis, a desk pose, a view turn) stays a `Vec2` in the record and
    becomes a `Dir2` where it is read, so files keep their bytes and nothing is normalised again on read;
  - no conversions from bare arrays: points are built with `Point2::new`.
- **Criteria:** one meaning per type (a point is not an offset); the same bits on native and wasm; files and pinned bits unchanged; the pad
  inside its budget; the crates the kernel stages grow into already in place.
- **Evidence:** wire, outline, hatch and determinism bits unchanged on native and wasm, without a re-pin. The pad grew 2.4 KB gzip: `atan2`
  is K0's, through the shared pure-Rust maths library, and lengths are scaled so huge or tiny vectors neither overflow nor underflow.
- **Rejected:** the pad's own arctangent beside math's (two answers to one question); the sketchbook on the B-rep kernel crate (it needs
  values, not topology); persisted vectors converted to directions on the wire (changes bytes for no gain).
- **Would reverse:** the pad's budget needing the 2.4 KB back; then the angle readouts (the only callers of `atan2` in the pad) move to a
  turn count with no arctangent, not to a second implementation.

## Materials crate, M1: section hatches as line families (2026-12-12)

- **Decision:** `crates/material` holds drawing materials, first section hatches. A pattern is a list of line families (angle, origin, shift
  along the line, pitch, dash list with 0 a dot); none means solid. It reads and writes the common hatch-pattern text format, with two comment
  directives that older readers skip: `;%UNITS=MM|INCH` and `;%TYPE=DRAFTING|MODEL`. Drafting patterns are paper mm and scale with the
  drawing; model patterns are fixed in model mm.
- The clip is exact in f64 (even-odd, holes, half-open across each line so a line on an edge runs along it on the material side), anchored to
  a placement origin so neighbouring regions line up. Directions come from an exact table or a Taylor series, so results match on wasm.
- The catalogue is metric and follows DIN 1356-1 practice with ISO 128 general rules: thin lines, 45° where possible, no two lines closer
  than 0.7 mm on paper (density clamps), hatch pen 0.35 mm at 1:50 and larger, 0.25 mm below. Pattern names and geometry are our own.
- Not line families, so deferred to M2: insulation (soft and rigid), timber along the grain, gravel (cells along a path or scattered), the
  damp-proof layer (a line style). National tables that differ come as remap profiles onto the same materials, not as new materials.
- **Rejected:** copying vendor pattern files or descriptions (only their text format is common ground); raster tiles (not exact, not measurable).
- **Would reverse:** a profile that needs geometry line families cannot express; then M2's cell patterns take it.

## Kernel numeric model (2026-12-11)

- **Decision:** the own kernel (K0, `crates/math`) works in mm, `f64`, in a model space of ±10 km around the local origin, with resolution
  1e-6 mm and a tolerance per entity (no global epsilon). Unbounded primitives are parallel when they do not meet inside model space, so no
  angular epsilon exists. Stored points are decided by exact adaptive-precision predicates; constructed points by a distance against the joined
  tolerance. Transcendentals come from one pure-Rust implementation and degrees are reduced exactly: right angles are exact, every target gives
  the same bits. Details: `docs/KERNEL.md`, "Numbers".
- **Evidence:** at 10 km the resolution is more than 500 ulps above rounding. `crates/math/tests/math/determinism.rs` pins the bits, equal
  on native and wasm.
- **Rejected:** a global epsilon (fails at both small and large scales); platform math libraries (differ in the last place between systems);
  a shared vector library (no point/vector distinction, platform `hypot`).
- **Reverses if:** a project needs more than ±10 km in one model; that is a second model with its own map conversion, not a larger extent.

## Curves that are neither straight nor round are one arm with a short list inside (F3, 2026-12-23)

- **Decision:** the plane gains one kind of curve, `Free` (in `ludwig-math`, so that areas and the 3D kernel have it too): a piece of an
  ellipse, by its centre, axes and angle, or a cubic with two control points. Both are kept exactly. A smooth curve through points is a chain
  of cubics whose ends are the points, with one direction and one curvature where two meet. A whole ellipse is two halves, like a whole circle.
- **The parameter** stays linear when a piece is cut, so a place kept by its parameter is found on the piece. It is not the share of the
  length, as it is on a line or an arc.
- **Written once for the list:** a curve is halved into stretches that turn by less than 30 degrees and about keep their pace. Nearest points,
  lengths and meetings are found on those, so a later kind only says its point, its speed, its box and its cut.
- **Meetings** are found by asking the other curve how far off a point is, and on which side. A bracket is trusted only when the other curve is
  one connected length near it and runs another way all along (they cross once at most); else it is halved. Looking at more places instead
  still missed crossings where a curve passes close beside itself.
- **What is not of its kind:** an offset is drawn with arcs within 0.01 mm, a fillet with one is refused, and a cubic does not go on beyond
  its ends. In a solid arcs stand for it: "Arcs stand for a smooth curve in a solid", below.
- **By hand and by call:** Ellipse takes its centre or one end of an axis, that axis's end, then how far it goes to the side. Smooth curve
  takes its points; Enter ends it and its first point closes it. The cubics are spaced by the root of the distance between points, so close
  points make no loops. Trim takes a whole ellipse as it takes a circle.
- **A snap** first asks a curve for a box it never leaves, without a search: 0.19 ms a snap over 10,000 curves.
- **In files:** a page has them as cubics, exact for a cubic and within a ten-millionth of its axis for an ellipse. DXF has an ellipse as an
  ellipse and cubics as one spline, both exact.
- **Evidence:** random curves and pairs against a walk along each; every hit lies on both within the tolerance and none is missed.
- **Size:** the guards went to 344 KiB (900 KiB raw), 544, 288 and 224 KiB; the solid one to 304, then 320 with distances and the STEP writer.
- **Rejected:** one rational cubic for both: exact, but a cut bends its parameter, and the axes must be dug out of it. Arcs with the ellipse
  kept beside them as a name: snaps and trims would meet the arcs, up to 0.01 mm off.
- **Would reverse:** a file format or a machine that needs one form for all; `Free` can take that form as a further kind.

## The solids leave as one STEP file (K5c, 2026-12-23)

- **Decision:** the whole book leaves as one assembly: a part once, by its name, with an occurrence for each place. Our own writer, in the
  kernel crate, gives text; the page saves it and `ludwig draft step BOOK` prints it. A part without a solid is left out and named with its reason.
- **Why:** other programs then count six windows as one window six times, and a face keeps the name of the curve that made it.
- **Rejected:** a file for each part (the places are lost); triangles (no exact surface is left to measure).
- **Left:** colours, roles and properties are not in the file. Reading: the entry below.

## A STEP file is read whole or refused by its line (6.7, 2026-12-31)

- **Decision:** our own reader, in the kernel crate. Each part becomes a body that passes our usual check; the first unknown line, or a part
  that fails, stops the file, by number.
- **Why:** a part that lacks a face, or is mended unseen, would be measured and issued as if it were whole.
- **Rejected:** reading what can be read and leaving gaps; healing beyond the precision the file itself gives.
- **Others' files:** a seam is taken out and a face that goes right round becomes two, for no face of ours meets itself; a ball gets an axis
  clear of its edges. Units come from the file. Checked on random cuts against a formula or the other kernel.
  A part more than 1 in 1,000 off the volume or area its file tells is refused.
- **Fitted curves (2027-01-02):** a spline without weights up to the third degree comes over as it is, point for point; any other spline,
  a parabola and a hyperbola become cubics within half the resolution. An edge that closes on itself is halved, and one that turns back
  round its face's axis is parted there, for an edge of ours runs one way. A curve may lie as far off its faces as the file says of itself.
- **Left:** fitted surfaces, for the kernel has none, and the command (what an opened part is in a book).

## Edges are rounded on the body itself (K5b, 2026-12-23)

- **Decision:** the kernel puts a face in place of the edge and shortens the faces beside it. It does not cut the body with a second one.
- **Why:** a round touches its two faces without crossing them, and that is where a cut between two bodies is least certain. Built in place,
  every new corner follows from the edge, the radius and the two faces, and each face keeps its name.
- **Rejected:** a cut with a shaped rod (touching faces everywhere); a layer in and out again (it rounds every edge or none).
- **Since 6.4:** a round may end on a slanting flat face and turn a sharp corner between flat faces: its edge is part of an ellipse there.
  Three rounds meet in a piece of a ball at any corner of three flat faces.
- **Left, refused by name:** edges of balls and rings, edges along a round side, a sharp corner beside a round side, two rounds that run down
  a third edge to different depths, and corners where more than three faces meet.

## A shell and eased rims are values of the part (K5a, K5b, 2026-12-23)

- **Decision:** a part keeps a wall thickness, the ends with no wall, and per end a rim round or cut. The engine makes the part's solid, hollows
  it, eases the rims, and only then joins and splits it.
- **Why:** they follow every change of the drawing, one call changes or removes each, and no edge has to be named: an end is always there.
  All other edges stand on a corner of the outline, where Fillet and Chamfer already draw them. A door cut out of a hollow part goes through
  its walls because the wall comes first.
- **Names:** a face inside a wall is called after the face it runs along, a rim's face after the end and the side it lies between.
- **Rejected:** a list of picked edges on the part (each would need a name that lives through every change of the outline; it can still be
  added beside this). Easing after the joins: the rim would change with every part that is cut out.
- **Refused before anything is made:** a round where the outline has a sharp corner beside an arc, a rim on a turned part, an open end on a
  part turned all the way round. What only the solid can tell, such as a wall thicker than the part, shows with the part in 3D.

## A corner is stored, a face keeps its plane (K1, 2026-12-21)

- **Decision:** a body stores each vertex's position once, with its tolerance, and each face's plane as its maker gave it. A motion moves both.
  Whether a vertex lies on a plane compares its distance with its tolerance. The faces round a vertex are its support; nothing else records it.
  Vertices nearer than their joined tolerance are a fault that names both. An operation that must merge several needs one point within every
  tolerance, or it refuses.
- **Evidence** (tolerance 1e-6 mm): after 100 motions at 8.5 km a stored corner is 2.5e-8 mm off its planes; in 3,000 cuts one after
  another, half within three tolerances of a corner, no corner leaves its tolerance.
- **Rejected:** corners derived from three planes, with exact signs: turned planes round to different values, so cuts along a cap went wrong
  until a tolerance merged the planes; where more than three faces meet (the peak of a hipped roof) the planes share no point after a turn;
  between nearly parallel faces the derived corner lay up to 50 mm away. Merging corners in storage order: the number left depended on the order.
- **Would reverse:** an operation whose decisions on stored corners contradict each other inside the tolerance and cannot be refused; then
  that operation decides on planes, and storage stays.

## A cut is taken just above its plane (K2a, 2026-12-22)

- **Decision:** a section is the solid just above the plane (the side of its normal). A corner within its tolerance of the plane counts as
  below. So a plane through a floor, sill or head has one meaning, and a face on it never appears twice or half. What only touches is no
  section. The turned plane gives the cut just below.
- **Evidence:** cuts of the frame from both sides, and slices of random turned prisms that add up to their volumes.
- **Refused by name:** a plane past two joined corners of unlike tolerance that count as below and above while they lie the other way round.
  A plane that slants through a ring's face, or runs within 1 in 10,000 along a cylinder's axis.
- **With arcs (S1).** An arc with both ends on one side is cut twice or not at all, by the height of its top or lowest point. Two cuts nearer
  than the resolution are one point, so rounding cannot swap them. Edges that leave one corner are ordered by where each is a resolution
  higher up: two arcs may both start out level, and then slopes say nothing.
- **At a corner (S1).** A cut is the corner itself only when it is within the corner's tolerance of it. Near a corner where an edge starts out
  nearly level, height alone would move the cut far sideways: 0.07 mm on an arc of 5 m.
- **Rejected:** deciding each edge by itself, which leaves loops open at a corner on the plane. Moving the plane a little, which measures
  another section than the one asked for.
- **Would reverse:** a drawing rule that needs both sides of the plane at once. Then the caller takes both cuts.

## A solid's edge may be a part of an ellipse (F3b, 2026-12-23)

- **Decision:** an edge is straight, round or a part of an ellipse, and each answers the same questions: nearest point, box, reach, crossing,
  half way. The ellipse is kept by its centre, axis, long half axis and the length of the short one, and bounds flat faces and cylinders
  alone. Seen along the cylinder its angle is the angle round the axis, so unrolled it is one wave that only runs forward.
- **Why:** where an ellipse meets a plane, a cylinder, a cone, a ball or another edge is one equation of the second degree in the cosine and
  sine of that angle, so one solver answers all. Area and volume need no new formula: the wave is a side of the unrolled face.
- **Evidence:** [KERNEL](../KERNEL.md).
- **Price:** the 3D module grew by 14 KB gzipped; its limit went from 352 to 376 KiB. Results of round bodies moved in their last bits.
- **Rejected:** arcs or cubics near the ellipse: the two faces would no longer lie on their edge, and the checks would need a looser limit.
- **Left:** two cylinders at an angle, but for equal ones ("Two equal cylinders cross in two ellipses"), and slanting cuts through cones,
  balls and rings. Their edges need the curve itself.

## An open cut of a cone is kept as cubics (F3b, 2026-12-23)

- **Decision:** a cone cut at a slant gives an ellipse by its own numbers, or a parabola or hyperbola as a chain of cubics through points of
  the curve with its own tangents: exact for a parabola, within 1e-6 mm for a hyperbola.
- **Why:** the 2D side, its snaps, DXF and PDF know cubics already. A conic arm of its own would touch each of them for a curve that is seen
  only in sections.
- **Evidence:** [KERNEL](../KERNEL.md).
- **Rejected:** one wide limit of a hundredth of a mm for fewer pieces: a dimension taken on the cut would show it.
- **Would reverse:** joins whose edge is such a curve (then the body needs the conic itself), or files that must keep it as one.

## Cones, balls and rings are one surface (K3b, 2026-12-23)

- **Decision:** a turned face lies on a line or an arc, its meridian, carried round an axis. The meridian runs with the solid on its left, so
  no mark says which side is solid. A face is one patch: two circles round the axis and two meridians, or one circle and a tip. Its loop is a
  rectangle in the angle and the way along the meridian. A whole turn is two halves.
- **Why:** where a level or an upright edge meets it is a question about two plane curves, already answered by the 2D rules, and one measure
  serves all, the cylinder too. Three kinds would each need their own check, measure and drawing.
- **Evidence:** [KERNEL](../KERNEL.md).
- **Price:** a cut that would leave a ring in another shape is refused by name; a ball and a cone may have any outline since 6.4. A tip has no
  angle of its own and is treated apart in the loop, the check and the drawing.

## A part says how it is made: its depth or its turn (K3b, 2026-12-23)

- **Decision:** a part has one `how`: the depth it goes, or the straight line it is turned about and by how many degrees, up to 360 either way.
  The line is named by its item and span, so it may be drawn for the turn or be a side of the outline. The solid follows it as it follows the
  outline. Revolve is two picks, the outline and then the line, with the degrees typed.
- **Why:** one field with two shapes cannot hold a depth and a turn at once, and lofts and sweeps are further shapes of it. A book with depths
  keeps its bytes. An axis of numbers would stay behind when the drawing moves.
- **Price:** the list of parts gives a turned part no size yet.
- **Evidence:** `crates/engine/tests/engine/turned.rs`, `crates/drafting/tests/drafting/revolve.rs`, `tools/pad-check/revolve.mjs`.
- **Would reverse:** turned parts about a line that no figure holds.

## Where two bodies touch is decided once (S2, 2026-12-23)

- **Decision:** a union, cut or common part first decides, with the tolerances, every place where the bodies touch: corners with corners, then
  corners with edges and faces, then edges with edges and faces. Each place is one node, known by its part of each body. After that, places are
  only sorted: edges and faces split at the nodes, each piece stays or goes by where it lies to the other body, and face pieces are rejoined.
  `Body::new` judges the result; what fails is refused, naming the parts or place.
- **Why:** the same question asked twice can get two answers, and a body made from both has a hole in it. One answer that is wrong gives a
  result the checks refuse, never a wrong solid.
- **Evidence:** random chains of grid blocks and slanting bodies, turned and far out: never a wrong volume.
- **Known limit:** one face that would pass a corner twice is refused, though the solid is sound (3 of 21,000 joins). Grid blocks that
  touch in an edge or a corner alone are refused.
- **Rejected:** a tiny shift to break ties: flush faces are the usual case in a building, and it leaves slivers there. Exact signs on the
  planes alone: a hipped roof turned by any angle has corners no plane passes exactly.
- **Round faces (S3).** The same holds for them: where an arc crosses or just touches an edge or a face is a node. A round face is sorted
  unrolled, where its edges are straight. Pieces that leave a node in one direction are told apart a little farther on, half way to the nearer
  end. Ellipses (F3b) needed nothing else: each contact is still a point. Two round faces at an angle are refused by name.
- **Would reverse:** a contact no point can stand for.

## An edge may be an arc, and no face goes right round (S1, 2026-12-22)

- **Decision:** a body keeps each arc once: its centre, axis and two end vertices, counter-clockwise about the axis. An edge is known by its
  two vertices and its arc, so a chord and its arc, or the two halves of a circle, are two edges. A face lies on a plane or on a cylinder, and
  a loop never goes right round a cylinder: a pin or a hole has two sides.
- **Why:** then every edge has two ends and every face an outline, as flat bodies have. A cylinder face is checked and measured unrolled,
  where its level arcs and upright edges are straight lines.
- **Evidence:** the arched frame measures as its fixture; random cases agree with their profiles and an independent search.
- **Refused by name:** two cylinders at an angle whose boxes meet, and an arc in the box of a cylinder that lies another way (`Unjudged`).
  They could meet in a loop on their sides that no edge passes. A cut refuses them by name too (S3).
- **Rejected:** a seam, one face whose edge it uses twice: every walk round a loop needs a special case. A closed edge without a vertex: the
  same. Polygons for arcs: every measure is then an estimate.
- **Would reverse:** a face that must stay whole all the way round. The two halves already share their source's ring.

## Topology references are generative names (2026-12-09)

- **Decision:** selections, measurements and dimensions refer to a face by what generated it (`outer.<segment>`, `opening<id>.<side>`,
  `cap.start`, `cap.end`), an edge by its two faces, never by kernel enumeration order.
  **Amended 2026-12-19 (V51.7).** An adjacent face pair or a carrier surface alone can match several outputs. Require generating spans,
  bounded intervals and orientation where necessary. Preserve recorded splits and merges. [Identity contract](../ARCHITECTURE.md).
- **Evidence:** generic naming for sweeps (Capoyleas, Chen, Hoffmann 1994/96); production systems treat entity IDs as transient.
  `generative_names_survive_edits` in `crates/cli/tests/cli/engine_occt.rs`. Notes: `lab/research/picking-and-naming/`.
- **Counterexample.** Two openings sharing heads and sills defeat the preview's carrier match. Repeat this fixture at each kernel switch.
  Return unresolved when provenance cannot uniquely identify a target.
  **Closed 2026-12-22 (K2a)** on our own kernel, which says what made each face. The comparison kernels still match by surface and report
  such faces as ambiguous.
  Revisit the naming scheme when a new operation cannot express its history through the adapter.

## A corner between two great circles stays (X20, 2026-12-24)

- After a join, two pieces of an edge along one curve become one. Arcs did so when centres agreed, but a ball's equator and meridian share a
  centre and are two circles: the corner between them was lost.
- Now the arc made must pass the corner and the middle of the other piece, as an ellipse's already had to. The case found is still refused, for
  a face with more than four sides on a ball, which is a known limit (`a_corner_between_two_great_circles_stays`).
- **Would reverse:** nothing known. The hunt after it found two older refusals, X21 and X22, below.

## Parts a hair apart touch, where a join else has no answer (X19, 2026-12-24)

- Two parts touch when no farther apart than their tolerances together (2 millionths of a mm as a rule). Where a join ends in a face without a
  side, or a body whose parts lie nearer than that, it looks once more, taking parts up to 0.00001 mm apart as touching. The body's corner there
  says it is that loose, and every body check still judges it.
- A corner at any distance from a pin, 0.1 millionth of a mm to 0.1 mm, inside or outside, joins. Cut away within that hair, it may leave a
  body that touches itself in a line or a point: that is no solid, and is refused as such.
- **Rejected:** a narrow piece that takes the side of its neighbours (tried): the side was found, but the sliver itself is thinner than a body
  can hold, so the join was refused one step later. A looser tolerance for every join: it would close real gaps.
- **Would reverse:** a model at true size with parts meant to stand less than 0.00001 mm apart.

## Faces that cross at a small angle (X21 and X22, 2026-12-25)

- **Round one axis (X21).** A ball and a ring that bite 0.001 mm into each other were refused as touching twice: the check guessed a place for
  a second meeting, and a guess fell beside the common edge, where surfaces crossing at two degrees are both within tolerance. Two such
  surfaces meet in whole circles that are known, so now only places on those are asked, and only on a circle that both corners stand on
  (the corners may stand on two).
- **Two flat faces (X22).** Where they cross at a hundredth of a degree near an edge of each, a strip of one lies within the other's tolerance
  and has no side. When a join finds no side for it, not even with a hair more, the strip counts as lying in the other face, the same way
  round or the opposite. The body's own check still judges what is made.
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

- **Decision:** two cylinders as wide as each other, whose axes meet, are cut in the two planes that halve the angles between the axes. The
  edge is the part of an ellipse we have; nothing new is stored. Whether two are equal and their axes meet is asked with the tolerance of the
  two faces, once: others that slant to each other are refused by name as before.
- **Where the two ellipses cross each other** the bodies touch, on the line square to both axes. No edge need pass there, so the join makes a
  corner there itself, and the check of a body looks at those two places too.
- **Near such a place** both surfaces lie within the tolerance of each other for some hundredths of a mm, and neither a distance nor a ray
  tells a side. The two planes do: a point of one cylinder is within the other when it lies between them. An edge meets the other cylinder
  where it meets a plane.
- **One without the other**, when it goes right through, is two pieces that touch in two points: refused, as that is no solid.
- **Evidence:** closed-form volume and area, and random pairs; one of 1,500 whose seam passes the touching place closely is refused by name.
- **A body grows evenly:** its ellipses stay in their planes. A corner on a seam now stays in the seam's plane, so the seam stays straight.
- **Would reverse:** the fitted edge (6.11) for unequal ones; equal ones stay exact.

## A ball's face has any outline of circles (6.4, 2026-12-31)

- **Decision:** a flat face or ball cuts a ball in a circle, an edge we have: nothing new is stored. In the ball's coordinates it is a wave,
  like an ellipse on an unrolled cylinder, split and wound by the same code.
- **A wave runs one way only** between the two places where the circle turns back round the ball's axis. There the join makes a corner itself,
  and the check of a body looks at those places too, as where equal cylinders touch.
- **Measured by the edges alone:** the area is what bends and corners leave of a whole turn (Gauss and Bonnet), the volume and its middle are
  integrals along the edges. No mesh, no sum over the face.
- **Drawn** from a projection that keeps circles circles: cut up there by the outline, then the longest side near by is halved until all are
  short enough. That takes a fifth of the triangles of halving all long sides at once, and no pole shows.
- **The pole.** A circle through the pole has no wave there. A whole ball is turned about its middle first, so its seam lies elsewhere. A ball
  that is already cut is refused by name when a face passes its pole within 0.0001 mm.
- **Evidence:** caps, a dome and two balls against their formulas; random blocks and chains of cuts.
- **Left:** a cylinder beside a ball's middle needs the fitted edge (6.11).
- **Would reverse:** nothing in the file knows of it. A ring's face with any outline needs another way, as its circles are few.

## A cone cut at a slant has edges that are ellipses (6.4, 2026-12-31)

- **Decision:** a flat face that leans less than a cone's side cuts it right round in one ellipse, an edge we have: nothing new is stored.
  Unrolled, the ellipse is a wave that runs one way, and the cone's lines to its tip stay straight, so the cylinder's drawing serves the cone.
  Area, volume and middle come from the edges alone.
- **Refused by name:** a face along the side or steeper cuts an open curve, which waits for the fitted edge (6.11); one within a
  ten-thousandth of that counts as such. (It has been built since: the entry on fitted curves, 2027-01-02.)
- **A short step along an ellipse** is not found by crossing it with a small ball, as rounding could take a place across the ellipse (in cut
  cylinders too). Two places are twice the sine of half their angle apart, times the speed half way, which only grows up to the tightest bend.
- **Evidence:** tips, stumps and random pairs of cuts against formulas and integrals; the independent kernel reads the files back.
- **Would reverse:** nothing in the file knows of it.

## An edge may be a fitted curve that tells how far off it is (6.11, 2027-01-02)

- **Decision:** where two surfaces meet in no line, circle or ellipse, the edge is a row of cubics, end to end, within half a millionth of a
  mm of the true curve (the resolution is one). Only what needs it gets it: two round bars of unlike width, or whose axes pass each other,
  and a cone cut along its side or steeper. Lines, circles and ellipses stay exact. Nothing in the file knows of it, for a body is worked out.
- **The curve is told first, then fitted.** Each place of it comes from a formula: on two bars by the angle round one of them, on a cone by
  how far along the level line through the point nearest the tip. So a fit is checked against the curve itself, never against points.
- **Two bars meet in four arcs,** parted where the curve turns back round the axis of either: between two such corners it runs one way on
  both faces, so unrolled it is a wave like the others. The join makes those corners, and the check of a body looks at them.
- **A bar through a cone, at any slant,** is seen along the bar: the cone is a wedge there, or all of the plane when the bar is steeper than
  its side, and the bar is a circle. Where the circle leaves the wedge the curve turns back round the bar; where a line from the tip touches
  the circle it turns back round the cone. So every corner comes from a line and a circle, and each place between from a quadratic.
- **A piece goes less than a third round its axis.** One cubic can hold a parabola all round a cone, and how far round it goes could then not
  be told from its ends.
- **Two pieces with one node between them** are one edge where they go on the same way, as each holds its own part alone.
- **A moved face** moves the curve: it is told anew between the two bodies' new surfaces, from the old one's arc.
- **Refused by name:** two bars that touch from within, so that the curve crosses itself in an eight; a plane or the
  skin of a bar within 0.0001 mm of a cone's tip; a bar that touches a cone's side.
- **Evidence:** volumes against integrals for any two bars and any bar and cone anywhere, slices at any slant, cuts of cones against their formulas, lines against
  rays, and the independent kernel reads the files back as sound bodies of
  the same faces. Its own sums over such faces are rough, up to 1 % off.
- **Left:** a ramp that widens on a turn, a bar beside a ball's middle, two cones with two axes, and what crosses a ring.
- **Would reverse:** a closed form for one of these; the kinds of edge are a closed list, so it would be one more.
