# 02 — Geometry representations and attributes

Four representations share one attribute vocabulary. This document defines the
data models, attribute layers, caches, sharing and conversion contracts. Exact
solids are detailed in [04](04-exact-solids-and-booleans.md); the connectivity
edit mesh in [05](05-topology-edit-mesh-and-operations.md).

## 1. Domains

Attributes live on one of five domains. Choose the coarsest domain that can
express the data; coarser domains are cheaper and smaller.

| Domain | Element | Typical attributes |
|---|---|---|
| `Vertex` | Position | position, normal, weight, colour, selection, hide |
| `Edge` | Two vertex indices | crease, sharp, seam, bevel weight, selection, hide |
| `Face` | A run of corners | material index, smooth flag, area, selection, hide |
| `Corner` | One (face, vertex) incidence | uv, corner normal, colour, tangents |
| `CurvePoint` | One point on a curve/control polygon | radius, tilt, weight |

A `Corner` is the per-face-corner incidence (the pair of a face and one of its
vertices, travelling in winding order). Corners are the only domain that can
store data that differs per face at a shared vertex (UV seams, split normals).

## 2. Attribute layers

Every attribute is a named, typed layer over a domain. Prefer a typed enum over
raw bytes so access is safe and self-describing.

```rust
pub enum AttrType {
    F32, F32x2, F32x3, F32x4,
    I32, I32x2, I32x3,
    U8, U8x4,            // colours
    Bool,                // packed BitSpan
    F64, F64x3,          // exact positions inside XGeo-adjacent meshes
}

pub struct AttrLayer {
    pub name: String,          // ".position", ".normal", "uv", "material_index", ...
    pub domain: Domain,
    pub data: AttrData,
}

pub enum AttrData {
    F32(Vec<f32>), F32x2(Vec<[f32;2]>), F32x3(Vec<[f32;3]>), F32x4(Vec<[f32;4]>),
    I32(Vec<i32>), I32x2(Vec<[i32;2]>), I32x3(Vec<[i32;3]>),
    U8x4(Vec<[u8;4]>), Bool(BitSpan), F64(Vec<f64>), F64x3(Vec<[f64;3]>),
}

pub struct AttributeStorage {
    layers: Vec<AttrLayer>,
    // fast lookup by (domain, name)
    index: HashMap<(Domain, String), usize>,
}
```

Access is through an accessor that validates domain and type once, then yields
typed spans:

```rust
pub trait AttributeAccessor {
    fn get_f32x3(&self, domain: Domain, name: &str) -> Option<Span<[f32;3]>>;
    fn get_mut_f32x3(&mut self, domain: Domain, name: &str) -> Option<SpanMut<[f32;3]>>;
    fn get_i32(&self, domain: Domain, name: &str) -> Option<Span<i32>>;
    fn contains(&self, domain: Domain, name: &str) -> bool;
    fn domain_len(&self, domain: Domain) -> usize;
}
```

Rules:

- Layer lengths must equal the domain element count; validate on insert.
- Names are unique per domain; a rename preserves data and references.
- Generic user attributes use `F32/F32x2/F32x3/F32x4/I32/Bool/U8x4`; named
  built-ins use reserved leading-dot names.
- Do not store `String` per element in the hot path; strings are sparse and use
  an index into a side table.

## 3. Built-in attributes

| Name | Domain | Type | Meaning |
|---|---|---|---|
| `.position` | Vertex | F32x3 (preview) / F64x3 (exact-adjacent) | Coordinates |
| `.edge_verts` | Edge | I32x2 | The two vertex indices |
| `.face_offsets` | — | I32 (len faces+1) | CSR offsets into corner arrays |
| `.corner_vert` | Corner | I32 | Vertex index of each corner |
| `.corner_edge` | Corner | I32 | Edge index of each corner |
| `.normal` | per normal domain | F32x3 / F64x3 | Normals |
| `material_index` | Face | I32 | Material slot |
| `uv` | Corner (or Vertex) | F32x2 | Texture coordinates |
| `.color` | Corner | U8x4 or F32x4 | Vertex colour |
| `.sharp_edge` | Edge | Bool | Sharp shading edge |
| `.sharp_face` | Face | Bool | Flat-shaded face |
| `crease` | Edge | F32 | Subdivision crease |
| `seam` | Edge | Bool | UV seam |
| `.select_vert` / `.select_edge` / `.select_face` | respective | Bool | Selection |
| `.hide_vert` / `.hide_edge` / `.hide_face` | respective | Bool | Visibility |
| `material` slot array | document | — | Referenced materials |

Edges are stored explicitly (not derived from faces) so loose edges and
edge-domain attributes work. Faces reference corners through `.face_offsets`;
corners reference vertices and edges.

