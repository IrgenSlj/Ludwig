# The model, drawings and agent

**Now:** [N3 in PLAN](../PLAN.md#now-and-next). The five tasks replay from a script and over loopback, and one local model has run them (4 of 5 books right). A hosted model runs through the same loop (N3.6); the AI window has a chat with a local model and shows what programs propose (T5, T6).
[PLAN](../PLAN.md#now-and-next) owns the queue. The [project architecture](ARCHITECTURE.md#project-architecture)
shows how the existing 2D tools can reach a linked model. [PLANE](PLANE.md) and [KERNEL](KERNEL.md) own
geometry qualification.

## What the repository supports

A command row defines its language and lifecycle. The running host reports which rows it runs and which have typed
batch handlers. The host checks whether a given actor may use the handler. Use the existing catalogue and dispatcher
to report capabilities. Add an operation to a public schema only when there is a callable handler, documented
preconditions and an integration test.

## Geometry and document boundaries

| Owner | Stores or computes |
| --- | --- |
| `math`, `plane` and later `kernel` | Typed lengths, angles and frames, explicit tolerance policy, analytic curves, predicates, intersections, topology and diagnostics. The 3D kernel starts with oriented closed planar profiles and extrusion, then sections. |
| Document session | Stable project, item, feature, occurrence, view and annotation identities. Owns revision, units, local frame and external map transform, parameters, constraints, representation links, layer and style, ownership and relations. The session owns transactions, reference resolution and file migration. |
| Derived scene and drawing jobs | Exact vector or analytic results where supported, meshes and spatial indexes keyed by dependency revision and generation settings. Results carry their sources and numerical quality. |
| Application | View, focus, selection and transient overlays scoped to each editor. Authored comments, work requests and approval records carry persistent references to a model revision. |

Persist definitions, placements and authored design relations. Use named feature outputs for referable subgeometry. A span ordinal is useful within a revision. Across a split or regeneration resolve by recorded lineage and semantic role, and return gone or ambiguous when the correspondence broke. Refuse ambiguous writes and highlight the candidates. Allocate durable IDs outside undoable state and preserve the high-water mark on reload, undo and replay. Give grid occurrences identity at creation, independent of array order. Treat caches and render results as disposable and suppress results for obsolete revisions.

Use local computation frames even on georeferenced projects. Keep tolerance policy independent of screen snapping and printer scale, and pass it explicitly at geometry boundaries. Check sketch closure, profile orientation, containment and invalid or indeterminate intervals before lifting 2D to surfaces. Distinguish validity of geometry from measurement method, units, tolerance and uncertainty. Store analytical volume, numerical estimate and unsupported as different results. Qualify 3D commands against closed-form invariants, adversarial fixtures and observable OCCT behavior. Capture oracle version, inputs, outputs, tolerance, rounding, reuse restrictions and discrepancies. Keep source study and implementation inputs auditable under the existing clean-room process. Record cases where Ludwig intentionally chooses different semantics.

## Meaning accrues independently of shape

An item may be a line, region, sketch, solid, group or link. It has an identity before any classification. Attach typed assertions using a stable namespace, field key and schema version. Store the value and dimension or unit, author and source, assertion state (suggested, accepted, superseded or rejected), evidence references, revision and applicable option or stage. Distinguish a missing value, an explicit unknown and a policy-approved exception. Derive quantities with the method and source revision and keep user-entered values auditable. Treat paper graphics as presentation and bind their tags or annotations to assertions where useful.

Keep the project's current workflow stage, an item's approval or issue state and its construction lifecycle separate. A versioned workflow profile defines the purpose of the current review, which assertions and geometry evidence are needed, who can approve, and what outputs are expected. Requirements can vary by assignment, discipline and option. Import classifications and export mappings at the edges. Keep external identifiers scoped to the source file or linked model and its revision. Begin with a small typed field set used by a real deliverable. Add a vocabulary mapping when an exchange requires it.

An early option might label a few regions with “public route” or “clear zone,” an intended width and a note linked to the brief. If a region gets a simple volume later, the intent and discussion stay with the design item. When one region is replaced by three developed items, record explicit `derived_from` relations and review which earlier assertions still apply. The model can ask for candidates to classify, submit proposed labels with evidence, and display uncertain or missing fields on the drawing. Acceptance of a classification and approval of geometry can happen independently. A later handoff can require navigable access, confirmed construction roles or measured quantities without burdening the concept sketch with the same fields.

## Optional cleanup and object definitions

A rough study is valid authored work. Keep open lines, groups, uneven corners and provisional masses
editable. Save an unfinished outline as an outline. Only promote it to a solid after the profile and
body checks pass. Preserve the source and proposed mapping. A refusal highlights the gap or ambiguity.

For the U7 acceptance test, use a study with a duplicated stroke, a small gap and a deliberate skew. Rust reports candidates,
distances, affected references and evidence within the chosen selection. The assistant may suggest grouping,
a reusable definition or a construction role. A person can do each operation directly. Review each
geometric repair separately from labels and definition sharing. Show all affected occurrences before linking
copies. Recompute the checked proposal after a partial selection. Never straighten or delete by proximity alone.

Accept a label, decline a repair and preserve the original coordinates and loose marks on reopen. Then undo.
Test cancellation, conflicting suggestions, a changed selection and a missing provider. An approximate study
can be shared as a study. A production check requiring a closed solid must report exactly what is missing.

## Placeholders with a current use

| Kind | Contract to preserve | First proof |
| --- | --- | --- |
| Concept intent | Preserve a region, envelope or datum and its document ID. Record the role it plays in a task together with its source and state. A clearance region can stay an envelope through review. Classification and geometry can develop independently. | A saved 2D region with a linked note can be located after reopening. Add a typed intent field when that workflow needs one. |
| Geometry representation | Associate each footprint, volume, vector projection or display approximation with its source and frame. Estimate, exact result and missing data carry different meanings. | A saved item exposes its authored geometry, placement and sheet anchor. Later a section links back to a feature. |
| Open requirement | Represent intent with undecided values or an issue linked to the element and revision. Record what the document knows and let the phase profile decide which missing fields block a handoff. | An unresolved dimension or a request for one decision remains visible after reopen. |
| Extension boundary | Keep geometry, file schema, commands and policy versionable. Add a small typed CAD, BIM or CNC schema with its first real use and migration fixture. | A consumer proves purpose, units, revision and provenance. IFC type mapping or toolpath setup then enters through its own tested adapter. |

A display approximation and an intentionally abstract design object can occupy the same space and serve different purposes. Keep explicit source and representation roles so the host can choose which geometry to render, query or export. IFC includes distinct space and generic proxy concepts, and OpenUSD provides separate visualization purposes for representations. Treat those as exchange design precedents. IDS can check what an IFC recipient requires at a milestone. [IFC space](https://standards.buildingsmart.org/IFC/DEV/IFC4_3/HTML/lexical/IfcSpace.html) · [IFC building element proxy](https://standards.buildingsmart.org/IFC/DEV/IFC4_3/HTML/lexical/IfcBuildingElementProxy.html) · [OpenUSD imageable purposes](https://openusd.org/release/api/class_usd_geom_imageable.html) · [IDS](https://github.com/buildingSMART/IDS)

For now the placeholders are contracts, existing IDs and frame fields, and test fixtures with a real consumer. Wait for a workflow before adding saved fields, empty modules or command handlers. When a later schema adds fields, exercise historical files, defaults and export loss on an actual fixture.

## Saved 2D books through the CLI

`cargo run -p ludwig-cli --no-default-features -- draft capabilities` lists callable IDs, their names and an
example argument object for each. Replace example item IDs with IDs from the drawing. `reference_kinds` lists
the accepted `on` tags for structured point references. A coordinate pair also reads as a point value.
`draft normalize BOOK` validates and writes the canonical book to stdout. `draft sheets BOOK [OFFSET]` pages
live sheet IDs and anchors. `draft items BOOK SHEET_ID [OFFSET]` pages live item IDs and kinds.
`draft item BOOK SHEET_ID ITEM_ID` returns the exact saved body and item placement in its source sheet.
Use `-` for stdin. Lists contain at most 64 rows. Reuse an offset against the same saved bytes.
These commands exercise the file reader and catalogue in a build with no 3D backend.

`ludwig draft help` lists the commands; `ludwig draft help pdf` shows one, and `ludwig draft help shell` a row of `draft call`: what it
does, an example as a shell takes it, and its fields. A command that does nothing says why on stderr and leaves the source as it was. It ends
with 1 where the drawing refuses, 2 for a wrong use and 3 for a file that fails (`crates/cli/src/draft/fail.rs`). `draft call` also prints a refusal
on stdout: `{"refused":{"code":"refused","step":1,"message":"…"}}`, where step 0 is the row itself, 1 the first of `--then`, and no step
means the call as a whole.

`ludwig draft serve BOOK [--port PORT]` opens the same book as a snapshot and prints a loopback URL and session token. Send the fragment value as `X-Ludwig-Session` with the loopback host printed in that URL. `GET /api/draft/capabilities` lists the drafting catalogue's batch operations. `POST /api/draft/inspect` accepts `{"kind":"sheets"}`, `{"kind":"items","sheet":"p1","offset":0}` or `{"kind":"item","sheet":"p1","id":"item-id"}` and returns the CLI's read results. The server loads the book once. This slice exposes inspection and discovery. Live writes belong to a future document session with explicit revision and proposal checks.

`ludwig draft mcp BOOK [--approve checked|ask|propose] [--steps one|two]` draws on the book over stdio MCP and saves each commit (see
[Hosts](#hosts)). A client's server entry runs that command; the book must exist, and `-` is refused, since
standard input carries the protocol.

`ludwig draft open BOOK [--port PORT] [--new-token] [--approve window|checked|ask|propose] [--steps one|two] [--page FOLDER] [--models URL] [--show] [--idle SECONDS] [--until stdin-closes]` opens the
book in a window of this computer's browser, with an agent beside the hand. It prints the window's address, and the
address and header an agent uses (MCP over HTTP POST). The page's files come from `apps/pad`, built by `tools/pad.sh`,
or from `--page`. The AI window's chat talks to the model server at `--models`, on this computer only
(`http://localhost:11434/v1` unless said). A drawing keeps its address and token from one run to the next (V105), so an agent is set up
once; `--port` gives it another port, `--new-token` another token. A port that is taken is said. A program that starts it
adds `--until stdin-closes` and holds its input open: when that program ends, however it ends, this one does too.
`--show` opens the browser itself, at the window that is there when the drawing is open already; `--idle` ends the program
once no window has had the drawing for so long. On a Mac `tools/mac-app.sh` makes Ludwig.app, which does both when a
`.mies` file is double-clicked.

The `edit_paper` row takes `{"format":"A4","scale":null}` to prepare a sheet for issue. The format is a paper
name or `endless`; `scale` is null on a page of placed views, or N in 1:N on a page drawn on itself; `landscape` is optional. The proposal's `paper` field
reports the resulting rectangle and anchor. Approval saves size and scale in one revision.

## Drawings and edits through drawings

Persist views and sheets now as demanded by 2D drawing work. A view has a source plane or camera, scope, clip, graphic policy and revision. A sheet has view placement, paper scale, annotation and styles. Derive a vector display list that records model-to-view and view-to-paper transforms. Each derived mark carries its source references and an edit policy. Free sheet marks remain editable in sheet space. Use this same projection result for display, picking and vector export. Later plan and section jobs supply cut contours, silhouette and hidden-line intervals with source and visibility. Keep arcs where the target format supports them. Tessellation policy belongs to output jobs.

A drawing gesture first picks a mark and resolves it to an authored operation. Moving a datum in plan can update its model-plane parameter. Editing a driving dimension changes the constraint or feature input and regenerates dependent geometry, views and schedules. A measured dimension reports a value and supports a graphics-only annotation move. A visible line may be coincident with several world edges or created by clipping. The view then offers the valid source choices or names the limitation. Track sheet-only notes independently and show orphaned references on regeneration. Version a published sheet against the model and graphic settings it used. Prototype this loop with two views of a planar model and one driving parameter before involving solids.

## Hosts

One document port, one tool table, three hosts: [AGENT-HOSTS](AGENT-HOSTS.md).

## Delivery and evidence

| Increment | Acceptance before advancing |
| --- | --- |
| 2D commands and persistence | Hand picks and typed calls yield equal results, stable identities and one-step undo. Reject superseded and failed proposals. Add bad-file/quota/two-tab recovery without overwrites, revision-safe native save and file migration fixtures. Keep Pad and drafting WASM size and input gates. |
| Numeric foundation and coverage | Reproduce circle internal tangency at tolerance, a far-origin plane intersection that crosses the bounded work area and a small profile at large coordinates. Define deterministic residual/refusal behavior. Broaden the fixture corpus with units, branch ambiguities, topology and failure/rollback cases. Test native and WASI on clean builds. |
| Editable 2D sheets | One authoritative planar figure regenerates twice on a sheet with two scales. A dimension edit and a datum edit update both views. Prove cancellation, constraint conflict, split-edge rebinding and orphan markers after reopen. Validate exported vectors with an independent reader. |
| 2D tools over MCP | A JSON-RPC transcript replays to the byte. A spawned server draws the Line fixture into a book that reopens, then five drafting tasks with their final books checked. Bounded inspection, checked dry proposals, and refusal of failed, stale, superseded, changed-file and read-only commits. Score a local model against the same tasks. |
| First native 3D feature | Extrude qualified 2D profiles and check exact orientation, volume, sections, lineage, deterministic refusal and regeneration. Include geometry-only scene invalidation, durable occurrence IDs, section cache identity and measurement quality in Preview 0 before its use as a comparison host. Qualify exchange with an independent analyser plus a receiving application, assess round-trip loss, reproducibility, memory and supported entity subset. |
| Semantics and native harness | Script annotate, classify, inspect, refine and approve across two stages in one useful workflow. Test missing and conflicting assertions, stable identity, lost approval, retry and stale selection. Measure at about 1,000, 10,000 and 100,000 items and 1, 100 and 1,000 scopes as benchmark inputs. Record p95 read/edit time, returned bytes, rebuild work and peak memory before setting SLA targets. |
| Live model evaluation and external tools | Run identical held-out tasks with a scripted baseline and pinned available models. Compare native and MCP using identical schemas, document state and permissions. Include noisy annotations, changed selections, wrong units, concise clarification, repeated edits, constrained sketches and vector interpretation. Score exact final state, satisfied intent/checks, erroneous writes, human interventions, cost, retries and median/tail latency. Establish release thresholds from the local task baseline. |
| Handoff | Validate mapped units, local and map transforms, source IDs, classifications, schedules and the published evidence from one revision. Prove a modest IFC/BCF handoff in two receiving applications before expanding project integrations. |

CI should run exact fixtures, format, lints, dependency/licence checks and native/WASI tests on the supported matrix. Run the OCCT oracle in its own pinned job, along with drift and version upgrade comparison. Measure kernel work separately from drawing and model latency. Record size, latency and launch cost for each new dependency. Keep the fixture, reproducible commands, intended behavior and observables in the repo as the team changes.
