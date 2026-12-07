# Feature catalogue

Every feature Ludwig adopts for 2D/3D modelling and interactive preview, with
its owning document, implementation phase, and acceptance check. This is the
checklist an implementation session is held to. A row is done only when its
acceptance check passes in the workspace verification run and the owning
document's invariants hold.

Phases map to [PLAN.md](../../PLAN.md): **A** = kernel qualification + precision
path; **B** = document, commands, scene graph, operators, jobs, mesh editing,
evaluation; **C** = interactive preview, materials, MCP and the AI seam;
**D** = desktop packaging, extensions and breadth. Phases are cumulative.

## Foundations

| # | Feature | Doc | Phase | Acceptance check |
|---|---|---|---|---|
| F-01 | Dual-precision math (`f64` exact, `f32` preview) with explicit boundary conversion | 01 | A | Round-trip `f32→f64→f32` within 1 ulp at preview boundary; no `f32` in exact types |
| F-02 | Unit-bearing scalar newtypes (`Length`, `Angle`, `Count`) and unit conversion | 01 | A | Mixed-unit fixture case is rejected or converted and reported |
| F-03 | Per-operation tolerance model (absolute linear, relative, angular) | 01 | A | Fixture passes at 0.01 mm / 1e-6 relative; no global mutable epsilon |
| F-04 | Generational handles and arenas | 01 | A | Stale handle access returns a typed error, never UB |
| F-05 | Offset-index (CSR) and grouped-span containers | 01 | A | Face→corner slicing matches analytic counts |
| F-06 | Index masks (run + bitset selection) | 01 | B | Operations on a masked subset leave unmasked elements byte-identical |
| F-07 | Spatial acceleration: BVH and k-d tree | 01 | A | Nearest-point and ray queries match brute force on random sets |
| F-08 | Typed error model with context; no panic on user input | 01 | A | All fixture failure cases return named errors, document unchanged |
| F-09 | Deterministic parallel primitives with grain thresholds | 01 | B | Same input → identical output across thread counts |
| F-10 | Implicit sharing / copy-on-write reference-counted buffers | 01/02 | B | Shared definition edited in one instance copies only on write |

## Geometry representations

| # | Feature | Doc | Phase | Acceptance check |
|---|---|---|---|---|
| G-01 | Domains: Vertex, Edge, Face, Corner, CurvePoint | 02 | A | Attribute count per domain equals element count |
| G-02 | Typed attribute layers with named generic attributes | 02 | A | Add/remove/rename layers; accessor round-trips values |
| G-03 | Built-in attributes (position, edge_verts, face_offsets, corner_vert, corner_edge, normal, material_index, uv, colour, sharp, seam, selection, hide) | 02 | A | All present and consistent on a primitive |
| G-04 | Normal domains (face / vertex / corner) with split-normal support | 02 | B | Smooth/flat/sharp combinations produce correct normals |
| G-05 | Lazy caches with tag invalidation (adjacency maps, triangulation, bounds, BVH) | 02 | B | Mutating positions invalidates only position-derived caches |
| G-06 | Attribute propagation contract across topology changes | 02 | B | Each operator declares and tests interpolate/copy/default mapping |
| G-07 | Copy-on-write sharing of evaluated geometry | 02 | B | 6 instances share one evaluated buffer until one diverges |
| G-08 | `AttrMesh` ↔ `TopoMesh` conversion | 02/05 | B | Round-trip preserves topology and named attributes |
| G-09 | `XGeo` → `AttrMesh` deflected tessellation with provenance back-map | 02/04 | A | Tessellation within deflection; every mesh element maps to an exact face/edge |
| G-10 | Memory accounting per representation | 02 | B | Reported byte counts match allocated buffers |

## 2D drafting

