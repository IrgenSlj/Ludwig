# Workspace map

Ludwig is split so that a person or agent can work on one part by reading that
part and the interfaces it depends on, not the whole tree. Each crate owns one
concern, exposes a narrow public API and depends only in the directions below.

## Crates

| Crate | Owns | May depend on | Status |
|---|---|---|---|
| `crates/math` (`ludwig-math`) | The base maths under every 2D and 3D crate, the own kernel's stage K0 (`docs/KERNEL.md`): numeric model and tolerances, typed values (`Point2`, `Vec2`, `Dir2`, `Point3`, `Vec3`), rigid transforms, exact predicates, intervals, roots, closed-form line/plane/circle intersections, loop areas and the even-odd test, angles (`angle`: the 15° and whole-degree directions in closed form, turns, detents, arc steps; the one way to read or make degrees) | `robust`, `libm` only. No workspace crate, no serde, no `unsafe` | K0 built |
| `crates/ops` (`ludwig-ops`) | The command table both programs host (`docs/COMMANDS.md`): a command declared once as a static `CommandSpec` (id, name, family, kind, lifecycle, typed alias, default keys as chord strings, hosts, the paired command in the other program, what it needs to start), the rows grouped shared, Ludwig only and pad only, and the lifecycle (`Lifecycle`: operators, tools and aids; Enter keeps, Esc drops then puts away, then puts the tool down, the pressed key tapped again puts it down, a new command keeps the work, an aid taken away by hand; put down, a program rests in select, `REST`) as a pure machine that returns steps for the host to carry out, and the display settings both programs read (`display::Display`: the keys' look and size overall and by kind, when they rest and wake, motion, contrast; defaults and ranges, `valid`) | Nothing: no workspace crate, no dependency. No `unsafe` | W1 built |
| `crates/sketchbook` (`ludwig-sketchbook`) | Hand sketches over views, sheets, tables or blank pages: sheet frames (view plane, camera image plane, paper mm with 1:N) and the never-stored screen viewport with a stored home, multi-tap counting and the pen latch, book/sheet/item model with per-item merge state, order keys, pens (medium, a size on a quarter-octave ladder with `Size::step`, dash, colour, `Opacity`, and an `Outline` that only a hatch keeps, `Body::keeps`; every change to a pen is a `pen::Change`) on every mark with dash pieces and a nine-colour palette, the media as one table (`media`: a record per medium; `pen::StoredMedium` reads former names as the medium and colour they drew), stroke centrelines and outlines from raw pen samples, straight lines and polylines, hatches of seven patterns clipped to boundaries with holes, text and sticky notes, plain dimensions (`Body::Dimension`; `dimension`: their marks, the number's slot and the box a tap finds), sheets that hide and lock, sheets with an opacity (`MIN_OPACITY`; `SheetHead::covers`, true only for paper at full opacity), paper stocks (tone, tooth, sheen) and formats (ISO A, rolls, endless) with cut, torn and taped edges and a derived ground per sheet, the paper's height field (`grain`: a hashed lattice with its own mip levels, the variance per level and the zoom-out rule, each paper sheet's place on it), trace sheet opacity, drawing scales with a scale bar and screen calibration, eraser and lasso tests, cuts of strokes and lines at a convex region's edge (`cut`: `Convex`, `Capsule`, `Window`, `cut`, `holds`), edits with undo/redo as new versions, merge of two copies, `ludwig.sketch/1` JSON through the crate's own codec (`json`: `Value`, `parse` (numbers to the nearest float by its own exact reader), `from_str`, `to_string`, `ToJson`/`FromJson`, `Fields` for records, `Named` and `names!` for unit enums, `Error` with the path; `FormatError::Json` carries it); the interactive pad as layers (`docs/SKETCHBOOK.md`): gesture and tap recognizers, drawing aids, tools with a catalogue of grouped entries that bind `ludwig-ops` rows and the style controls each reads (select and move, match properties (`Kind::Match`: a hatch's pattern changes by `Edit::Repattern`), freehand, polyline, eraser by item, circle or window, region hatch and lasso, circle and window hatch (`Kind::Sweep`, regions from `Region::all`), text and sticky notes, the plain dimension (`Kind::Dimension`, `Dimensioner`), compass, edit paper; the rail's groups `Group::RAIL`, edit paper in `Group::Sheet` outside it, `Kind::Paper`); a tool may show what it draws at rest (`Tool::refresh`), take presses before the desk (`Tool::before_desk`) and preview the paper's frame (`Tool::framing`, `scene::Framing`); an entry makes a tool or puts an aid on the desk (`Entry::make`, `Entry::aid`); values and angles from `ludwig-math`; drafting instruments as data on a desk (`instrument`: rule, set squares, drafting head, protractor, shape template, round glasses and a cocktail glass, whose lenses (`Lens`, `paint::Geom::Lens`) the painter fills with what lies beneath, enlarged; the protractor and template made in sizes by a knob (`Form::sized`, `Desk::resize`, `On`, a record's `size`); edge capture, the quick rule, compass and quick-rule figures, bodies as coats in a look), the single-writer `pad` session (commands read as one flat record, sheet, paper, scale and zoom commands, the `ludwig-ops` lifecycle carried out (Esc, Enter, a new tool, the pressed key again, a double tap takes an instrument away; a selection takes each pen change as one edit; `run` starts any command the pad hosts by id, with the chord that ran it (a digit's opacity); `display` sets the display record), chrome state with the tool's status, where its value keys sit (`values_at` beside the pointer, `values_under` under the running tool's key), its size wheel (each stop's width and the line's pattern), whether it is in full screen, the current command, the aids out and the keys the pad hosts, a settings record of what was used last, the desk and the display settings included), a derived-geometry cache, the scene read model (each layer's opacity and shift) and its binary `wire` records (instrument bodies, desk poses, figures over the desk) | `ludwig-math`, `ludwig-ops`, `zmij` (shortest float text). No other workspace crate; no platform maths, so transcendentals go through `ludwig-math` (same bits on wasm); no `unsafe` | Started |
| `crates/sketchbook-web` (`ludwig-sketchbook-web`) | The wasm module for `apps/pad/`: `extern "C"` exports over one `wire::Bridge`, nothing else | `ludwig-sketchbook` only. Its `#[unsafe(no_mangle)]` export attributes and those of `preview-web` are the only `unsafe` outside `geometry-occt` | Started |
| `crates/geometry` (`ludwig-geometry`) | Units, acceptance budgets, validated profiles (lines, arcs, persistent segment IDs), placement, map conversion, the `KernelAdapter` trait | `glam`, `robust` only. No native code, no serde, no engine | Built |
| `crates/geometry-occt` (`ludwig-geometry-occt`) | The only place OCCT, C++ and `unsafe` exist: `cxx` bridge (`src/native.rs`, `cpp/`) behind the off-by-default `native` feature; without it `open()` returns `BackendUnavailable` | `ludwig-geometry`, `cxx` | Built, passes the fixture on OCCT 7.9.3 |
| `crates/geometry-truck` (`ludwig-geometry-truck`) | Truck 0.6 adapter (candidate B), pure Rust, no `unsafe`; occurrences share their base solid; mass from a cached mesh | `ludwig-geometry`, Truck crates, `serde` | Built, fails the fixture (see its README) |
| `crates/engine` (`ludwig-engine`) | Document model (`model`), typed commands (`command`), the single-writer `Session` (revisions, dry runs, undo/redo, per-part build cache, display meshes), save/reopen (`persist`), exact sections (`section`), generative names (`naming`) | `ludwig-geometry`, `serde` | Built (Preview 0) |
| `crates/qualify` (`ludwig-qualify`) | Typed fixture schema, harness revision state (`part.rs`), the single runner, JSON report. Kernel-neutral | `ludwig-geometry`, `serde`; Truck as a dev-dependency | Built |
| `crates/preview` (`ludwig-preview`) | The JSON API over one engine `Session` (`api::route`, pure; `Files` says where a host keeps files, none in a browser) and the loopback HTTP session endpoint (token and Host checks, feature `serve`, on by default); embeds `apps/web/index.html` | `ludwig-engine`, `ludwig-geometry`, `tiny_http` (with `serve`), `serde` | Built (Preview 0) |
| `crates/preview-web` (`ludwig-preview-web`) | Ludwig's engine for the public test site: `extern "C"` exports answering the preview's routes over one session on Truck, framed through one buffer; the page side is `apps/web/engine.js` | `ludwig-preview` (no `serve`), `ludwig-engine`, `ludwig-geometry-truck`. Export attributes are its only `unsafe`. Never ships (excluded from `cargo deny`'s shipped graph) | Built (test site) |
| `crates/cli` (`ludwig-cli`) | The `ludwig` binary: `qualify`, `serve`, and backend selection (`--features occt`) | every crate above | Built |
| `crates/material` (`ludwig-material`) | Drawing materials, M1 section hatches: patterns as line families, the hatch-pattern text format with units and space directives, the exact clip to regions with holes (dashes, dots, origin anchoring), the metric section catalogue (DIN 1356-1 practice), densities with the 0.7 mm gap, hatch pens by scale | `ludwig-math` only. Directions through `math::angle` (same bits on wasm), no `unsafe` | Started |
| `crates/plane` (`ludwig-plane`) | The 2D kernel (`docs/PLANE.md`): exact segments, circular arcs and circles in model mm (`curve`: `Seg`, `Arc`, `Circle`, `Curve`, construction with its refusals (`Refusal`: out of model space, no longer than the tolerance, an arc's end off its circle), point and direction of travel at the length fraction `t` with the stored ends returned exactly, length, tight bounding box, reversal, nearest point and point on, split, a circle opened into an arc); curve against curve (`hit`: `hits` gives each `Hit` (`Cross`, `Touch`, `Overlap`) with both curves' parameters, by ascending `t` on the first). Snaps, the arrangement into regions and the 2D constructions come by milestone | `ludwig-math` only (`serde_json` for tests). Transcendentals through `math::num` (same bits on wasm), no `unsafe` | M1 built |
| `crates/mcp` (`ludwig-mcp`) | Protocol adapter over the engine command path | `ludwig-engine` | Scaffold |

## Rules

- `math` sits below everything and depends on no workspace crate. The B-rep
  kernel's later stages (K1 topology onward) start `crates/kernel` on top of
  it, which gains `ludwig-geometry` when it implements `KernelAdapter` (K2).
  `sketchbook` and `material` depend on `math` only, never on the B-rep
  kernel: the engine only hands the sketchbook anchors, and it never edits
  the model; drawings and sketches call `material`, never the reverse.
- `plane`, the 2D kernel, depends on `math` only. Ludwig's 2D commands, and
  the pad when it links them (`docs/PLANE.md` D2), call it; it never calls a
  host, and the B-rep kernel's planar work will call it, never the reverse.
  `geometry` and `engine` move from `glam` to `math` at K2.
- `ops` depends on nothing. The sketchbook binds its rows, and Ludwig's
  surfaces (keys, panels, MCP, the agent) will bind them too (W2–W5): a
  surface names a command by id and never redefines one.
- `sketchbook-web` depends on `sketchbook` only. `apps/pad/` loads its
  module and holds no rule (see `docs/SKETCHBOOK.md`).
- Dependencies point down: `geometry` → adapters (`geometry-occt`, `geometry-truck`) →
  `qualify`/`engine` → `preview`/`mcp` → `cli`. Only `cli` depends on `qualify`.
  Only adapter crates and backend selection in `cli` name a kernel (tests may
  use Truck as a dev-dependency), and `preview-web`, the test site's engine,
  which runs on Truck and never ships.
- `apps/web/index.html` is the browser client: one file, hand-written WebGL2, no
  build step and no third-party code. On the test site it loads `engine.js`,
  which answers the same routes from `preview-web` in the page. It changes the document only through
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
- `crates/qualify/tests/layering.rs` enforces the dependency table: a new
  crate or dependency edge fails it until both the test table and this file
  are updated.
- One formatter: `cargo fmt --all` with the root `rustfmt.toml`.
