# 03 — Profiles and 2D drafting

Ludwig is precision-first and architecture-oriented: most work begins as a 2D
profile on a construction plane, then becomes an exact wire, then a solid. This
document defines the profile model, analytic curves, sketch entities, the
optional constraint solver, 2D editing operators, snapping and validation. All
profile geometry is exact (`f64`), independent of any tessellation.

## 1. Construction plane and local frame

A sketch lives on a construction plane with an origin and an orthonormal frame.

```rust
pub struct ConstructionPlane {
    pub origin: Vec3,          // exact, document units (mm)
    pub x_axis: Vec3,          // unit
    pub y_axis: Vec3,          // unit, x × y = normal
    // local (u,v) -> world: origin + u*x_axis + v*y_axis
}
```

Rules:

- Profile coordinates are 2D (`Vec2`) in plane space; the plane maps them to
  world. Moving the plane must not change the profile's local values.
- The survey/placement transform is document metadata, stored separately from
  the construction plane and part coordinates (see [PLAN.md](../../PLAN.md) and
  [ARCHITECTURE.md](../ARCHITECTURE.md)). Editing it never changes the profile.
- Right-handed; Z up for the world; the plane's normal defines the extrude
  direction by default.

## 2. Analytic curve model

Profiles are ordered boundary segments. Keep curves analytic — never replace an
arc with a polyline in the exact model.

```rust
pub enum Curve2 {
    Line   { a: Vec2, b: Vec2 },
    Arc    { center: Vec2, radius: f64, start_angle: f64, sweep_angle: f64, ccw: bool },
    Circle { center: Vec2, radius: f64 },
    Ellipse{ center: Vec2, x_axis: Vec2, y_axis: Vec2, start: f64, sweep: f64 }, // half-axes vectors
    Bezier { p: [Vec2; 4] },                 // cubic
    Spline { degree: u8, ctrl: Vec<Vec2>, knots: Vec<f64>, weights: Option<Vec<f64>> }, // NURBS
}
```

Each curve exposes:

```rust
impl Curve2 {
    pub fn start(&self) -> Vec2;
    pub fn end(&self) -> Vec2;
    pub fn point_at(&self, t: f64) -> Vec2;          // t in [0,1]
    pub fn tangent_at(&self, t: f64) -> Vec2;        // unnormalised ok
    pub fn length(&self) -> f64;                     // analytic where possible
    pub fn bbox(&self) -> Bounds;
    pub fn reversed(&self) -> Self;
    pub fn split(&self, t: f64) -> (Self, Self);     // exact split
    pub fn is_circular_arc(&self) -> bool;
}
```

Requirements:

- Circle/arc length is analytic (`r·|sweep|`); do not approximate.
- Split of an arc yields two arcs sharing an endpoint; split of a Bézier/NURBS
  uses exact de Casteljau / knot insertion.
- Tolerance is passed to length/intersection helpers; the curve type itself
  stays exact.
- Serialization is exact (store endpoints/centre/radius/angles, not sampled
  points).

## 3. Profile representation

```rust
pub struct Profile {
    pub id: StableProfileId,
    pub plane: ConstructionPlane,
    pub segments: Vec<Segment>,
    pub closed: bool,
    pub orientation: Orientation,     // Ccw | Cw | Undefined
}

pub struct Segment {
    pub curve: Curve2,
    pub start_vertex: StablePointId,  // identity for constraints/dimensions
    pub end_vertex: StablePointId,
    pub reversed: bool,
}
```

Rules:

- Segments are ordered and share endpoints (within tolerance). Each junction is a
  named point for constraint and dimension references.
- A closed profile has `segments.last().end == segments.first().start`.
- Orientation is the signed area sign; enforce counter-clockwise for outer
  boundaries by convention, but accept and normalise.
- Holes are separate closed profiles; a region is an outer profile plus holes
  (doc 04 handles region → face).

## 4. Profile validation

Validation is a pure function returning typed errors; it never mutates.

```rust
pub fn validate_profile(p: &Profile, tol: Tolerance) -> Result<ProfileInfo>;

pub struct ProfileInfo {
    pub area: f64,
    pub perimeter: f64,
    pub orientation: Orientation,
    pub segment_count: usize,
    pub vertex_count: usize,
}
```

Checks, in order:

1. **Closure**: consecutive endpoints coincide within `tol.linear`; else
   `Error::OpenBoundary { gap }`. (Fixture: "open boundary names the gap".)
