# The solid kernel

`crates/kernel`: Ludwig's own solids, in Rust alone. It makes what a building needs and refuses the rest by name. What is built next is group 6 of the [plan](../PLAN.md#6-the-engine); why
it is so stands in [the decisions](decisions/kernel.md); working notes lie in the ignored `lab/kernel/`.

## Principles

1. **The product is the scope.** A general kernel is no aim. A shape comes in when a part of a building needs it and the ones we have can't make it as well.
2. **The data follows the hard operations:** joins, sections and hidden lines were drawn up together with it.
3. **What can't be rebuilt is kept.** An edge knows its curve in space and on each of its faces, in closed form.
4. **Decide exactly, build within a tolerance.** Which side, does it cross, are they equal: an exact predicate or a stated tolerance. Each part has its own; none holds for all.
5. **Refuse, don't guess.** Every body made is checked. It is valid, or an error names the parts and the place.
6. **Every step says what made each face.** Names that last are built on that.
7. **Determinism.** The same input gives the same bits and the same order on every target, wasm too. No hash map reaches a decision.
8. **Independent checks.** Closed forms, invariants over random shapes, rays through triangles, and an independent kernel while we have one.

## The data

A `Body` has shells, a shell faces, a face loops, a loop directed uses of edges (coedges), an edge two vertices. The two uses of an edge point at each other, so no edge has a record of its own. A maker lists a
`Draft`, `Body::new` checks it, and only a `Body` measures. Indices never leave the crate: outside, a face goes by what made it.

| | Kinds |
|---|---|
| Edges | Line, arc, part of an ellipse, helix; cubics within half a millionth of a mm where no closed form holds; a cut or a view may hold looser ones, with their distance told |
| Faces | Plane, cylinder; turned (cone, ball, ring: one kind, a line or an arc carried round an axis); rising (a line or an arc that climbs as it turns) |

An edge is at most an arc under a full turn and no face goes right round: a whole turn is two faces.

### K1: the checks

They run in this order, each leaning on the ones before, so one damage gives one reason.

1. **Joins.** Every edge has two opposite uses, and the faces round a vertex make one fan.
2. **Surfaces.** Each vertex and edge lies on its faces within its tolerance.
3. **Clearances.** Parts that don't join are farther apart than their tolerances together. Only the smallest parts that meet are named, which is enough: the line where two faces
   meet ends on an edge of one of them.
4. **Loops.** An outline runs counter-clockwise, a hole clockwise, inside the outline and outside the other holes.
5. **Shells.** From the outside in, solid and void take turns. Which lies in which comes from the solid angle a shell covers, or, where arcs leave no closed form, from a ray clear of its edges.

For a shell of genus g with flat faces, V − E + Σ(1 − holes per face) = 2 − 2g.

### Flat frame

The body that many tests share: the [arched fixture](../fixtures/modeling/frame-detail.json) with its crown replaced by a line from (1200, 1450) to (0, 1450) mm. 90 mm deep, cut at
z = 45 mm, the opening from (110, 200) to (1090, 1380) mm. The edit moves the jambs to x = 100 and 1100 mm.

| Opening width | Net section area | Volume of each | Section loops |
|---|---|---|---|
| 980 mm | 583,600 mm² | 52,524,000 mm³ | 2 |
| 1,000 mm | 560,000 mm² | 50,400,000 mm³ | 2 |

## What it does

