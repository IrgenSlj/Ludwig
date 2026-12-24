# Workspace map

Ludwig is split so that a person or agent can work on one part by reading that
part and the interfaces it depends on, not the whole tree. Each crate owns one
concern, exposes a narrow public API and depends only in the directions below.

## Crates

Read a row from left to right. Under `crates/`, directory `plane` builds package `ludwig-plane`.
The last two columns list direct workspace imports in the manifests. A dash means none. An asterisk
marks an optional import. External dependencies and feature selections live in each manifest.
The [layer test](../crates/qualify/tests/qualify/layering.rs) limits these edges.
The live graph for a host depends on its selected features.

| Crate | Layer | Owns today | Normal | Test only |
|---|---|---|---|---|
| math | 0 | K0 numbers, tolerances, transforms, predicates, intervals, roots, intersections, loop integrals, angles and stable sort | — | — |
| plane | 0 | [2D kernel](PLANE.md). Analytic paths, intersections, guides, snaps, constructions, arrangements, regions, analysis protocol and lettering | math | — |
| paint | 0 | Paint on paper: a surface of cells in tiles, and what a stick of chalk, pastel or charcoal leaves on the paper's tooth. Numbers alone | — | — |
| ops | 1 | [Command table](COMMANDS.md), lifecycle, default keys, modes and display settings | — | — |
| geometry | 1 | 3D units, budgets, validated profiles and segment IDs, placement, map conversion and `KernelAdapter`, with what made each face. A profile's segments are curves of `plane`, which says where they cross and how far apart they are | math, plane | — |
| material | 2 | Section hatch catalogue, patterns, exact clipping to regions with holes, density and pens by scale | math | — |
| kernel | 2 | [Solid kernel](KERNEL.md), stages K1 and K2a, with arcs. Closed bodies of flat and round faces, the checks a draft must pass, exact measures, the sweep of a region with holes, sections, the lines seen from a side, and its own adapter | geometry, math | — |
| geometry-occt | 2 | Native comparison bridge. The default stub reports `BackendUnavailable` until the native feature is enabled | geometry | — |
| local | 2 | What a host on this computer needs beside a document: the loopback server with its token, host and origin rules, and the file one writer at a time replaces | — | — |
| llm | 2 | Model stream request, reply events and assembled message. No transport | — | — |
| book | 3 | [The document](SKETCHBOOK.md#layers). Codec, merge, sheets, items, parts as records, snap references, edits with history, geometry derived from a book, inspection, the issued page and DXF | material, math, plane | — |
| qualify | 3 | Fixture schema, harness revisions, comparison runner and report | geometry | kernel |
| engine | 4 | The solids of a book's parts, kept up with the book, each face named by the curve that swept it, and the view they are seen and picked in. Exact sections of the parts where they stand, as paths the book keeps. It holds no document and saves nothing | book, geometry, math, plane | kernel |
| sketchbook | 4 | [The Pad](SKETCHBOOK.md#layers). The session that is a book's one writer, tools and instruments, scene and wire records | book, material, math, ops, plane | — |
| drafting | 5 | 2D tools plugged into the book session, typed calls, reference resolution, transforms, hatches and dimensions. Local analysis by default | book, material, math, ops, plane, sketchbook | — |
| agent | 5 | [Drawing port and tools](AGENT-MODEL.md), session adapter, checks, proposals, approval and direct loop | book, llm, ops, sketchbook | drafting |
| mcp | 6 | Protocol discovery, bounded framing, tool dispatch, approval modes and transcript replay | agent | drafting, sketchbook |
| cli | 6 | Native entry point, saved books, direct agent, stdio and HTTP hosts, comparison runner and backend selection | agent, book, drafting, engine, geometry, geometry-occt, kernel, llm, local, mcp, qualify, sketchbook | math, plane |
| sketchbook-web | 6 | Pad and drafting Wasm exports, drafting imports for deferred analysis | drafting*, sketchbook | — |
| analysis-web | 6 | Wasm export for region queries after first paint | plane | math |
| files-web | 6 | The files module of the page: a sheet as SVG, PDF, DXF or a laser's jobs from the book's text, and what was left out; a DXF file as a drawing to import; loaded after first paint | book | — |
| solid-web | 6 | The 3D module of the page: the open book's parts as solids on the own kernel, and the view they are seen and picked in, loaded when 3D is first opened | book, engine, kernel | math, plane |

## Migration boundaries

These moves are approved. The table above stays a map of the build that passes today. Introduce each
boundary with its first test. The [queue](../PLAN.md#now-and-next) determines when.

| Trigger | Rust ownership and allowed imports | Test that permits the move |
|---|---|---|
| Saved documents | Native hosts use `local::saved_file` for local locking and replacement. The book codec owns validation and bytes. | Competing writers, interruption, recovery and reopen for each file family |
| Profile handoff | Done (G7): `geometry` builds a profile from the curves of `plane`, and a drawn path hands its own over unchanged. Coordinates are converted at the boundary. | The same holes, orientation, area and source intervals survive drafting and extrusion |
| K2 | Done at K2a: `kernel` implements the adapter on `geometry` and `math`, and a host injects it into `engine`. Import `plane` when planar work first needs it. | Checker rejects damaged bodies. The engine runs the prism fixture without importing an implementation |
| First linked figure | A placed view is an item in `book`, a part a plain record beside the sheets (V93). No new crate. | An old file reopens with the same bytes. Two views share one figure before adding the solid |
| First linked edit | Evaluation is apart from the preview's session: `engine::solids` reads parts from the document and uses `geometry`. Domain commands prepare changes and the book's session alone publishes. | One history entry covers the figure, feature and sheets. Cancellation and stale work publish nothing |
| Native jobs | Compose document ports in the host. A job calls the same commands and output code. Separate CLI options for preview and qualification when building the first worker. | Inspect and issue without window, server, comparison backend or model provider. Check the resolved release graph |

Keep the current crate names through these moves. A new stage preset, agent role or output format starts
as data or a module in its owner. Extract only a tested dependency boundary. See [architecture](ARCHITECTURE.md#rust-boundaries-and-migration).

## Rules

- `math` is the numeric foundation. Route transcendental functions through it for native and Wasm parity.
  Complete the move of `geometry` and `engine` to shared maths at K2. Keep `sketchbook` and `material`
  independent of the solid kernel. Pass view anchors into the Pad. A project edit goes through the book's session.
- `plane`, the 2D kernel, depends on `math` only. Ludwig's 2D commands and
  the sketchbook (its path body, `docs/PLANE.md` D2) call it; it never calls a
  host, and the B-rep kernel's planar work will call it, never the reverse.
- `book` is the document. It names no command, session, gesture or tool, so an engine, a job or a check reads and
  issues a book without the pad.
- `drafting` holds Ludwig's 2D tools over `sketchbook` and `plane`. The
  sketchbook never depends on it: a session takes its tools as plugs in the
  catalogue it is made with.
- `ops` owns command IDs. Surfaces bind commands by ID. Keep execution and argument checks with the domain.
- Saved-book and live 2D hosts share `book::inspect` for paging and measurement. The native agent adapter
  pins inspections and proposals to a document connection, revision and sheet. No agent or model-stream crate is
  in the Pad or drafting Wasm dependency graph.
- `sketchbook-web` depends on `sketchbook`, and on `drafting` only in the
  second module's build; `analysis-web` on `plane` alone, `files-web` on `book` alone. The drafting module reaches the analysis module only
  through the page, as bytes. `apps/pad/` loads the pad's module, or for Ludwig 2D (`?program=ludwig`) the drafting module and, after first paint, the analysis module. Both load the files module after first paint;
  it paints the sheets and owns the browser's live Screen source (see
  `docs/SKETCHBOOK.md`).
- Imports point to the same or a lower layer. Both `engine` and the adapters import the contract in
  `geometry`. The host supplies the implementation. Only adapters and host selection name a concrete
  kernel at runtime. `cli` runs the comparison; `solid-web` runs the own kernel.
  Only `cli` imports `qualify`. The native drawing path runs `cli` → `mcp` → `agent` → `sketchbook`.
  The host supplies drafting tools. Keep `mcp` independent of any session implementation.
- A kernel handle, C++ type or arena index never crosses a crate boundary or
  enters a file. A `ShapeKey` identifies a shape only inside its owning adapter session. Persist authored IDs and generative references.
- The Rust-only workspace build never needs a native package. Native backends
  are opt-in features.
- Keep source files small enough to read in one pass (aim < 600 lines). Split by
  concern before a file grows past that.
- A crate's public items are its contract. Change them deliberately and update
  this table when ownership or dependencies change.
- Every crate passes `RUSTFLAGS="-D warnings" cargo test -p <crate>` on its own.
- `crates/qualify/tests/qualify/layering.rs` checks declared workspace imports and layers using offline Cargo metadata.
  It checks aliases and optional imports even when disabled and separates fixture-only imports. Update its
  table and this file together. Inspect resolved feature graphs separately for each shipped host.
- One formatter: `cargo fmt --all` with the root `rustfmt.toml`.
- Each `Cargo.toml` names its layer (`[package.metadata.agora] layer`: 0 primitives, 1 contracts, 2 modules and
  adapters, 3 engines, 4 session, 5 control and surface, 6 hosts, 7 interface). Two crates span two and may
  split: `engine` (view 4, its shapes 3), `sketchbook` (session 4, its tools 5).
