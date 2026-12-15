# Architecture: foundation contracts

See [the 2D-first model, drawing and agent plan](AGENT-MODEL.md) for current delivery order, host capabilities and tests.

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
    pub fn commit(&mut self, id: ProposalId) -> Result<Revision, OpError>;              // held by the engine; re-checks base
    pub fn undo(&mut self, base: Revision) -> Result<Revision, OpError>;
    pub fn redo(&mut self, base: Revision) -> Result<Revision, OpError>;
}
```

Each committed revision keeps its `edits` as the durable delta: it is what
`link` sends, what the agent reads, and what later sync would replay.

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

Built so far (W1): `crates/ops` holds `CommandSpec` (id, name, family, tone,
lifecycle, alias, keys, hosts, pair, needs), one static row per command, and
the lifecycle machine; the pad binds its rows (`docs/COMMANDS.md`). The
parameters, doc and examples below join the row when the engine's commands
move in.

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

- A **batch** is a list of `(op id, params)` whose steps may name their
  results and refer to them later. It proposes and commits as one step. It is
  the agent's main tool and the script format.
- **The registry is an explicit static list** (`pub static OPS: &[&OpEntry]`).
  Nothing is registered before `main` and nothing is collected by the linker,
  so it behaves the same on native and wasm.
- **Keymap presets** map keys and aliases to op ids. A preset never changes
  what an op does.
- A test walks the registry: every op has docs, at least one example, and
  every example proposes without error on its fixture.

## Command language

One text form for everything a person, a script or the agent writes:

```
w = wall(path=[(0,0), (6000,0), (6000,4000)], thickness=200, height=2700)
opening(host=w, offset=1200, width=900, height=2100); export(format="pdf", view="plan")
```

- **Canonical form:** Python call syntax with keyword arguments, `;` or newline
  between statements, `name = op(...)` to name a result, and `a.top` style
  references to named faces. This is the simple-statement subset of Starlark,
  so a full script language can be added later without changing any stored
  text (see the trigger below).
- **Where it is used:** the command line's history, saved scripts, skill
  bodies, `OpSpec` examples, the agent's `run` tool and `ludwig ctl`. Every
  action in the UI, a click or a drag included, is echoed into history in
  this form. A history is therefore a runnable script, and any recorded
  session can be replayed as a regression test.
- **The drafting-style front end:** `EXT 100`, prompts with `[Option]` letters,
  `@dx,dy` and `@d<angle` fill the same parameter record and are echoed in
  canonical form. Aliases and prompt replays are never stored, because they
  change with keymaps and releases.
- **One parser and one printer,** in `ops`, with no dependencies.
  `print(parse(text)) == text` for canonical text, and
  `parse(print(batch)) == batch`, are property tests. `link` carries the
  parsed `Batch`, so there is one grammar and one wire form.
- **Setup is data:** aliases, keymap presets, harness settings and skill
  manifests are TOML. Nothing in them executes, and startup files may hold
  settings commands only, never document edits.
- **Not in the language:** files, network, processes, clocks and `while`.
  System access comes from outside, through `ludwig ctl` in a real shell.
- **Script engine trigger:** loops, `def` and conditionals are added (as
  Starlark, Apache-2.0, behind a feature) only when the agent evaluation or a
  real parametric need shows that array and pattern ops are not enough. The
  alternative script engines were rejected: one fails the licence gate, and
  the others have file access on by default or a C core.

## Session protocol (`link`)

The same messages run in-process (the desktop shell calls `Session` through
a channel) and over the wire (WebSocket for the web build and hosted
sessions, stdio for scripts).

- **Framing:** UTF-8 JSON, one message per line. Requests are at most 1 MiB.
  Meshes travel as binary frames referenced by `(revision, key)`.
- **Requests:** `propose`, `commit`, `undo`, `redo`, `query`, `subscribe`,
  `cancel`. Each carries a request id and, for edits, a base revision.
- **Events:** `revision { n, edits, change_set, mesh_keys }`,
  `job { id, state }`. A client keeps a read-only replica of the document by
  applying `edits` with `model::apply`, and replaces only the listed meshes.
- **Commit by id:** `commit { proposal }` names a proposal the engine holds,
  so preview meshes never travel back.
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

- The native UI drains events. One synchronous writer owns document state, revision and history. Producers
  submit work through bounded inboxes. A full command inbox rejects new work before creating a document change.
  Derived display jobs can coalesce by request slot.
- Workers receive immutable intent and input identifiers. Every result names its source document revision and
  the relevant job inputs, such as a view generation. The host drops results superseded by either and rechecks
  the base at the writer before installing document changes. Publish export files only for accepted results.
- Each worker owns its kernel session. Shape handles stay in their originating session. Use direct Rust calls
  within the writer and add async I/O at the native provider or transport boundary when needed.
- Evaluate a restartable OCCT process with crash, hang and retry tests before promising hard cancellation or crash
  recovery. The existing public preview runs its test kernel in Wasm and the shared 2D writer runs in the page.
  [Runtime milestone](../PLAN.md#follow-on-architecture-milestones)

## Workspace rules

- **Layout:** `crates/*` are libraries, and the `cli` binary is the only
  native entry point (`qualify`, `serve`, `ctl`, `chat`, `gui`). `shell` is a
  library with a wasm entry point. It depends on `model`, `ops`, `link` and
  `render`, never on `engine`; `cli gui` wires the two together in-process.
- **Pure crates** (`geometry`, `model`, `ops`, `link`, `sketch`, `produce`) do
  no file, network, thread or process I/O and build for
  `wasm32-unknown-unknown`. `render` does GPU work and no other I/O.
- **A crate is created when real code moves into it**, never as an empty
  placeholder: `model` from `engine::model`; `ops` started from the pad's
  catalogue (W1), and `engine::command` moves in next.
- **Toolchain** pinned in `rust-toolchain.toml`. Release builds use LTO and
  one codegen unit.
- **Unsafe:** every crate has `#![forbid(unsafe_code)]` except
  `geometry-occt`, whose only unsafe item is the `cxx` bridge declaration.
  New unsafe code needs a `SAFETY:` comment and a reason in review.
- **Licence gate:** `deny.toml` permits only the licences listed in
  [MASTERPLAN.md](MASTERPLAN.md) §7. `cargo deny check` fails
  on anything else, including transitive crates.
- **Determinism:** document serialisation is ordered (maps sorted by id) and
  stable across runs, so saved files and revision hashes diff cleanly.
