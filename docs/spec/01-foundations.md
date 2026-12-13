# 01 — Foundations

The Base layer is dependency-light and underpins every other crate. Build it
first; nothing above it may reach around it for math, units, tolerance, handles,
containers or errors. This document defines the contracts.

## 1. Crate layout

The workspace currently holds `crates/geometry`, `crates/engine` and
`crates/mcp`. Split geometry into focused crates so dependencies stay
one-directional and testable. Recommended graph:

```
base  ──► geometry ──► mesh ──► eval ──► preview
                 └────► geometry-exact (feature-gated kernel adapters)
engine ──► geometry, mesh, eval, io
mcp    ──► engine
apps/* ──► engine (command client), preview (if native)
```

| Crate | Owns | Depends on |
|---|---|---|
| `base` | math, units, tolerance, handles/arenas, containers, spatial trees, parallelism, errors, IDs | std, `glam`, `rayon`, optional exact predicates |
| `geometry` | public geometry facade: `XGeo` types, profiles, builders, tessellation, `KernelAdapter` trait | `base` |
| `geometry-exact` | concrete kernel adapters (external or native); feature-gated; handles private | `geometry` |
| `mesh` | `AttrMesh`, `TopoMesh`, attribute layers, mesh operators, mesh-side modifiers | `base`, `geometry` |
| `eval` | `EvalGraph`, modifiers, fields, copy-on-write evaluation, contexts | `base`, `geometry`, `mesh` |
| `preview` | GPU abstraction, draw manager, preview renderer, picking, overlays | `base`, `mesh`, `eval` |
| `io` | format adapters (STEP, DXF, glTF, OBJ, STL), provenance reports | `base`, `geometry`, `mesh` |
| `engine` | document, entities, property schema, commands, transactions, undo, revisions | all of the above |
| `mcp` | protocol adapter over the engine dispatcher | `engine` |

If you keep fewer crates, keep these module boundaries identical. The public
facade remains `geometry` so [PLAN.md](../../PLAN.md) stays valid.

## 2. Numeric model: two precisions, one boundary

Two precisions, never mixed silently:

- **Exact** (`f64`): `XGeo`, profiles, analytic curves and surfaces, tolerance
  checks, measurement, STEP/DXF, document geometry intent.
- **Preview** (`f32`): `AttrMesh` positions/normals/uvs, GPU buffers, snapping
  markers after projection, viewport.

Type aliases in `base::math`:

```rust
pub type Scalar = f64;              // exact
pub type Vec2 = glam::DVec2;        // exact 2D
pub type Vec3 = glam::DVec3;        // exact 3D
pub type Mat4 = glam::DMat4;        // exact transform (column-major)
pub type Quat = glam::DQuat;

pub type PVec2 = glam::Vec2;        // preview 2D
pub type PVec3 = glam::Vec3;        // preview 3D
pub type PMat4 = glam::Mat4;        // preview transform
```

`glam` provides both `f64` (`DVec*`, `DMat*`, `DQuat`) and `f32` variants; use it
rather than a hand-rolled linalg layer. Apply these rules:

1. Exact types never contain `f32`. The preview boundary is a single explicit
   conversion module, `base::convert`, with `to_preview`/`to_exact`.
2. Determinism: avoid `fast-math`; use stable summation for reductions; compute
   normals from exact positions, not from preview positions.
3. Robustness: geometric predicates that decide topology (point-in-polygon,
   orientation, segment intersection, in-circle) must be exact or filtered-
   exact. Use adaptive precision predicates (`orient2d`, `orient3d`,
   `incircle`) as generic `base::predicates`; never rely on an `f64` sign for a
   boolean decision.
4. Matrices are column-major and affine; store a `Transform { basis: Mat3,
   translation: Vec3 }` for exact placement plus a cached `Mat4` for preview.

## 3. Units and tolerance

Internal canonical length is the millimetre (`f64`). Documents declare a unit
and tolerance; values crossing a command boundary are unit-bearing.

```rust
pub enum LengthUnit { Millimetre, Centimetre, Metre, Inch, Foot }

#[derive(Clone, Copy, PartialEq)]
pub struct Length(pub f64);   // always stored in mm
#[derive(Clone, Copy, PartialEq)]
pub struct Angle(pub f64);    // always stored in radians
pub struct Units { pub length: LengthUnit }

#[derive(Clone, Copy)]
pub struct Tolerance {
    pub linear: Length,       // absolute, default 0.01 mm
    pub relative: f64,        // default 1e-6
    pub angular: Angle,       // default ~1e-6 rad
}
```

Rules:

- A `Length` is always mm internally; construction from another unit converts at
  the edge and records the source unit for reporting.
- Tolerance is passed explicitly to every geometric decision; there is no global
  mutable epsilon. Different operations may use different tolerances by design.