2. **Non-degenerate segments**: length > `tol.linear`; radius > 0; else
   `Error::Degenerate`. (Fixture: zero-width slit.)
3. **Simple (no self-intersection)**: test all segment pairs with exact
   predicates; arcs/circles use exact analytic intersection; else
   `Error::SelfIntersection`. (Fixture: bowtie.)
4. **Tangent continuity where declared**: optional; report breaks, don't fail
   unless the profile requires it.
5. **Area sign and magnitude.** Integrate in a local frame, including arc contributions. Check orientation
   and degeneracy against an area budget in mm². Exercise the far-origin regression in PLAN V51.6.

Arc handling for the fixture: radius 1275.000, centre (600, 325) in the local frame, sagitta 150.000,
chord at Y=1500 = 989.949 mm, perimeter 5349.391 mm, area 1861486.878 mm². These
are acceptance values; a polyline approximation must fail them.

## 5. Sketch entities (authoring model)

Authoring is a superset of `Profile`: a sketch may be open while being drawn.

```rust
pub enum SketchEntity {
    Point { id: PointId, p: Vec2 },
    Line { id: CurveId, a: PointId, b: PointId },
    Arc { id: CurveId, center: PointId, radius: f64, start: f64, sweep: f64 },
    Circle { id: CurveId, center: PointId, radius: f64 },
    Spline { id: CurveId, ctrl: Vec<PointId>, degree: u8 },
}
pub struct Sketch {
    pub plane: ConstructionPlane,
    pub points: Arena<SketchPoint>,
    pub entities: Arena<SketchEntity>,
    pub constraints: Vec<Constraint>,
    pub dimensions: Vec<Dimension>,
}
```

Points carry identity so constraints and dimensions reference them stably. When
the sketch is closed into a profile, entity order is derived; point identities
persist into `Profile.segments`.

## 6. Constraints and the solver (optional phase, doc FEATURES D-05/D-06)

A small numeric solver handles parametric intent. It is optional for the first
milestone (the fixture uses fixed coordinates) but specified now so it is
designed into the data model.

```rust
pub enum Constraint {
    Coincident(PointId, PointId),
    Horizontal(CurveId), Vertical(CurveId),
    Parallel(CurveId, CurveId), Perpendicular(CurveId, CurveId),
    Tangent(CurveId, CurveId), Equal(CurveId, CurveId),
    Distance(PointId, PointId, Length),
    PointLineDistance(PointId, CurveId, Length),
    Radius(CurveId, Length), Angle(CurveId, CurveId, Angle),
    Fix(PointId),
}
pub struct Dimension { pub constraint: Constraint, pub label: String, pub reference: bool }
```

Solver design:

- Unknowns: the 2D coordinates of non-fixed points (and arc radii/angles where
  free). Build a residual vector `r(x)`; solve `r(x) = 0` by damped
  Gauss–Newton / Levenberg–Marquardt.
- Jacobian: analytic per constraint where possible, otherwise complex-step or
  central differences; sparse assembly.
- Convergence: residual norm ≤ tolerance; cap iterations; report `Converged`,
  `UnderConstrained { dof }`, `OverConstrained { conflicts }`, `Failed`.
- DOF analysis: rank of the Jacobian via QR/SVD; DOF = unknowns − rank. Name
  conflicting constraints when over-constrained.
- Dragging: while dragging, add a temporary soft "follow" residual on the
  grabbed point; solve; on commit, freeze and validate.
- Determinism: fixed variable ordering; no randomness.

Rules:

- The solver mutates only the sketch, never the document.
- A failed solve leaves the previous valid sketch intact.
- Solved geometry feeds the profile; exact curve types are preserved (an arc
  solved from constraints stays an arc).

## 7. 2D editing operators

Each operator acts on a working copy and returns an `OpReport`. They preserve
closure when the input was closed, or return a typed error.

| Operator | Behaviour |
|---|---|
| Add vertex | Insert a point into a segment (line splits; arc stays an arc if split analytically; spline inserts a knot). |
| Move vertex | Move a junction; adjacent segments follow (line endpoints move; arcs adjust or stay circular per mode). |
| Delete vertex | Merge adjacent segments; must stay valid or error. |
| Fillet | Replace a corner with a tangent arc of given radius; compute tangency exactly. |
| Chamfer | Replace a corner with a line at a given distance; compute split points. |
| Offset | Offset a closed profile inward/outward by a distance; handle self-intersections (miter/round/square); detect collapse. |
| Trim | Cut a segment at the nearest intersection with another. |
| Extend | Extend a segment to meet another within tolerance. |
| Split | Split a segment at a parameter or point. |
| Join | Join two open endpoints into one segment set. |
| Mirror | Mirror about an axis; optionally weld. |
| Rectangular/polar array | Repeat a closed profile on a grid/ring. |

