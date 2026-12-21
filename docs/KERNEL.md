# Kernel: the functionality spine

Ludwig's own boundary-representation kernel, in pure Rust. It is built in
stages, and each stage is driven by what the design process needs
([PROCESS.md](PROCESS.md)). See [the retirement gates](#retiring-the-comparison-backends) and the
[provenance decision](decisions/kernel.md). Engineering notes and reference maps
live in the ignored `lab/kernel/`.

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
2. **K1 experiment.** Compare storing rounded vertex positions with deriving planar corners from
   their supporting planes. Rotate a prism and slice it at 40 levels. Check closure, incidence, winding,
   tolerance growth and area against analytic results. Test three near vertices where the two extremes
   disagree. Require an admissible common point for the whole group or report ambiguity. Permute allocation
   order. Keep the decision independent of arena indices. Test curved joins before generalizing the rule.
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
| Surfaces | plane | cylinder | cone, sphere, torus, NURBS |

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

In `kernel`, separate the topology store, surface and curve evaluation, construction, validity checks and
queries. Topology records incidence and orientation. Geometry answers where points lie. A coedge is one
directed use of a shared edge in a face loop. It stores the sense and the curve in the surface's coordinates.
A builder owns a private candidate. Only a checked body can enter evaluation. References to authored spans
and generated roles leave through the adapter as provenance. Internal indices die with the candidate.

Start with closed, orientable polygonal solids. Check each shell for connected faces, closed ordered loops,
opposite paired edge uses, one connected fan per vertex, oriented outer and hole loops, plane residuals,
self-intersection and outward orientation. Test topology independently of mass. For a connected shell of
genus g with planar faces, count V − E + Σ(1 − holes per face) = 2 − 2g. A box gives 8 − 12 + 6 = 2.
A rectangular prism with one through hole gives 16 − 24 + (10 − 2) = 0. Check signed volume independently.
Inject a reversed use, missing twin, pinched vertex, crossing loop and off-plane corner. Each must name the
fault and affected inputs without changing the prior body. Repeat with shuffled allocation and reversed
profile input. Keep the vertex representation open until the [K1 experiment](#retiring-the-comparison-backends).

At K2 extend the single-loop prism contract with a region sweep and source correspondence. Give adapters
an explicit unsupported result where needed. A hole swept with the outer loop proves no Boolean operation.
Test cut, union and intersection independently, including coincident and near-touching failures.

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
cuts and sections. K3 takes the arched-frame fixture after K2 qualifies. Test topology, measurement, lineage,
refusals and rollback on native and WASI. For the backend transition and size evidence, see the
[follow-on milestones](../PLAN.md#follow-on-architecture-milestones).

| Stage | Capability | Process need |
|---|---|---|
| **K0 math** (built) | Vectors and transforms; exact orientation and in-circle predicates; interval bounds; root finding; plane, line and circle intersection in closed form; areas of line and arc loops | everything |
| **K1 topology** | Half-edge body; Euler operators (make or kill vertex, edge, face, loop); the validity checker; mass properties of a polyhedral body | everything |
| **K2 prismatic** | Extrude a polygon with holes; box. Booleans on planar bodies: union, cut, common, split by plane. Exact planar section → loops and areas. Point-in-solid. Bounding box. Area by face filter (orientation, tag). Tessellation of planar faces | massing options, envelope intersection (zoning), floors by slicing, floor and facade areas, volumes; walls, slabs, openings |
| **K3 round** | Cylinders and arcs in profiles; plane–cylinder booleans and sections (lines, circles, ellipses); tessellation by chord tolerance | round columns, curved walls, pipes, rounded corners |
| **K4 drawings** | Exact hidden-line projection of bodies to a view plane, with visible and hidden edges, silhouettes of cylinders and section cuts with their face tags (for hatching); 2D offsets of loops | plans, sections, elevations, details; drawing sets as a function of a revision |
| **K5 detail and exchange** | Offset faces and shell (wall layers, linings); constant-radius fillets and chamfers between planes and cylinders; distance and interference (clash) between bodies; STEP write | layered types, quantities per layer, clash checks, technical design, export to consultants |
| **K6 later** | Sweep along a path (handrails, profiles), loft, NURBS curves and surfaces, STEP read, unfolding of sheet parts, CNC contours with tool offset | freeform facades, fabrication and shop drawings |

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