| # | Feature | Doc | Phase | Acceptance check |
|---|---|---|---|---|
| D-01 | Profiles from ordered segments: line, circular arc, circle, ellipse, Bézier/spline | 03 | A | Fixture profile has 4 edges (3 line, 1 arc), area 1861486.878 mm² |
| D-02 | Profile orientation, closedness and self-intersection validation | 03 | A | Bowtie rejected; open-boundary names the gap; degenerate slit rejected |
| D-03 | Analytic arc representation (center, radius, angles) preserved exactly | 03 | A | Chord at Y=1500 = 989.949 mm; arc exports as a circle entity |
| D-04 | Sketch entities: point, line, arc, circle, spline | 03 | B | Entities snap and constrain consistently |
| D-05 | Optional geometric constraint solver (coincident, horizontal, vertical, parallel, perpendicular, tangent, distance, angle, radius, equal, fix) | 03 | B | Under/over-constrained states detected; solved residuals below tolerance |
| D-06 | Degrees-of-freedom analysis and diagnosis | 03 | B | Solver reports DOF and names conflicting constraints |
| D-07 | 2D editing operators: move/add/delete, fillet, chamfer, offset, trim, extend, split, join, mirror, array | 03 | B | Each preserves closure and validity or returns typed error |
| D-08 | 2D snapping targets: endpoint, midpoint, center, intersection, tangent, perpendicular, on-curve, grid | 03/08 | C | Snap resolves to exact analytic point before pixel rounding |
| D-09 | Construction plane and local coordinate frame | 03 | B | Sketch in a tilted plane produces correct world geometry |
| D-10 | Profile → exact wire/face and → `TopoMesh` conversion | 03 | A | Extrude consumes the exact wire; preview mesh matches |

## Exact solids

| # | Feature | Doc | Phase | Acceptance check |
|---|---|---|---|---|
| S-01 | Boundary representation: vertices, analytic edges, analytic faces, shells, solids | 04 | A | Fixture solid: 1 closed shell, watertight |
| S-02 | Kernel adapter trait with private opaque handles | 04 | A | No kernel handle escapes the adapter module |
| S-03 | Extrude profile along direction with caps | 04 | A | Volume 212209504.148 mm³; bbox 1200×1600×114 |
| S-04 | Revolve, loft, sweep | 04 | B | Analytic checks per builder |
| S-05 | Shell / offset / solidify | 04 | B | Wall thickness within tolerance; watertight |
| S-06 | Robust boolean union/difference/intersect | 04 | A | Through-cut yields volume 80379904.148 mm³ |
| S-07 | Near-coincident / sliver handling policy (heal or typed rejection) | 04 | A | Fixture sliver case yields documented valid result or named rejection |
| S-08 | Plane–solid section returning exact loops | 04 | A | Section area 47880.000 mm²; 2 loops; outer height 1600 |
| S-09 | Measurement: volume, area, bbox, mass properties within tolerance | 04 | A | Matches analytic values at declared tolerance |
| S-10 | Stable topological naming for faces/edges across regeneration | 04/07 | B | Editing shared dimension updates all instances; dimensions resolve or surface unresolved |
| S-11 | Failure recovery: invalid operations leave prior state intact | 04/07 | A | Every failure case returns typed error, no revision bump |
| S-12 | Deflection-bounded tessellation to preview mesh | 04 | A | Chordal deviation ≤ declared limit |

## Mesh editing (TopoMesh)

