# 07 — Document, commands, revisions and undo

The engine owns document state; the browser, desktop shell, CLI and MCP adapter
are clients of one command interface. This document defines the document model,
entities, the property schema, versioned persistence, the command lifecycle,
revisions, undo/redo, references and the MCP mapping.

## 1. Document model

```rust
pub struct Document {
    pub id: DocId,
    pub schema_version: u32,
    pub units: Units,
    pub tolerance: Tolerance,
    pub revision: u64,
    pub entities: EntityStore,
    pub roots: Vec<EntityId>,           // top-level scene/collection ordering
    pub undo: UndoStack,
    pub next_ids: IdAllocator,
}

pub struct EntityStore {
    by_id: HashMap<EntityId, Entity>,
    // typed indices for fast iteration
    parts: Vec<EntityId>, instances: Vec<EntityId>, profiles: Vec<EntityId>,
    materials: Vec<EntityId>, planes: Vec<EntityId>, meshes: Vec<EntityId>,
}
```

Rules:

- One external mutation path: `apply(Command) -> Result<Outcome>` on the engine.
- `revision` increments by exactly one per committed transaction.
- Units and tolerance live at the document root and are inherited unless an
  entity overrides them explicitly.
- IDs are stable across regeneration and save/reopen; never reuse a deleted ID.

## 2. Entity kinds

```rust
pub enum Entity {
    PartDefinition(PartDefinition),
    Instance(Instance),
    Profile(Profile),
    MeshData(MeshData),          // direct mesh / imported mesh
    Material(Material),
    ConstructionPlane(ConstructionPlane),
    Group(Group),
    Settings(Settings),
}

pub struct PartDefinition {
    pub id: EntityId,
    pub name: String,
    pub profile: Option<EntityId>,     // 2D source, if profile-driven
    pub mesh: Option<EntityId>,        // direct mesh source, if mesh-driven
    pub stack: ModifierStack,
    pub materials: Vec<EntityId>,
}
pub struct Instance {
    pub id: EntityId,
    pub name: String,
    pub def: EntityId,
    pub transform: Transform,
    pub overrides: OverrideSet,
}
```

- `PartDefinition` is the shared intent; `Instance` places it. Six instances
  reference one definition and one parameter.
- `Profile` and `MeshData` are reusable sources referenced by definitions.
- `Material` is referenced by slot index; `ConstructionPlane` is referenced by
  profiles/sketches.
- Deleting an entity must resolve or surface references; no dangling IDs.

## 3. Property schema (runtime reflection)

A lightweight runtime type/property registry describes entity fields so the UI,
command validation, serialization and MCP introspection share one definition.

```rust
pub struct PropertyDef {
    pub name: &'static str,
    pub ty: PropType,                 // Float, Int, Bool, String, Enum, Vec3, Length, Angle, Ref(EntityKind), ...
    pub unit: Option<UnitKind>,
    pub default: Value,
    pub min: Option<f64>, pub max: Option<f64>,
    pub flags: PropFlags,             // ReadOnly | Animatable | Hidden | ...
}

pub trait PropertyGroup {
    fn group() -> &'static [PropertyDef];
    fn get(&self, path: &str) -> Option<Value>;
    fn set(&mut self, path: &str, v: Value) -> Result<()>;
}
```

Why: one source of truth drives generated UI forms, command parameter schemas,
persistence field ordering and MCP tool schemas. Without it, each consumer
re-implements field metadata and drifts.

Rules:

- The schema is declarative and exhaustive for persisted/editable fields.
- `Value` is a typed enum; conversion to/from `Length`/`Angle` validates units.
- Every command parameter maps to a schema property or a typed command struct.
- Schema changes are versioned with the document (section 5).

## 4. Commands, proposals and commit

```rust
pub struct Command {
    pub op: OpKind,
    pub targets: Vec<EntityId>,
    pub base_revision: u64,
    pub params: ParamMap,             // typed, unit-bearing
}

pub enum Outcome {
    Preview(Proposal),
    Committed { revision: u64, affected: Vec<EntityId> },
    Rejected { error: Error, diagnostics: Vec<Diagnostic> },
}

pub struct Proposal {
    pub affected: Vec<EntityId>,
    pub changes: Vec<ChangeSummary>,   // per entity: geometry delta, dimension delta
    pub diagnostics: Vec<Diagnostic>,  // warnings, unresolved references
    pub base_revision: u64,
}
```

Lifecycle:

1. **Validate**: schema + units + targets exist + `base_revision == doc.revision`.
   Stale → `Error::StaleRevision`, no change.
2. **Preview** (optional, side-effect free): compute the proposal without
   mutating the document. Returns affected entities and diagnostics.
3. **Commit**: apply to a working copy, validate invariants, swap, increment
   revision by one, push one undo entry.
4. **Report**: structured outcome; diagnostics attached.

Rules:

- UI and MCP share this dispatcher and validation exactly.
- A preview is advisory; commit revalidates the base revision.
- A failed commit leaves the document and revision untouched.
- Preview and commit use the same code path for geometry, so preview cannot
  disagree with commit.

Command kinds (minimum): create/edit/delete entity; set parameter; add/remove/
reorder modifier; sketch edit; move/transform instance; boolean; section;
measure; import/export; undo/redo.

## 5. Versioned persistence

Persist exact intent in a self-describing, versioned container. Do not depend on
in-memory struct layout.

