# 04 — Exact solids and booleans

Exact geometry (`XGeo`) is the authority for precise parts. This document
defines the boundary representation, the kernel adapter boundary, the solid
builders (extrude/revolve/loft/sweep/shell), robust booleans, sections, stable
topological naming, tessellation to preview and measurement. The kernel itself is
interchangeable; the adapter is the only place kernel handles exist.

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

pub struct XVertex { pub id: VertexId, pub point: Vec3 }
```

Rules:

- Curves and surfaces stay analytic. A cylinder is a cylinder, not a mesh.
- Every topological element carries an identity (`FaceId`, `EdgeId`,
  `VertexId`) and provenance (`FeatureId`) for stable naming (section 5).
- Loops are ordered, oriented boundary cycles; a face has one outer loop and
  zero or more hole loops.
- Tolerance travels with the body; predicates and sewing use it explicitly.
- Watertightness is a validated property, not an assumption: `validate_body`
  checks that every edge is shared by exactly two faces (manifold solid) or
  reports the open boundary.

## 2. Kernel adapter boundary

The exact kernel is hidden behind one trait. Kernel handles never escape.

```rust
pub trait KernelAdapter: Send + Sync {
    fn create_prism(&self, wire: &XWire, dir: Vec3, caps: bool) -> Result<KernelShape>;
    fn create_revolve(&self, wire: &XWire, axis: Axis, angle: Angle, caps: bool) -> Result<KernelShape>;
    fn create_loft(&self, sections: &[XWire], ruled: bool) -> Result<KernelShape>;
    fn create_sweep(&self, profile: &XWire, path: &XWire, opts: SweepOptions) -> Result<KernelShape>;
    fn boolean(&self, op: BoolOp, a: &KernelShape, b: &KernelShape) -> Result<KernelShape>;
    fn shell(&self, s: &KernelShape, thickness: f64, faces: &[FaceId]) -> Result<KernelShape>;
    fn fillet(&self, s: &KernelShape, edges: &[EdgeId], radius: f64) -> Result<KernelShape>;
    fn chamfer(&self, s: &KernelShape, edges: &[EdgeId], dist: f64) -> Result<KernelShape>;
    fn section(&self, s: &KernelShape, plane: Plane) -> Result<Vec<XWire>>;
    fn tessellate(&self, s: &KernelShape, deflection: f64) -> Result<TessResult>;
    fn measure(&self, s: &KernelShape) -> Result<MassProperties>;
    fn export(&self, s: &KernelShape, fmt: ExchangeFormat) -> Result<Vec<u8>>;
    fn import(&self, bytes: &[u8], fmt: ExchangeFormat) -> Result<KernelShape>;
    fn validate(&self, s: &KernelShape) -> Result<Validation>;
}
```

Contracts:

- `KernelShape` is an opaque owned handle; no other crate names it. Convert to
  and from the public `XGeo` at the adapter edge, or keep `XGeo` as the public
  form and `KernelShape` as an internal cache.
- Every method maps kernel failures to `Error::Kernel`/`Error::BooleanFailed`
  with detail; never abort or unwind.
- The adapter is the only place `unsafe` FFI lives; validate pointers and
  lengths, and wrap calls to catch native exceptions where the kernel throws.
- Two adapters may exist (an established external kernel and a native
  candidate); the fixture (doc 09) chooses between them. The public `XGeo` and
  the command vocabulary must not change with the adapter.
- Recommended public shape: `geometry` defines `XGeo` and the trait; each
  adapter lives in a feature-gated crate (`geometry-exact-*`).

### 2.1 Native-form vs cached-form

Keep the authoritative document geometry as `XGeo` (serializable), and a
kernel-form cache in the evaluated object for the active backend. Regeneration
rebuilds the kernel cache from `XGeo`; the document never depends on kernel
serialization.

## 3. Solid builders

### 3.1 Prism (extrude)

Input: closed planar wire (outer + holes), direction, optional taper. Output:
solid with cap faces on the start and end loops and side faces swept from each
wire edge.

```rust
pub struct PrismParams { pub direction: Vec3, pub length: Length, pub taper: f64, pub caps: bool }
```

- Side face from a line edge → planar/cylindrical ruled face; from an arc edge →
  cylindrical face. Keep analytic.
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

Fixture: through-opening cut of rectangle X∈[-490,490], Y∈[130,1310] through all
→ volume 80379904.148 mm³, opening perimeter 4320.000, still one solid.

Rules:

- Deterministic: same inputs and tolerance → same topology (record kernel
  determinism in the decision record).
- Never warp the part to make a boolean succeed.
- Preserve identities of untouched faces where the kernel exposes history;
  otherwise re-run stable naming (section 5).

## 5. Stable topological naming

Dimensions, constraints and references must survive regeneration. This is the
hardest identity problem in exact modelling.

Goals: after an edit (e.g. changing one opening width), the faces/edges that did
not change conceptually keep the same `FaceId`/`EdgeId`; a reference that no
longer has a successor becomes explicitly unresolved.

Design (pragmatic, layered):

1. **Feature provenance**: every face/edge records the `FeatureId` and a local
   sub-identifier assigned at creation (e.g. "prism side of profile segment 3",
   "cap", "boolean tool face 2"). Stable across parameter changes of the same
   feature.
2. **Kernel history**: if the kernel reports which input faces map to output
   faces (boolean/fillet history), use it to propagate ids.
3. **Geometric signature**: for elements without history, compute a signature
   (surface type, adjacency pattern, relative position, normal direction) and
   match against the previous revision within tolerance.
4. **Unresolved state**: if no unique successor exists, mark the reference
   `Unresolved` and surface it to the user; never rebind to a different element.

```rust
pub struct TopoId { pub feature: FeatureId, pub local: LocalId, pub kind: ElemKind }
pub enum Resolved { Ok(TopoId), Unresolved { reason: String }, Ambiguous { candidates: Vec<TopoId> } }
```

Rules:

- Names are deterministic and persisted with the document.
- The fixture requires: editing the shared opening width updates every instance
  and moves no other face; dimensions resolve. Record the naming scheme's tested
  success rate in the decision record.
- Mesh/`AttrMesh` provenance back-maps (doc 02) carry these ids to picking.

## 6. Sections

Plane–solid intersection returns exact loops (lines/arcs/ellipses/NURBS).

```rust
pub fn section(body: &XGeo, plane: Plane, tol: Tolerance) -> Result<Vec<XWire>>;
```

Rules:

- Loops are exact wires; compute area/perimeter analytically where possible.
- Tessellation for preview is separate and deflection-bounded.
- Fixture: plane X=0 → area 47880.000 mm², 2 loops, outer loop height 1600.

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

- [ ] Fixture solid is watertight: 1 solid, 1 closed shell.
- [ ] Extrude volume/bbox match analytic values within tolerance.
- [ ] Through-cut yields the exact volume and perimeter, one solid.
- [ ] Near-coincident cut yields a documented valid result or a named `Sliver`
      rejection, never a crash.
- [ ] Section returns the exact area, loop count and height.
- [ ] Editing the shared opening width updates every instance and moves no other
      face; dimensions resolve or surface unresolved.
- [ ] Tessellation stays within deflection and carries a correct back-map.
- [ ] No kernel handle type is visible outside the adapter crate.
- [ ] Every failure case returns a typed error with the document unchanged.
