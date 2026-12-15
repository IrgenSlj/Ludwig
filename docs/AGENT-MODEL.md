# The model, drawings and agent

Ludwig starts with exact 2D drafting in the session it shares with Pad. Pad can eventually run on its own. Its release follows Ludwig 2D and the two share command definitions, geometry, document work and tests now. After shared 2D, build and qualify basic 3D for Ludwig. The 3D preview remains a comparison host. A small native harness starts on the 2D kernel's call and commit now ([BACKLOG U11](BACKLOG.md#u-model-drawing-and-agent)); the full harness and MCP follow basic 3D to complete the base package. CAD, BIM and CNC extensions follow the workflows they serve. [PLANE](PLANE.md) is the runnable 2D sequence, [KERNEL](KERNEL.md) the geometry contract, and [the build order](MASTERPLAN.md#6-build-order) sets the gates.

## What the repository supports

The command tables have 87 rows across shared, Ludwig and Pad. A row is a language and lifecycle definition. Whether the current host can run it, whether it has a typed batch handler, and whether an actor may use that handler are separate facts. The drafting host has seven batch handlers, including Mirror and Scale. The Preview 0 modeling enum has eight variants for the fixture application. Use the existing catalogue and dispatcher to report capability. Add a public schema with an operation only when there is a callable handler, documented preconditions and an integration test.

(The counts are a snapshot. The registry and running host are the sources of truth.)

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
Invalid input goes to stderr with a failure status and the source is preserved. These commands exercise the
file reader and catalogue in a build with no 3D backend.

`ludwig draft serve BOOK [--port PORT]` opens the same book as a snapshot and prints a loopback URL and session token. Send the fragment value as `X-Ludwig-Session` with the loopback host printed in that URL. `GET /api/draft/capabilities` lists the drafting catalogue's batch operations. `POST /api/draft/inspect` accepts `{"kind":"sheets"}`, `{"kind":"items","sheet":"p1","offset":0}` or `{"kind":"item","sheet":"p1","id":"item-id"}` and returns the CLI's read results. The server loads the book once. This slice exposes inspection and discovery. Live writes belong to a future document session with explicit revision and proposal checks.

## Drawings and edits through drawings

Persist views and sheets now as demanded by 2D drawing work. A view has a source plane or camera, scope, clip, graphic policy and revision. A sheet has view placement, paper scale, annotation and styles. Derive a vector display list that records model-to-view and view-to-paper transforms. Each derived mark carries its source references and an edit policy. Free sheet marks remain editable in sheet space. Use this same projection result for display, picking and vector export. Later plan and section jobs supply cut contours, silhouette and hidden-line intervals with source and visibility. Keep arcs where the target format supports them. Tessellation policy belongs to output jobs.

A drawing gesture first picks a mark and resolves it to an authored operation. Moving a datum in plan can update its model-plane parameter. Editing a driving dimension changes the constraint or feature input and regenerates dependent geometry, views and schedules. A measured dimension reports a value and supports a graphics-only annotation move. A visible line may be coincident with several world edges or created by clipping. The view then offers the valid source choices or names the limitation. Track sheet-only notes independently and show orphaned references on regeneration. Version a published sheet against the model and graphic settings it used. Prototype this loop with two views of a planar model and one driving parameter before involving solids.

## The native loop

The first slice uses the drafting rows' existing dry call and commit (BACKLOG U11). It has four tools: discover
callable rows with an example each, inspect bounded drawing data, propose with checks, and commit by proposal ID
and base revision. A scripted adapter replays five synthetic tasks offline. A second adapter then streams from a
local model server over the Rust standard library. Reuse the provider stream, pure loop and tests from the project
owner's other Rust agent project. Qualified 3D commands join the same four tools.

The drafting and sketchbook crates own the drawing contracts and their tests. The loop discovers commands,
references and checks from the document port. The geometry kernel supplies pure constructions and measurements.

