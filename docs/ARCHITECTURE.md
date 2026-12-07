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

## Initial engineering decisions

Evaluate an established open-source boundary-representation kernel behind the Rust geometry adapter alongside a Rust-native candidate. Select one backend using the fixture, measurements and redistribution review in milestone 1. Choose a renderer and packaging framework after measuring interaction and installation on reference hardware. These boundaries allow that choice without changing the saved document or command vocabulary.
