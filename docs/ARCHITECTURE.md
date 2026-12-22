# Architecture: foundation contracts

[PLAN](../PLAN.md#now-and-next) owns the queue. [WORKSPACE](WORKSPACE.md) describes the crates that exist.
[AGENT-MODEL](AGENT-MODEL.md) lists host capabilities and tests.
Changes to accepted contracts go through [DECISIONS](DECISIONS.md).

## Project architecture

**Accepted 2026-12-19, V53–V65.** This is the target. [WORKSPACE](WORKSPACE.md) separates today's imports
from the [migration steps](WORKSPACE.md#migration-boundaries). Build one local Rust application with testable
libraries. A project can begin with a single planar figure. Keep the same authored figure when it drives a solid,
appears on two sheets and acquires a construction role. A person and an agent can take turns editing that figure.
The project owns the edit, its consequences and its place in history.

### The first linked project

Use the [flat frame](KERNEL.md#flat-frame) with a 980 × 1,180 mm through opening. Extrude it 90 mm,
place six occurrences and show it at 1:50 and 1:10. Pick a jamb in either view or identify the opening by a typed reference.
Widen the opening to 1,000 mm about its centre. Before accepting, show the two moving jambs, the six affected
occurrences and the sheets that will change. Both routes must produce the following results.

- One definition rebuilds. The opening widens by 20 mm. Each solid loses 2,124,000 mm³. Its placements stay fixed.
- The new width measures 20 mm and 100 mm on the two sheets. Both report 1,000 model mm. A paper note stays put.
- The chosen jamb remains identifiable. A reference with two plausible successors prompts for a choice.
- A concurrent hand edit invalidates the prepared change. Retrying an acknowledged request returns its receipt.
  One undo restores every affected representation. Reopening and rebuilding from scratch gives the same geometry.

This is the acceptance test for basic 3D. N11 independently qualifies issued 2D drawings. A polygonal opening
tests the full path at K2. The arched reference fixture adds curved geometry at K3.

### What owns a value

| Question | Authority | What can be rebuilt |
|---|---|---|
| What did the designer specify? | Versioned project data. Named parameters, work planes, 2D paths, ordered features, definitions, occurrences, views, annotations and typed properties | Dependency order, search indexes and selection sets |
| What is the shape? | Evaluated analytic curves and checked boundary representation at a stated revision | Regions, bodies, exact sections, measures and generated names |
| What is printed? | Authored view placement, paper size, annotation and issue settings, pinned to a project revision | Visible curves, hatches, page marks and output bytes |
| What was issued? | A frozen deliverable and receipt identifying the revision, settings, evaluator version and checks | A later regeneration is a new issue when the result changes |
| What is being tried? | A session holds a proposal. Each editor owns its camera, selection, tool gesture and overlays | Ghost geometry, previews, meshes and graphics buffers |

Keep three kinds of 2D content explicit. **Model geometry** lives in a work plane in model millimetres.
**Projected geometry** comes from a named view and can lead a pick back to a model input. **Paper ink** lives
in paper millimetres. A scale change resizes a placed view. Changing a legacy scaled page retains its existing
measurement semantics. Turning paper ink into model geometry is an explicit operation with a preview of the frame,
scale and resulting size. Perspective traces need an explicit calibration or reconstruction step.

The Pad keeps its own book, undo and settings. It can trace a revision of Ludwig and propose a transfer with
source IDs. Acceptance creates project entities in one project transaction. A later change to the Pad book
requires another explicit transfer. The standalone Pad uses the same book and tools.

### Rust boundaries and migration

Use the existing workspace. Start with modules and concrete types. Extract a crate when it enforces a real
dependency boundary or a second host needs it. Keep changes to the layer table and workspace map in the same step.

| Area | First change to existing Rust | Boundary to introduce when needed |
|---|---|---|
| Numeric and planar geometry | Share local-frame integration through `math`. Keep analytic paths, intersections, arrangements and snap constructions in `plane`. | One validated planar profile with oriented outer and inner loops, frame, units and source span intervals for drafting and extrusion. |
| Solids | Keep `geometry` as the contract and `engine` as the consumer. `kernel` holds checked bodies and implements the contract for straight outlines with holes (K2a). | The kernel uses `math` and reuses `plane` for planar operations. What it cannot do yet is an explicit refusal. |
| Authored data | The book holds the project: figures as sheets, placed views, parts as plain records (V93). `engine::model` serves the preview until the linked opening replaces it. Preserve existing typed IDs. | The document is the crate `book` (V95). Keep kernel handles outside it. |
| Transactions | Reuse the two existing writers in their respective documents. Have each prepare checked changes from an immutable base. | For a linked project, the book's session owns the root and publishes one revision; `engine` evaluates its parts and never writes. Reuse pure preparation from the domains. No second commit or undo stack in the linked path. |
| Commands | `ops` owns IDs and lifecycle. Domain crates own typed arguments, validation, execution, checks and examples. | Assemble the available handlers once per host. Derive command help, forms and agent schemas from each handler's descriptor. Require an executable fixture for each advertised capability. |
| Views and issue | Reuse the existing page and lettering pipeline. Bind each derived mark to its source, view transform and editing policy. | Extract a shared vector output module when model views supply marks. Keep display tessellation outside measurement and issue. |
| Hosts | Keep CLI, browser bridges, file I/O, model providers and MCP at the edges. | A desktop host wires the same Rust libraries in process. A headless host can inspect, evaluate and issue without a window or model provider. |

The target direction of **Rust imports** is from left to right. Each box here can start as a module.

```text
host → application commands → project session → authored model → plane → math
host → application commands → ops
project session → evaluation → geometry → plane
evaluation → authored model
host → kernel implementation → geometry, plane, math
host → drafting → sketchbook → plane, material, ops
host → MCP → agent → document port
host → optional model loop → provider stream
```

Keep product algorithms in our Rust sources. For each existing external primitive, record its purpose,
replacement cost and independent tests. Remove unused features first. Replace a dependency once its owned
implementation passes the same correctness, portability and performance tests. New dependencies still require
owner approval. Isolate input, graphics, native storage and provider I/O behind narrow host bindings.
Build and test the headless core offline from a prepared toolchain and pinned inputs.

The host supplies the kernel to evaluation and implements the document port over the active session.
Use enums for closed domain choices and traits at replaceable boundaries. Keep provider messages and transport
JSON in adapters. A command handler receives typed inputs and returns a checked change or a structured error.
Keep the current book codec readable. Move shared semantics first and retire old implementations only after
the same fixture passes through their replacement.

### Identity across edits

An entity has a durable, document-scoped ID. A path has durable span IDs. A generated face has a feature ID,
an output role and generating references. An occurrence selects a particular placement. A view adds presentation
context. A kernel arena index lasts for one evaluation. A wire ordinal lasts for one response.

For each edit, record how old references correspond to new ones, including changes in orientation and parameter
interval. A split can preserve an anchored point on one child. A midpoint of an entire span may need a decision.
A merge retains all contributing sources. Coplanar faces need their bounded source intervals. Use geometry to
check a proposed match. Return a unique target, candidates, a removed target or insufficient evidence.
Show the last known point and reason on unresolved annotations. Block dependent writes and flag affected issues.
On old files, resolve an ordinal against the original path before allocating stable IDs. Preserve uncertainty if
an earlier edit already destroyed the evidence.

In the book a path's span keeps its name through Trim, Extend, Fillet and Chamfer, and no name is given twice on one path.
Spans are named 0, 1, 2 as drawn; a file writes the names only once a cut has made them differ from the order. The same
edit says which spans went on in another path, as a split does. A construction on a span with two surviving fragments
keeps its last point and is marked unresolved. The drawing shows UNRESOLVED in the number's place, and the MCP proposal
includes the flag in the changed dimension. The reader checks each stored construction against its point. A matching
point alone cannot recover lineage already lost in an older save.

### One operation from either surface

1. **Read.** Inspect a bounded page at a project ID, revision and target scope. Carry units, frame, occurrence
   and source IDs. A human pick resolves against exact geometry. A typed request can supply the same reference.
2. **Prepare.** Resolve inputs and permissions against that scope. Apply a domain command to a private candidate.
   Check affected references, geometry and requested outcomes. Return a visual overlay and a structured change set
   from the same result. Include indirect changes, omissions, unresolved references and checks that could not run.
3. **Decide.** Bind approval to the specific proposal, scope and checks. A hand gesture can accept on release.
   Agent grants can limit the actor to inspection or proposals. Issuing files has a separate grant.
4. **Commit.** The writer rechecks the base and authorization. Publish a single validated root and history entry.
   A retry key identifies one request and its recorded result. Reusing the key with a different payload is an error.
   Undo publishes a new revision and keeps the allocation high-water mark.
5. **Observe.** Return the receipt and changed IDs. Each client can fetch the exact values, preview and reasons
   for that revision. A stale proposal must be prepared and reviewed again. The agent can resume from the receipt
   after a lost response. The person can inspect its actions, interrupt it and undo the accepted batch.

Start with direct, synchronous Rust calls. Let a gesture update a disposable preview locally. Send expensive
work to bounded workers with immutable inputs. The writer installs only results matching the project,
revision and request generation. Each worker owns any transient kernel handles it uses.

### Evaluation, recovery and growth

Keep an explicit, acyclic list of dependencies per feature. Validate cycles before accepting a definition.
If constraints become necessary, put coupled equations inside one solver operation with diagnostics. A measured
dimension reads its source. A driving dimension proposes a change to an identified parameter. An approved view
edit follows that link back to its source and regenerates downstream views.

Key a cached result by the inputs that affect it, including tolerance policy, evaluator version and geometric
frame. Use a normalized local plane and body generation for a section. A camera move touches display work.
A placement change updates the occurrence and affected views. A style change invalidates presentation. A
geometry change invalidates dependent geometry. Compare cached and clean results after every fixture edit.
Keep correctness checks for analytic outputs independent of frame time and mesh quality.

Distinguish an in-memory revision, a durable save and a published issue. Direct native saves first support
local disks. For saved-book commands, stage the candidate before publishing success. Serialize cooperating
writers per document with a stable lock across
replacement. Check the disk base under the lock, create an exclusive sibling temporary file, sync and replace,
then complete the platform's durability steps. Persist the receipt with the saved revision. After an uncertain
replacement read back the revision and request ID before retrying. Browser storage needs its own atomic
transaction and two-tab test. Route live clients to the active writer.

A saved-book inspection starts from the latest complete save. Keep subsequent pages pinned to that base
or report a conflict. For a native editor, retain the disk base from open or the last successful save, including
an explicit absent state for a new path. A conflict preserves the editor's unsaved work. A saved-book
command that fails before replacement leaves the prior book intact. After replacement, a lost reply
must be recoverable without applying the command twice. Test these cases separately.

Prefer a versioned snapshot of authored data with explicit migrations and recoverable saved revisions.
Prove both existing file families reopen, preserve IDs and units, and survive interrupted upgrades. Keep a
bounded local history. Add journaling or chunked storage when measured save cost or crash recovery requires it.
Keep classifications, issue states and workflow rules as typed properties and commands above the kernel.
An architecture, exchange or fabrication workflow earns its first module with a real consuming deliverable.

### Precision, from the model to the screen and the page

The book holds lengths in model millimetres and positions in local `f64` frames. A placed view adds its transform from model to
paper and its scale. Pixel aperture, model tolerance and print scale are three separate quantities. A pick turns its aperture
on the screen into model units and returns a model point with the curve it lies on. Only a displayed value is rounded.

Lines and arcs stay lines and arcs up to the scene's edge, and snaps, picks and eraser sweeps read the same curves. Where a
painter needs short segments, they stay within 0.5 CSS px of the exact curve at the current zoom. Coordinates are narrowed to
`f32` only after a local origin is subtracted.

A drawing hands the 3D side closed, oriented loops with their source curve IDs, a plane frame and millimetres. An open,
self-crossing or ambiguous boundary is refused before any solid is made. In 3D a mesh names the build of its part, an
occurrence its own transform and identity, and a section the revision and plane it was cut with. Show only results that match
the active view, and label a measure taken from a mesh as an estimate.

### Exchange with other programs

Translate at the edge, one adapter a format, never wired into the document. State the units on both sides. Report a placement
that was applied, never bake it in silently. Keep IDs where the format can carry them. Each import or export returns a report of
what was kept, changed, approximated and lost. Publish the subset of each format that is tested, and reopen every export in an
independent reader. Arcs and circles leave a 2D drawing or a solid as arcs and circles. A mesh format carries no units or
topology, so its report says which unit was assumed.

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
5. **Exact geometry.** Measurements, sections, snap targets and drawing dimensions come from
   analytic 2D geometry or the checked solid. Meshes and GPU buffers are disposable.
6. **Outputs are functions of a revision.** A mesh, view, sheet or export is
   keyed by `(revision, inputs)` and may be cached, recomputed or done
   headless.
7. **Long work never blocks edits.** Kernel jobs run on workers, tagged with
   the revision they read; a stale result is dropped.
8. **IDs survive.** Entity IDs are allocated once and never reused. Faces and
   edges are referenced by generative names; a name that no longer resolves
   is reported as unresolved, not guessed.

## Threads and jobs

```
UI thread ──calls─► engine thread (Session, single writer) ──► worker pool (kernel jobs)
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
- Keep comparison jobs isolated. Test crashes, hangs and retries before relying on process recovery.
  [Runtime milestone](../PLAN.md#follow-on-architecture-milestones)

## Headless jobs and publication

Use a typed Rust request and result, with a CLI adapter first. A job reads an immutable snapshot. The
local runner and a hosted worker execute the same checks and issue code. A design change returns a
proposal to the active writer. No job mutates a live project from a snapshot.

1. Pin project, revision, input content, linked assets, units, command and evaluator versions, settings,
   expected outputs and limits. Resolve prerequisites before starting. Never substitute the latest revision.
2. Stage outputs privately. Return a manifest of inputs, artifact digests, diagnostics, checks and losses.
   Compare local and worker bytes for deterministic files. For variable metadata or images, define a
   normalized comparison or visual tolerance before the test.
3. Keep a durable request key per tenant and project. A repeated key with different inputs fails. An
   interrupted attempt can resume missing artifacts. Publish a complete manifest only once after rechecking
   the issue grant and approval for that exact result. Cancellation keeps partial work private.
4. The service authenticates and meters requests outside the engine. Bind each job to its own allowed
   inputs, output location, time and memory limits. Isolate tenant storage, caches, logs and credentials.
   No ambient access to the studio, other clients or model providers. Scope client downloads to named issues.

Prove the offline route first with a saved drawing and an independent page check. For a service pilot,
compare a hosted replay, interrupt before publication, retry after a lost response and revoke access.
Two customers using identical project and request IDs must see only their own results. Test recovery
of the manifest, a single usage record and delivery after restart. A subscription change never changes
the file format or the ability to open local work.

## Workspace rules

- [WORKSPACE](WORKSPACE.md#rules) owns the allowed dependencies and host boundaries.
  Keep file, network and process I/O in hosts. Create a crate when real code moves into it.
  Test resolved dependencies for native, browser, comparison and development builds, including renamed
  and optional dependencies. Keep model providers out of drafting and solid kernels out of standalone Pad.
- **Toolchain** pinned in `rust-toolchain.toml`. Release builds use LTO and
  one codegen unit.
- **Unsafe:** the workspace denies unsafe code by default. Review the narrow bridge exceptions in
  the workspace map. Require a safety explanation for each new exception.
- **Licence gate.** Use the allowlist in `deny.toml` for the checked graph. [Dependency policy](MASTERPLAN.md#7-dependencies-and-licences).
- **Determinism:** document serialisation is ordered (maps sorted by id) and
  stable across runs, so saved files and revision hashes diff cleanly.