- **Rows:** a row with a call is a tool. Each ships with one example argument object, and a test proposes every example on a fixture book.
- **References:** the reference kinds are a table the reader matches on and the capabilities answer prints.
- **Checks:** tagged kinds (`length` first, the untagged form still read as it); new kinds arrive with the steps that can measure them.
- **Proposals:** one document port (revision, inspect, propose, commit) with an adapter per kernel and one conformance test for both. `ludwig-agent` holds the port and the pad adapter; `ludwig-llm` holds the model stream.
- **Refusals:** proposal lifecycle codes cover `stale`, `superseded`, `nothing_proposed`,
  `check_failed`, `row_not_callable`, `empty_proposal`, `proposal_ids_exhausted`, and `refused_by_book`.
  The agent port exposes them beside the human-facing message. Command argument and geometry-specific
  codes follow as their typed validation lands.
- **Reads:** the reader lives in the sketchbook, not the CLI; sheet rows carry units and scale, item rows bounds and length.
- **Canvas:** the pad draws a kept proposal as an overlay, the same for a typed one and an agent's.
- **Tasks:** scripted tasks in `fixtures/agent/` replay with no model in the kernel's tests; each new callable row adds one.

The 2D scaffold exposes revision, rows with tested call examples, propose and commit. The CLI and loopback
capabilities also expose reference tags from the drafting decoder. The adapter tests verify a checked dry call,
stale revision rejection and a blocked failed check. The next drawing slices add
a shared bounded reader and tagged checks. The scripted loop will replay the
same commands, check final book state and exercise stale and superseded proposals before the loopback model trial.

After basic 3D is qualified, extend the native host with one Rust worker and the existing document writer. A
bounded message channel can join the UI, worker and writer. Reuse the scripted adapter to qualify the 3D document
port. A cloud adapter needs an owner decision on the provider and TLS. Measure the native build, transitive
licences and cancellation behavior before adopting an SDK. Keep credentials at the native host boundary and
provider code outside the drawing Wasm. Introduce a Rust MCP adapter over the same contracts once there is a local
external-client use case. Pin the protocol revision and test the same authorization and proposal rules over
both transports.

1. Capture intent, the document revision, a scoped selection, active sheet or view, working frame and unit context. Attach user annotations with explicit item/view references. The canvas can show referenced objects, open questions and a distinct before/after overlay for each proposal.
2. Offer a small starter set for discovering commands, selecting and inspecting, measuring, proposing and verifying. Advertise the host's supported subset of operations and select detailed schemas on demand. Prefer typed requests such as Move with item IDs and endpoint/intersection references. Resolve coordinates in Rust. Accept explicit typed coordinates where they express the intent.
3. Return bounded query pages carrying revision, sort order, cursor and truncation. Send selected exact evidence, compact summaries by scope and, optionally, a cropped vector view or image alongside inspectable references. Plan with a short series of typed operations and declared checks. Candidate execution runs against a pinned revision in a scratch state. It returns created, changed and removed IDs, geometry or metadata diff, failed preconditions, measurements with precision and a visual overlay when available.
4. Approval names one proposal and its document revision. A single writer validates and applies that exact batch or refuses it. An intervening human edit produces a conflict and fresh inspection. Use scoped grants and a deliberate undo boundary before allowing repeated low-risk work without a per-edit prompt. Gate export, issuance and external write separately. Persist a commit receipt with the actor, command versions, evidence, approval and resulting revision so a retry can recover the outcome without a duplicate edit.
5. The worker stops at accepted checks, a decision needing a person, cancellation, or its configured limit. Set caps on time, tool rounds, returned bytes and candidate size. Model output, external files and notes are inputs to validate. The application owns the authoritative state, including active goals, accepted decisions and unresolved references. Provider context trimming or continuation may help latency. Save public requests, results and concise handoff summaries for evaluation and recovery.

