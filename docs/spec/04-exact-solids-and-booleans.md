# 04 — Exact solids and booleans

Exact geometry (`XGeo`) is the authority for precise parts. This document
defines the boundary representation, the kernel adapter boundary, the solid
builders (extrude/revolve/loft/sweep/shell), robust booleans, sections, stable
topological naming, tessellation to preview and measurement. [KERNEL](../KERNEL.md) defines the supported subset by stage. Types below sketch internal data.

## 1. Boundary representation

```rust
pub struct XGeo {
    pub bodies: Vec<Body>,
    pub tolerance: Tolerance,
}

pub struct Body {
    pub shells: Vec<Shell>,          // outer + inner (cavities)
    pub kind: BodyKind,              // Solid | Sheet | Wire | Compound
    pub source: FeatureId,           // which builder produced it
}

pub struct Shell {
    pub faces: Vec<FaceId>,
    pub closed: bool,
}

pub struct XFace {
    pub id: FaceId,
    pub surface: Surface,            // Plane | Cylinder | Cone | Sphere | Torus | Nurbs
    pub bounds: Vec<EdgeLoop>,       // outer loop + hole loops
    pub orientation: Sense,          // Forward | Reversed
    pub provenance: FeatureId,
}

pub struct XEdge {
    pub id: EdgeId,
    pub curve: Curve3,               // Line | Circle | Ellipse | Nurbs
    pub start: VertexId,
    pub end: VertexId,
    pub adjacent_faces: Vec<FaceId>,
}

pub struct XVertex { pub id: VertexId, pub position: VertexGeometry } // K1 checks support and residuals
```

Rules:

- Curves and surfaces stay analytic. A cylinder is a cylinder, not a mesh.
- Use private topology indices. Each face loop orders directed edge uses with orientation, trimmed
  bounds and a parameter-space curve. Test shell validity and per-entity tolerances with the
  [K1 checker](../KERNEL.md#k1-topology-and-validity). A closed edge count alone cannot certify a body.

## 2. Kernel adapter boundary

[`KernelAdapter`](../../crates/geometry/src/kernel.rs) is the Rust contract. One worker owns the
adapter and its transient keys. Callers receive typed failures, checked measures and source correspondence.
Keep internal arenas and native handles private. The host chooses the implementation. Temporary adapters
supply comparison evidence under [the retirement plan](../KERNEL.md#retiring-the-comparison-backends).

Store authored profiles, placements and feature parameters. Rebuild exact bodies and display data.
Use the same validated planar loops for drafting and extrusion. Add unsupported operations only as their
fixtures qualify. A portable command never silently selects a different kernel.

## 3. Solid builders

### 3.1 Prism (extrude)

Sweep an oriented region with an outer loop and optional holes along its normal. Cap the start and
end and create one side per input edge.

```rust
pub struct PrismParams { pub region: PlanarRegion, pub depth: PositiveDepthMm }
```

- Start with perpendicular, untapered extrusion. A straight side sweeps a plane at K2.
  Circular arcs sweep cylinders at K3. A tapered sweep needs its own surface tests.
- Caps are planar faces bounded by the wire loops.
- Fixture: profile extruded +Z by 90.000 mm → volume 167533819.064210 mm³,
  bbox (0,0,0)–(1200,1600,90).

### 3.2 Revolve

Input: planar wire, axis in the same plane, angle. Output: revolved solid.
Arc edges revolve to toroidal/spherical surfaces; line edges to cones/cylinders.
Caps if angle < full turn and `caps`.

### 3.3 Loft and sweep

- Loft: ordered sections (wires) joined by ruled or smooth faces; require
  compatible segment counts or resample analytically.
- Sweep: profile along a path, with orientation frames (Frenet or fixed-up),
  torsion handling, and end caps. Guard against self-intersection and frame
  flips; report `Sliver`/`BooleanFailed` if degeneracy.

### 3.4 Shell / offset / solidify

Shell removes selected faces and offsets the rest by a thickness, producing an
inner cavity. Offset a whole body for a hollow part (fixture-style frames).
Validate wall thickness against tolerance; reject if the offset collapses.

## 4. Booleans

Boolean is the highest-risk exact operation. Use the kernel's robust boolean;
do not hand-roll mesh CSG for exact parts.

```rust
pub enum BoolOp { Union, Difference, Intersect }
```

Contract and procedure:

1. **Validate inputs**: both bodies valid and closed; else `Error::Validation`.
2. **Run kernel boolean** at the declared tolerance; request tolerance-aware
   processing.
3. **Handle near-coincident geometry**: coplanar faces, tangent faces and
   sub-tolerance overlaps are the failure mode. Policy is explicit and recorded:
   - **Heal**: merge near-coincident faces within tolerance when the result stays
     valid.
   - **Reject**: return `Error::Sliver { width, limit }` naming the sliver.
   The fixture fixes Ludwig's policy as reject: a cut boundary within 0.1 mm of
   the part boundary fails with `near_coincident_cut` before the kernel runs,
   and a nearby cut at 1.0 mm must succeed.
4. **Validate output**: closed shell, manifold, expected volume sign, no
   zero-area faces beyond tolerance.
5. **Recover on failure**: discard the working result; the prior body is intact.

For the [frame](../../fixtures/modeling/frame-detail.md), cut x = 110…1090 and y = 200…1380 through
90 mm. Expect one solid of 63,457,819.064210 mm³ and an opening perimeter of 4,320 mm.

Rules:

- Deterministic: same inputs and tolerance → same topology (record kernel
  determinism in the decision record).
- Never warp the part to make a boolean succeed.
- Preserve identities of untouched faces where the kernel exposes history;
  otherwise re-run stable naming (section 5).

## 5. Stable topological naming

Dimensions, constraints and references must survive regeneration. This is the
hardest identity problem in exact modelling.

Use [source correspondence](../ARCHITECTURE.md#identity-across-edits) through generation, split,
merge and removal. Surface and adjacency tests can reject candidates. They cannot establish provenance
on their own. Test aligned openings before relying on a generated name for an edit.

```rust
pub struct TopoId { pub feature: FeatureId, pub local: LocalId, pub kind: ElemKind }
pub enum Resolved { Ok(TopoId), Unresolved { reason: String }, Ambiguous { candidates: Vec<TopoId> } }
```

Rules:

- Names are deterministic and persisted with the document.
- The fixture requires: editing the shared opening width updates every instance
  and moves no other face; dimensions resolve. Record the naming scheme's tested
  success rate in the decision record.
- Display meshes carry source references for picking.

## 6. Sections

Plane–solid intersection returns exact loops (lines/arcs/ellipses/NURBS).

```rust
pub fn section(body: &XGeo, plane: Plane, tol: Tolerance) -> Result<Vec<XWire>>;
```

Rules:

- Loops are exact wires; compute area/perimeter analytically where possible.
- Tessellation for preview is separate and deflection-bounded.
- At z = 45 mm the base frame has two loops, height 1,600 mm and net area 705,086.878491 mm².

## 7. Measurement

```rust
pub struct MassProperties {
    pub volume: f64, pub surface_area: f64, pub centroid: Vec3,
    pub bbox: Bounds, pub inertia: Option<Mat3>,
}
```

Compute with the kernel where it is reliable; verify against analytic values in
tests. Report the kernel's tolerance alongside the number. Fixture volumes:
step 2 = 167533819.064210 mm³, step 3 = 63457819.064210 mm³, step 5 per
instance = 61333819.064210 mm³ (`fixtures/modeling/frame-detail.md`). Tolerance: 0.01 mm linear, 1e-6 relative for area/volume.

## 8. Tessellation to preview

The adapter's `tessellate` produces preview geometry plus a provenance map.

```rust
pub struct TessResult {
    pub positions: Vec<[f32;3]>,
    pub normals: Vec<[f32;3]>,
    pub indices: Vec<[i32;3]>,          // triangulated for preview
    pub tri_to_face: Vec<FaceId>,
    pub edge_segments: Vec<([f32;3],[f32;3], EdgeId)>, // for edge overlays/snapping
    pub deflection: f64,
}
```

Rules:

- Adaptive deflection: chordal and angular limits derived from part size and
  tolerance; record the value.
- Deterministic ordering.
- Keep edge segments for edge display and snapping; analytic snapping still uses
  exact targets (doc 08).
- Rebuild from `XGeo` whenever the part changes; never treat the tessellation as
  authority.

## 9. Failure recovery

Every operation runs against a working copy. On any typed error:
- discard the working copy,
- leave the committed body and revision untouched,
- return the error with context.

The fixture's failure cases (self-intersecting sketch, degenerate profile, open
boundary, near-coincident cut, stale revision, mixed units) must all behave this
way; a crash, silent invalid solid, or revision bump is a failure.

## 10. Acceptance for this document

A ticked box names the test that proves it, as `crate: test`. An open one says nothing about the code. The fixture has an arch:
our own kernel proves its solid, cut and section with a straight head today (`engine: the_flat_frame_measures_and_cuts_exactly`),
and the boxes wait for K3.

- [ ] Fixture solid is watertight: 1 solid, 1 closed shell.
- [ ] Extrude volume/bbox match analytic values within tolerance.
- [ ] Through-cut yields the exact volume and perimeter, one solid.
- [x] Near-coincident cut yields a documented valid result or a named `Sliver`
      rejection, never a crash.
      `engine: every_refusal_is_named_and_leaves_the_document`
- [ ] Section returns the exact area, loop count and height.
- [ ] Editing the shared opening width updates every instance and moves no other
      face; dimensions resolve or surface unresolved.
- [ ] Tessellation stays within deflection and carries a correct back-map.
- [x] No kernel handle type is visible outside the adapter crate.
      `qualify: workspace_crates_depend_only_downward`
- [x] Every failure case returns a typed error with the document unchanged.
      `engine: every_refusal_is_named_and_leaves_the_document`