## 4. AttrMesh — the evaluated split-array mesh

`AttrMesh` is the preview/interchange representation: dense, contiguous,
cache-friendly, upload-ready.

```rust
pub struct AttrMesh {
    // topology
    pub positions: Vec<[f32; 3]>,      // vertex domain, dense
    pub edges: Vec<[i32; 2]>,          // edge domain
    pub face_offsets: Vec<i32>,        // len = faces + 1
    pub corner_verts: Vec<i32>,        // len = total corners
    pub corner_edges: Vec<i32>,
    // everything else
    pub attrs: AttributeStorage,
    // derived, lazily built
    pub runtime: MeshRuntime,
}

impl AttrMesh {
    pub fn vertex_count(&self) -> usize { self.positions.len() }
    pub fn edge_count(&self) -> usize { self.edges.len() }
    pub fn face_count(&self) -> usize { self.face_offsets.len().saturating_sub(1) }
    pub fn corner_count(&self) -> usize { self.corner_verts.len() }
    pub fn face_range(&self, f: usize) -> Range<usize>;
    pub fn face_verts(&self, f: usize) -> &[i32];
    pub fn face_edges(&self, f: usize) -> &[i32];
}
```

Index width: use `i32` in-memory (matches common GPU layouts and halves
bandwidth) with a hard limit well below `i32::MAX`; use `u32` in GPU index
buffers at upload. Assert counts at build.

### 4.1 Face offsets invariant

`face_offsets[0] == 0`, non-decreasing, `face_offsets.last() == corner_verts.len()`,
and `corner_verts.len() == corner_edges.len()`. A face is the contiguous corner
run `face_offsets[f]..face_offsets[f+1]`. Support n-gons natively; never store
only triangles in the authoritative mesh (triangulation is a cache, doc 4.2).

## 5. Normals

Choose the least complex normal domain that encodes all needed sharpness. This
is a performance contract, not an implementation detail.

```rust
pub enum NormalDomain { Face, Vertex, Corner }

impl AttrMesh {
    pub fn normals_domain(&self) -> NormalDomain;   // inferred from sharp flags/custom normals
    pub fn face_normals(&self) -> &[[f32; 3]];      // cache
    pub fn vert_normals(&self) -> &[[f32; 3]];      // cache
    pub fn corner_normals(&self) -> &[[f32; 3]];    // cache, only if Corner domain
}
```

Rules:

- All-smooth → vertex normals. All-flat → face normals. Mixed sharp → corner
  normals (split). Custom normals force corner domain.
- Vertex normals are the angle-weighted (or area-weighted) average of incident
  face normals; loose vertices use a normalised direction.
- Normals are computed from `f64` positions in exact-adjacent meshes and stored
  in the chosen precision. Compute once per change, cache, tag-invalidate.

## 6. Lazy caches and invalidation tags

Derived data is built on demand and invalidated by tags, never recomputed
eagerly.

```rust
pub struct MeshRuntime {
    // adjacency / lookup caches
    vert_to_face: OnceCache<GroupedSpan<i32>>,
    corner_to_face: OnceCache<Vec<i32>>,
    edge_to_corner: OnceCache<GroupedSpan<i32>>,
    loose_verts: OnceCache<IndexMask>,
    loose_edges: OnceCache<IndexMask>,
    // geometry caches
    corner_tris: OnceCache<(Vec<[i32;3]>, Vec<i32>)>, // tris + source face per tri
    bounds: OnceCache<Bounds>,
    face_normals: OnceCache<Vec<[f32;3]>>,
    vert_normals: OnceCache<Vec<[f32;3]>>,
    // spatial
    bvh_tris: OnceCache<Bvh>,
    bvh_edges: OnceCache<Bvh>,
}
```

Tag API: call after mutation to invalidate exactly the affected caches.

```rust
impl AttrMesh {
    pub fn tag_positions_changed(&mut self);        // bounds, normals, bvh
    pub fn tag_positions_changed_uniformly(&mut self);
    pub fn tag_topology_changed(&mut self);         // everything
    pub fn tag_edges_split(&mut self);
    pub fn tag_visibility_changed(&mut self);
    pub fn tag_material_index_changed(&mut self);
    pub fn tag_sharpness_changed(&mut self);
}
```

Contract:

- Mutating positions invalidates position-derived caches only; adjacency stays
  valid.
- Mutating topology invalidates everything.
- GPU upload decisions read these same tags (doc 08): position-only changes
  upload only position buffers.

## 7. Copy-on-write and implicit sharing

Evaluated geometry is immutable and shared; writes clone once.

```rust
pub type MeshRef = Shared<AttrMesh>;   // Shared from doc 01

impl AttrMesh {
    /// Returns a mutable mesh, cloning only if the buffer is shared.
    pub fn make_own(buf: &mut MeshRef) -> &mut AttrMesh { buf.make_mut() }
}
```

