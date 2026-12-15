# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Ludwig is a 2D/3D precision modelling application: a native Rust engine owns the document, and a browser client (later a desktop shell, MCP and an agent) sends it commands. Ludwig Pad, its sketchbook, also runs alone in a browser. Current state, the next step and what waits on the owner are in the **Status** paragraph of `PLAN.md`; read it before starting work.

## Ground rules (AGENTS.md, README, lab/README.md)

- Refer to the project owner by role title. Their personal name or handle goes only in copyright/licence notices; this holds in the ignored `lab/` too.
- Read `docs/WORKSPACE.md` first: each crate's ownership and allowed dependency edges. Work inside one crate's contract where possible.
- Code, specs and tracked docs name no external product or upstream source; write original code against the described engineering. Vendor comparisons, timings and drafts go in the git-ignored `lab/research/` (index `lab/research/INDEX.md`).
- `lab/sources/` is reference code: read only, never built, run or imported. The provenance rule in `lab/README.md` is binding: read, write a note in our own words in `lab/kernel/`, implement from the note and the paper, never translate. OCCT serves only as a black-box oracle in tests.
- Decisions go in `docs/decisions/<area>.md` (kernel, application, sketchbook, pad), each with its line in the `docs/DECISIONS.md` index. A reference written DECISIONS "Title" names an entry there.

## How the work runs (docs/BACKLOG.md)

- Work the backlog in stage order. A step ends with its gates green and a commit to main, pushed.
- Gates: CI's four (fmt, clippy, `-D warnings` tests, `cargo deny`); locally also the wasm tests, `node tools/pad-check.mjs` after a pad change, `node tools/web-check.mjs` after a preview change, and the OCCT tests after an engine or kernel change.
- A commit changes up to about 400 lines, tests and goldens aside; split a bigger step.
- Record each owner message before working on it: verbatim in `lab/research/owner-notes/verbatim.md`, and each request in it as a BACKLOG row with a review stage.
- Write a question for the owner in full under BACKLOG "Waiting on the owner" when it arises, then go on.
- Stop for the owner only on a look or brand choice with no clear winner, a new dependency, a change to a ground rule, or a gate that cannot be made green.

## Commands

Rust 1.95.0 (`rust-toolchain.toml`, with the `wasm32-unknown-unknown` and `wasm32-wasip1` targets), edition 2024. Every crate must pass `RUSTFLAGS="-D warnings" cargo test -p <crate>` on its own.

```bash
# CI's gates (.github/workflows/rust.yml: Linux, default features, so no OCCT)
cargo fmt --all --check                                      # root rustfmt.toml, max_width 120
cargo clippy --workspace --all-targets --locked -- -D warnings
RUSTFLAGS="-D warnings" cargo test --workspace --locked
cargo deny check                                             # licences, advisories, bans, sources of the shipped graph (OCCT, no Truck)

cargo test -p ludwig-engine <test_name_substring>            # one test
cargo test -p ludwig-qualify --test layering                 # one integration test file

# Same bits on wasm (local only; .cargo/config.toml runs the binaries under Node via tools/wasi-run.mjs)
cargo test --target wasm32-wasip1 -p ludwig-math -p ludwig-plane -p ludwig-sketchbook -p ludwig-drafting -p ludwig-material
PROPTEST_CASES=50000 cargo test --release -p ludwig-math --test properties
```

OCCT is the native backend, off by default: the Rust-only build needs no native package and uses Truck through the default `ludwig-cli/truck` feature, which never ships. OCCT needs `brew install opencascade` (7.9.3); `crates/geometry-occt/build.rs` finds it via `OCCT_PREFIX` or the Homebrew prefix.

```bash
cargo test -p ludwig-cli --features occt                     # crates/cli/tests/engine_occt.rs (exact fixture volumes/sections)
cargo run -p ludwig-cli --features occt -- qualify [--out report.json] [--timeout 600]
cargo run --release -p ludwig-cli -- qualify --backend truck
cargo run -p ludwig-cli --features occt -- serve [DOC.json] [--port N] [--backend occt|truck]
cargo run -p ludwig-cli -- draft mcp BOOK.json [--approve checked|ask|never]  # the 2D tools over stdio MCP, each commit saved
```