```rust
pub struct DocFile {
    pub magic: [u8; 8],
    pub schema_version: u32,
    pub app_version: String,
    pub payload: Vec<u8>,             // encoded entity graph
    pub checksum: u64,
}
```

Rules:

- Encode with an explicit schema (field names/types per version), not a raw
  struct dump. `serde` is acceptable if every persisted type has a stable schema
  and a version gate.
- **Upcasters**: a chain `vN → vN+1`; opening an old file runs the chain. New
  fields get defaults.
- **Forward compatibility**: unknown fields are preserved when re-saving where
  safe, or dropped with a recorded warning; never silently reinterpret.
- Persist exact geometry (curves, surfaces, parameters), stable IDs, units,
  tolerance, survey transform and overrides. Do not persist GPU buffers,
  tessellations or caches.
- Atomic write: write to a temp file in the same directory, fsync, rename over
  the target. Keep the previous version for recovery.
- Crash recovery: an autosave journal can be replayed; a corrupt temp is ignored.

## 6. Revisions, conflicts and staleness

- `revision` is monotonic per document.
- Every command carries `base_revision`; mismatch → `StaleRevision`.
- Concurrent clients (UI, MCP) must re-preview after a stale rejection.
- Evaluated data is tagged with the revision that produced it; a stale evaluated
  buffer is never shown as current.

## 7. Undo and redo

Two levels:

- **Document undo**: one transaction = one undo entry. Store a compact inverse
  or a copy-on-write snapshot of the entities touched by the transaction.
- **Edit-mode undo**: while editing a `TopoMesh`, keep a bounded stack of mesh
  states (copy-on-write blocks) so structural edits are individually reversible;
  commit folds a completed edit into one document transaction.

```rust
pub struct UndoStack { entries: Vec<UndoEntry>, cursor: usize, limit: usize }
pub struct UndoEntry {
    pub revision: u64,
    pub label: String,
    pub changed: Vec<EntitySnapshot>,   // CoW snapshots of touched entities
    pub selection_before: SelectionState,
}
```

Rules:

- Undo restores exactly the prior state and increments the revision (or restores
  the prior revision counter per a recorded policy; choose one and document it).
  The fixture requires: undoing step 5 restores volume on all six instances and
  the revision increments once for step 5 only.
- Redo re-applies the redo branch; a new command after undo truncates redo.
- Undo is deterministic and bounded; document the memory budget.
- Sharing: unchanged entities are not snapshotted (CoW), so undo stays cheap on
  large documents.

## 8. References, dimensions and unresolved state

- Dimensions and constraints reference stable point/segment/topological IDs (doc
  03, doc 04), not array indices.
- After regeneration, resolve each reference; if no unique successor exists,
  mark `Unresolved` and surface it in the proposal diagnostics.
- Never silently rebind to a different element.
- Deleting a referenced entity either cascades (documented) or blocks with
  `Error::Referenced`, naming referrers.

## 9. Shared definitions, instances, overrides

- Parameters exposed by a definition are addressable by path; instances inherit
  unless an override sets a value.
- Editing a shared parameter updates all non-overriding instances in one
  transaction (fixture: opening 980 → 1000 updates six instances, moves no other
  face).
- Override resolution and conflicts are reported; an override referencing a
  removed parameter becomes unresolved, not silently dropped.

## 10. MCP adapter mapping

The MCP adapter is a thin protocol layer over the same dispatcher.

```rust
pub trait CommandClient {
    fn inspect(&self, target: EntityId) -> Result<InspectReport>;
    fn measure(&self, target: EntityId, query: MeasureQuery) -> Result<MeasureReport>;
    fn propose(&self, cmd: &Command) -> Result<Proposal>;
    fn apply(&self, cmd: &Command) -> Result<Outcome>;
}
```

Rules:

- Expose inspect, measure, propose and apply; start with local stdio, add
  authenticated streamable HTTP for hosted use.
- Tool schemas are generated from the property schema so they cannot drift.
- Applying a user-approved proposal checks its base revision and records one undo
  transaction.
- The session owns project access; the adapter never bypasses validation.
- Same edit via UI and MCP must produce identical results (acceptance C-13).

## 11. Diagnostics and errors

```rust
pub struct Diagnostic {
    pub severity: Severity,        // Info | Warning | Error
    pub code: &'static str,
    pub message: String,
    pub targets: Vec<EntityId>,
    pub detail: Option<String>,
}
```

- Every warning and failure is attached to the outcome and surfaced to all
  clients.
- Errors are typed (doc 01 §9) with context; diagnostics add human-readable
  detail and target IDs.
- Logging is structured and redacts anything sensitive.

## 12. Acceptance for this document

- [ ] Save/reopen reproduces stable IDs, units, tolerance and exact geometry.
- [ ] Old schema opens via upcasters; new fields default; unknown fields handled
      per policy.
- [ ] Interrupted atomic write never corrupts the last good document.
- [ ] Preview leaves revision and entities unchanged; commit bumps revision once.
- [ ] Stale base revision is rejected with no change.
- [ ] Undo step restores prior volumes on all six instances; revision behaves as
      specified.
- [ ] Editing a shared parameter updates all non-overriding instances.
- [ ] Missing face/edge reference becomes unresolved and is reported.
- [ ] UI and MCP produce identical results for the same command.
- [ ] Property schema drives form generation and MCP tool schema without drift.
