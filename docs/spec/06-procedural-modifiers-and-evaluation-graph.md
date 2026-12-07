# 06 — Procedural modifiers and the evaluation graph

The document stores intent; the evaluation graph derives evaluated geometry from
that intent under dirty tags and caching, using copy-on-write. Modifier stacks
are the first consumers. This document defines the modifier model, the
evaluation graph, geometry fields, multi-context evaluation, caching and
instancing.

## 1. Original vs evaluated

- **Original**: the authoritative document entity (part definition, profile,
  mesh data, placements, modifier stack). Persisted.
- **Evaluated**: an immutable snapshot derived for a given revision and context.
  Shared across consumers; disposable.

The preview renderer and measurement read evaluated data. Commands mutate
originals. They never share mutable state.

```rust
pub struct Original<T> { pub id: EntityId, pub data: T }
pub struct Evaluated<T> { pub revision: u64, pub context: EvalContext, pub data: Shared<T> }
```

## 2. Modifier model

An ordered stack per object/part. Each modifier consumes evaluated geometry and
produces new evaluated geometry.

```rust
pub struct Modifier {
    pub id: StableModifierId,
    pub kind: ModifierKind,
    pub enabled: bool,
    pub mode: ModifierMode,       // Generate | Deform
    pub params: ModifierParams,   // typed enum payload
}

pub struct ModifierStack { pub modifiers: Vec<Modifier> }
```

Rules:

- Order matters and is observable; first modifier consumes the base geometry.
- Disabled modifiers pass their input through unchanged (and share it).
- A `Generate` modifier replaces topology; a `Deform` modifier keeps topology and
  moves existing elements (so attributes and ids mostly survive).
- Parameters are typed and unit-bearing; they are part of the document and
  command vocabulary.
- Each modifier declares its attribute propagation policy (doc 02 §10).

## 3. Modifier catalogue

### 3.1 Generate

| Modifier | Behaviour |
|---|---|
| Array | Repeat geometry on a linear/radial/object grid; count, offset, merge option. |
| Mirror | Duplicate across an axis/plane; optional weld at the seam. |
| Solidify | Offset surface to a shell with a rim; thickness, offset, rim mode. |
| Subdivide (simple) | Split faces without smoothing. |
| Subdivision surface | Catmull–Clark (or a selectable scheme) on the control cage; levels, creases. |
| Remesh | Voxel/quad remesh to a target size; loses ids, reports loss. |
| Decimate | Collapse/planar decimation to a ratio or target; preview/export only. |
| Bevel | Bevel edges by angle/weight; segments, profile. |
| Boolean (mesh) | Mesh-level CSG; for exact solids prefer `XGeo` booleans (doc 04). |
| Screw/Spin | Revolve a profile into geometry. |
| Wireframe | Replace faces with a wire skeleton. |

### 3.2 Deform

| Modifier | Behaviour |
|---|---|
| Displace | Offset along normals by a texture/field; direction and strength. |
| Simple deform | Bend/twist/taper/stretch around an axis with an angle/factor. |
| Shrinkwrap | Project vertices onto a target surface (nearest/along normal). |
| Lattice | Deform through a control lattice (free-form). |
| Curve deform | Map geometry along a curve with a frame. |
| Normalize | Scale to a target size/centre. |

Each modifier is a pure function:

```rust
pub trait ModifierEval {
    fn evaluate(&self, input: MeshRef, ctx: &EvalContext) -> Result<MeshRef>;
}
```

- Pure: no document mutation, no I/O, deterministic.
- May return the input `MeshRef` unchanged (sharing).
- On error, returns the typed error; the caller keeps the last good evaluation.

## 4. Evaluation graph

```rust
pub struct EvalGraph {
    nodes: Vec<Node>,
    relations: Vec<Relation>,
    // id → node
    ids: HashMap<EvalNodeId, usize>,
    pub graph_revision: u64,
}

pub enum NodeKind {
    Entity(EvalNodeId),         // an original entity's evaluated output
    Component(EvalNodeId),      // one sub-data of an entity (e.g. its mesh)
    Operation(EvalNodeId),      // a modifier / constraint / generator step
    Parameter(EvalNodeId),      // an input parameter value
    Time(EvalNodeId),           // (reserved; animation out of scope)
}

pub enum Relation {
    Depends { from: EvalNodeId, to: EvalNodeId },
    Geometry { from: EvalNodeId, to: EvalNodeId },
    Component { from: EvalNodeId, to: EvalNodeId },
}
```

### 4.1 Dirty tags and invalidation

```rust
pub struct Tags(u32);
impl Tags {
    pub const COPY_ON_WRITE: u32 = 1 << 0;
    pub const TRANSFORM: u32 = 1 << 1;
    pub const GEOMETRY: u32 = 1 << 2;
    pub const SHADING: u32 = 1 << 3;
    // ...
}
pub fn tag_node(&mut self, id: EvalNodeId, tags: Tags);
```

