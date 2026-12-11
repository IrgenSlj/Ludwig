# Modeling and Preview — Engineering Specification

This directory is the implementation specification for Ludwig's 2D/3D modelling
and interactive preview subsystems, written to be built in Rust by an
independent engineering session. It is written from first principles: it names
no external product, library or upstream project, and an implementer should not
introduce such references into code, comments, or documentation.

The specification targets the direction recorded in [PLAN.md](../../PLAN.md)
and [docs/ARCHITECTURE.md](../ARCHITECTURE.md): precise profile drawing, exact
solid editing, revisioned commands, a native Rust engine with a browser and
desktop client, and geometry that another tool can consume. It deliberately
stops before final photorealistic rendering; only interactive preview is in
scope.

Which documents are active for the first two modes, and which stay reference until a mode needs them, is set in [MASTERPLAN.md](../MASTERPLAN.md) §5.

## What this specification covers

| Area | In scope | Document |
|---|---|---|
| Numeric, container and handle foundations | `f64` exact / `f32` preview split, units, tolerance, arenas, index masks, offset tables, spatial trees, parallelism | [01-foundations](01-foundations.md) |
| Geometry data models | Exact boundary representation, connectivity edit mesh, evaluated attribute mesh, per-domain attribute layers, copy-on-write sharing | [02-attribute-and-mesh-representations](02-attribute-and-mesh-representations.md) |
| 2D drafting | Profiles with analytic curves, sketch entities, optional constraint solver, 2D editing operators, snapping, validation | [03-profile-and-2d-drafting](03-profile-and-2d-drafting.md) |
| Exact solids | Boundary representation, kernel adapter boundary, extrude/revolve/loft/sweep/shell, robust booleans, sections, stable topological naming, tessellation | [04-exact-solids-and-booleans](04-exact-solids-and-booleans.md) |
| Mesh editing | Connectivity mesh (vertices/edges/loops/faces), pools and index tables, selection state, editing operators, validation and repair | [05-topology-edit-mesh-and-operations](05-topology-edit-mesh-and-operations.md) |
| Procedural evaluation | Modifier stacks, copy-on-write, dependency evaluation graph, dirty tags, caching, geometry fields, instancing | [06-procedural-modifiers-and-evaluation-graph](06-procedural-modifiers-and-evaluation-graph.md) |
| Document and commands | Entities, stable IDs, property schema, versioned persistence, commands, preview/commit, revisions, undo/redo, overrides | [07-document-commands-undo](07-document-commands-undo.md) |
| Preview viewport | GPU abstraction, draw manager, preview shading modes, attribute-to-GPU upload, picking, snapping overlays, gizmos, sections, frame budget | [08-preview-viewport-and-gpu](08-preview-viewport-and-gpu.md) |
| Interchange, tests, plan | Format adapters, fixtures, test strategy, benchmarks, phased roadmap mapped to milestones | [09-io-testing-and-roadmap](09-io-testing-and-roadmap.md) |
| Application shell | Main loop, platform services, workspaces and areas, editors, schema-driven property editor, modes, selection tiers, notifications, preferences, history UI, native/web parity | [10-application-shell-and-modes](10-application-shell-and-modes.md) |
| Scene graph | Scenes, collections, object/data separation, transforms and parenting, visibility, linked data and overrides, instancing, outliner | [11-scene-graph-and-objects](11-scene-graph-and-objects.md) |
| Operators and tools | Operator contract, context resolution, modal lifecycle, tools, keymap, repeat/redo panel, macros, command palette | [12-operator-tool-and-input](12-operator-tool-and-input.md) |
| Materials and appearance | Material datablock, typed shader graph, surface parameters, images and colour space, UV mapping, slots, preview, glTF mapping | [13-materials-and-appearance](13-materials-and-appearance.md) |
| Jobs and concurrency | Main-thread mutability rules, job model, scheduler, priorities, cancellation, backpressure, result integration, autosave | [14-jobs-scheduling-and-main-loop](14-jobs-scheduling-and-main-loop.md) |
| AI and agents | Agent as a command client, generated tool surface, inspection/measurement, typed plans, propose/approve/commit, provenance, guardrails, local-first privacy, evaluation harness | [15-ai-and-agent-integration](15-ai-and-agent-integration.md) |
| Extensibility and integration | Extension points, sandboxed plugins and macros, custom data, protocols, settings, versioning | [16-extensibility-and-integration](16-extensibility-and-integration.md) |
| Feature catalogue | Every feature, its owning document, phase and acceptance check | [FEATURES](FEATURES.md) |

Out of scope for this specification: final offline rendering (path tracing,
global illumination bake), animation, rigging, simulation, sculpting brushes,
video sequencing, and construction-workflow formats (handled in later
milestones).

## The four-representation model

Ludwig is precision-first. Exact geometry is authoritative; meshes are derived
and disposable. The specification keeps four representations with explicit,
one-directional conversion boundaries:

