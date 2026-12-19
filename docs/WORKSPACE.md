# Workspace map

Ludwig is split so that a person or agent can work on one part by reading that
part and the interfaces it depends on, not the whole tree. Each crate owns one
concern, exposes a narrow public API and depends only in the directions below.

## Crates

| Crate | Owns | May depend on | Status |
|---|---|---|---|
| `crates/math` (`ludwig-math`) | The base maths under every 2D and 3D crate, the own kernel's stage K0 (`docs/KERNEL.md`): numeric model and tolerances, typed values, rigid transforms, exact predicates, intervals, roots, closed-form intersections; for loops of lines and arcs the moments, winding, crossings and extent (`area`); angles (`angle`, the one way to read or make degrees); the one stable sort for every 2D crate (`sorted`; the root `clippy.toml` bans the standard sorts outside tests) | `robust`, `libm` only. No workspace crate, no serde, no `unsafe` | K0 built |
| `crates/ops` (`ludwig-ops`) | The command table both programs host (`docs/COMMANDS.md`): each command declared once as a static `CommandSpec` (id, family, kind, lifecycle, alias, default keys, hosts, its pair in the other program); the lifecycle of operators, tools and aids as a pure machine that returns steps for the host (`Lifecycle`, `REST`); the display settings both programs read (`display::Display`) | Nothing: no workspace crate, no dependency. No `unsafe` | W1 built |
| `crates/sketchbook` (`ludwig-sketchbook`) | Ludwig Pad's document and session; `docs/SKETCHBOOK.md` gives its layers. The book, its sheets and items with order keys, per-item merge state and `ludwig.sketch/1` through its own JSON codec (`json`); sheet frames, scales, calibration and the never-stored viewport; pens and media; strokes, lines, hatches, text, notes and dimensions, each dimension point kept with the snap construction that made it (`refs`: `Ref`, `CurveRef`, `Curves`) and followed by the writer (`edit::follow`); paper stocks, formats, edges and grain; eraser, lasso and cut tests; edits with undo and redo as new versions, and merge; gestures, aids and tools, with the catalogue a host's tools plug into (`Kind::Plug`, `Catalogue::faults`); drafting instruments as data on a desk, lenses included; the single-writer `pad` session with its chrome state, settings, dry calls and approved commits; the scene read model and its binary `wire` records; the issued page in paper mm (`page`) | `ludwig-material` (the one hatch clip), `ludwig-math`, `ludwig-ops`, `ludwig-plane` (the exact path body, D2), `zmij` (shortest float text). No other workspace crate; no platform maths, so transcendentals go through `ludwig-math` (same bits on wasm); no `unsafe` | Started |
| `crates/sketchbook-web` (`ludwig-sketchbook-web`) | The wasm modules for `apps/pad/`: `extern "C"` exports over one `wire::Bridge`; with the feature `drafting`, the second module, `drafting.wasm` (Ludwig 2D, `?program=ludwig`), and only there the call and its commit and the imports `analysis.ask` and `analysis.take` to the analysis module | `ludwig-sketchbook`; `ludwig-drafting` without its default features, only under the feature `drafting`. Its export attributes, its two imports and the exports of `analysis-web` and `preview-web` are the only `unsafe` outside `geometry-occt` | Started |
| `crates/analysis-web` (`ludwig-analysis-web`) | The pad's third module, `analysis.wasm`: the region search the drafting module asks for, loaded after first paint; one buffer and one export, `analysis_serve`, over `plane::region::serve` | `ludwig-plane` | Started |
| `crates/geometry` (`ludwig-geometry`) | Units, acceptance budgets, validated profiles (lines, arcs, persistent segment IDs), placement, map conversion, the `KernelAdapter` trait | `glam`, `robust` only. No native code, no serde, no engine | Built |
| `crates/geometry-occt` (`ludwig-geometry-occt`) | The native comparison bridge, containing all C++ and native `unsafe`: `cxx` bridge (`src/native.rs`, `cpp/`) behind the off-by-default `native` feature; without it `open()` returns `BackendUnavailable` | `ludwig-geometry`, `cxx` | Built, passes the fixture on OCCT 7.9.3 |
| `crates/geometry-truck` (`ludwig-geometry-truck`) | Truck 0.6 adapter (candidate B), pure Rust, no `unsafe`; occurrences share their base solid; mass from a cached mesh | `ludwig-geometry`, Truck crates, `serde` | Built, fails the fixture (see its README) |
| `crates/engine` (`ludwig-engine`) | Document model (`model`), typed commands (`command`), the single-writer `Session` (revisions, dry runs, undo/redo, per-part build cache, display mesh generations), signed instance grid intent, save/reopen (`persist`), exact sections (`section`), generative names (`naming`) | `ludwig-geometry`, `serde` | Built (Preview 0) |
| `crates/qualify` (`ludwig-qualify`) | Typed fixture schema, harness revision state (`part.rs`), the single runner, JSON report. Kernel-neutral | `ludwig-geometry`, `serde`; Truck as a dev-dependency | Built |
| `crates/preview` (`ludwig-preview`) | The JSON API over one engine `Session` (`api::route`, pure; `Files` says where a host keeps files, none in a browser) and the loopback HTTP session endpoint (token and Host checks, feature `serve`, on by default); embeds `apps/web/index.html` | `ludwig-engine`, `ludwig-geometry`, `tiny_http` (with `serve`), `serde` | Built (Preview 0) |
| `crates/preview-web` (`ludwig-preview-web`) | Ludwig's engine for the public test site: `extern "C"` exports answering the preview's routes over one session on Truck, framed through one buffer; the page side is `apps/web/engine.js` | `ludwig-preview` (no `serve`), `ludwig-engine`, `ludwig-geometry-truck`. Export attributes are its only `unsafe`. Never ships (excluded from `cargo deny`'s shipped graph) | Built (test site) |
| `crates/cli` (`ludwig-cli`) | The `ludwig` binary: `draft` saved-book I/O and capability discovery via CLI and loopback HTTP, `draft mcp` (the agent's tools over stdio MCP on a saved book, each commit saved), `qualify`, `serve`, and backend selection (`--features occt`) | every crate above | Built |
| `crates/material` (`ludwig-material`) | Drawing materials, M1 section hatches: patterns as line families and their text format, the exact clip to regions with holes and arc edges (`hatch`), the metric section catalogue (DIN 1356-1 practice), densities, hatch pens by scale | `ludwig-math` only. Directions through `math::angle` (same bits on wasm), no `unsafe` | Started |
| `crates/plane` (`ludwig-plane`) | The 2D kernel; `docs/PLANE.md` lists its modules. Exact segments, arcs and circles in model mm with their refusals (`curve`); curve hits (`hit`); tracking lines (`guide`); the exact point a pick means, kept as a construction found again from the curves (`snap`); paths, the book's exact body (`path`); similarity motions (`place`); constructions (`build`, `tangent`), trim and extend (`cut`), fillet and chamfer (`corner`); the arrangement into faces with holes and their measures (`graph`); the face under a point and its versioned bytes for the analysis module (`region`). Single-stroke lettering for dimensions and the title block (`letter`). An authored circle stays one carrier (D7) | `ludwig-math` only (`serde_json` for tests). Transcendentals through `math::num` (same bits on wasm), no `unsafe` | M1–M8, M11–M13 built |
| `crates/drafting` (`ludwig-drafting`) | Ludwig's 2D drafting in the sketchbook's session (`docs/PLANE.md` 2.4): a batch of points, each a value or a snap's construction over the sheet's curves (`refs`, with the sketchbook's `Ref` and `Curves`); lines, polylines, circles, arcs, rectangles, polygons, trim and extend, fillet and chamfer, Boundary, Area, the section hatch and dimensions (`dimension`, linear and aligned) as tools plugged into a session's catalogue (`ENTRIES`) and as calls from JSON references (`call`, `REFERENCES`, `ARGUMENTS`); items carried through a `Motion` (`transform`, D6). Boundary arranges in place with the default feature `analysis`; without it, in the page, it asks the analysis module | `ludwig-material` (the section hatch's catalogue), `ludwig-math`, `ludwig-ops`, `ludwig-plane`, `ludwig-sketchbook`. Never named by the sketchbook: it plugs its tools into a session's catalogue | Started |
| `crates/mcp` (`ludwig-mcp`) | The agent's tool table over the Model Context Protocol, sans-I/O: `Server::handle` answers one JSON-RPC line, `serve` frames lines from a reader with a bound; the stateless version and those that open with `initialize`; `tools/list`, `tools/call` and the approval mode (`never`, `ask`); replayed transcripts in `fixtures/mcp/` | `ludwig-agent`, `serde_json`; `ludwig-drafting` and `ludwig-sketchbook` in its tests | Started (N2.6) |
| `crates/llm` (`ludwig-llm`) | The model stream, sans-I/O: reply events, the whole message, the request | `serde_json` for tool arguments and schemas | Scaffold |
| `crates/agent` (`ludwig-agent`) | The agent over a drawing: the `Document` port (rows, a dry proposal with checks and a one-line summary, commit on a base), its 2D adapter over the pad session, the tool table every host serves (`tools`: `Tool`, `Table`, the approval path) and the JSON Schema subset it checks (`check`) | `ludwig-sketchbook`, `serde_json` for the agent-facing port, `ludwig-drafting` in tests. `ludwig-llm` when the loop lands | Started (N2.6) |

## Migration boundaries

These moves are approved. The table above stays a map of the build that passes today. Introduce each
boundary with its first test. The [queue](../PLAN.md#now-and-next) determines when.

| Trigger | Rust ownership and allowed imports | Test that permits the move |
|---|---|---|
| Saved documents | Host owns locking and replacement. `engine::persist` and the book codec own validation and bytes. Share the file operation across native callers. | Competing writers, interruption, recovery and reopen for each file family |
| Profile handoff | `geometry` gains `math` for profile integrals. At K2 add `plane` for checked loop sets. Keep coordinate conversion at the boundary. | The same holes, orientation, area and source intervals survive drafting and extrusion |
| K1 → K2 | Add `kernel` at layer 2 on `math`. At K2 import `geometry` and `plane`. Implement the adapter inside `kernel`. A host injects it into `engine`. | Checker rejects damaged bodies. The engine runs the prism fixture without importing an implementation |
| First linked figure | Extract `engine::model` data, durable IDs and migrations into `model` at layer 2 on `math` and `plane`. Separate legacy decoding from project types. | An old file reopens. Two views share one driving parameter before adding the solid |
| First linked edit | In `engine`, separate evaluation from the session. Both use `model`. Evaluation uses `geometry`. Domain commands prepare changes and the session alone publishes. | One history entry covers the figure, feature and sheets. Cancellation and stale work publish nothing |
| Model views | Move reusable drawing preparation and vector page operations below both sessions when consumed. Keep gestures, instruments and media in `sketchbook`. | Same vectors and references at two scales. Pad builds without project, solid or agent crates |
| Native jobs | Compose document ports in the host. A job calls the same commands and output code. Separate CLI options for preview and qualification when building the first worker. | Inspect and issue without window, server, comparison backend or model provider. Check the resolved release graph |

Keep the current crate names through these moves. A new stage preset, agent role or output format starts
as data or a module in its owner. Extract only a tested dependency boundary. See [architecture](ARCHITECTURE.md#rust-boundaries-and-migration).

## Rules

- `math` sits below everything and depends on no workspace crate. The B-rep
  kernel's later stages (K1 topology onward) start `crates/kernel` on top of
  it, which gains `ludwig-geometry` when it implements `KernelAdapter` (K2).
  `sketchbook` and `material` depend on `math` (the sketchbook also on `ops`,
  `plane` and `material`), never on the B-rep kernel: the engine only hands the sketchbook anchors, and it never edits
  the model; drawings and sketches call `material`, never the reverse.
- `plane`, the 2D kernel, depends on `math` only. Ludwig's 2D commands and
  the sketchbook (its path body, `docs/PLANE.md` D2) call it; it never calls a
  host, and the B-rep kernel's planar work will call it, never the reverse.
- `drafting` holds Ludwig's 2D tools over `sketchbook` and `plane`. The
  sketchbook never depends on it: a session takes its tools as plugs in the
  catalogue it is made with.
  `geometry` and `engine` complete the move to `math` at K2.
- `ops` depends on nothing. The sketchbook binds its rows, and Ludwig's
  surfaces (keys, panels, MCP, the agent) will bind them too (W2–W5): a
  surface names a command by id and never redefines one.
- Saved-book and live 2D hosts share `sketchbook::inspect` for paging and measurement. The native agent adapter
  pins inspections and proposals to a document connection, revision and sheet. No agent or model-stream crate is
  in the Pad or drafting Wasm dependency graph.
- `sketchbook-web` depends on `sketchbook`, and on `drafting` only in the
  second module's build; `analysis-web` on `plane` alone. The drafting module reaches the analysis module only
  through the page, as bytes. `apps/pad/` loads the pad's module, or for Ludwig 2D (`?program=ludwig`) the drafting module and, after first paint, the analysis module;
  it paints the sheets and owns the browser's live Screen source (see
  `docs/SKETCHBOOK.md`).
- Dependencies point down: `geometry` → adapters (`geometry-occt`, `geometry-truck`) →
  `qualify`/`engine` → `preview` → `cli`. Only `cli` depends on `qualify`. The 2D side
  runs `sketchbook`/`drafting` → `agent` → `mcp` → `cli`; `mcp` names no session, only the agent's port.
  Only adapter crates and backend selection in `cli` name a kernel (tests may
  use Truck as a dev-dependency), and `preview-web`, the test site's engine,
  which runs on Truck and never ships.
- `apps/web/index.html` is the browser client: one file, hand-written WebGL2, no
  build step and no third-party code. On the test site it loads `engine.js`,
  which answers the same routes from `preview-web` in a dedicated browser worker. It changes the document only through
  `/api/command`, `/api/undo` and `/api/redo`.
- A kernel handle, C++ type or arena index never crosses a crate boundary or
  enters a file. Callers hold `ShapeKey`s and persistent IDs.
- The Rust-only workspace build never needs a native package. Native backends
  are opt-in features.
- Keep source files small enough to read in one pass (aim < 600 lines). Split by
  concern before a file grows past that.
- A crate's public items are its contract. Change them deliberately and update
  this table when ownership or dependencies change.
- Every crate passes `RUSTFLAGS="-D warnings" cargo test -p <crate>` on its own.
- `crates/qualify/tests/layering.rs` checks declared workspace imports and layers using offline Cargo metadata.
  It checks aliases and optional imports even when disabled and separates fixture-only imports. Update its
  table and this file together. Inspect resolved feature graphs separately for each shipped host.
- One formatter: `cargo fmt --all` with the root `rustfmt.toml`.
- Each `Cargo.toml` names its layer (`[package.metadata.agora] layer`: 0 primitives, 1 contracts, 2 modules and
  adapters, 3 engines, 4 session, 5 control and surface, 6 hosts, 7 interface). Three crates span two and may
  split: `engine` (session 4, its build cache 3), `sketchbook` (session 4, its tools 5), `preview` (API 5,
  loopback server 6).