- Mixed-unit input is either converted and reported, or rejected with
  `Error::UnitMismatch`; never silently reinterpreted.
- Angle is radians internally; degrees only at input/output boundaries.

## 4. Identity: stable IDs vs runtime handles

Two identity systems with different lifetimes:

- **Stable ID** (`EntityId`, `FaceId`, `EdgeId`): document-scoped, persisted,
  survives regeneration and save/reopen. Represented as a 128-bit value
  (UUIDv7 or a 64-bit counter plus document salt). Used in commands, references,
  dimensions, overrides and interchange provenance.
- **Handle** (`Handle<T>`): runtime generational index into an arena. Ephemeral;
  never persisted; invalidated on removal; cheap to copy.

```rust
pub struct Handle<T> { index: u32, generation: u32, _marker: PhantomData<T> }

pub struct Arena<T> { slots: Vec<Slot<T>>, free: Vec<u32>, len: usize }
enum Slot<T> { Occupied { generation: u32, value: T }, Vacant { next_free: Option<u32> } }

impl<T> Arena<T> {
    pub fn insert(&mut self, value: T) -> Handle<T>;
    pub fn get(&self, h: Handle<T>) -> Option<&T>;
    pub fn get_mut(&mut self, h: Handle<T>) -> Option<&mut T>;
    pub fn remove(&mut self, h: Handle<T>) -> Option<T>;
    pub fn iter(&self) -> impl Iterator<Item = (Handle<T>, &T)>;
}
```

Choose per structure:

- `Arena` + `Handle` for `TopoMesh` elements during editing (stable across many
  structural changes within an operation).
- Dense `Vec` + free-list for the final `AttrMesh` element arrays (contiguous,
  upload-friendly).
- Stable IDs only on the document store; `EvalGraph` and meshes use handles and
  dense indices internally.

Never expose `&mut T` across a module boundary for shared geometry; return
handles or copy-on-write views.

## 5. Containers

Implement or wrap these primitives in `base::containers`. They are the
vocabulary the higher layers use; do not invent ad-hoc alternatives.

### 5.1 Spans

Use `&[T]` / `&mut [T]` directly, with a thin `Span` alias and helper
trait for typed slicing. Do not introduce a second slice type.

```rust
pub type Span<'a, T> = &'a [T];
pub type SpanMut<'a, T> = &'a mut [T];
```

### 5.2 Offset indices (CSR)

A compact face→corner (and similar variable-width group) representation. This
is the primary topology encoding of `AttrMesh`.

```rust
pub struct OffsetIndices { offsets: Vec<i32> } // len = groups + 1, monotone

impl OffsetIndices {
    pub fn len(&self) -> usize;                 // number of groups
    pub fn range(&self, group: usize) -> Range<usize>;
    pub fn total(&self) -> usize;
    pub fn iter(&self) -> impl Iterator<Item = Range<usize>> + '_;
}
```

Invariant: `offsets[0] == 0`, non-decreasing, last equals the total element
count. A face is a contiguous run of corners; edges and vertices are indexed
into separate dense arrays.

### 5.3 Grouped spans

The same CSR idea for adjacency (`vertex → incident faces`, `edge → incident
corners`). Return `(OffsetIndices, Vec<T>)`; provide `GroupedSpan<'a, T>` that
yields slices per group.

### 5.4 Index masks

Selection and "process a subset" must not copy whole arrays. An `IndexMask` is
a run-length list of contiguous ranges with an optional bitset for sparse cases.

```rust
pub struct IndexMask { runs: Vec<Range<usize>>, /* optional bitset for holes */ }
impl IndexMask {
    pub fn all(n: usize) -> Self;
    pub fn from_runs(runs: Vec<Range<usize>>) -> Self;
    pub fn iter(&self) -> impl Iterator<Item = usize> + '_;
    pub fn contains(&self, i: usize) -> bool;
    pub fn union(&self, other: &Self) -> Self;
    pub fn intersect(&self, other: &Self) -> Self;
}
```

Every operator that can act on a subset takes `&IndexMask` and preserves
untouched elements byte-for-byte.

### 5.5 Bit spans

Per-element booleans (selection, hide, sharp, seam) are packed bit vectors.

```rust
pub struct BitSpan { words: Vec<u64> }
impl BitSpan { pub fn get(&self, i: usize) -> bool; pub fn set(&mut self, i: usize, v: bool); /* ... */ }
```

### 5.6 Pool / arena

A typed free-list allocator for `TopoMesh` elements. It must keep elements
stable in memory while an operation runs and support O(1) insert/remove and
O(n) iteration. Back it with `Vec` + free-list, not `Box` per element.

### 5.7 Disjoint set, heap, chunked vector

Provide `DisjointSet` (union-find with path compression) for weld/connected
components, a binary `Heap` for best-first search, and a `ChunkedVec<T>` for
append-only growth without reallocation spikes.