```
                 author edits
                      │
                      ▼
        ┌───────────────────────────┐
        │  Exact Geometry (XGeo)    │  B-rep + analytic curves, kernel-backed
        └──────────────┬────────────┘
                       │ tessellate (deflection-bounded)
                       ▼
        ┌───────────────────────────┐
        │  Attribute Mesh (AttrMesh)│  Split arrays + per-domain attribute layers
        └──────────────┬────────────┘
                       │ upload (tagged, incremental)
                       ▼
        ┌───────────────────────────┐
        │  Preview buffers (GPU)    │  Interleaved vertex/index buffers, batch
        └───────────────────────────┘

        ┌───────────────────────────┐
        │  Topology Mesh (TopoMesh) │  Connectivity edit cage; converts to/from
        └───────────────────────────┘  AttrMesh and to XGeo margins
```

Rules:

1. **The document stores exact intent**, not tessellated results. A saved part
   must regenerate its exact geometry and a bounded tessellation.
2. **`XGeo` is the authority for precise parts**. It owns analytic curves and
   surfaces and is the only representation used for STEP/DXF output and
   tolerance-bearing measurement.
3. **`AttrMesh` is the preview and interchange workhorse**: split arrays,
   per-domain attribute layers, lazy caches, cheap to evaluate, cheap to upload.
4. **`TopoMesh` is the editable connectivity structure** used for direct mesh
   modelling, profile editing, mesh-based modifiers and mesh booleans. It is not
   persisted as the source of truth for exact parts.
5. Conversions are explicit and lossy in declared, tested ways. Nothing
   silently upgrades a tessellation into exact geometry.

## Adaptation to Ludwig's direction

This specification adopts the reference engineering patterns but bends them to
Ludwig's precision-first, command-driven product:

- **Boundary-representation-first, mesh-derived.** Exact geometry is the source
  of truth; meshes are evaluated derivatives. A pure mesh modeller would invert
  this and lose analytic arcs, exact sections and STEP fidelity.
- **Exact intent persists, derived state never does.** Saved documents store
  curves, surfaces, parameters and stable IDs; tessellations, caches and GPU
  buffers regenerate.
- **Commands, revisions, undo and MCP are first-class**, not bolted on: one
  dispatcher serves the browser, desktop shell, CLI and MCP; a transaction is one
  revision and one undo entry.
- **Two precision tiers with tested boundaries.** `f64` exact for authority and
  measurement; `f32` preview for interaction; one conversion module.
- **Preview is not rendering.** The viewport is a rasterised approximation with
  picking and snapping; final offline rendering is out of scope.
- **Browser and native parity.** One rendering core and one shader source target
  both a desktop build and a WebGPU browser build.
- **Construction workflows attach at the document edge** (later milestones), not
  inside the geometry kernel.

## Vocabulary

These terms are the only names used in code. Do not substitute external
project names.

| Term | Meaning |
|---|---|
| **Document** | The persisted project: entities, settings, units, tolerance, revision. |
| **Entity** | A typed, identity-bearing record (part definition, instance, profile, mesh data, material, construction plane, group). |
| **Stable ID** | A document-scoped identity that survives regeneration, editing and save/reopen. |
| **Handle** | A runtime generational index into an arena; not persisted. |
| **Command** | A typed, unit-bearing request that names targets, a base revision, an operation and parameters. |
| **Proposal** | The result of previewing a command: affected entities, geometric change, diagnostics, without mutating the document. |
| **Transaction** | One undoable commit of one or more commands that produces exactly one new revision. |
| **Revision** | A monotonic document version. Commands carry an expected base revision. |
| **XGeo** | Exact geometry: boundary representation with analytic curves and surfaces, kernel-backed. |
| **TopoMesh** | Connectivity edit mesh: vertices, edges, loops, faces with radial/disk/cycle links. |
| **AttrMesh** | Evaluated attribute mesh: split arrays plus per-domain attribute layers. |
| **Domain** | Vertex, Edge, Face, Corner, or CurvePoint — the element class an attribute lives on. |
| **Layer** | A named, typed attribute array over a domain (position, normal, uv, material index, colour, any custom name). |
| **Modifier** | A procedural geometry operation in an ordered stack that consumes and produces evaluated geometry. |
| **EvalGraph** | The dependency graph that derives evaluated outputs from document inputs under dirty tags and caching. |
| **Field** | A lazily evaluated per-element expression over a geometry context, materialised to a dense array on demand. |
| **Kernel Adapter** | The narrow owned boundary to a boundary-representation kernel; kernel handles never escape. |
| **Preview Renderer** | The interactive rasterised viewport renderer. Not a final offline renderer. |
| **Base** | The utility layer: math, units, tolerance, containers, spatial structures, parallelism, errors. |
| **Scene** | A tree of collections containing objects, with its own settings and camera. |
| **Collection** | A named, nestable grouping node controlling organisation and visibility; may link objects defined elsewhere. |
| **Object** | A placed instance of data: transform, parent, visibility, modifier ownership and material slots. |
| **Mode** | An explicit editing state (object, mesh, curve, sketch, material, preview) that fixes what tools and selection mean. |
| **Context** | The derived answer to "what is the operator acting on, in which mode and editor". |
| **Operator** | The unit that turns an intent into a validated command and transaction; has a poll, exec and optional modal loop. |
| **Tool** | A persistent, mode-like operator that stays active across gestures (select, draw, measure). |
| **Material** | An entity describing surface appearance through a typed shader graph; referenced by slot index. |
| **Job** | A pure, cancellable unit of background work with immutable inputs and outputs; never touches the document. |
| **Plan** | A typed, validated sequence of operator steps an agent proposes; executes atomically as one transaction. |
| **Provenance** | Recorded authorship of a transaction (person, agent with model/plan, or import) that survives undo. |