Contract:

- Exact arithmetic for tangent/offset geometry; arcs stay arcs.
- Agents of failure: `OpenBoundary`, `SelfIntersection`, `Degenerate`, `Sliver`.
- Each operator defines attribute/dimension remapping and records it.

## 8. Snapping targets

Snapping resolves in exact plane space before projection; the preview only
displays the marker (doc 08).

```rust
pub enum SnapKind {
    Endpoint, Midpoint, Center, Quadrant,
    Intersection, Tangent, Perpendicular, OnCurve,
    Grid, Vertex, Edge, Face, Origin, Axis,
}
pub struct SnapCandidate {
    pub kind: SnapKind,
    pub point: Vec2,            // exact (plane space) or Vec3 (world)
    pub source: SnapSource,     // curve/vertex/edge/face id
    pub priority: u8,
}
pub fn snap(sketch: &Sketch, cursor: Vec2, mask: SnapMask, tol: f64) -> Option<SnapCandidate>;
```

Rules:

- Enumerate candidates within the screen/plane tolerance, choose by priority,
  then by distance. Intersection/tangent use exact analytic solutions.
- Grid snap uses the plane grid spacing; axis snap uses plane axes.
- ON/OFF per kind is a tool setting, carried in the tool state (doc 08), not the
  document.

## 9. Profile → geometry conversion

- **Profile → XGeo wire**: each segment becomes an analytic edge; junctions
  become shared vertices; the wire is closed. Arcs remain circular edges.
- **Profile → exact face**: a closed planar profile becomes a planar face with a
  wire outer boundary and optional hole wires; handed to the kernel (doc 04).
- **Profile → preview.** Tessellate within declared deflection and keep the source intervals.

```rust
pub trait ProfileExtrude {
    fn to_wire(&self) -> Result<XWire>;
    fn to_face(&self, holes: &[Profile]) -> Result<XFace>;
    fn to_attr_mesh(&self, deflection: f64) -> Result<AttrMesh>;
}
```

Rules:

- Exact conversion never tessellates; preview conversion always declares its
  deflection.
- Vertex/point identity flows into exact edges so dimensions can reference them.
- Tessellation is deterministic. A pick returns to the analytic source through the provenance map.

## 10. Dimension and identity persistence

Dimensions and constraints reference stable point/segment identities, not array
indices. When a profile is edited:
- Surviving points keep their `StablePointId`.
- Split points create new stable ids derived from parent + parameter.
- Deleted points mark referencing dimensions unresolved (doc 07), never silently
  rebind to a different point.

## 11. Acceptance for this document

A ticked box names the test that proves it, as `crate: test`. An open one says nothing about the code.

- [x] Fixture profile yields 4 edges (3 line, 1 arc), area 1861486.878 mm²,
      perimeter 5349.391 mm, chord at Y=1500 = 989.949 mm.
      `geometry: fixture_outer_area_matches_closed_form`, `arc_crossing_a_line_is_found`; `math: moments_give_centroid_and_length`
- [x] Bowtie rejected as self-intersection; open boundary names the gap;
      zero-width slit rejected as degenerate; document unchanged in all three.
      `geometry: open_loop_names_the_gap`; `engine: every_refusal_is_named_and_leaves_the_document`
- [ ] Fillets meet both carriers tangentially. Chamfers preserve the specified setbacks.
      Check offset distance and keep circular arcs analytic.
- [ ] Constraint solver solves the tangent/parallel/perpendicular set; reports
      DOF and conflicts; failed solve leaves prior sketch intact.
- [x] Snapping resolves endpoints, centers, intersections and tangents to exact
      points, independent of viewport pixel size.
      `plane: centres_and_quadrants_are_exact`, `where_two_curves_cross`, `tangent_from_the_last_point`, `a_snap_is_found_again`
- [ ] Profile → exact wire/face preserves analytic arcs; → `AttrMesh` within
      deflection; point identities persist.
