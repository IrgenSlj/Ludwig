# Architecture: foundation contracts

The types and rules every later feature builds on. [MASTERPLAN.md](MASTERPLAN.md)
says what gets built and in what order; this file fixes the contracts so that
Assist, Pro and Studio can all sit on them unchanged. The Rust below is a design
sketch, not compiled code. Field names may change; the rules may not without an
entry in [DECISIONS.md](DECISIONS.md).

## Invariants

1. **One writer.** Only `Session` changes the document, and only by committing
   a proposal. The shell, the agent, MCP, the CLI and tests all go through the
   same `ops` registry, validation and revision check. No client has a private
   edit path.
2. **Nothing changes until everything is checked.** A rejected request leaves
   the document, revision, history and caches as they were.
3. **Every edit names its base revision.** A stale base is rejected and the
   caller asks for a fresh proposal. Nothing is merged silently.
4. **One gesture, one undo step.** A drag, a modal tool or an agent batch
   commits once. Cancelling leaves no step.
5. **Exact truth flows down, pictures flow up.** Measurements, sections,
   snap targets and drawing dimensions come from the exact B-rep. Meshes and
   GPU buffers are derived, disposable and never persisted.
6. **Outputs are functions of a revision.** A mesh, view, sheet or export is
   keyed by `(revision, inputs)` and may be cached, recomputed or done
   headless.
7. **Long work never blocks edits.** Kernel jobs run on workers, tagged with
   the revision they read; a stale result is dropped.
8. **IDs survive.** Entity IDs are allocated once and never reused. Faces and
   edges are referenced by generative names; a name that no longer resolves
   is reported as unresolved, not guessed.

## Document model

Persisted intent only. The schema is versioned (`ludwig.document/N`), and
older versions are upgraded by pure migration functions on read, each with a
fixture test. A file is never written in an old version.

```rust
pub struct Document {
    pub schema: Schema,                       // ludwig.document/2
    pub units: Units,                         // display units; storage is always mm and radians
    pub policy: Policy,                       // tolerances, reject bands
    pub params: Map<ParamId, Param>,          // named values with units, used by features
    pub defs: Map<DefId, Arc<Definition>>,    // shared geometry definitions
    pub instances: Map<InstId, Instance>,     // placements of definitions
    pub groups: Map<GroupId, Group>,          // levels, layers, collections: one generic tree
    pub views: Map<ViewId, View>,             // camera + cut + scope + style (drawings, renders, agent views)
    pub sheets: Map<SheetId, Sheet>,          // later: views placed on paper with annotations
    pub next_id: u64,
}

pub struct Definition {                       // "part" in the UI
    pub name: String,
    pub features: Vec<Feature>,               // ordered history; evaluated top to bottom
    pub sketches: Map<SketchId, Sketch>,      // 2D entities + constraints (crate `sketch`)
}

pub enum Feature {                            // each one is exact intent, never a mesh
    Extrude { sketch: SketchId, depth: Expr, dir: Side },
    Revolve { sketch: SketchId, axis: AxisRef, angle: Expr },
    Cut     { sketch: SketchId, depth: Depth },
    Fillet  { edges: Vec<TopoRef>, radius: Expr },
    Pattern { feature: FeatureId, kind: PatternKind },
    // added one at a time, each with a fixture
}

pub struct Instance { pub def: DefId, pub placement: Placement, pub group: Option<GroupId> }
pub enum Expr { Value(Length), Param(ParamId), Formula(String) }   // Formula only once needed
pub struct TopoRef(pub String);               // a generative face or edge name
```

- **Today → target.** Preview 0's `Part` (outer profile, depth, openings) is
  one `Definition` with a `Sketch`, an `Extrude` and `Cut`s. The migration
  `/1 → /2` is the first one written.
- **Architecture objects are definitions plus features**, not a second model:
  a wall is a definition with a wall feature (a path, a thickness and a
  height), and an opening is a hosted `Cut`. Levels and grids are `groups`
  and reference geometry. Studio adds metadata, not new geometry types.
- **`Arc<Definition>`** makes a document snapshot cheap: cloning shares every
  definition that did not change, and `Arc::ptr_eq` tells the evaluator and
  the diff what did change.

## Edits, proposals and history

The engine has a small set of primitive edits. Every user-level command is
lowered to them, so the diff, the undo record, the `link` message and what
the agent sees are the same data.

```rust
pub enum Edit {
    Insert { id: Id, value: Entity },
    Set    { id: Id, field: FieldPath, value: Value },   // whole-field assignment
    Remove { id: Id },
}

pub struct Proposal {
    pub base: Revision,
    pub edits: Vec<Edit>,
    pub diff: ChangeSet,              // for people and the agent
    pub diagnostics: Vec<Diagnostic>, // typed, with codes
    pub preview: PreviewKey,          // ghost meshes, fetched on demand
}

pub struct ChangeSet {
    pub created: Vec<(Id, String)>,
    pub changed: Vec<(Id, String, Vec<FieldPath>)>,
    pub removed: Vec<(Id, String)>,
    pub metrics: Vec<Metric>,         // volume, area, key dimensions: before → after, exact
}

impl Session {
    pub fn propose(&self, base: Revision, batch: &Batch) -> Result<Proposal, OpError>;  // no state change
    pub fn commit(&mut self, p: Proposal) -> Result<Revision, OpError>;                 // re-checks base
    pub fn undo(&mut self, base: Revision) -> Result<Revision, OpError>;
    pub fn redo(&mut self, base: Revision) -> Result<Revision, OpError>;
}
```