| # | Feature | Doc | Phase | Acceptance check |
|---|---|---|---|---|
| M-01 | Connectivity mesh: vertex (position, normal, one-edge), edge (two vertices, loop, disk links), loop (vertex, edge, face, radial, cycle), face (first loop, length, normal, material) | 05 | B | Radial/disk/cycle traversal visits every neighbour exactly once |
| M-02 | Element pools and lazily built index tables | 05 | B | Index table rebuild matches pool contents |
| M-03 | Element flags (select, hidden, seam, smooth, tag) and selection-order list | 05 | B | Selection convert/grow/shrink consistent |
| M-04 | Topology validation and repair (weld, remove doubles, remove non-manifold) | 05 | B | Invalid input rejected or repaired with report |
| M-05 | Primitive builders: plane, box, circle, cylinder, cone, sphere (UV + icosphere), torus, grid | 05 | B | Euler characteristic correct per primitive |
| M-06 | Extrude (region/edge/vertex), inset, bevel (vertex/edge, segments), loop cut/slide, subdivide | 05 | B | Each preserves manifoldness or returns typed error |
| M-07 | Knife/project knife, bridge edge loops, grid fill | 05 | B | Result manifold and matches analytic where applicable |
| M-08 | Spin/screw, solidify, mirror, weld, dissolve (vert/edge/face), triangulate, fill holes | 05 | B | Deterministic, attribute-preserving |
| M-09 | Normals: recalculate, flip, shade smooth/flat, sharp edges, custom normals | 05 | B | Matches orientation expectations |
| M-10 | Selection operators: convert, linked, loops/rings, grow/shrink, by trait | 05 | B | Analytics on a known mesh |
| M-11 | Transform operators with pivot, orientation and snap | 05/08 | B/C | Numeric input reproduces exact transform |
| M-12 | Transactional application on a working copy | 05/07 | B | Failed op discards the working copy, document unchanged |

## Procedural evaluation

| # | Feature | Doc | Phase | Acceptance check |
|---|---|---|---|---|
| E-01 | Ordered modifier stack per object/part | 06 | B | Stack order observable in evaluated output |
| E-02 | Generate modifiers: array, mirror, solidify, subdivide, remesh, decimate, bevel, boolean, screw, wireframe | 06 | B | Analytic/snapshot checks per modifier |
| E-03 | Deform modifiers: displace, simple deform (bend/twist/taper), shrinkwrap, lattice, curve deform, normalize | 06 | B | Analytic checks per modifier |
| E-04 | Multi-context evaluation (preview, export, headless) with LOD policy | 06 | B | Export path never uses decimated preview geometry |
| E-05 | Evaluation graph: nodes, relations, dirty tags, topological order, cycle rejection | 06 | B | Independent branches evaluate in parallel; cycles rejected |
| E-06 | Per-node caching keyed by input version/hash | 06 | B | Re-evaluating unchanged graph does no work |
| E-07 | Copy-on-write evaluated objects; shared when unmodified | 06 | B | Shared instances allocate once |
| E-08 | Geometry fields / virtual arrays materialised on demand | 06 | B | Field-driven deformation matches dense reference |
| E-09 | Instancing with shared definitions and per-instance transforms/overrides | 06/07 | B | Six instances share one definition; one override diverges |
| E-10 | Cancellation and deterministic scheduling | 06 | B | Cancel mid-eval leaves last good revision |

## Document and commands

| # | Feature | Doc | Phase | Acceptance check |
|---|---|---|---|---|
| C-01 | Document with stable IDs, schema version, units, tolerance, revision | 07 | B | Save/reopen reproduces IDs and units |
| C-02 | Entity kinds: part definition, instance, profile, mesh data, material, construction plane, group | 07 | B | Each creates, edits, deletes and round-trips |
| C-03 | Property schema (runtime type/property metadata) for UI, commands, serialization, introspection | 07 | B | Schema drives generated forms and MCP tool schema |
| C-04 | Versioned persistence with upcasters and defaults | 07 | B | Old snapshot opens; unknown fields preserved or dropped per policy |
| C-05 | Atomic save (temp + rename) and crash recovery | 07 | B | Interrupted write never corrupts the last good document |
| C-06 | Command envelope: targets, base revision, operation, unit-bearing params | 07 | B | Schema validates; wrong units rejected |
| C-07 | Preview/proposal without mutation | 07 | B | Preview leaves revision and entities unchanged |
| C-08 | Commit as one transaction with one revision increment | 07 | B | Fixture undo step restores volume; revision bumps once |
| C-09 | Stale base-revision rejection | 07 | B | Stale command rejected, no change |
| C-10 | Undo/redo at document and edit-mode levels | 07 | B | Fixture step 8 undo restores prior volumes on all instances |
| C-11 | Shared definition propagation across instances | 07 | B | Editing one parameter updates all six instances |
| C-12 | Persistent dimension/constraint references with unresolved state | 07 | B | Missing face/edge surfaces unresolved, not silent |
| C-13 | MCP adapter over the same dispatcher (inspect/measure/propose/apply) | 07 | C | Same edit via UI and MCP gives identical result |
| C-14 | Structured diagnostics and warnings attached to proposals | 07 | B | Every warning surfaced to both clients |

