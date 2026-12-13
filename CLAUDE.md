# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Ludwig is a 2D/3D precision modelling application: a native Rust engine that owns document state, with a browser client (and later desktop shell and MCP) as command clients. Current state and next steps are in the **Status** paragraph of `PLAN.md`; read it before starting work.

## Ground rules (from AGENTS.md and README)

- Refer to the project owner by role title. Their personal name or handle goes only in copyright/license notices, including in the ignored `lab/research/` directory.
- Read `docs/WORKSPACE.md` first. It maps each crate's ownership and the allowed dependency edges. Work inside one crate's contract where possible.
- Code, specs and tracked docs name no external product or upstream source; write original code against the described engineering. Vendor comparisons, timings and drafts go in the git-ignored `lab/research/` (indexed by `lab/research/INDEX.md`). The ignored `lab/` also holds read-only reference sources and kernel notes (`lab/README.md`: its provenance rule is binding: read, write a note in our words, implement from the note, never translate). Reproducible decisions go in `docs/DECISIONS.md`.

## Commands

Rust 1.95.0, edition 2024. Builds run with `RUSTFLAGS="-D warnings"`, and every crate must pass on its own with it.

```bash
cargo test --workspace --locked
RUSTFLAGS="-D warnings" cargo test -p ludwig-engine          # one crate, as CI-equivalent
cargo test -p ludwig-engine <test_name_substring>            # one test
cargo test -p ludwig-qualify --test layering                 # one integration test file
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check                                      # root rustfmt.toml, max_width 120
cargo deny check                                             # licences, advisories, bans, sources of the shipped (OCCT) graph
```

OCCT is the native backend. It is off by default, so the Rust-only build needs no native package (that build uses Truck through the default `ludwig-cli/truck` feature, which never ships). OCCT needs `brew install opencascade` (7.9.3); `crates/geometry-occt/build.rs` finds it via `OCCT_PREFIX` or the Homebrew prefix.

```bash
cargo test -p ludwig-cli --features occt                     # crates/cli/tests/engine_occt.rs (exact fixture volumes/sections)
cargo run -p ludwig-cli --features occt -- qualify [--out report.json] [--timeout 600]
cargo run --release -p ludwig-cli -- qualify --backend truck
cargo run -p ludwig-cli --features occt -- serve [DOC.json] [--port N] [--backend occt|truck]
```

CI: `.github/workflows/rust.yml` runs fmt, clippy, the tests (default features, so no OCCT) and `cargo deny` on every push to main and every pull request; `site.yml` builds and publishes the test site. The OCCT tests, clippy on the native bridge and the `ludwig-math` wasm canary run only locally.

`qualify` prints a `ludwig.report/1` JSON report and exits with 0 pass, 1 checks failed or timed out, 2 fixture/usage error, or 3 backend unavailable (built without `--features occt`). `serve` prints a loopback URL with a session token. `apps/web/index.html` is embedded at build time, so rebuild after editing it.

## Architecture

Dependencies point one way, `geometry` → kernel adapters (`geometry-occt`, `geometry-truck`) → `engine`/`qualify` → `preview`/`mcp` → `cli`. `crates/qualify/tests/layering.rs` enforces the table in `docs/WORKSPACE.md`, so adding a crate or dependency edge means updating both.