| Module | What it does | How far |
|---|---|---|
| `sweep` | A flat region with holes drawn up | Lines and arcs |
| `turn` | The same turned about a line in its plane, all the way or in part | The outline may not cross the axis, nor touch it in the middle of an arc |
| `wind` | A turn that climbs evenly, up to 100 times round | One turn must clear the next; the outline keeps off the axis. Rise 0 is `turn`, to the bit |
| `along` | An upright outline carried along lines and arcs, open or closed, level or climbing | A corner is mitred where both pieces lie level. Refused: a corner that climbs, one at an arc, a path that turns back or crosses itself, a round outline on a line that climbs |
| `piped` | An outline carried along lines, arcs and a helix in space, square to the way all along | Lines meet in a mitre; an arc or a helix goes on smoothly from what is before it. Refused by name: an outline that reaches the middle of an arc, a coil that meets itself, pieces that cross |
| `loft` | An outline to another, or to a point; a taper | Flat faces only: an arc, a twisted side and a side used up before the top are refused. With another number of corners neither outline may have an inward one, and some faces have three corners (`math::between`) |
| `roof` | An outline and courts in it, a slope for each side | Straight sides; the plan's own method (`plane::roof`) says the corners, one flat face a side |
| `boolean` | Union, cut, common | Flat faces with everything, a cylinder at any slant; round ones about one axis or along each other; two cylinders at any angle, equal or not; a ball with flat faces and with balls, anyhow; a cone with flat faces and with cylinders, anyhow. Not yet: two round faces that touch where they cross, two cones with two axes, what crosses a ring, a cylinder beside a ball's middle, a rising face |
| `section` | The closed loops of any plane, each piece with its face | Exact; a ring, a rising face and a hyperbola as cubics, within 0.002 mm |
| `seen` | The lines of any number of bodies seen from anywhere, with what is hidden | In closed form, no triangles; a ring or a rising face at a slant within 0.002 mm |
| `moved` | Each face out or in by its own distance; a layer is one copy cut out of another | What would shrink to nothing is refused |
| `eased` | Edges rounded or cut on the body itself | Any edge between flat faces, one radius: ends on slanting flat faces, sharp corners by a mitre, corners of three edges by a piece of a ball. Rims round an axis. At a sharp corner beside an arc that corner is rounded first |
| `gap` | How two bodies stand: apart by so much, touching, clashing in so much, or not judged | Between two real points of the faces, never of triangles. Two points that go to each other from between the two solids give a first distance, and nothing farther is looked at; the first point that both have ends the search |
| `measure` | Volume, area, centroid | Closed forms, or a rule closer than rounding |
| `triangles` | Triangles and lines for the screen | As near as is asked for, the same on both sides of an edge; never kept |
| `step` | STEP out: each part once, each place an occurrence, faces named. STEP in: what we write comes back the same, and what others write as our bodies, their seams gone, whole turns in halves, and the volume and area that the file tells held against ours | mm out, any unit in; flat faces, cylinders, cones, balls and rings; edges that are splines, parabolas or hyperbolas come in as cubics. A rising face, a fitted surface and a part placed by a mapped item are refused, by the line's number |

A rising face is refused by name in joins, in moved faces, by eased edges and in STEP. What each part promises, with its numbers, is in its tests and in the [decisions](decisions/kernel.md). The engine reaches all this through `KernelAdapter`; a kernel that lacks something answers `Unsupported`.

**Rules worth knowing before a change**

- A cut is taken just above its plane, so it never hangs on a corner that lies in it.
- Where two bodies touch is decided once, for both. A piece's side is judged by the solid angle the other body covers; a face seen edge-on counts for nothing.
- A line seen from a side is split wherever another meets it, and one point in the middle decides for the whole piece. Nothing is asked at a border.
- A face that rises is looked at in the half plane of its outline: carried back round the axis and down by its climb, each of its points lies there. The climb moves whole upright slices, so
  the volume is that of the turn without it.
- Where a path climbs round a corner, its two pieces would miss each other by `2 d m tan(a/2)` at `d` beside it, with `m` the climb a mm and `a` the corner's angle. So a corner is level, or it is round.
- An arc that climbs past half round is two pieces, and the second is numbered after the last of the path: no other face changes its name. Where a line meets a bend at one slope the top runs on
  smoothly on the path itself; beside it there is a faint crease.

## Numbers

`crates/math`, under everything else.

- **Space.** Millimetres in `f64`, within ±10 km of a local origin (`tol::EXTENT`), resolution 1e-6 mm (`tol::RESOLUTION`). Places on the earth come in only through the map's own record.
- **Tolerance.** Each part has one, from 1e-6 to 1 mm. Between two parts their sum decides. Widening one past 1 mm is refused, not capped.
- **Decide, then build.** An intersection is first told apart, touching, crossing or the same, by a distance against the tolerance; then the point is worked out. Points as they were given are asked by exact predicates.
- **No tolerance for angles.** Two lines are parallel when they don't meet inside the space, and the same when they stay within the tolerance all across it. Three planes have a corner only where the line of two crosses the third.
- **Exact predicates.** Which side in 2D and 3D, inside a circle or a ball: adaptive arithmetic (Shewchuk 1997). It reads what is under 2⁻¹⁰⁰ mm as zero and takes nothing over 2¹⁰⁰ mm; there the sign is exact, tested against whole numbers.
- **The same bits.** Sines and roots come from one implementation in Rust. Degrees are reduced exactly, so turns by 90° are exact. `crates/math/tests/math/determinism.rs` pins the bits, natively and on wasm.
- **Sums** are taken from the first corner with compensation; areas of lines and arcs are in closed form.
- **Types.** A point is not a vector, a direction has length one, a frame is square and right-handed. No scale and no shear reaches the kernel.