## Ground rules for implementers

1. **No external names.** Code, comments, docs, identifiers and commit messages
   must not mention any external product or upstream source.
2. **Precision first, determinism always.** Exact geometry is `f64`; preview is
   `f32`. The same input must produce byte-identical evaluated output on the
   same target.
3. **No raw pointers across module boundaries.** Use handles, arenas and
   copy-on-write shared ownership. Validate at every FFI boundary; never unwind
   across it.
4. **Everything is a command.** UI, the MCP adapter and the AI client share one
   dispatcher and one validation path. No hidden mutation from any client.
5. **Disposable derivatives.** GPU buffers, tessellations and caches are
   regenerate-only. Never persist them as authority.
6. **Typed errors, no panics for user input.** Every failure the user can cause
   returns a named error and leaves the document unchanged.
7. **Measure before gating.** Performance budgets are set from reproducible
   measurements on reference hardware, not guesses.
8. **Test by analytics.** Every geometric operation has hand-derivable expected
   values from the existing fixture, not snapshots taken from the implementation.

## Reading order for an implementation session

1. [FEATURES](FEATURES.md) — the checklist you will be held to.
2. [01-foundations](01-foundations.md) — build Base first; everything depends on it.
3. [02-attribute-and-mesh-representations](02-attribute-and-mesh-representations.md) — the geometry data models.
4. [03-profile-and-2d-drafting](03-profile-and-2d-drafting.md) and
   [04-exact-solids-and-booleans](04-exact-solids-and-booleans.md) — precision path.
5. [05-topology-edit-mesh-and-operations](05-topology-edit-mesh-and-operations.md) —
   mesh edit path.
6. [06-procedural-modifiers-and-evaluation-graph](06-procedural-modifiers-and-evaluation-graph.md) —
   how evaluated state is produced.
7. [07-document-commands-undo](07-document-commands-undo.md) — the contract the UI, MCP and AI share.
8. [08-preview-viewport-and-gpu](08-preview-viewport-and-gpu.md) — interactive viewport.
9. [09-io-testing-and-roadmap](09-io-testing-and-roadmap.md) — exchange, tests, sequencing.
10. [10-application-shell-and-modes](10-application-shell-and-modes.md) — the shell that runs the tool.
11. [11-scene-graph-and-objects](11-scene-graph-and-objects.md) — scenes, objects, transforms, instancing.
12. [12-operator-tool-and-input](12-operator-tool-and-input.md) — how input becomes a validated command.
13. [13-materials-and-appearance](13-materials-and-appearance.md) — materials and preview shading.
14. [14-jobs-scheduling-and-main-loop](14-jobs-scheduling-and-main-loop.md) — background work and concurrency.
15. [15-ai-and-agent-integration](15-ai-and-agent-integration.md) — the AI seam built on the command surface.
16. [16-extensibility-and-integration](16-extensibility-and-integration.md) — extension, protocol and settings boundaries.

## Traceability to the development plan

| Plan milestone | Specification coverage |
|---|---|
| 1. Qualify the modelling kernel | 04 (kernel adapter, boolean/section contract), 02 (tessellation), 09 (fixtures, measurement). |
| 2. Document and commands | 07 (entities, property schema, commands, revisions, undo), 06 (evaluation), 10 (shell), 11 (scene graph), 12 (operators/tools), 14 (jobs). |
| 3. Interactive editing and MCP | 08 (preview, picking, snapping), 07 (command/preview/commit, MCP mapping), 12 (input/tools), 13 (materials), 15 (AI seam). |
| 4. Offline desktop workflow | 08 (native/WebGPU parity), 09 (I/O breadth, packaging checks), 10 (platform services), 16 (extensions, settings). |
| 5. Construction workflows | Boundary only; 09 and 16 record how later formats and extensions attach at the document edge. |

## Definition of done

A phase is done when: the owning [FEATURES](FEATURES.md) rows pass their
acceptance checks; the fixture in `fixtures/modeling/` reproduces its analytic
expectations within tolerance; failure cases return typed errors with an
unchanged document; the evaluated output is deterministic; and the checks run
in the workspace verification command. Decisions that cannot be reversed are
recorded in [docs/DECISIONS.md](../DECISIONS.md).