For a request such as “keep that route open and move these objects outside it,” capture the user's selection and the referenced view first. Ask the engine for a bounded spatial query and a clearance check tied to that revision. Return identities, relationships, placement and bounds by default, then exact measurements or relevant faces on demand. A highlighted plan or cropped section helps the user and model agree on what was meant. Once the engine knows the targets, discover the required edit schema and propose it with before/after evidence. Clarify through the canvas when two items fit the same words. Test against a nearby lookalike and a concurrent human change. The final state, clarification count, latency and query sizes are measurable against the same request with fixed tools and with discovery. Test whether a referenced view helps by comparing the structured query path with and without it. [Function calling and deferred tools](https://developers.openai.com/api/docs/guides/function-calling) · [MCP tools](https://modelcontextprotocol.io/specification/2025-11-25/server/tools)


A geometry result and each requested artifact have their own outcome. If an artifact fails after a commit, return the committed revision and a per-artifact result so retries write only missing outputs. For a quantity, identify its representation and method as well as units and source revision. Watertight mesh validation and analytic measurement are independent checks.

Start with in-process revision conflicts and offline saves. Remote collaborators can later use the same writer and scoped transactions before testing live concurrency policies. Keep audit and chat provenance across undo. Distinguish agent draft from agreed model state in the interface.

## Delivery and evidence

| Increment | Acceptance before advancing |
| --- | --- |
| 2D commands and persistence | Hand picks and typed calls yield equal results, stable identities and one-step undo. Reject superseded and failed proposals. Add bad-file/quota/two-tab recovery without overwrites, revision-safe native save and file migration fixtures. Keep Pad and drafting WASM size and input gates. |
| Numeric foundation and coverage | Reproduce circle internal tangency at tolerance, a far-origin plane intersection that crosses the bounded work area and a small profile at large coordinates. Define deterministic residual/refusal behavior. Broaden the fixture corpus with units, branch ambiguities, topology and failure/rollback cases. Test native and WASI on clean builds. |
| Editable 2D sheets | One authoritative planar figure regenerates twice on a sheet with two scales. A dimension edit and a datum edit update both views. Prove cancellation, constraint conflict, split-edge rebinding and orphan markers after reopen. Validate exported vectors with an independent reader. |
| Small native 2D harness | Replay five drafting tasks without a model server and verify the final book. Exercise bounded inspection, checked dry proposals, and rejection of failed, stale and superseded proposals. Score a loopback model against the same tasks. |
| First native 3D feature | Extrude qualified 2D profiles and check exact orientation, volume, sections, lineage, deterministic refusal and regeneration. Include geometry-only scene invalidation, durable occurrence IDs, section cache identity and measurement quality in Preview 0 before its use as a comparison host. Qualify exchange with an independent analyser plus a receiving application, assess round-trip loss, reproducibility, memory and supported entity subset. |
| Semantics and native harness | Script annotate, classify, inspect, refine and approve across two stages in one useful workflow. Test missing and conflicting assertions, stable identity, lost approval, retry and stale selection. Measure at about 1,000, 10,000 and 100,000 items and 1, 100 and 1,000 scopes as benchmark inputs. Record p95 read/edit time, returned bytes, rebuild work and peak memory before setting SLA targets. |
| Live model evaluation and external tools | Run identical held-out tasks with a scripted baseline and pinned available models. Compare native and MCP using identical schemas, document state and permissions. Include noisy annotations, changed selections, wrong units, concise clarification, repeated edits, constrained sketches and vector interpretation. Score exact final state, satisfied intent/checks, erroneous writes, human interventions, cost, retries and median/tail latency. Establish release thresholds from the local task baseline. |
| Handoff | Validate mapped units, local and map transforms, source IDs, classifications, schedules and the published evidence from one revision. Prove a modest IFC/BCF handoff in two receiving applications before expanding project integrations. |

CI should run exact fixtures, format, lints, dependency/licence checks and native/WASI tests on the supported matrix. Run the OCCT oracle in its own pinned job, along with drift and version upgrade comparison. Measure kernel work separately from drawing and model latency. Record size, latency and launch cost for each new dependency. Keep the fixture, reproducible commands, intended behavior and observables in the repo as the team changes.
