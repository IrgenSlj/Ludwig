# 11 — Scene graph, objects and hierarchy

The document ([07](07-document-commands-undo.md)) stores identity-bearing
entities. This document defines how those entities compose into a scene: the
hierarchy, object/data separation, transforms and parenting, visibility and
selection, instancing and collections. It is the structural model the outliner,
tools and commands operate on.

## 1. Scene structure

A document owns one or more scenes; each scene is a tree of collections with
objects as leaves.

```rust
pub struct Scene {
    pub id: EntityId,
    pub name: String,
    pub root: Collection,             // synthetic root collection
    pub settings: SceneSettings,      // unit override, grid, gravity (future)
    pub cameras: Vec<EntityId>,
    pub active_camera: Option<EntityId>,
}

pub struct Collection {
    pub id: EntityId,
    pub name: String,
    pub children: Vec<CollectionNode>,
    pub objects: Vec<EntityId>,       // objects directly in this collection
    pub visible: bool,
    pub selectable: bool,
    pub color_tag: Option<ColorTag>,
}

pub enum CollectionNode { Collection(Collection), Link(EntityId) }
```

Rules:

- Collections nest arbitrarily and may **link** an object defined elsewhere (an
  object can appear in more than one collection). A linked object shares its
  identity and data; unlinking removes the appearance, not the data.
- The tree is the authority for display order and outliner structure; document
  root ordering ([07](07-document-commands-undo.md) §1) is the flat fallback.
- Deleting a collection reparents or unlinks its contents per a declared policy,
  never leaves dangling references.
- Scene settings may override document units only explicitly; the base unit comes
  from the document.

## 2. Object versus data

Separate placement (object) from payload (data). One data block can be shared by
many objects.

```rust
pub enum ObjectKind { Mesh, Curve, Empty, Camera, Light, Instance }

pub struct Object {
    pub id: EntityId,
    pub name: String,
    pub kind: ObjectKind,
    pub data: Option<EntityId>,       // MeshData, CurveData, CameraData, LightData
    pub transform: LocalTransform,    // section 3
    pub parent: Option<EntityId>,
    pub parent_inverse: Mat4,
    pub visibility: ObjectVisibility,
    pub modifiers: ModifierStack,     // doc 06; may be on data instead
    pub material_slots: Vec<EntityId>,
    pub overrides: OverrideSet,       // per-object overrides of shared data
}
```

Rules:

- Object transforms placement; data is the geometric/material payload. Editing
  shared data is visible through every object that uses it
  ([06](06-procedural-modifiers-and-evaluation-graph.md) §7).
- A modifier stack belongs to exactly one owner (object or data) and says which;
  never duplicate it in both.
- `Empty` is a transform-only node (parent, hook, axis reference).
- `Instance` references another object/collection (section 6).
- Materials are referenced by slot index; slots resolve to material entities.

## 3. Transforms and parenting

```rust
pub struct LocalTransform { pub translation: Vec3, pub rotation: Quat, pub scale: Vec3 }
```

World transform:

```text
world = parent_world × parent_inverse × local_matrix
```

Rules:

- Exact transforms are `f64`; preview uses `f32` ([01](01-foundations.md) §2).
- `parent_inverse` is set when parenting so the object does not visually jump.
- Applying a transform ("apply rotation/scale") bakes it into the data and resets
  the corresponding local component; this is an explicit command and is
  undoable.
- Pivot, orientation and constraint targets are tool state, not object state.
- Keep hierarchy acyclic; reject cycles at command validation.

## 4. Visibility and selectability

```rust
pub struct ObjectVisibility {
    pub hide_viewport: bool,
    pub hide_select: bool,
    pub hide_render: bool,      // preview/materials only
}
```

- Effective visibility is the AND of the object flag and all ancestor collection
  flags; the outliner shows the effective state with the local override marked.
- Hidden objects are excluded from picking and rendering ([08](08-preview-viewport-and-gpu.md)).
- Selectability is independent of visibility so a visible object can be locked.
- Toggling visibility is a command; it never changes geometry.

## 5. Linked data and overrides

- Multiple objects may reference one data block (linked duplicates). A per-object
  override can change selected properties (e.g. one material slot) without
  copying the whole payload; an unmodified object keeps sharing.
- "Make single user" is an explicit command that deep-copies the data and drops
  sharing.
- Override resolution and conflicts are reported as diagnostics
  ([07](07-document-commands-undo.md) §9).

## 6. Instancing

Three instancing forms, each with distinct semantics:

| Form | Meaning | Evaluated cost |
|---|---|---|
| Linked object | Several objects share one data block. | Data evaluated once; transforms differ. |
| Duplicated object | Objects with copied data. | Independent evaluation. |
| Collection instance | An object that instances another collection/subtree. | Shared subtree evaluation; transforms composed. |

Rules:

- Collection instances never copy source data; edits to the source show in every
  instance.
- Per-instance override of a collection instance is explicit and reported.
- Instance evaluation reuses copy-on-write sharing
  ([02](02-attribute-and-mesh-representations.md) §7); do not flatten until export
  or a modifier requires it.
- Recursion is rejected (an instance cannot contain itself).

## 7. Groups, collections and naming

- Collections are the organisational and visibility unit; they are not a
  geometric merge.
- Join (merge meshes into one object) and separate (split one object into many)
  are explicit operators that move data, not hierarchy operations.
- Names are labels, not identity. Identity is `EntityId`. Rename is a normal
  command and never rewrites references.

## 8. Scene evaluation inputs

The evaluation graph ([06](06-procedural-modifiers-and-evaluation-graph.md)) reads:

- object placements and hierarchy (transform nodes),
- data blocks and their modifier stacks,
- material slot assignments,
- visibility and instance structure.

A transform-only change tags `TRANSFORM`; a data or modifier change tags
`GEOMETRY`; a material assignment tags `SHADING`. This keeps orbit and selection
from rebuilding geometry.

## 9. Cameras and lights (preview scope)

- Camera data: projection (persp/ortho), focal/sensor or ortho scale, clip range.
- Light data: type (point/sun/area), color, intensity; preview approximation only.
- These are scene objects; final offline rendering is out of scope
  ([README](README.md)).

## 10. Outliner operations

- Reparent by drag with cycle rejection.
- Link into another collection; unlink from one.
- Toggle visibility/selectability; rename; select hierarchy subtree.
- Every operation maps to a command targeting stable IDs and is undoable.

## 11. Persistence

Persist scenes, collections, objects, transforms, parent links and
`parent_inverse`, data references, modifier ownership, material slots and
overrides. Reconstruct runtime handles and evaluation caches on load. Never
persist evaluated meshes or GPU buffers.

## 12. Acceptance for this document

- [ ] Reparenting preserves world placement via `parent_inverse`; cycles are
      rejected.
- [ ] Linked objects share one data block until an override or "make single user".
- [ ] Effective visibility is the AND of object and ancestor collection flags.
- [ ] Transform-only edits tag `TRANSFORM` and do not rebuild geometry.
- [ ] Collection instances reflect source edits and reject recursion.
- [ ] Deleting a collection never leaves dangling object references.
- [ ] Join/separate are explicit, undoable data moves.
- [ ] Scenes, hierarchy and transforms round-trip through save/reopen with stable
      IDs.