## 6. Spatial acceleration

Two structures, both immutable after build:

- **BVH** over triangles, edges, or points. Build top-down with a surface-area
  heuristic; support `raycast(ray) -> Option<Hit>`, `nearest(point) -> Option<Hit>`,
  and `overlap(aabb) -> impl Iterator<Item = u32>`. Used for picking
  confirmation, nearest-point snapping, and broad-phase.
- **k-d tree** over points (vertex snapping, nearest Neighbour). Balanced,
  median split.

```rust
pub struct Bvh { /* nodes, primitive indices */ }
pub struct Hit { pub prim: u32, pub t: f64, pub bary: [f64; 3], pub point: Vec3 }
impl Bvh {
    pub fn build(prims: &[BvhPrim]) -> Self;
    pub fn raycast(&self, ray: &Ray) -> Option<Hit>;
    pub fn nearest(&self, p: Vec3, max_dist: f64) -> Option<Hit>;
}
```

Caches live next to the geometry they describe (see doc 02), not in a global
registry.

## 7. Parallelism and determinism

Use `rayon` data parallelism behind a small `base::parallel` facade with grain
thresholds so tiny inputs stay single-threaded.

```rust
pub fn for_each_mut<T: Send>(data: &mut [T], grain: usize, f: impl Fn(usize, &mut T) + Sync + Send);
pub fn reduce<T: Send, R: Send>(data: &[T], grain: usize, init: impl Fn() -> R + Sync,
                                map: impl Fn(&T) -> R + Sync, combine: impl Fn(R, R) -> R + Sync + Send) -> R;
```

Rules:

- Deterministic reductions: fixed-order combination (e.g., chunk reduction then
  ordered merge), never floating-point atomic accumulation.
- No nested parallel loops that oversubscribe; check `rayon` thread pool depth.
- Cancellation is cooperative: operations poll an `AtomicBool` at grain
  boundaries and return `Error::Cancelled` without partial mutation.
- The same input must produce identical output regardless of thread count.

## 8. Implicit sharing and copy-on-write

Large buffers (positions, indices, attribute arrays, evaluated meshes) are
shared by reference and copied only on write.

```rust
pub struct Shared<T> { inner: Arc<SharedInner<T>> }
impl<T: Clone> Shared<T> {
    pub fn share(&self) -> Self;
    pub fn make_mut(&mut self) -> &mut T;   // clones if refcount > 1
    pub fn is_shared(&self) -> bool;
}
```

Use `Arc` with `Arc::make_mut` semantics (or a custom `COW`). This is the
mechanism behind six instances sharing one evaluated definition until a single
instance diverges. Document the exact sharing contract at each API: which
holder owns the sole copy after an operation.

## 9. Errors

One error taxonomy in `base::error`; higher layers add variants but never
panic for user-caused conditions.

```rust
pub enum Error {
    UnitMismatch { expected: LengthUnit, found: LengthUnit },
    InvalidProfile { reason: ProfileError },
    OpenBoundary { gap: (usize, usize) },
    SelfIntersection { at: Vec2 },
    Degenerate { element: &'static str },
    Sliver { width: f64, limit: f64 },
    NonManifold { element: &'static str },
    BooleanFailed { detail: String },
    Kernel { code: i32, detail: String },
    StaleRevision { expected: u64, found: u64 },
    NotFound { entity: EntityId },
    Cancelled,
    Io { detail: String },
}
pub type Result<T> = core::result::Result<T, Error>;
```

Rules:

- Errors carry enough context to name the cause in the user's language.
- No `unwrap`/`expect` on data derived from user input.
- FFI boundaries: catch, convert to `Error`, never unwind across.
- A failed operation must leave the document and any working copy untouched.

## 10. Build and dependency policy

- Dependencies: `glam` (math), `rayon` (parallelism), `thiserror` (errors),
  `serde` + a compact codec for persistence (doc 07). Exact predicates may use a
  small proven crate or a hand-written adaptive implementation.
- No dependency with a copyleft license incompatible with the project's
  `MIT OR Apache-2.0` distribution. Run a license check in CI.
- `#![forbid(unsafe_code)]` in `base` unless a proven predicate/FFI module needs
  it; isolate and document any `unsafe`.
- Feature-gate external kernel adapters and GPU backends so headless builds stay
  lean.

## 11. Acceptance for this document

- [ ] `base` compiles with the stated public API and no geometry dependency.
- [ ] Unit, tolerance and conversion tests pass, including the mixed-unit case.
- [ ] Stale-handle access returns `Error`, never UB.
- [ ] BVH/k-d nearest and raycast match brute force on randomized fixtures.
- [ ] Determinism test passes across 1/2/4/8 threads.
- [ ] A shared buffer clones only on first write (observable via refcount test).
