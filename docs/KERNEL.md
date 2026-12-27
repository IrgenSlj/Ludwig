# Kernel: the functionality spine

Ludwig's own boundary-representation kernel, in pure Rust. It is built in
stages, and each stage is driven by what the design process needs
([PROCESS.md](PROCESS.md)). See [the retirement gates](#retiring-the-comparison-backends) and the
[provenance decision](decisions/kernel.md). Engineering notes and reference maps
live in the ignored `lab/kernel/`. What a building asks of it, with a reason for
each yes and no: [KERNEL-NEEDS](KERNEL-NEEDS.md).

## Principles

1. **Scope is the product.** The kernel does what building design needs and
   refuses the rest with a typed error. A general-purpose kernel is a
   non-goal: the earlier pure-Rust attempt that aimed at generality was shut
   down after six years without booleans.
2. **Design the data around the hard operations.** The topology and geometry
   types are drafted together with booleans, sections and hidden-line
   removal, never in isolation and filled in later.
3. **Never throw away what cannot be rebuilt.** Each edge use on a face keeps
   its curve in that face's parameter space as well as in 3D. For planes,
   cylinders and their intersections, both have a closed form, so this costs
   little and avoids reconstruction by projection, which fails in degenerate
   cases.
4. **Exact decisions, tolerant constructions.** Every topological decision
   (which side, does it cross, are they equal) uses exact predicates or a
   stated tolerance. Each vertex, edge and face carries its own tolerance.
   There is no global epsilon.
5. **Refuse rather than guess.** The checker runs after every operation in
   debug builds and tests. A result is either valid or an error that names
   the entities involved.
6. **Every operation reports its provenance:** which entities it generated,
   modified and deleted, and from which inputs. Generative names, labels and
   change sets are built on it.
7. **Deterministic.** The same input gives the same output and the same
   entity order on every platform, wasm included. No hash-map iteration
   reaches a decision.
8. **Independent checks.** Qualify each operation against analytic results, topology invariants and
   adversarial cases. Compare shared fixtures through `ludwig-qualify` while the reference is available.
   Record discrepancies and resolve them against the stated geometry contract.

## Retiring the comparison backends

The product kernel is our Rust implementation. The temporary backends provide measurements for qualification.
Keep a capability table at the host. A failing or unsupported operation gives a typed diagnostic. The same
input must have the same meaning on every product host.

1. **Before K1**, record fixtures with inputs, units, tolerance, expected topology and measures, rejection
   cases and derivations. Keep version-specific observations in the ignored lab. For each feature we study,
   write the algorithm and failure cases in our own words in `lab/kernel/`, cite the paper, close the
   reference and implement from the note and paper. See DECISIONS "Accepted: kernel provenance".
2. **K1 experiment (done 2026-12-21).** Stored corners were compared with corners derived from their planes, on turned
   prisms, 40 levels, near vertices and peaks of many faces. Corners are stored: decision "A corner is stored, a face
   keeps its plane". Test curved joins before generalizing the rule (K3).
3. **K2 handoff.** Accept a certified planar region with a local frame, oriented loops, holes and
   source spans. A prism with a through opening can sweep the inner loop directly. Qualify Boolean cuts
   separately. Return the checked body and the correspondence of its faces and edges to the inputs. Compare
   closed-form volume, section loops, names and rollback. K3 adds the arched fixture.
4. **Product switch.** Gate each advertised capability on its own fixtures. A clean product build and its
   supported workflows must pass without comparison libraries installed or linked. Test native and Wasm
   feature graphs separately. Move comparison adapters out of product composition, build defaults and
   release checks together. Verify independent readers for issued files.
5. **Removal.** Once the remaining comparisons have reproducible independent tests, remove the temporary
   adapters and native bridge, keeping the neutral fixture runner. Check that the product opens earlier
   documents and reports any unsupported feature before editing or saving.

**Where it stands (2026-12-22).** The default build and the page run our kernel. The pure-Rust comparison kernel is removed. OCCT is
a feature of the command line alone and compares the arched frame; it goes when S2 and S3 have independent tests of their own.

## Data model

```
Body ─► Shell* ─► Face ─► Loop* ─► Coedge ─► Edge ─► Vertex
          │         │                 │         │
          │         └ surface, sense  │         └ 3D curve, tolerance
          │                           └ parameter-space curve on the face
          └ solid | sheet
```

| Layer | Stage K2 (prismatic) | Stage K3 (round) | Later (K6) |
|---|---|---|---|
| Curves | line segment | circle, arc, ellipse (plane ∩ cylinder) | NURBS |
| Surfaces | plane | cylinder; cone, sphere, torus (K3b) | NURBS |

- **Storage:** arenas with typed indices inside one body. Indices never
  leave the kernel crate. Outside, entities are reached through
  `ShapeKey` and generative names, as today.
- **Attributes:** a face, edge or body may carry opaque tags (a label, a
  layer, a material slot). Operations carry tags through by provenance, so
  that labels given to geometry come back out of later operations.
- **Units:** millimetres, `f64`.

### Flat frame

For K1 and K2 use the dimensions and placements of the [arched fixture](../fixtures/modeling/frame-detail.json).
Replace the crown with a line from (1200, 1450) to (0, 1450) mm. Keep the 90 mm depth, section at
z = 45 mm and opening from (110, 200) to (1090, 1380) mm. The edit moves the jambs to x = 100 and
1100 mm. Both section loops are rectangles. Their area difference gives the following expectations.

| Opening width | Net section area | Volume per occurrence | Section loops |
|---|---|---|---|
| 980 mm | 583,600 mm² | 52,524,000 mm³ | 2 |
| 1,000 mm | 560,000 mm² | 50,400,000 mm³ | 2 |

At K1 construct the body directly to test incidence and mass without needing extrusion. At K2 generate
it from a region with a hole, then independently by cutting a box. Compare the table, winding and
coverage of every boundary. The [linked edit](ARCHITECTURE.md#the-first-linked-project) uses the sweep.
At K3 restore the arc and use the original fixture's expected values.

### K1 topology and validity

**Built 2026-12-21** in `crates/kernel`. `Draft` is a body as its maker lists it, `Body::new` checks it, and only a
`Body` measures. It gives the parts' counts, the genus, each edge with its two faces, volume, area and centroid. A
`Fault` names parts by the draft's numbers; internal indices never leave. A coedge is one directed use of an edge in a
loop; the two uses of an edge point at each other, so no edge record exists yet. A straight edge's curve in a face's
coordinates follows from its vertices and the plane, so none is stored. Operators that edit a body in place
(make or kill a vertex, edge, face or loop) come with the first operation that needs them, at K2.

The checks run in stages, each relying on the ones before, so one damage gives one reason:

1. **Joins.** Every edge has two opposite uses, and the faces round a vertex make one fan.
2. **Surfaces.** Each vertex and edge lies on its faces' planes or cylinders within its tolerance.
3. **Clearances.** Parts that do not join are farther apart than their tolerances together: vertex, edge and face
   against each other, and two faces sharing two vertices do not cross between them. Only the smallest parts that
   meet are named. This is enough: where two faces meet, the meeting line ends on an edge of one of them.
4. **Loops.** An outline runs counter-clockwise, a hole clockwise, inside the outline and outside other holes.
5. **Shells.** From the outside in, solid and void take turns. Which shell lies in which comes from the solid angle it
   covers, not from a ray; round a shell with arcs, whose solid angle has no closed form, from a ray clear of its edges.

**Arcs and cylinders came with S1** (2026-12-22, decision "An edge may be an arc, and no face goes right round"). An arc
that shares a vertex with another edge is looked at in the arc's own plane; other pairs of edges are halved until their
chords decide. Two cylinders near each other at an angle are refused by name.

Evidence: breaking the checker in 26 places, one at a time, fails a test each time. 200,000 pairs of boxes meet exactly when no axis separates
them, and 40,000 turned prisms with an opening measure their closed form. A wall of 900 openings (3,606 faces) is
checked in 27 ms (49 before S1). The number of pairs grows a little under the square of the parts; measure again at K2.

For a connected shell of genus g with flat faces, V − E + Σ(1 − holes per face) = 2 − 2g. A box gives 8 − 12 + 6 = 2,
and a rectangular prism with one through hole 16 − 24 + (10 − 2) = 0.

### K2a sweep and section

**Built 2026-12-22.** `sweep` draws a flat region with holes up to a body and says what made each face: the region at
either end, or one span of one ring. `Body::section` gives the closed loops of a plane, each piece with its face
(decision "A cut is taken just above its plane"). `Body::draw` makes triangles and polylines for display only.

**With arcs since S1** (2026-12-22). A span may be an arc, whose side is a cylinder. A plane level with a cylinder cuts it
in arcs, one along its axis in straight lines. Since F3 (2026-12-23) a slanting
one cuts it in parts of an ellipse, whose angle is the angle round the axis (`section/slant.rs`); only one so nearly along the
axis that the ellipse is 10,000 times longer than wide is refused by name. An arc is drawn in equal parts, the same in both its faces and its edge, so a drawing has no gaps. Checked: in
20,000 random prisms every cut is as long as the profile's own cut by that line, through corners and touching arcs too,
and in 60,000 cut at any slant the area is that of the strip of the profile the plane goes through.

At the seam, `KernelAdapter::extrude` takes an outline and its holes. By default it is a prism and one cut for each
hole, so the comparison kernels work as before. `SolidKernel` sweeps them and fills `FaceInfo::source`, from which the
engine names each face without looking at its surface. Exchange files are `Unsupported` until K5.
Ludwig's 3D mode runs on it.

Evidence: both rows of the table above, exact. Section areas of 256 turned prisms, taken from both sides of every
corner's height, add up to the volume within 1e-7 of it, up to 8 km out. Two openings with their sills and heads in
line keep names of their own through an edit, undo, redo, the removal of one, and reopening. Natively and on WASI a
turned section has the same bits. A wall of 900 openings is cut in 1.6 ms and each end split in 48 ms.

### K2b union, cut and common

**Built 2026-12-23** (step S2). `join` makes one body of two and says which face of which body each of its faces is a
part of (decision "Where two bodies touch is decided once"). Flat faces are cut, by the ends of round parts too: a
column on a slab, a round pocket.
Refusals: a contact that hangs on where one looks, a face whose cuts do not close, nothing left, and a result that is
no solid, with the place in mm. `Body::placed` moves, turns or mirrors a body.

At the seam `cut` keeps the name of each face of the target that stays in one piece; the tool's faces have none yet.
The [arched frame's qualification](../fixtures/modeling/frame-detail.md) passes on our kernel, 99 checks, all but the
exchange files (K5).

A piece's side is judged by the solid angle the other body covers, seen from inside the piece. A face seen edge-on
counts for nothing: before, rounding could give its triangles a side when the point was in line with two of its
corners. The body checker uses the same function, so it is mended too.

Evidence: in the decision. Of 39 deliberate breaks no test sees three, which are guards that change no result. The
100th opening in a wall is cut in 4.6 ms, 1.3 of them the check of the result; the 400th in 21 ms.

**Round faces are cut too since S3** (2026-12-23), square to their axis or along it: a slot in a column's head, a door in a
curved wall, a pin in its hole, two pins side by side. The new edges are straight lines and arcs. Two round faces at an angle
meet in a curve of the fourth degree and are refused by name (`Refusal::Slanting`).

**A flat face cuts a cylinder at any slant since F3b** (2026-12-23): a rail with a slanting end, a pin at an angle through a wall. The
edge is a part of an ellipse (`oval.rs`), and only one over 10,000 times longer than wide is refused by name. Such a body is
measured, checked, cut, seen from any side, grown, drawn and written to STEP like any other; its slanting edges are not rounded.

Evidence: a pin cut at a slant has its volume, area and centre by the formulas (1e-9). 27,000 random chains of bars, slots and leaning
blocks add up, hold the points they should and draw closed. Of 24,000 joins 14 were refused, each a solid that would touch itself.
20,000 planes cut the parts in as much as the whole, 3,000 views agree with rays through the triangles, and 5,000 bodies grow by
their area. The independent kernel gives the same for 40 cuts, and reads the files back whole.

**A cut round face is drawn since S3b** (2026-12-23). It is unrolled, where its arcs are level and its other edges upright,
its holes are bridged as a flat face's are, and the corner that is narrowest round the axis is cut off first. So no
triangle of a curved wall with a door and a window lies farther from it than the bow asked for, from 30 mm to 0.1.
Numbers that are the same but for rounding are made one first, or a triangle without width could look inwards. 40,000
random chains of round shapes draw closed; a wall with 80 windows, 2,052 triangles, takes 1.1 ms.

Evidence: a slotted column, one with a side cut flat and a curved wall with a door and a window are within 1e-12 of their
closed forms. Ten cuts of columns, curved walls and drilled plates, as drawn and turned, agree with OCCT within 1e-9 in volume and
area (`crates/cli/tests/cli/cuts_occt.rs`). 20,000 random chains each of boxes, pins and curved walls: in whole numbers,
a hair off them, and in no special place.

### K3b: turned solids

`turn` carries a flat region with holes round a line in its plane, all the way or a part of it (2026-12-23), and says what made
each face as `sweep` does. A cone, a ball and a ring are one kind of surface: a line or an arc, the meridian, carried round an
axis (decision "Cones, balls and rings are one surface"). A face of it is one patch between two circles and two meridians, so a
whole turn has two for each span. A region that reaches over its axis, or touches it in the middle of an arc, is refused by name.

Measures of all round faces, cylinders too, come from one formula: the angle is integrated in closed form and the meridian by a
rule that is exact for a line and off by less than rounding for an arc. The checks find where an edge meets such a face when it
lies level or in one plane with the axis.

Turned bodies are joined, cut and shared (2026-12-23) with flat faces square to their axis or through it, and with all that is
round about the same axis: a ball in halves and eighths, a sunk hole, a ring in a cove. Any other part may touch them or stand
clear, as a leg does under a top with a rounded edge, or a knob on a door. Whether it stands clear is told by its height and its
distance from the axis (`band.rs`). What would cross a cone, a ball or a ring at a slant or beside its axis is refused by name, and
so is a cut that leaves a round face with more than four sides.

A plane cuts a turned body level, in circles, or through its axis, in its meridian on one side or both, running over a tip where
it has to.

**Any other plane cuts a cone and a ball too** (F3b, 2026-12-23): a ball in a circle, a cone in an ellipse, a parabola or a
hyperbola, or in two lines through its tip. The open ones are kept as cubics, exact for a parabola and within a millionth of a mm
for a hyperbola (`section/cone.rs`). A ring's cut, and that of a
face that rises as it turns, has no closed form as a whole, but at each angle round the axis it has one: it is followed by that
angle and kept as cubics within 0.002 mm (`section/rising.rs`).

Evidence: 60,000 random shapes and planes give the area of an independent integral within a millionth of it, a part and the part
missing from it make up the whole, and every piece lies on its face and in the plane. 60 planes through a cone with a ball on it
give the loops and lengths of the independent kernel. 2,500 views with the plane inside such shapes agree with rays.

`seen` draws a turned body from any side. It shows its meridian on either side, the highest and
lowest circles of an arc from the side and the widest and narrowest from above. At a slant (F3) a cone shows two
straight sides, or none when the eye is within the cone that goes on over its tip, and a ball a great circle (`seen/tilted.rs`). A
ring's outline has no closed form there: it is followed as a cut is and kept as cubics within 0.002 mm (`seen/rising.rs`). Every
point of it lies as far from the ellipse the ring's middle is seen as, square to it, as the ring is thick.

Evidence of the joins: 12,000 random chains each, about one axis in no special place, in whole numbers where circles and tips
fall together, and with blocks beside and across. Every point asked is in or out as the formula says, what is in both is counted
twice in the two, the drawing closes, and only what touches itself is refused. Twelve cuts agree with the independent kernel;
half a baluster is half to the last digit in ours, and a millionth short in the other.

Evidence of the rest: ball, cone, ring and tube, whole and in part, against their closed forms. 40,000 random outlines each: the volume is the
area times the way its middle goes; a point is inside when it is inside the outline there; the drawing is closed, looks outwards
and is as near as the bow asked for. An outline that crosses itself or its hole is refused exactly when a prism on it is.
100,000 random cuts each: level, the rings of the outline's own cut; through the axis, the outline on each side; a hair off, right
or refused. The lines of 20,000 random shapes are where rays through their triangles say. The bits are the same natively and on WASI.
Through the seam (`KernelAdapter::revolve`) sixteen solids, whole and in part, measure as the independent kernel's do
(`crates/cli/tests/cli/turns_occt.rs`). In the book a part is made by its depth or its turn (decision "A part says how it is made").

### K4: seen from a side

`seen` gives the lines of any number of bodies where they stand, as they are seen on a plane (2026-12-23). It works on that plane,
in closed form, and no mesh takes part. An edge shows where its faces meet at an angle, and a round face where it turns away from
the eye. Each line is split where it meets another. One point in the middle of a piece decides for all of it: it is hidden when the
solids cover it on both its sides, so nothing is asked at a border, where the answer would hang on rounding. Of lines that lie on
each other the nearest is kept. What lies before the plane is cut away, and the cut hides what is behind it. An arc is seen face
on, edge on, or at a slant as a part of an ellipse, whose angle keeps pace with the arc's (F3, 2026-12-23): its place and its
depth are in closed form, and two such lines meet at the roots of a polynomial of the fourth degree (`math/src/oval.rs`).

The tests hold it against closed forms, against boxes in whole numbers that line up and touch, and against rays through the
triangles of 12,000 random shapes with round faces, of 8,000 more looked at from any height, and of 3,000 cones and balls. A building of 1,010 parts gives 2,139 lines in 0.2 to 0.4 s (release build,
a busy computer).

### K5a: layers and distances

- **Faces moved** (`moved.rs`). Each face goes out or in, square to itself, by a distance of its own. The parts keep their numbers and
  joins: a corner goes to the point nearest its old place that lies on all its moved faces, an arc keeps its axis, and the tip of a
  turned face goes along the axis. What would shrink to nothing is refused by name; the body's own checks judge the rest.
- **A layer** is one moved copy cut out of another, open at the faces named. Each of its faces tells which face it runs along.
- **The gap** (`gap.rs`). Triangles within 0.001 mm of the faces (0.05 mm for those bent both ways) say which pairs of faces may hold
  the nearest points. From there each point goes to the nearest one of the other face, on the face itself, until neither moves. So the
  distance is one between two real points and never a triangle's.
- **How two bodies stand:** apart, with the gap; touching; clashing, with the solid they share; or unjudged, when they meet in a
  shape the kernel does not make.
- **Checked:** closed forms for boxes, pins, pipes, balls, cones and rings; 8,000 random bodies grow and shrink by their area and come
  back; 2,000 random pairs have no two nearer points among those strewn over them.

### K5b: rounded and cut edges

- **On the body itself** (`eased.rs`). An edge gives way to a face, and the faces beside it end where that begins; no other body is
  cut out of it. Faces keep their numbers, and each new one tells which edge or corner it stands for.
- **Exact shapes.** A ball of the radius rolls along the edge: between flat faces it leaves part of a cylinder, between faces round one
  axis part of a ring, and where three square rounds meet part of a ball. A cut leaves a plane, a cylinder or a cone.
- **Corners.** An eased edge ends on a face square to it, goes on smoothly into the next, or meets two more. Cuts also turn any corner
  of flat faces. A round that would turn a sharp corner is refused by name: round the upright edge first, then the rim.
- **Two round faces with no axis in common** (`between.rs`) are told apart by a plane between them that one of the two touches at
  its edges alone. Whatever they then share lies on an edge, and edges are asked for themselves.
- **Checked** by formula: boxes rounded all over at any place (inner box, faces, edges and corners add up), rims of columns and
  holes, and 2,000 plates of 3 to 7 corners at any angle, both rims rounded and cut; 10,000 pairs of pins against points strewn in them.

- **In the program** Shell and Rim (decision "A shell and eased rims are values of the part"), through `KernelAdapter::shell` and `ease`.

### K5c: STEP out

- **What goes out** (`step.rs`). Each part is one product with one solid shape, and each place is an occurrence of it in the project's
  own product. A mirrored place has a shape of its own, since a mirror is no place in the format. Lengths are mm, and the file says
  how far its corners may be off.
- **Exact surfaces:** plane, cylinder, cone, sphere and ring, with lines and circles. A turned arc of less than half a circle on its
  chord goes as an arc swept round: as the inner part of a ring that crosses itself, the independent kernel read the wrong side of
  the angle (17,508 for 39,791 mm³).
- **Names:** part, project and face, each in any letters. A face goes by what made it (`edge 3`, `hole 2, edge 1`, `Door: edge 3`).
- **Checked:** the independent kernel reads each file back with the same volume and area (1e-9), middle (1e-5 mm), solids, shells,
  faces and names: plates, a hollow wall in two with a solid in its cavity, eight turned outlines at three angles, and four places,
  one leant and one mirrored.

## Numeric model (K0, built)

Code: `crates/math` (`ludwig-math`), the base crate under material and the
sketchbook too; K1 onward starts `crates/kernel` on top of it. Decision
records: DECISIONS, "Kernel numeric model" and "K0 is the base maths".

- **Units and space.** Millimetres in `f64`. Model space is ±10 km
  (`tol::EXTENT`) around the local origin; site coordinates enter only
  through the map conversion. Resolution 1e-6 mm (`tol::RESOLUTION`), more
  than 500 ulps above rounding anywhere in model space.
- **Tolerance per entity.** `Tol` lies in [1e-6, 1] mm. A decision between
  two entities uses the sum of their tolerances: the regions where each may
  truly lie touch.
- **Decide, then construct.** Every intersection first classifies (apart,
  touching, crossing, coincident) by comparing a distance with the
  tolerance, then constructs the point or line in floating point.
  Classification of stored input points uses exact predicates instead.
- **No angular epsilon.** Two unbounded lines or planes are parallel when
  they do not meet inside model space, and coincident when they stay within
  the tolerance across all of it. A segment against a plane is decided by
  the sides of its two ends, because signed distance is affine along it.
- **Exact predicates.** Orientation in 2D and 3D, in-circle and in-sphere
  signs by adaptive-precision arithmetic (Shewchuk 1997). The method is exact
  only while no product underflows, so the predicates read coordinates below
  2⁻¹⁰⁰ mm (about 8e-31 mm) as zero and take nothing beyond 2¹⁰⁰ mm. On
  that domain every intermediate value stays on a grid coarser than the
  subnormal step, so the sign is exact; `tests/math/exact_predicates.rs` checks
  it against big-integer determinants on random, nearly and exactly
  degenerate, and tiny-scale inputs.
- **Corners decided pairwise.** Three planes meet in a point only if the
  line of the first two crosses the third; planes sharing a line within the
  tolerance have no corner, whatever their rounded determinant.
- **Tolerance never silently capped.** Widening past 1 mm is refused, not
  clamped: the entity is a modelling error to report.
- **Determinism.** Basic operations and square roots are correctly rounded.
  Transcendentals come from one pure-Rust implementation on every target.
  Angles given in degrees are reduced exactly, so multiples of 90° are exact
  and 30°, 45° and 60° are correctly rounded. `tests/math/determinism.rs` pins
  the bits; `cargo test --target wasm32-wasip1 -p ludwig-math` checks them
  on wasm.
- **Affine types.** Points and vectors are distinct types; directions are
  unit vectors; frames are right-handed and orthonormal; transforms are
  rigid motions with optional mirror (no scale or shear reaches the kernel).
- **Accurate sums.** Areas are summed relative to the first vertex with
  compensation; `θ − sin θ` for shallow arcs uses a series. Loop areas of
  lines and arcs are closed-form (Green's theorem).

## Operations and queries by stage

The engine uses a `KernelAdapter` capability once its fixture passes. K2 starts with polygonal extrusions,
cuts and sections. The order is PLAN's: K3's arcs come before K2b's Booleans, so those are written once, on bodies that
may have curved faces. Test topology, measurement, lineage,
refusals and rollback on native and WASI. For the backend transition and size evidence, see the
[milestones](../PLAN.md#milestones-beyond-the-queue).

| Stage | Capability | Process need |
|---|---|---|
| **K0 math** (built) | Vectors and transforms; exact orientation and in-circle predicates; interval bounds; root finding; plane, line and circle intersection in closed form; areas of line and arc loops | everything |
| **K1 topology** (built) | Half-edge body; the validity checker; mass properties of a polyhedral body | everything |
| **K2 prismatic** | Operators that edit a body in place (make or kill vertex, edge, face, loop), where an operation needs them. Extrude a polygon with holes; box. Booleans on planar bodies: union, cut, common, split by plane. Exact planar section → loops and areas. Point-in-solid. Bounding box. Area by face filter (orientation, tag). Tessellation of planar faces | massing options, envelope intersection (zoning), floors by slicing, floor and facade areas, volumes; walls, slabs, openings |
| **K3 round** | Cylinders and arcs in profiles; plane–cylinder booleans and sections (lines, circles, ellipses); tessellation by chord tolerance | round columns, curved walls, pipes, rounded corners |
| **K4 drawings** | Exact hidden-line projection of bodies to a view plane, with visible and hidden edges, silhouettes of cylinders and section cuts with their face tags (for hatching); 2D offsets of loops | plans, sections, elevations, details; drawing sets as a function of a revision |
| **K5 detail and exchange** | Offset faces and shell (wall layers, linings) and distance and clash (built) and STEP write (built); constant-radius fillets and chamfers between planes and cylinders | layered types, quantities per layer, clash checks, technical design, export to consultants |
| **K6 later** | Sweep along a path (handrails, profiles) and turn with a rise ([designed](#shapes-along-a-path-k6a-designed)), loft, NURBS curves and surfaces, STEP read, unfolding of sheet parts, CNC contours with tool offset | freeform facades, fabrication and shop drawings |

## Shapes along a path (K6a, designed)

Designed 2026-12-24 (V195); the bar and the flat path are built, the rest is not; the order is PLAN's OC15. The aim is one new kind of surface and one new kind of edge,
and all else out of what is there.

- **Bar** (built, `crates/drafting/src/bar.rs`). A profile drawn up from a plane that stands square to the line between two points: an
  extrusion in a place of its own. The profile's upright side stays as near to upright as the bar lets it; for an upright bar the
  call says which way it faces. Bars of one length are one part in many places. A tower of 102 bars (`crates/cli/tests/house/leaning.rs`)
  is made in 2 ms, cut in a plan in 0.47 s and seen in an elevation of 442 lines in 1.57 s (release build, 2026-12-24).
- **Along a flat path** (built 2026-12-25, `crates/kernel/src/along.rs`). The profile stands upright and square to the path, of lines and arcs, open or closed. A line of it gives an extruded piece and an arc a turned one. Where two lines meet in a corner, both
  pieces end in the plane that halves it. The faces are planes, cylinders and turned ones, one name for each side of the profile.
  Refused by name: a corner at an arc, a profile that reaches an arc's middle, a line too short for its mitres, a path that turns
  back or crosses itself. Twenty pairs of profile and path agree with the comparison kernel (`crates/cli/tests/cli/carried_occt.rs`).
- **Turn with a rise** (built 2026-12-26, `crates/kernel/src/wind.rs`: the body, its checks, measures and triangles). The meridian, a
  line or an arc, goes up evenly while it is carried round. An upright line still gives a cylinder; any other gives the new surface
  (`rising.rs`), and each corner the new edge, a helix. A face goes half round at the most. Rise 0 is `turn`, to the bit. It may go
  round more than once, as long as one turn clears the next, and the outline keeps off the axis.
  Carried back round the axis and down by its climb, a point of the surface lies on the meridian: so the checks ask in that half
  plane, as for a turned face. The rise moves each upright slice as a whole, so the volume is that of the turn without it, to 1e-11.
  Two triangles across a twisted face lie off by its twist, not by the bow of its edges alone: it is drawn in rows, 32 at the most,
  so a steep one close to its axis lies farther off than asked. Joins, moved faces, eased edges and STEP refuse it by name.
- **Cuts of it** (built 2026-12-26, `crates/kernel/src/section/rising.rs`). A level cut of a flat ramp is a straight line, and a plane through
  the axis cuts the meridian itself. Any other cut is no line, arc or ellipse and is kept as cubics. 4,000 random ramps, rails and
  springs, and as many rings and parts of rings, were cut level, upright, at a slant, through the axis and through a corner, also far
  from the origin: none is refused, every piece lies within 0.002 mm of its face, and 24 points of each plane are in the cut when they
  are in the body.
- **Views of it** (built 2026-12-26, `crates/kernel/src/seen/rising.rs`). A helix seen from above is an arc; from anywhere else it is drawn
  in cubics, about 40 a turn at 2 m from the axis, that stray by a hundred-thousandth of a mm. The line along which the surface turns
  away is followed along the meridian: at each place of it the angles have a closed form. What hides what is asked of the surface
  itself, not of triangles. 1,500 random ramps, rails and springs, from the side, from above and from anywhere, some cut by the plane
  of the view, agree with rays through their triangles. A ramp of 1.25 turns is seen in 3 ms, a spring of five in 25 ms (release build).
- **Joins of it.** One that crosses the new surface is refused by name at first, as with the turned one; beside it, or touching at a
  flat end, parts may stand.
- **Spiral in 2D** (built 2026-12-26, `crates/plane/src/spiral.rs`). Arcs that run on into each other, each with a centre of its own, so no
  new curve comes into the plane. The true curve lies within a distance that is told, and more arcs a turn make it smaller.
- **Along a path that rises** (built 2026-12-27, `climb` in `crates/kernel/src/along.rs`). Each point of the path has a height, and it climbs evenly
  from one to the next. The profile stands upright, as a ramp's does: lines go up as slanted flat pieces, arcs as turns with a rise. All
  heights 0 are the flat path, to the bit; one arc is the turn with the same rise. A round profile on a line that climbs would need a
  cylinder that is not round, and is refused by name.
  Arcs that run on into each other fit, whatever their centres: both pieces end in one upright plane, at one height. A corner does not:
  beside the path the outer way round is longer, so at `d` from it the two pieces miss each other by `2 d m tan(a/2)`, with `m` the climb
  a mm and `a` the corner's angle. It is refused, unless both pieces lie level there.
  An arc that climbs past half round is two pieces; the first is numbered after the last of the path, so no other face changes its name.
  Where a line meets a bend at one slope the top runs on smoothly on the path itself, and beside it has a faint crease. A view asks in the
  middle of the seam: with the path along the middle it draws no line there, with the path to one side it does.
  12,000 random ramps hold their profile times its length, and as many were cut by any plane; 400 were seen where rays say.
- **Between two paths.** The profile's two ends run on an inner and an outer path of as many pieces, so a ramp may widen on a line. Arcs in pairs
  round one centre keep to the surfaces above, and their width stays. One that widens on a turn has the same top, but its edge is a line on
  it that we lack: with B5.
- **To a like outline or a point** (built 2026-12-27, `crates/kernel/src/loft.rs`). Corner to corner, with sides parallel in pairs, so every face is
  flat; a taper leans each side in or out by as much. An arc, a twisted side and a side used up before the top are refused by name.
- **Through outlines.** Straight from one to the next. With sides parallel in pairs every face is flat, and
  two arcs round one axis give a cylinder or a cone; a twisted face is refused by name. The first corners are matched by the shortest way. A roof is the same from one outline: each side leans by its
  own slope, and the planes meet in hips and valleys.

- **From lines** (built 2026-12-27, `crates/kernel/src/panel.rs`). Three corners or more in space give an outline in a plane of its own, and a thickness
  makes the body. Corners off the plane by more than 0.01 mm are refused, with the distance; nearer ones are laid on it.
- **Left to free surfaces (K6).** A twisted panel, a smooth loft, a surface through a net of lines or laid over points. These are fitted: they need a
  tolerance that is told, and a body that carries it.

**Would change the design:** a model that needs cuts through a rising surface first. Then its crossings are worked out before
the sweep that rises.

## Queries the rest of Ludwig relies on

- **Measures:** volume, area, centroid, moments; area of a section; area of
  faces matching a filter; lengths of edges matching a filter. All of them
  are exact in closed form for K2–K3 geometry.
- **Sections and drawings:** a plane cut gives closed loops with tags; a
  view gives classified 2D curves.
- **Picking:** a ray gives the first face hit and its name.
- **Clash:** two bodies give an interference volume, or the minimum distance
  and the pair of entities.
- **Display:** tessellation with a chord tolerance and per-face tags. It is
  derived and never persisted.

## Doors kept open

What later markets need from the two kernels, so that each is an addition and never a rewrite (V136, 2026-12-23). The kernels
are finished when PLAN's group 7 is; nothing in this table is built before a use asks for it.

| Later | What must hold now | State, 2026-12-23 |
|---|---|---|
| Free curves and surfaces (NURBS) | Kinds of curve and surface are closed lists, and each kind answers the same few questions: point, direction, box, crossing, split. An exact kind stays exact; a new one states its tolerance | Holds. F3 proves it first in 2D, with the ellipse and the smooth curve |
| Meshes | A mesh is a third sort of body: shown, measured and cut for a drawing, and never an operand of an exact join or cut | Holds. Our own triangles are for display only |
| Building models (BIM) | A part has a lasting id, a kind and properties; its shape is an outline, a depth and places, as an extruded solid is in the building exchange standard | All hold; a part's role has the standard's class names (K2e) |
| Exchange with other CAD | Faces and edges lie on exact planes, cylinders, lines and circles | Holds. They go out as STEP (K5c) |
| CNC and laser | Exact loops with holes, an offset that keeps arcs, and the side and order of a cut as data | Loops, islands and the offset hold; a sheet for a laser is written as DXF, sides and order worked out (A6). Tool paths for a mill are not begun |

**How the two join.** Neither edits the other: both follow the book. Today an outline goes up into a solid and a section comes
back as paths. A body seen from a side comes back as paths, each with the names of the faces it lies between (K4).
A level cut comes back as a floor plan (X12). One joint is missing: a drawing on a face (PLAN X13). A picked face becomes the plane of a new outline, which needs the lasting names of L6.

## Not in scope

Healing of broken foreign geometry. Legacy exchange formats. Non-manifold
cellular models (until a measured need arises). General NURBS booleans
before K6. Variable-radius blends.

## Build order inside a stage

1. Write the fixture case and its oracle numbers.
2. Write the lab note (algorithm, source paper, failure modes).
3. Write the property tests: the invariants hold for random inputs.
4. Implement it, run the checker after every operation, then fuzz it.
5. Run it differentially against the reference kernel. It is done when the
   numbers match.