`qualify` prints a `ludwig.report/1` JSON report and exits 0 pass, 1 checks failed or timed out, 2 fixture/usage error, 3 backend unavailable (built without `--features occt`). `serve` prints a loopback URL with a session token. `apps/web/index.html` is embedded at build time (`include_str!` in `crates/preview/src/serve.rs`), so rebuild after editing it.

```bash
tools/pad.sh && node tools/pad-check.mjs                     # the pad's wasm and the drafting module into apps/pad/; drives both, checks budgets
python3 -m http.server -d apps/pad                           # serve the pad (Ludwig's 2D tools: ?tools=drafting)
tools/web.sh && node tools/web-check.mjs                     # Ludwig's engine for the test site (Truck) into apps/web/; checks it
tools/pad.sh && tools/web.sh && node tools/site.mjs          # the test site into target/site (site.yml publishes main)
python3 -I tools/icons/pad.py                                # regenerates apps/pad/icons.js
python3 -I tools/icons/mark.py [--check]                     # both apps' tab icon, from the mark's one source
```

## Architecture

Dependencies point one way: `geometry` → kernel adapters (`geometry-occt`, `geometry-truck`) → `engine`/`qualify` → `preview` → `cli` (2D: `sketchbook`/`drafting` → `agent` → `mcp` → `cli`), with `math` under all 2D/3D crates and `ops`, `plane`, `sketchbook`, `drafting`, `material` beside the chain. `crates/qualify/tests/layering.rs` enforces the table in `docs/WORKSPACE.md`, so a new crate or dependency edge means updating both. A crate's public items are its contract: change them deliberately and update `docs/WORKSPACE.md`. Keep source files under ~600 lines; split by concern before they grow past that.

- **Base maths and own kernel** (`crates/math`): the pure-Rust B-rep kernel is built in stages (`docs/KERNEL.md`). Stage K0 is `ludwig-math`: numeric model, typed values (`Point2`, `Vec2`, `Dir2`, `Point3`, `Vec3`), exact predicates, closed-form intersections, loop areas, angles. It depends on no workspace crate. K1+ will start `crates/kernel` on top of it, not yet behind `KernelAdapter`; `geometry` and `engine` move from `glam` to `math` at K2.
- **Sketchbook** (`crates/sketchbook`, on `ludwig-math`, `ludwig-ops` and `ludwig-plane` only): hand sketches on sheets, independent of the engine. A sheet stores its frame (view plane in model mm, camera image plane, or paper mm), never screen pixels; the viewport is derived. Strokes keep raw pen samples and outlines are derived. Items merge by version then a tie-break, and undo is a new version. No platform maths (transcendentals only through `ludwig-math`), so results are bit-identical on wasm. Interaction lives in the crate as layers (`docs/SKETCHBOOK.md`): recognizers, aids, tools, and the `pad` session as single writer. `crates/sketchbook-web` exports it to wasm for the thin client `apps/pad/`, which only paints and forwards input: no rule in JavaScript.
- **Commands** (`crates/ops`, no dependencies): the one command table both programs host (`docs/COMMANDS.md`), rows as named statics (shared, Ludwig only, pad only), and the lifecycle (operator, tool, aid, instant) as a pure machine that returns steps for the host to carry out. A surface binds ids and never redefines a command.
- **2D kernel** (`crates/plane`, on `ludwig-math` only): exact segments, arcs and circles (`curve`) and their hits (`hit`: cross, touch, overlap), snaps that keep their construction (`snap`) with tracking lines (`guide`), paths of segments and arcs (`path`), the book's exact body, and motions (`place`), built step by step after `docs/PLANE.md`, whose **Now** line names the next step. A curve is checked once when made (`Refusal`); ends come back exactly at `t` = 0 and 1. Each 2D command will be a pure function here.
- **Drafting** (`crates/drafting`, over `sketchbook` and `plane`): Ludwig's 2D tools in the sketchbook's session. A point is a `Ref`, a value or a snap construction naming the sheet's curves by item and span; a typed list of them builds lines and polylines with no picks, the same bits as a hand's picks. The sketchbook never names it: a session takes its tools as plugs in its `Catalogue`.
- **Material** (`crates/material`, on `ludwig-math` only): M1 section hatches as line families in the common text format (plus `;%UNITS=`/`;%TYPE=` directives), an exact clip to regions with holes, a metric catalogue after DIN 1356-1. Drawings and sketches call it, never the reverse.
- **Kernel seam**: `ludwig_geometry::kernel::KernelAdapter` is the only interface to a kernel. Kernel handles, C++ types and arena indices never cross a crate boundary or reach a file; callers hold `ShapeKey`s and persistent IDs. All C++ and `unsafe` code lives in `crates/geometry-occt` (`src/native.rs` + `cpp/bridge.*`, a `cxx` bridge behind its `native` feature); the only other `unsafe` is the wasm export attributes in `sketchbook-web` and `preview-web`. Only adapter crates, `cli` backend selection and `preview-web` name a kernel; tests may use Truck as a dev-dependency.
- **Engine** (`crates/engine`): `model` is persisted intent, `command` is the only way to change it, and `session::Session` is the single writer. It validates commands before any kernel call, supports dry runs, keeps revisions with stale-base rejection, records undo/redo as new revisions, caches per-part builds and produces display meshes. `persist` is atomic save/reopen of `ludwig.document/1`, `section` does exact cuts, and `naming` gives generative face/edge names that survive edits.
- **Representations**: exact B-rep is the only authority for measurement and export. Meshes and GPU buffers are derived and never persisted.
- **Preview** (`crates/preview`): a pure JSON API over one `Session` (`api::route`), served by a `tiny_http` loopback server with token and Host checks (feature `serve`). `crates/preview-web` answers the same routes in the browser on Truck for the public test site (via `apps/web/engine.js`); it never ships and is excluded from `cargo deny`'s graph. The client `apps/web/index.html` is one hand-written WebGL2 file, no build step, no third-party code. It holds only view state and changes the document only through `/api/command`, `/api/undo` and `/api/redo`; section loops and dimensions come from `GET /api/section` (the kernel's exact cut).
- **Qualification** (`crates/qualify`): a kernel-neutral runner drives an adapter through `fixtures/modeling/frame-detail.json` (`ludwig.fixture/1`, oracle values in the fixture) and emits the report. OCCT passes 139/139. Truck fails documented checks (`crates/geometry-truck/README.md`), pinned by `crates/qualify/tests/truck.rs`.
- `crates/mcp` serves the agent's tool table over MCP, sans-I/O (`Server::handle(line)`), checked by replayed transcripts in `fixtures/mcp/`; `apps/fonts` holds the OFL outline faces both programs load.
- `crates/agent` is the agent over a drawing: a `Document` port (rows, dry proposal with checks, commit on a base) and its adapter over the pad session; `crates/llm` is the sans-I/O model stream. Neither enters a wasm module (BACKLOG U11).
- UI, MCP and the future AI client all go through the same command dispatcher. The AI seam never gains an edit the UI lacks (`docs/spec/12`, `docs/spec/15`).