## Preview viewport

| # | Feature | Doc | Phase | Acceptance check |
|---|---|---|---|---|
| V-01 | Thin GPU abstraction over the platform graphics API (native + WebGPU) | 08 | C | Same scene renders on native and web targets |
| V-02 | Shader module system with variants/specialisation | 08 | C | One source compiles to all preview modes |
| V-03 | Draw manager with batching and instancing | 08 | C | Draw-call count independent of repeated instances |
| V-04 | Preview shading modes: solid, shaded PBR-lite, material preview | 08 | C | Visual golden tests per mode |
| V-05 | Color management: linear workflow, sRGB output, basic tone map | 08 | C | Known colours round-trip within tolerance |
| V-06 | Attribute-to-GPU upload with incremental tagged updates | 08 | C | Moving one vertex uploads only affected range |
| V-07 | Frustum culling and preview LOD | 08 | C | Off-screen objects are not drawn |
| V-08 | GPU id-buffer picking plus exact BVH confirmation | 08 | C | Hover picks match exact raycast on edge cases |
| V-09 | Selection modes and outline/overlay rendering | 08 | C | Vertex/edge/face selection renders correctly |
| V-10 | Snap overlays and markers from analytic targets | 08 | C | Marker aligns to exact snapped point |
| V-11 | Gizmos: translate/rotate/scale handles with hit-testing | 08 | C | Drag produces expected transform |
| V-12 | Camera: orbit/pan/zoom, ortho/perspective, framing | 08 | C | 16.7 ms frame budget on reference laptop |
| V-13 | Section/clipping plane preview | 08 | C | Clip matches exact section plane |
| V-14 | Device-loss handling and surface reconfiguration | 08 | C | Recovery restores view without data loss |

## Interchange, testing, delivery

| # | Feature | Doc | Phase | Acceptance check |
|---|---|---|---|---|
| I-01 | STEP AP242 exact solid export/import | 09 | A | Reopens in independent tool; arc is a circle entity; units mm |
| I-02 | DXF profile import/export | 09 | B | Profile round-trips with arcs preserved |
| I-03 | glTF/GLB preview export | 09 | C | Opens in an independent viewer |
| I-04 | OBJ/STL mesh exchange | 09 | B | Watertight mesh round-trips |
| I-05 | Format adapter boundary records units, transforms, IDs, unsupported entities, approximations | 09 | A | Report lists every loss per conversion |
| I-06 | Analytic unit and property tests per operation | 09 | A | Derived expected values, not implementation snapshots |
| I-07 | Property/fuzz tests for topology, booleans, triangulation | 09 | B | Invariants hold across generated inputs |
| I-08 | Determinism tests | 09 | A | Same input → byte-identical output |
| I-09 | Golden render and pick tests (headless offscreen) | 09 | C | Stable within declared pixel tolerance |
| I-10 | Benchmarks: per-step time, p95 frame time, peak memory | 09 | A–D | Recorded; budgets set from reproducible runs |
| I-11 | Desktop packaging with broad validation | 09 | D | Clean machine opens DXF, models, saves, exports STEP + PDF |
| I-12 | Phased roadmap and risk register | 09 | A–D | Each phase has a definition of done |

## Application shell and modes

