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

## Operations and queries by stage

Each stage is shipped as a `KernelAdapter` that must pass the fixture before
the engine uses it. Each row says which process stage needs it.

| Stage | Capability | Process need |
|---|---|---|
| **K0 math** | Vectors and transforms; exact orientation and in-circle predicates; interval bounds; root finding; plane, line and circle intersection in closed form | everything |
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
