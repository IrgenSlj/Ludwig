# Kernel: the functionality spine

Ludwig's own boundary-representation kernel, in pure Rust. It is built in
stages, and each stage is driven by what the design process needs
([PROCESS.md](PROCESS.md)). Decision and gate: MASTERPLAN P1. Provenance
rule: DECISIONS, "Kernel provenance". Engineering notes and reference maps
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
8. **Oracle-gated.** An operation is done when it matches the reference
   kernel's exact numbers on the shared fixtures (`ludwig-qualify`).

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
| Curves | line segment, circle, arc | ellipse (plane ∩ cylinder) | NURBS |
| Surfaces | plane | cylinder | cone, sphere, torus, NURBS |

- **Storage:** arenas with typed indices inside one body. Indices never
  leave the kernel crate. Outside, entities are reached through
  `ShapeKey` and generative names, as today.
- **Attributes:** a face, edge or body may carry opaque tags (a label, a
  layer, a material slot). Operations carry tags through by provenance, so
  that labels given to geometry come back out of later operations.
- **Units:** millimetres, `f64`.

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
  subnormal step, so the sign is exact; `tests/exact_predicates.rs` checks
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
  and 30°, 45° and 60° are correctly rounded. `tests/determinism.rs` pins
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