| # | Feature | Doc | Phase | Acceptance check |
|---|---|---|---|---|
| SH-01 | Fixed main loop: event pump → input dispatch → jobs → snapshot swap → layout → render | 10 | B | Idle frames do no work; button/key edges never dropped |
| SH-02 | Platform services abstraction (files, dialogs, clipboard, time, scale) | 10 | C | Web and native implement it; no direct `std::fs` in shell |
| SH-03 | Screens, workspaces, split/maximize areas, serialized layout | 10 | C | Layout round-trips by name; unknown editors fall back safely |
| SH-04 | Editor set: viewport, outliner, properties, sketch, material, history, console, conversation | 10 | B–C | Each saves and restores its UI state |
| SH-05 | Schema-driven property editor | 10 | B | Schema change renders without per-editor code |
| SH-06 | Mode stack (object, mesh, curve, sketch, material, preview) | 10 | B | Mode switch preserves document; selection converts or clears |
| SH-07 | Two-tier selection (document objects + edit-mode elements) | 10 | B | Active element distinct from selected; commands target stable IDs |
| SH-08 | Notifications, status, progress, structured console | 10 | B | Every proposal/commit diagnostic has a stable code |
| SH-09 | Preferences (units seed, theme, keymap, viewport, autosave, AI, a11y) | 10 | B | Persist atomically; corrupt file falls back with warning |
| SH-10 | History UI with labels, revision and author | 10 | B | Jump-to-state matches engine undo semantics |
| SH-11 | Native/web parity of shell and editors | 10 | C | Same workspace renders and behaves on both |

## Scene graph and objects

| # | Feature | Doc | Phase | Acceptance check |
|---|---|---|---|---|
| SG-01 | Scenes, nested collections, object leaves | 11 | B | Outliner structure round-trips with stable IDs |
| SG-02 | Object/data separation with shared data blocks | 11 | B | Linked objects share one data block |
| SG-03 | Local/world transforms with parent-inverse | 11 | B | Reparent preserves world placement; cycles rejected |
| SG-04 | Visibility and selectability aggregation over collections | 11 | B | Effective visibility is the AND of ancestors |
| SG-05 | Linked data and per-object overrides; make-single-user | 11 | B | Override diverges one object only; others keep sharing |
| SG-06 | Instancing: linked object, duplicated object, collection instance | 11 | B | Collection instance reflects source edits; recursion rejected |
| SG-07 | Join/separate as explicit data moves | 11 | B | Undoable; hierarchy unchanged by merge |
| SG-08 | Cameras and preview lights as scene objects | 11 | C | Camera data drives viewport; lights are preview-only |
| SG-09 | Outliner operations (reparent, link/unlink, visibility, rename) | 11 | C | Each maps to an undoable command |

## Operators, tools and input

| # | Feature | Doc | Phase | Acceptance check |
|---|---|---|---|---|
| OP-01 | Operator descriptor with poll/exec/invoke and schema properties | 12 | B | Every UI action maps to an operator |
| OP-02 | Context resolution (mode, target, selection, area, cursor) | 12 | B | `poll` gates UI, palette and planner with a reason |
| OP-03 | Modal lifecycle with transient preview and cancel | 12 | B | Cancel leaves document byte-identical |
| OP-04 | Persistent tools with session-scoped settings | 12 | B | Switching tools flushes in-progress gesture |
| OP-05 | Keymap: ordered rules, contexts, user overrides, conflict detection | 12 | B | Overrides shadow presets; conflicts reported |
| OP-06 | Repeat-last and redo-panel parameter adjustment | 12 | B | One correct transaction each |
| OP-07 | Macro operators executed atomically | 12 | B | Any step failure rolls back all steps |
| OP-08 | Command palette generated from the registry | 12 | C | Lists only operators whose `poll` passes |
| OP-09 | Gizmo drag as a modal operator producing one transform command | 12 | C | Numeric input overrides pointer |
| OP-10 | Headless-safe flag and external invocation parity | 12 | C | Click, palette and AI produce identical results |

## Materials and appearance