- **Base maths and own kernel** (`crates/math`): the pure-Rust B-rep kernel is built in stages (`docs/KERNEL.md`). Stage K0 is `ludwig-math`, the base under all 2D and 3D crates: numeric model, typed values (`Point2`, `Vec2`, `Dir2`, `Point3`, `Vec3`), exact predicates, closed-form intersections, loop areas, angles. It depends on no workspace crate; `sketchbook` and `material` use it, and K1+ will start `crates/kernel` on top of it, not yet behind `KernelAdapter`. Its determinism canary also runs on wasm: `cargo test --target wasm32-wasip1 -p ludwig-math` (Node runs the binaries via `tools/wasi-run.mjs`).
- **Sketchbook** (`crates/sketchbook`): hand sketches on sheets, independent of the engine (its workspace dependencies are `ludwig-math` and `ludwig-ops`). A sheet stores its frame (view plane in model mm, camera image plane, or paper mm), never screen pixels; the screen viewport is derived. Strokes keep raw pen samples, and outlines are derived; lines, hatches (own light hatch) and trace sheet style sit beside them. Items merge by version and then a tie-break, and undo is a new version. Geometry uses no platform maths (transcendentals only through `ludwig-math`), so its outline- and hatch-bits tests also run on wasm. Interaction is in the crate too, as layers (`docs/SKETCHBOOK.md`): recognizers, aids, tools, and the `pad` session as single writer. `crates/sketchbook-web` exports it to wasm for the thin client Ludwig Pad, `apps/pad/` (no rule in JavaScript). Build with `tools/pad.sh`, check budgets with `node tools/pad-check.mjs`, serve with `python3 -m http.server -d apps/pad`; `apps/pad/icons.js` is generated by `python3 -I tools/icons/pad.py`, and both apps' tab icon by `python3 -I tools/icons/mark.py` (the mark's one source; `--check` verifies).
- **Commands** (`crates/ops`): the one command table both programs host (`docs/COMMANDS.md`), rows as named statics (shared, Ludwig only, pad only), and the lifecycle (operator, tool, aid, instant) as a pure machine that returns steps for the host to carry out. It depends on nothing. A surface binds ids and never redefines a command; the pad's catalogue binds its rows.
- **Material** (`crates/material`): drawing materials, on `ludwig-math` only. M1 is section hatches: patterns as line families in the common text format (plus `;%UNITS=`/`;%TYPE=` directives), an exact clip to regions with holes, and a metric catalogue after DIN 1356-1. Hatch bits are pinned on wasm too.
- **Kernel seam**: `ludwig_geometry::kernel::KernelAdapter` is the only interface to a kernel. Kernel handles, C++ types and arena indices never cross a crate boundary or reach a file; callers hold `ShapeKey`s and persistent IDs. All C++ and `unsafe` code lives in `crates/geometry-occt` (`src/native.rs` + `cpp/bridge.*`, a `cxx` bridge behind the `native` feature); the only other `unsafe` is the wasm export attributes in `crates/sketchbook-web` and `crates/preview-web`. Only adapter crates, `cli` backend selection and `preview-web` (the test site's engine on Truck, never shipped) name a kernel. Tests may use Truck as a dev-dependency.
- **Engine** (`crates/engine`): `model` is persisted intent, `command` is the only way to change it, and `session::Session` is the single writer. It validates commands before any kernel call, supports dry runs, keeps revisions with stale-base rejection, and records undo/redo as new revisions. It also caches per-part builds and produces display meshes. `persist` handles atomic save/reopen of `ludwig.document/1`, `section` does exact cuts, and `naming` gives generative face/edge names that survive edits (see DECISIONS "Topology references are generative names").
- **Representations**: exact B-rep is the only authority for measurement and export. Meshes and GPU buffers are derived and never persisted.
- **Preview** (`crates/preview`): a pure JSON API over one `Session` (`api::route`), served by a `tiny_http` loopback server with token and Host checks (feature `serve`). `crates/preview-web` answers the same routes in the browser for the public test site (Truck; `tools/web.sh`, `node tools/web-check.mjs`); `tools/site.mjs` builds the site, which every push to main publishes. The client (`apps/web/index.html`) is one hand-written WebGL2 file with no build step or third-party code. It holds only view state and changes the document only through `/api/command`, `/api/undo` and `/api/redo`. Section loops and dimensions come from `GET /api/section` (the kernel's exact cut).
- **Qualification** (`crates/qualify`): a kernel-neutral runner drives an adapter through `fixtures/modeling/frame-detail.json` (`ludwig.fixture/1`, oracle values in the fixture) and emits the report. OCCT passes. Truck fails documented checks (see `crates/geometry-truck/README.md`), and `crates/qualify/tests/truck.rs` pins those findings.
- `crates/mcp` is a one-line placeholder (no tools yet); `apps/fonts` holds the OFL outline faces both programs load.
- UI, MCP and the future AI client must all go through the same command dispatcher. The AI seam never gains an edit the UI lacks (`docs/spec/12`, `docs/spec/15`).

Keep source files under ~600 lines and split by concern before they grow past that. A crate's public items are its contract: change them deliberately and update `docs/WORKSPACE.md`.

## Docs map

- `docs/PROCESS.md`: the design process spine (brief → feasibility → concept → schematic → development → technical → tender → shop drawings → handover → use). Every module traces to the stages it serves.
- `docs/KERNEL.md`: the own Rust kernel's principles, data model and stages K0–K6, each tied to a process need.
- `docs/MASTERPLAN.md`: three modes (Assist, Pro, Studio) over one engine, planned modules (`ops`, `link`, `render`, `shell`, `agent`, `produce`), flows, proposed decisions P1–P8, build order, which spec docs are active.
- `PLAN.md`: milestones, the Preview 0 feature table (IDs refer to `docs/spec/FEATURES.md`), and what to test.
- `docs/ARCHITECTURE.md`: foundation contracts (invariants, document model, edits/proposals, `ops` registry, `link` protocol); `deny.toml` is the supply-chain gate (`cargo deny check`).
- `docs/spec/`: implementation-ready engineering spec, documents 01–16.
- `docs/DECISIONS.md`: open questions and accepted decisions.
- `docs/SKETCHBOOK.md`: Ludwig Pad's layers (values → model → derive → change → recognize → aids → tools → pad → scene), the wasm bridge and the thin client; the rules every sketch stage follows.
- `docs/BACKLOG.md`: every owner request for the sketchbook and the design, with stage and state; work it in stage order.
- `docs/COMMANDS.md`: the one command table both programs host (shared, paired, Ludwig only, pad only), the operator/tool/aid lifecycle, shared x,y.
