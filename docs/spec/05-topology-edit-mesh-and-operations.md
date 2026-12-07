# 05 — Topology edit mesh and operators

`TopoMesh` is the connectivity-rich editable mesh used for direct polygon
modelling, profile editing, mesh-based modifiers and mesh booleans. It is not the
persisted authority for exact parts; it converts to and from `AttrMesh` and
informs `XGeo` at the margin. This document defines its structures, invariants,
operators, validation and transactional application.

## 1. Why a separate connectivity structure

`AttrMesh` is a flat, dense encoding optimised for evaluation and upload. Editing
needs fast adjacency (what edges meet at this vertex, what faces share this
edge, what loops bound this face). A connectivity structure with explicit radial,
disk and cycle links makes these O(degree) instead of O(n). Use it only during
editing and mesh operations; flatten back to `AttrMesh` for evaluation and
preview.

## 2. Element structures

Mirror the proven connectivity design: vertices, edges, loops and faces, with a
shared header carrying flags and an optional per-element attribute block.

```rust
pub struct ElemHeader {
    pub flags: ElemFlags,        // select, hidden, seam, smooth, tag bits
    pub index: i32,              // -1 = unset; used by tools/tessellation
}

pub struct Vertex {
    pub head: ElemHeader,
    pub co: Vec3,                // exact; preview converts
    pub no: Vec3,
    pub edge: Option<EdgeH>,     // any incident edge; anchor of the disk cycle
}

pub struct Edge {
    pub head: ElemHeader,
    pub v1: VertexH,
    pub v2: VertexH,
    pub loop_: Option<LoopH>,    // any loop using this edge; anchor of the radial cycle
    pub disk_v1: DiskLink,       // next/prev edges around v1
    pub disk_v2: DiskLink,       // next/prev edges around v2
}

pub struct Loop {
    pub head: ElemHeader,        // loops carry corner-domain attributes (uv, colour)
    pub v: VertexH,              // vertex this corner points to
    pub e: EdgeH,                // edge this corner uses
    pub f: FaceH,                // face this corner belongs to (back-pointer)
    pub radial_next: LoopH,      // next loop around the same edge
    pub radial_prev: LoopH,
    pub next: LoopH,             // next corner in the same face (winding)
    pub prev: LoopH,
}

pub struct Face {
    pub head: ElemHeader,
    pub first_loop: LoopH,       // anchor of the face's corner cycle
    pub len: u32,                // number of corners
    pub no: Vec3,
    pub material_index: i32,
}

pub struct DiskLink { pub next: EdgeH, pub prev: EdgeH }
```

Design notes:

- Vertex stores one incident edge; walking `disk_v1`/`disk_v2` enumerates all
  incident edges (the disk cycle). Edge stores one loop; walking
  `radial_next`/`radial_prev` enumerates all faces sharing the edge (the radial
  cycle). Face stores one loop; walking `next`/`prev` enumerates its corners (the
  cycle). Direction of the face cycle defines winding.
- The header is kept small (two machine words plus flags/index); attribute data
  is external (section 3), not inline per element.
- Use `Option<Handle>` rather than null pointers. Handles are generational
  (doc 01) so removed elements are detectable.

## 3. Storage: pools, index tables, attributes

```rust
pub struct TopoMesh {
    pub verts: Arena<Vertex>,
    pub edges: Arena<Edge>,
    pub loops: Arena<Loop>,
    pub faces: Arena<Face>,
    // attributes: per-domain typed layers (same vocabulary as AttrMesh)
    pub vattr: AttributeStorage,
    pub eattr: AttributeStorage,
    pub fattr: AttributeStorage,
    pub lattr: AttributeStorage,
    // lazily built dense handle tables for indexed algorithms
    vt: Option<Vec<VertexH>>, et: Option<Vec<EdgeH>>, ft: Option<Vec<FaceH>>,
    index_dirty: ElemTypeSet,
    pub selectmode: SelectMode,     // Vertex | Edge | Face
    pub active: Option<ActiveElem>, // selection order / active element
    pub select_order: Vec<ActiveElem>,
    pub errors: Vec<OpError>,
}
```

Rules:

- Arenas give stable handles during an operation; free-list reuse gives O(1)
  remove and O(n) iteration.
- Index tables (`vtable`/`etable`/`ftable` equivalents) map dense index ↔ handle
  for algorithms needing arrays; rebuild lazily when dirty.
- Attributes are per-domain typed layers (doc 02 vocabulary). In `TopoMesh`,
  resolve layers to typed spans for an operation, then write back.