| # | Feature | Doc | Phase | Acceptance check |
|---|---|---|---|---|
| MA-01 | Material datablock referenced by slots, per-face indices | 13 | C | Default material present; missing slot warns, no crash |
| MA-02 | Typed shader graph (nodes, sockets, links, surface output) | 13 | C | Type-incompatible links and cycles rejected |
| MA-03 | Principled-style surface parameters (base, metallic, roughness, etc.) | 13 | C | Values linear; display transform applied at output |
| MA-04 | Images with explicit colour space and source (embedded/file/generated) | 13 | C | Colour space drives sampling; decode runs off-frame |
| MA-05 | Multiple UV layers and mapping transform | 13 | C | `Mapping` node transforms selected layer |
| MA-06 | Material slot add/remove/reindex and face assignment | 13 | C | Removing referenced slot reindexes or errors |
| MA-07 | Preview shading shortcut and cached material thumbnails | 13 | C | Thumbnail caches by graph hash |
| MA-08 | glTF material import/export of the supported subset | 13 | C | Round-trips subset with a loss report |

## Jobs and concurrency

| # | Feature | Doc | Phase | Acceptance check |
|---|---|---|---|---|
| JB-01 | Main-thread-only document/GPU/UI; jobs are pure and `Send` | 14 | B | No job touches the document, GPU or UI |
| JB-02 | Job model with kind, priority, cancel token, progress | 14 | B | Jobs are deterministic; cancel leaves no partial output |
| JB-03 | Scheduler with priority, FIFO tie-break, no starvation | 14 | B | Background work eventually runs under load |
| JB-04 | Deduplicate identical in-flight requests; coalesce superseding ones | 14 | B | Superseding request cancels older job |
| JB-05 | Backpressure with priority-aware drops | 14 | B | Interactive work never dropped |
| JB-06 | Result integration: discard stale revision/context, O(1) swap | 14 | B | Stale results never displayed |
| JB-07 | Autosave and snapshot jobs with crash recovery | 14 | B | Atomic write; last good document recoverable |
| JB-08 | Job observability (timing, queue wait, outcome) | 14 | C | Status bar and job log reflect active work |

## AI and agents

| # | Feature | Doc | Phase | Acceptance check |
|---|---|---|---|---|
| AI-01 | Agent as a command client over inspect/measure/propose/apply | 15 | C | No private mutation path; UI parity |
| AI-02 | Tool surface generated from operators and property schema | 15 | C | Tool schema and UI schema cannot drift |
| AI-03 | Bounded inspection and exact measurement reports with revision | 15 | C | Reports size-bounded; stale revision detectable |
| AI-04 | Typed plan validated before execution | 15 | C | Invalid step reported for repair, not executed |
| AI-05 | Propose/approve/commit with stale-revision recheck | 15 | C | Stale plan rejected at propose and apply |
| AI-06 | Approval policy for destructive/wide-scope steps | 15 | C | Agent cannot self-approve `requires_approval` |
| AI-07 | Provenance (model, plan id) persisted and shown in history | 15 | C | Agent edits are undoable with author |
| AI-08 | Context assembly with retrieval and citations | 15 | C | Context bounded by token budget; citations point at docs |
| AI-09 | Guardrails: units, scope, loops, prompt-injection, exfiltration | 15 | C | Guardrails tested, not just documented |
| AI-10 | Local-first routing, opt-in remote, redaction, offline mode | 15 | C | Offline disables remote calls entirely |
| AI-11 | Scenario evaluation harness with regression gate | 15 | D | Fixture suite gates model/prompt changes |

## Extensibility and integration

| # | Feature | Doc | Phase | Acceptance check |
|---|---|---|---|---|
| EX-01 | Typed extension registries for all extension points | 16 | D | Reject incompatible artifact with a diagnostic |
| EX-02 | Capability-based sandboxed plugins and declarative macros | 16 | D | Plugins reach core only through the dispatcher |
| EX-03 | Namespaced custom attributes and properties, preserved on save | 16 | D | Namespaced, persisted, visible to AI surface |
| EX-04 | Integration protocols (local, HTTP, file, AI provider) share one vocabulary | 16 | D | Same command/revision yields identical results |
| EX-05 | Settings for engine/extensions/AI/telemetry, versioned and atomic | 16 | D | Never mutates open documents |
| EX-06 | Disabling an extension preserves its data as opaque | 16 | D | Data readable after disable |
