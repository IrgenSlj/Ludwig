# Architecture

The native Rust engine owns document state. The browser, desktop shell, future CLI and MCP adapter are clients of its command interface. A hosted session can run the same engine as a project worker.

| Boundary | Responsibility |
|---|---|
| Geometry | Evaluate profiles, solids, intersections, sections and measurements in double precision. Keep kernel-specific handles private. Return typed errors, analytic curves for snapping and disposable display meshes. |
| Engine | Own stable object IDs, component definitions and instances, explicit units and tolerances, source placements, revisions and atomic undoable edits. Use local modeling coordinates and store the survey transform separately. |
| Browser editor | Own camera, selection, construction planes, snap feedback and transient drag previews. Submit unit-bearing commands on commit. Update only affected display objects when a revision lands. |
| Desktop shell | Bundle the editor and local engine, handle open/save dialogs and supervise the engine lifetime. The development browser connects to a session-scoped loopback endpoint. |
| MCP | Expose inspection, measurement, edit preview and application through the engine command interface. Start with local stdio. A hosted project can later expose an authenticated streamable HTTP endpoint. |
| Exchange | Translate at the document boundary. Record source identifiers, units, transforms, unsupported entities and approximations. Retain revision provenance for linked files. |

## Editing contract

A command names the target objects, base revision, operation and units. A preview returns affected objects, geometric changes and validation diagnostics. A person can commit the approved preview as one undoable transaction. A stale base revision requires a fresh preview. Failed operations leave the last committed revision intact. UI and MCP edits use the same validation.

Document IDs survive regeneration. When a face or edge changes, dimensions and constraints must resolve to a verified successor or surface as unresolved. Persist exact geometry, operation parameters, placements and schema version in recoverable snapshots. Regenerate display buffers from the document.

## Engineering specification

The implementation-ready specification for 2D/3D modelling and interactive
preview lives in [docs/spec/README.md](spec/README.md), with a feature checklist
in [docs/spec/FEATURES.md](spec/FEATURES.md). It fixes four representations with
one-directional conversion boundaries:

| Representation | Role |
|---|---|
| Exact geometry | Authoritative boundary representation with analytic curves and surfaces; the only source for tolerance-bearing measurement and STEP/DXF. |
| Topology edit mesh | Connectivity edit cage (vertices, edges, loops, faces) for direct mesh editing and mesh operations. |
| Attribute mesh | Evaluated split arrays plus per-domain attribute layers; the preview and interchange workhorse. |
| GPU buffers | Disposable, incrementally uploaded preview data. |

The document stores exact intent; tessellations, caches and GPU buffers are
derived and never persisted as authority. Commands, preview and commit share one
dispatcher for both the UI and MCP. The specification names no external product;
implementers must not introduce such references into code or documentation.

## Application core

Documents 10–16 turn the engine into a usable tool without changing the
boundaries above:

- **Shell** ([spec/10](spec/10-application-shell-and-modes.md)) — main loop,
  platform services, workspaces, editors, schema-driven properties, modes,
  selection tiers, preferences and history UI.
- **Scene graph** ([spec/11](spec/11-scene-graph-and-objects.md)) — scenes,
  collections, object/data separation, transforms and parenting, linked data,
  instancing.
- **Operators and tools** ([spec/12](spec/12-operator-tool-and-input.md)) — the
  single path from input to a validated command and transaction.
- **Materials** ([spec/13](spec/13-materials-and-appearance.md)) — typed shader
  graphs and preview appearance.
- **Jobs** ([spec/14](spec/14-jobs-scheduling-and-main-loop.md)) — background
  evaluation, import/export and autosave off the frame path.
- **AI seam** ([spec/15](spec/15-ai-and-agent-integration.md)) — an assistant is
  an ordinary command client with generated tools, typed plans and the same
  propose/approve/commit and undo contract; it never gains an edit the UI lacks.
- **Extensions** ([spec/16](spec/16-extensibility-and-integration.md)) — typed
  registries and sandboxed plugins that reach the core only through commands.

Two invariants hold across the application core: only the main thread mutates the
document, and only through the dispatcher; and every client (person, MCP, AI)
uses the same schema, validation and revision checks.

## Initial engineering decisions

Evaluate an established open-source boundary-representation kernel behind the Rust geometry adapter alongside a Rust-native candidate. Select one backend using the fixture, measurements and redistribution review in milestone 1. Choose a renderer and packaging framework after measuring interaction and installation on reference hardware. These boundaries allow that choice without changing the saved document or command vocabulary.