- Selection is stored as per-element flags plus an ordered `select_order` list
  (mirrors "selection order" behaviour: tools may use order); the active element
  is separate so it can be active while unselected.
- Keep a per-operation error stack for diagnostics.

## 4. Invariants

These must hold after every successful operation; validation checks them.

1. **Edge/vertex consistency**: `e.v1 != e.v2`; both endpoints exist; the edge
   appears exactly twice in the disk cycles of its endpoints.
2. **Disk cycle**: for vertex `v`, following `disk_v*` returns to the anchor and
   visits each incident edge exactly once; each visited edge contains `v`.
3. **Radial cycle**: for edge `e`, following `radial_next` from `e.loop_` returns
   to the anchor; every loop in the cycle has `l.e == e`; each loop's face is
   distinct within the cycle (a manifold edge has exactly two loops; boundary
   has one).
4. **Face cycle**: following `next` from `f.first_loop` returns to the anchor and
   visits exactly `f.len` loops; every loop has `l.f == f`; consecutive loops
   share a vertex (`l.next.v` equals the next loop's `v` in winding).
5. **Loop consistency**: `l.v` is an endpoint of `l.e`; `l.e` connects the
   current corner vertex to the next corner's vertex.
6. **No duplicates**: no two edges connect the same vertex pair; no two faces
   have the same vertex cycle (unless intentional doubles, which validation
   rejects for solids).
7. **Manifoldness (for solid operations)**: every edge is shared by exactly two
   faces; every vertex has a single closed fan.

## 5. Validation and repair

```rust
pub fn validate(m: &TopoMesh) -> ValidationReport;
pub struct ValidationReport {
    pub manifold: bool,
    pub boundary_edges: Vec<EdgeH>,
    pub non_manifold_edges: Vec<EdgeH>,
    pub wire_edges: Vec<EdgeH>,
    pub inconsistent_loops: Vec<LoopH>,
    pub duplicate_faces: Vec<FaceH>,
}

pub fn weld(m: &mut TopoMesh, tol: f64) -> Result<OpReport>;        // merge by distance
pub fn remove_doubles(m: &mut TopoMesh, tol: f64) -> Result<OpReport>;
pub fn remove_non_manifold(m: &mut TopoMesh) -> Result<OpReport>;
pub fn recalc_normals(m: &mut TopoMesh, inside: bool) -> Result<OpReport>;
```

Repair order: weld vertices → rebuild disk links → remove duplicate/degenerate
edges and faces → rebuild radial links → validate.

## 6. Primitive builders

Each builder returns a manifold `TopoMesh` with correct Euler characteristic.

| Primitive | Notes |
|---|---|
| Plane/grid | Subdivisions in u and v; grid quads. |
| Box | Six quads, shared vertices. |
| Circle | n-gon or ring + fan; expose as profile if planar. |
| Cylinder/cone | Side ring quads + cap n-gons/fans. |
| Sphere | UV sphere and icosphere variants. |
| Torus | Major/minor ring quads. |
| Empty mesh | For building from scratch. |

```rust
pub struct MeshPrimitive { /* kind + parameters */ }
pub fn build_primitive(p: &MeshPrimitive) -> Result<TopoMesh>;
```

All builders accept an optional transform and a material slot; they produce
deterministic vertex/face order.

## 7. Editing operators

Each operator runs on a working copy, takes a selection and an operation
context, returns an `OpReport`, and defines attribute propagation (doc 02 §10).

```rust
pub struct OpContext { pub tol: Tolerance, pub units: Units, pub cancel: CancelToken }
pub trait MeshOp { fn run(&self, m: &mut TopoMesh, sel: &Selection, ctx: &OpContext) -> Result<OpReport>; }
```

### 7.1 Region extrude

1. Determine the boundary loop(s) between selected and unselected faces.
2. Duplicate the boundary vertices and the region's connected interior.
3. Create side quads along boundary edges connecting old and new loops.
4. Move new geometry along the extrude axis/free direction.
5. Reconnect radial/disk links; copy attributes per policy.
6. If a boolean/solid result is required, hand the profile to `XGeo` instead.

### 7.2 Edge/vertex extrude

Extend selected edges/vertices into new faces/edges; used for sheets and wires.

### 7.3 Inset

Offset the selected region's boundary inward by a distance; create an inner ring
and connect with quads. Handle self-intersection by clamping or erroring.

### 7.4 Bevel

Replace selected edges (or vertices) with a rounded/chamfered strip of
`segments` steps and a profile shape. Compute offsets per adjacent face, intersect
offset lines, create a strip of quads, and adjust the original faces. Guard
against overlapping bevels; clamp width or error.

### 7.5 Loop cut and slide

Insert a loop of edges crossing a ring of quads at a parameter `t`; slide along
adjacent edges. Deterministic ring selection; n-gons require a triangulation or
are rejected per policy.

### 7.6 Subdivide

Simple subdivision splits each face into quads/triangles by adding edge
midpoints and face centres, preserving shape. Smooth subdivision (Catmull–Clark)
is a modifier (doc 06), not an edit operator, so the base cage stays editable.

### 7.7 Knife / project knife

Insert edges by cutting faces along a polyline; project mode cuts along a view
direction. Use exact segment/face intersection; split faces and edges; validate.

### 7.8 Bridge and grid fill

Bridge two edge loops with quads (match vertex counts or resample). Grid fill
fills a closed loop with a quad grid.

### 7.9 Spin / screw

Revolve selected geometry around an axis by a step/8 angle, creating faces
between successive copies. Useful for lathed details.

### 7.10 Solidify / mirror / weld / dissolve / triangulate / fill holes

- Solidify: create an offset shell and rim (mesh-level; exact shell lives in
  `XGeo`).
- Mirror: duplicate across an axis, optionally weld the seam.
- Weld/remove doubles: merge vertices within tolerance, rebuild topology.
- Dissolve: remove vertices/edges/faces, merging adjacent faces (limited dissolve
  optional).
- Triangulate: convert n-gons to triangles for a target pipeline (cache, not
  authority).
- Fill holes: cap boundary loops (fan or grid).

### 7.11 Normals

Recalculate outward, flip, shade smooth/flat (set/clear `sharp_face`), mark sharp
edges (`sharp_edge`), and support custom corner normals. Store per the normal
domain (doc 02 §5).

### 7.12 Selection operators

Convert (vertex↔edge↔face), select linked (connected), select loops/rings, grow/
shrink, select by trait (material, angle, face count), all using `IndexMask`/
flags. Selection order and active element are preserved for tools that use them.

### 7.13 Transforms

Translate/rotate/scale with pivot, orientation (global/local/plane/normal) and
snapping. Numeric input bypasses mouse ambiguity and must reproduce the exact
transform.

## 8. Transactional application

Editing is copy-then-swap:

```rust
pub fn try_apply(m: &mut TopoMesh, op: &dyn MeshOp, sel: &Selection, ctx: &OpContext) -> Result<OpReport> {
    let mut work = m.clone();                 // or copy-on-write clone
    let report = op.run(&mut work, sel, ctx)?;
    validate(&work)?;                          // reject if invariants fail
    *m = work;                                 // commit
    Ok(report)
}
```

Rules:

- A failed or invalid result discards the working copy; the caller's mesh is
  untouched.
- Validation runs before commit for solid-producing operations.
- The operation reports created/removed counts and per-layer propagation.
- Determinism: stable iteration order (index tables) and no unseeded randomness.

## 9. Conversions

```rust
impl TopoMesh {
    pub fn from_attr(mesh: &AttrMesh) -> Result<TopoMesh>;  // build connectivity
    pub fn to_attr(&self) -> AttrMesh;                       // flatten, preserve layers
    /// Optional: convert to an exact wire/face when the mesh is planar and clean.
    pub fn to_xgeo_margin(&self, ctx: &OpContext) -> Result<Option<XGeo>>;
}
```

Rules:

- `from_attr` requires manifold input unless `allow_boundary` is set; otherwise
  report boundary edges.
- `to_attr` writes dense positions/edges/face_offsets/corner arrays and copies
  every named layer; triangulation is a cache.
- `to_xgeo_margin` only for clean planar regions with analytic intent; never
  auto-promote a general mesh to exact geometry.

## 10. Acceptance for this document

- [ ] Radial, disk and cycle traversal each visit neighbours exactly once.
- [ ] Index tables rebuild correctly after add/remove.
- [ ] All primitives have correct Euler characteristic and are manifold.
- [ ] Extrude/inset/bevel/loop cut/subdivide preserve manifoldness or return a
      typed error.
- [ ] Knife/bridge/grid fill produce manifold results where specified.
- [ ] Normals recalculate/flip/shade correctly; sharp edges respected.
- [ ] Selection convert/grow/shrink/loop/ring analytics match a known mesh.
- [ ] A failed operator leaves the input mesh byte-identical.
- [ ] `AttrMesh → TopoMesh → AttrMesh` round-trips topology and named layers.