**History stores document snapshots, not inverse commands.** With
`Arc<Definition>` a snapshot costs one map clone and shares every unchanged
definition. That removes a whole class of bugs (hand-written or captured
inverses that drift from `apply`), and undo restores the exact cached build.
The cost is memory per step, bounded by a history limit. Undo and redo are
new revisions, as today. Revisit this only if a measured document makes
snapshots too large.

A **gesture** (drag, modal tool) proposes on every pointer move and commits
once on release. Only the commit enters history.

## Command registry (`ops`)

One declaration per command is the single source of truth. The input bar,
prompts, keymaps, the properties panel, the agent's tool docs and the MCP
schema are all generated from it.

```rust
pub struct OpSpec {
    pub id: &'static str,                  // "extrude"
    pub title: &'static str,
    pub doc: &'static str,                 // one paragraph, written for people and models
    pub aliases: &'static [&'static str],  // launch namespace: "EXT", "E"
    pub kind: OpKind,                      // Edit | Query | View
    pub params: &'static [ParamSpec],
    pub examples: &'static [Example],      // checked by tests: each must propose cleanly
}

pub struct ParamSpec {
    pub name: &'static str,
    pub ty: ParamType,
    pub prompt: &'static str,              // "Specify depth"
    pub options: &'static [(char, &'static str)], // in-command namespace: option letters
    pub default: Option<Default>,
}

pub enum ParamType {
    Length, Angle, Count, Bool, Text, Choice(&'static [&'static str]),
    Point2, Point3, Vector3,
    Entity(EntityFilter), Face, Edge, Sketch,
}

pub trait Op {
    const SPEC: OpSpec;
    type Params: serde::de::DeserializeOwned;
    /// Validate against the document and lower to primitive edits.
    /// Pure: no kernel call, no I/O. Geometry validity is checked by `propose`.
    fn lower(p: &Self::Params, doc: &Document) -> Result<Vec<Edit>, OpError>;
}
```

- A **batch** is a list of `(op id, params)` whose steps may refer to the
  ids created by earlier steps (`"$1"`). It proposes and commits as one step.
  It is the agent's main tool and the script format.
- **Keymap presets** map keys and aliases to op ids. A preset never changes
  what an op does.
- A test walks the registry: every op has docs, at least one example, and
  every example proposes without error on its fixture.

## Session protocol (`link`)

The same messages run in-process (the desktop shell calls `Session` through
a channel) and over the wire (WebSocket for the web build and hosted
sessions, stdio for scripts).

- **Framing:** UTF-8 JSON, one message per line. Requests are at most 1 MiB.
  Meshes travel as binary frames referenced by `(revision, key)`.
- **Requests:** `propose`, `commit`, `undo`, `redo`, `query`, `subscribe`,
  `cancel`. Each carries a request id and, for edits, a base revision.
- **Events:** `revision { n, change_set, mesh_keys }`, `job { id, state }`.
  A client applies a revision event by replacing the listed meshes only.
- **Errors:** a stable `code`, a human `detail`, and the failing parameter
  when there is one.
- **Grants:** a connection has a scope (read, propose, commit). The agent
  can be limited to propose, so a person commits.

The current `preview` HTTP API is the first transport. It becomes a thin
adapter over these messages.

## Threads and jobs

```
UI thread ──link──► engine thread (Session, single writer) ──► worker pool (kernel jobs)
     ▲                         │                                       │
     └──── revision events ◄───┴──────── results tagged with revision ◄┘
```

The UI thread never calls the kernel. `propose` runs on the engine thread;
long ones (booleans on large models, hidden-line projection, export) become
jobs that can be cancelled.

## Workspace rules

- **Layout:** `crates/*` are libraries, and the `cli` binary is the only
  entry point. The shell will be added as a binary crate, and the web build as
  a target of the same shell crate.
- **Toolchain** pinned in `rust-toolchain.toml`. Release builds use LTO and
  one codegen unit.
- **Unsafe:** every crate has `#![forbid(unsafe_code)]` except
  `geometry-occt`, whose only unsafe item is the `cxx` bridge declaration.
  New unsafe code needs a `SAFETY:` comment and a reason in review.
- **Licence gate:** `deny.toml` permits only the licences listed in
  [MASTERPLAN.md](MASTERPLAN.md) §7. CI and `cargo deny check licenses` fail
  on anything else, including transitive crates.
- **Determinism:** document serialisation is ordered (maps sorted by id) and
  stable across runs, so saved files and revision hashes diff cleanly.