Rules:

- The `EvalGraph` stores `MeshRef` per evaluated object. Unchanged branches share.
- A modifier that only reads returns its input `MeshRef` unchanged.
- A modifier that writes calls `make_mut`; the first writer pays the copy.
- Six instances reference one `MeshRef` until one instance's modifier diverges.
- Document that a modifier's output may alias its input; callers must not assume
  uniqueness unless they hold the only reference.

## 8. TopoMesh and XGeo (summary)

- **TopoMesh** (doc 05) is the connectivity edit cage: vertices, edges, loops,
  faces with radial/disk/cycle links, used by edit operators and mesh booleans.
  It converts to and from `AttrMesh`.
- **XGeo** (doc 04) is the exact boundary representation: vertices, analytic
  edges (lines, arcs, ellipses, splines), analytic faces (planes, cylinders,
  cones, spheres, tori, NURBS), shells, solids. Kernel-backed; handles private.

## 9. Conversions

All conversions are explicit, directionally defined and tested.

| From → To | Direction | Contract |
|---|---|---|
| `XGeo` → `AttrMesh` | tessellate | Deflection-bounded; weld; compute normals; produce a provenance back-map |
| `AttrMesh` → `TopoMesh` | edit | Build connectivity; require manifold or report boundaries |
| `TopoMesh` → `AttrMesh` | flatten | Dense arrays; preserve named layers; triangulation cache on demand |
| `XGeo` → `TopoMesh` | via `AttrMesh` | Only for mesh-editing preview; never promotes mesh to exact |
| Profile → `XGeo` wire/face | exact | Analytic segments preserved; arcs stay arcs |
| Profile → `TopoMesh` | preview | Tessellate arcs within deflection |

### 9.1 Tessellation provenance back-map

When tessellating `XGeo`, record which exact face/edge each produced triangle,
corner and vertex came from, so picking and measurement can resolve to exact
geometry.

```rust
pub struct TessellationMap {
    pub tri_to_face: Vec<FaceId>,        // exact face per triangle
    pub corner_to_edge: Vec<Option<EdgeId>>,
    pub vert_to_vertex: Vec<Option<VertexId>>,
    pub deflection: f64,
}
```

The map is disposable but must be regenerated deterministically with the mesh.

### 9.2 Tessellation policy

- Adaptive: subdivide curves until chordal deviation ≤ deflection and angular
  deviation ≤ a limit; also subdivide long edges for stable preview.
- Deflection derived from part size and tolerance; record it with the mesh.
- Never weld away analytic distinction needed for snapping; snapping uses the
  exact targets, not the tessellation (doc 08).
- Deterministic vertex order: stable traversal of faces/edges.

## 10. Attribute propagation contract

When an operator changes topology, every existing layer must define how it maps
to new elements. Each operator implements and tests one of:

- **Copy**: value carried unchanged (selection, material).
- **Interpolate**: value blended across a split/merge (UV, colour, weight).
- **Default**: initialised from defaults (new faces' material index).
- **Drop**: removed by design (documented per operator).

```rust
pub trait TopologyOp {
    /// Apply to a working copy. `prop` records how each layer is mapped.
    fn apply(&self, mesh: &mut TopoMesh, sel: &Selection, ctx: &OpContext) -> Result<OpReport>;
}
pub struct OpReport {
    pub created: ElemCounts,
    pub removed: ElemCounts,
    pub propagated: Vec<LayerPropagation>, // per-layer decision + count
    pub warnings: Vec<String>,
}
```

If an operator cannot define propagation for a custom layer, it must copy the
nearest-then-default policy and record a warning, never silently zero it.

## 11. Memory accounting and budgets

Report per-representation bytes; large projects depend on it.

```rust
pub struct MemoryBreakdown {
    pub positions: usize, pub topology: usize, pub attributes: usize,
    pub caches: usize, pub total: usize,
}
impl AttrMesh { pub fn memory(&self) -> MemoryBreakdown; }
```

Budgets are set from measured reproducible runs (doc 09); do not gate before a
baseline exists.

## 12. Acceptance for this document

- [ ] Every domain attribute count equals its element count on all primitives.
- [ ] `face_offsets` invariants hold under all operators and after load.
- [ ] Add/remove/rename layers round-trips values and keeps references valid.
- [ ] Normal domain is inferred correctly for smooth/flat/sharp/custom cases.
- [ ] Position-only mutation invalidates position-derived caches only.
- [ ] Tessellation stays within deflection and produces a correct back-map.
- [ ] `XGeo → AttrMesh → TopoMesh → AttrMesh` preserves topology and named layers.
- [ ] Sharing test: six references, one write, exactly one clone.
