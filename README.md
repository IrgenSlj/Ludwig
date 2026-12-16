# Ludwig

Ludwig is a 2D and 3D precision modelling application for architects, engineers, designers and makers. One native
Rust engine owns the document and is the only thing that changes it. A browser client, a desktop shell and an agent
all send it the same commands. Exact B-rep geometry is the authority for every measurement and export. Meshes are
derived for display and never saved.

Ludwig Pad is its sketchbook. It handles pen, paper and drafting instruments. It runs alone in a browser or over a
Ludwig view, and it shares Ludwig's command table.

## Try it

Every push to main publishes a test build to this repository's GitHub Pages site, under `/Ludwig/`. It is not
ready for use: it changes with each push and may break.

- **Ludwig**
  - What it does: models the arched frame detail. You set the outline, depth, openings and an array, with a dry run
    before each commit, and undo and redo. Save downloads the document.
  - Limits: in the browser the engine runs on the test kernel, so measurements show as unverified, there is no exact
    section, and there is no STEP export. The installed program has all three.
- **Ludwig 2D** runs the exact drafting tools in the shared Pad session at `/Ludwig/pad/?tools=drafting`. The
  Drafting tools picker exposes Line, Polyline, Circle and Arc. Circle can use two edges and a numeric radius
  or three picked edges. The standalone sketchbook preview is at `/Ludwig/pad/`.
- **Ludwig Pad**
  - Drawing: pencil, pens, brush, marker and watercolour on paper stocks; hatches; text and sticky notes;
    sheets as layers.
  - Instruments: a rule, set squares, a drafting head, a protractor, a shape template and a compass; round
    glasses that enlarge the sketch below and a cocktail glass to draw round.
  - The file key (the mark, top left) saves and opens a sketch and exports an image. It also opens the settings.
  - Sketches are kept in the browser.

## Where it stands

| Part | State |
|---|---|
| Engine and preview (`crates/engine`, `crates/preview`, `apps/web`) | Preview 0 runs. Revisions, dry runs, rejection of stale edits, undo as new revisions, exact sections, save and reopen |
| Kernel qualification (`crates/qualify`) | OCCT 7.9.3 passes the frame-detail fixture, 139 of 139 checks. Truck fails documented checks and is a test kernel only |
| Own kernel (`crates/math`) | Stage K0, the base maths: exact predicates, closed-form intersections, loop areas. It gives the same bits on native and wasm |
| Sketchbook (`crates/sketchbook`, `apps/pad`) | Browser preview with paper, pen, instruments and a live Screen underlay. Multi-sheet routing, placed references and recent projects are scheduled. Input p99 remains under 1 ms in the browser gate |
| Commands (`crates/ops`) | One table both programs host, with the operator, tool, aid and instant lifecycle |
| Materials (`crates/material`) | M1: section hatches with an exact clip, and a metric catalogue |

The current milestone and next steps are in the **Status** paragraph of [PLAN.md](PLAN.md). Every owner request
for the sketchbook and the design is in [docs/BACKLOG.md](docs/BACKLOG.md), with its stage and state.

## Build and run

Rust 1.95.0 (`rust-toolchain.toml`), edition 2024.

```bash
cargo test --workspace --locked                              # Rust only; Truck stands in for the native kernel
cargo run -p ludwig-cli -- serve                             # Ludwig in a browser on loopback (prints the URL)
brew install opencascade                                     # the native kernel, OCCT 7.9.3
cargo run -p ludwig-cli --features occt -- qualify           # the fixture on OCCT, as a JSON report
tools/pad.sh && python3 -m http.server -d apps/pad           # Ludwig Pad
tools/pad.sh && tools/web.sh && node tools/site.mjs          # the test site, into target/site
```

The checks every change passes, and how to run one crate or one test, are in [AGENTS.md](AGENTS.md) and
[DEVELOPMENT.md](DEVELOPMENT.md).

## Layout

`geometry` → kernel adapters (`geometry-occt`, `geometry-truck`) → `engine`, `qualify` → `preview`, `mcp` →
`cli`. `math` sits under all of these, with `ops`, `sketchbook` and `material` beside them. A test enforces these
dependency directions. [docs/WORKSPACE.md](docs/WORKSPACE.md) lists what each crate owns and may depend on. All
C++ and `unsafe` code stays in `crates/geometry-occt`. The only exceptions are the export attributes of the two
wasm crates.

## Documents

- [docs/PROCESS.md](docs/PROCESS.md): the design process, from brief to use, that every module serves.
- [docs/MASTERPLAN.md](docs/MASTERPLAN.md): the three modes (Assist, Pro, Studio), the module map and the build
  order.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): the foundation contracts (invariants, document model, proposals,
  command registry).
- [docs/KERNEL.md](docs/KERNEL.md): the own kernel's stages, K0 to K6.
- [docs/SKETCHBOOK.md](docs/SKETCHBOOK.md): the pad's layers and its thin client.
- [docs/COMMANDS.md](docs/COMMANDS.md): the one command table and its lifecycle.
- [docs/spec/README.md](docs/spec/README.md): the engineering specification, documents 01 to 16.
- [docs/DECISIONS.md](docs/DECISIONS.md): accepted decisions and open questions, an index into `docs/decisions/` by area.

The specification names no external product or upstream source: it describes the engineering, and the code is
written against it. Comparisons with other products and working research stay in the ignored `lab/` directory.

## Licence

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion
in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above,
without any additional terms or conditions.