Contract:

- Tagging a node invalidates its cache and marks downstream dependents dirty.
- Dirty propagation is transitive along `Depends`/`Geometry` edges.
- A change to a transform tags `TRANSFORM` (no geometry rebuild); a change to a
  profile or modifier parameter tags `GEOMETRY`.
- Upload tags (doc 08) derive from the same tagging.

### 4.2 Evaluation order and cycles

- Compute a topological order of dirty nodes; evaluate in order.
- Independent branches evaluate in parallel (doc 01 §7); join before dependents.
- Detect cycles at graph construction and reject with `Error::Cycle` (the graph
  must be a DAG). A modifier cannot depend on its own output.

### 4.3 Caching

- Each node has a cache entry keyed by an input version/hash (revision + upstream
  output identity).
- Re-evaluating with unchanged inputs returns the cached output (shared).
- Caches are bounded and evicted by an LRU policy per context; eviction only
  drops derived data.
- A cache entry records the `Tags` it satisfies so partial reuse works (e.g.,
  transform-only change reuses geometry).

### 4.4 Copy-on-write rules

- Evaluated outputs are immutable and shared.
- A node that only reads returns its input `MeshRef` unchanged.
- A node that writes calls `make_mut`; the first writer pays the copy (doc 02).
- Document that a modifier's output may alias its input.

## 5. Geometry fields (virtual arrays)

Fields let an operation describe per-element computation without materialising
storage until needed (procedural displacement, attribute-driven selection,
generated coordinates).

```rust
pub trait Field<T> {
    fn evaluate(&self, ctx: &GeometryContext, mask: &IndexMask) -> Vec<T>;
}
pub struct GeometryContext<'a> {
    pub mesh: &'a AttrMesh,
    pub params: &'a ParamScope,
}
```

Rules:

- A field is a pure `Fn(&GeometryContext, &IndexMask) -> Vec<T>`.
- Evaluate lazily into a dense array at the point of use; cache only if repeated.
- Index masks let a field process only affected elements.
- Fields are the extension point for procedural tools; they do not replace the
  modifier stack but serve it.
- Determinism and cancellation apply (poll the cancel token at grain boundaries).

## 6. Multi-context evaluation

The same original can evaluate differently per context:

```rust
pub enum EvalContext { Preview { lod: f32 }, ExportExact, HeadlessExact, Measurement }
```

Rules:

- `ExportExact`/`HeadlessExact` use exact geometry and never the decimated
  preview mesh. Decimation/remesh modifiers are preview-only unless explicitly
  opted in for a mesh export.
- `Preview` may use LOD, decimated geometry, and simplified shading.
- Caches are per context; never mix a preview buffer into an export path.
- The selected kernel backend is a context input; swapping backends regenerates
  kernel-form caches but not the document.

## 7. Instancing and overrides

Textbook case: six instances share one definition and one parameter.

```rust
pub struct PartDefinition { pub id: EntityId, pub profile: ProfileId, pub stack: ModifierStack }
pub struct Instance { pub id: EntityId, pub def: EntityId, pub transform: Transform,
                      pub overrides: OverrideSet }
pub struct OverrideSet { /* parameter paths -> values, per instance */ }
```

Rules:

- Evaluated geometry is keyed by (definition, parameter set, context); instances
  with identical inputs share one `Shared<AttrMesh>`.
- Per-instance transforms are separate and cheap (no geometry copy).
- A per-instance override that changes geometry causes that instance to evaluate
  a distinct variant; others keep sharing.
- Editing the shared definition parameter updates every instance that does not
  override it (fixture: opening width 980 → 900 updates all six).
- Override resolution is explicit and reported; unresolvable overrides surface as
  warnings.

## 8. Scheduling, cancellation, determinism

- Cancel cooperatively: poll `CancelToken` between nodes and at chunk
  boundaries; a cancelled evaluation discards partial results and keeps the last
  good revision.
- Determinism: fixed topological order (tie-break by stable node id), stable
  reductions, no unseeded randomness.
- Thread safety: evaluated outputs are `Send + Sync` immutable; originals are
  mutated only under the command transaction (doc 07).
- Memory: caches bounded; report per-context memory (doc 02 §11).

## 9. Acceptance for this document

- [ ] Stack order is observable in evaluated output; disabling a modifier passes
      input through unchanged.
- [ ] Each generate/deform modifier passes its analytic/snapshot check.
- [ ] Export context never uses decimated preview geometry.
- [ ] Dirty tagging invalidates only affected downstream nodes.
- [ ] Unchanged graph re-evaluation performs no work (cache hit).
- [ ] Cycles are rejected at construction.
- [ ] Six instances share one evaluated buffer until one overrides geometry.
- [ ] Editing the shared definition updates all non-overriding instances.
- [ ] Cancellation leaves the last good revision; no partial mutation.
- [ ] Determinism holds across thread counts.