## Docs map

- `docs/PROCESS.md`: the design process spine (brief → feasibility → concept → schematic → development → technical → tender → shop drawings → handover → use). Every module traces to the stages it serves.
- `docs/MASTERPLAN.md`: three modes (Assist, Pro, Studio) over one engine, planned modules (`ops`, `link`, `render`, `shell`, `agent`, `produce`), flows, proposed decisions P1–P8, build order, and (§5) which spec documents are active.
- `PLAN.md`: status, milestones, the Preview 0 feature table (IDs refer to `docs/spec/FEATURES.md`) and what to test.
- `docs/BACKLOG.md`: every owner request (pad, design, base), engineering findings T1–T10, the open owner questions and the work rules above.
- `docs/KERNEL.md`: the own kernel's principles, data model and stages K0–K6.
- `docs/PLANE.md`: the 2D kernel's build plan (crate `plane`, the 2D commands): guard rails, steps, decisions; its **Now** line is the next step.
- `docs/ARCHITECTURE.md`: foundation contracts (invariants, document model, edits/proposals, `ops` registry, `link` protocol).
- `docs/SKETCHBOOK.md`: Ludwig Pad's layers (values → model → derive → change → recognize → aids → tools → pad → scene), the wasm bridge and the thin client.
- `docs/COMMANDS.md`: the one command table (shared, paired, Ludwig only, pad only) and the operator/tool/aid lifecycle.
- `docs/spec/`: the engineering spec; documents are numbered 01–16, and only the active ones are present.
- `docs/DECISIONS.md`: the index of accepted decisions and open questions in `docs/decisions/`.
- `DEVELOPMENT.md`: the same commands for people, with the preview and test-site details.