## What a building asks

A yes names a part of a building that needs it. What is only usual in such kernels is no reason. Before a yes is built it gets a note in our own words from its papers and a test in closed form.

| To be built | For | Plan |
|---|---|---|
| One picked edge as a value of a part, with a name that lasts | A worktop, a step's nose | 6.9 |
| The fitted edge on a ramp that widens on a turn, and where a bar goes beside a ball's middle | A ramp round a corner, a flue beside the top of a dome | 6.11 |
| Reading fitted surfaces from STEP | A consultant's part, a maker's window | 6.7 |
| Free surfaces, with a use | A twisted panel, a shell roof, ground over points | 6.10 |

| Not built | What serves instead |
|---|---|
| A side that is exactly an ellipse or a smooth curve | Arcs within 0.01 mm of it, made by the engine from the drawn curve |
| A radius that changes along an edge | Rare in a building; a loft makes the few there are |
| Rib, groove, boss, drilled hole | Each is a join. The commands know them, not the kernel |
| Pushing a face of a finished solid | How a part is made is kept: the outline or the opening changes, and the solid follows |
| Mending broken solids of others | It guesses. A file is taken when it passes our check, or else shown and not joined |
| Solids that share a face inside one body | Two parts that touch are two parts; which ones touch can be asked |
| Two parts that touch in a line or a point as one | That is no solid; the two can stay, in a group |
| Unequal scale of a finished solid | The outline and the depth are scaled instead |
| Triangles as solids | A mesh may be shown and cut for a drawing one day, never joined |

Later, when a use asks: a sheet laid flat for the workshop, triangles as a file for a printed model.

**How the design goes on**

- **Between two paths.** The outline's two ends run on an inner and an outer path of as many pieces, so a ramp may widen on a line. Arcs in pairs round one centre keep to the faces above.
  One that widens on a turn needs a fitted edge on a face that rises (6.11).
- **Arcs between two outlines.** Two arcs round one axis would give a cylinder or a cone; today a loft takes straight sides alone.
- **Free surfaces** are fitted: they need a tolerance that is told, and a body that carries it.

## Doors kept open

Each of these is to be an addition, never a rewrite.

| Later | What must hold now |
|---|---|
| Free curves and surfaces | Kinds of curve and face are closed lists, and each answers the same few questions: point, direction, box, crossing, split. An exact kind stays exact, a new one says its tolerance |
| Meshes | A third sort of body: shown, measured, cut for a drawing, never an operand |
| Building models | A part has a lasting id, a role with the standard's class names and properties; its shape is an outline, a depth and places |
| Other CAD | Faces and edges lie on exact planes, cylinders, lines and circles |
| Mills and lasers | Exact loops with holes, an offset that keeps arcs, the side and order of a cut as data |

The 2D and the 3D kernel never edit each other: both follow the book. An outline goes up into a solid; a section, a floor plan and a view come back as paths that name their faces. A drawing can be opened on a face (Work plane); that it stays there when the solid changes is still missing (6.9).

## Retiring the comparison backends

The product runs on our kernel alone. OCCT stays behind the feature `occt` of the command line, for tests. It goes when:

1. every comparison left has a test of our own: a closed form, an integral, or a bound we can prove (6.8);
2. 6.6 and 6.11 are built, each with such a test, and STEP is read back by our own reader (6.7);
3. a clean copy builds, runs its workflows and opens older files without the library installed or linked, natively and on wasm;
4. the fixture runner stays, and names no kernel.

Until then the same input means the same on every host, a feature is switched on only by its own fixture, and a difference is settled against the stated geometry, not by the other kernel's word. Free surfaces are no condition.

## How a step is built

1. The fixture and its numbers by hand.
2. A note: the method, the paper, how it fails. Read the paper, close every reference, write from the note.
3. Tests of what must hold for random shapes; they fail.
4. The code, with the check of the body after every operation.
5. Against the independent kernel, and breaking our own code on purpose to see a test fail. The time and size go into the commit.
