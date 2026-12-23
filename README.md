# Ludwig

Ludwig is a 2D and 3D precision modelling application for architects, engineers, designers and makers. A Rust session
owns each document. People and agents work through checked commands. Exact measurements use analytic 2D
geometry or checked solid boundaries. Display meshes are derived. The [approved architecture](docs/ARCHITECTURE.md)
extends today's separate books and 3D preview into linked figures, solids and drawing sets. Studio coordination
and hosted jobs are planned.

Ludwig is one program: 2D, 3D and the pad. Ludwig Pad is its sketchbook, the sketch supermode: pen, paper and
drafting instruments. It opens in front of Ludwig, shares its 2D tools and its command table, and will one day also
ship alone, exported from this repository.

## Try it

Every push to main publishes a test build to this repository's GitHub Pages site, under `/Ludwig/`. It is not
ready for use: it changes with each push and may break.

- **Ludwig 2D**, at `/Ludwig/`: exact drafting. Lines, polylines, shapes, circles and arcs; trim, extend, fillet and
  chamfer; move, copy, rotate, mirror and scale; dimensions, section hatches, boundaries and areas. The key at the
  bottom left opens the pad. A closed path of a figure and a depth make a solid. The switch to 3D gives it the
  whole window, and it follows the drawing.
- **Ludwig Pad**, at `/Ludwig/?program=pad` or from Ludwig's key
  - Drawing: pencil, pens, brush, marker and watercolour on paper stocks; hatches; text and sticky notes;
    sheets as layers.
  - Instruments: a rule, set squares, a drafting head, a protractor, a shape template and a compass; round
    glasses that enlarge the sketch below and a cocktail glass to draw round.
  - The file key (the mark, top left) saves and opens a sketch and exports an image. It also opens the settings.
  - Sketches are kept in the browser.

## Where it stands

| Part | State |
|---|---|
| 2D kernel (`crates/plane`) | Exact lines, arcs and circles, snaps, transforms, tangents, trim, fillet, faces and holes from an arrangement, exact areas; the same bits on native and wasm |
| Ludwig 2D (`crates/drafting`) | Line through Chamfer, Boundary, Area, the section hatch and dimensions (linear, aligned, angle, radius, diameter, arc length), each by hand and by typed call, equal to the bit |
| Agent seam (`crates/agent`, `crates/mcp`) | The 2D commands over stdio MCP (`ludwig draft mcp BOOK`); each commit saved, the person asked first if set; or over HTTP on a drawing open in a window (`ludwig draft open BOOK`), beside the hand |
| Pad (`crates/sketchbook`, `apps/pad`) | Paper, pens, instruments, Share screen and Share Ludwig, a stopped share kept as a picture to trace; input p99 under 1 ms in the browser gate |
| Commands (`crates/ops`) | One table both programs host, its rows grouped into modes |
| Materials (`crates/material`) | Section hatches with an exact clip on lines and arcs, and a metric catalogue |
| 3D (`crates/engine`, `crates/solid-web`, `apps/pad/solid.js`) | The parts of a book as solids on our own kernel, in the whole window: made in 2D by a typed depth and a pick, following the drawing and its undo, measured on exact surfaces |
| Kernel qualification (`crates/qualify`) | OCCT 7.9.3 passes the frame-detail fixture, 139 of 139 checks; our own kernel gives its values through the engine and stops at the first cut of one body by another |
| Own 3D kernel (`crates/math`, `crates/kernel`) | Exact predicates, closed-form intersections, loop areas; bodies of flat and round faces that are checked before use, with exact volume, area and centroid; regions with arcs and holes swept, cut by planes and drawn; two bodies joined or one cut by the other, round faces square to their axis or along it. 3D runs on it |

The current step and what comes next are in the **Status** paragraph of [PLAN.md](PLAN.md).

## Build and run

Rust 1.95.0 (`rust-toolchain.toml`), edition 2024.

```bash
cargo test --workspace --locked                                     # Rust only, on our own kernel
tools/pad.sh && node tools/site.mjs && python3 -m http.server -d target/site   # Ludwig 2D and the pad
cargo run -p ludwig-cli -- draft open BOOK.json                     # a saved book in a window, an agent beside the hand
```

The gates every change passes are in [AGENTS.md](AGENTS.md); OCCT, the MCP server, icons and focused replays in
[DEVELOPMENT.md](DEVELOPMENT.md).

## Layout

2D: `math` → `plane` → `book` → `sketchbook` → `drafting` → `agent` → `mcp` → `cli`, with `ops` and `material` beside.
3D: `math` → `geometry` → kernels (`kernel`, ours; `geometry-occt`, for comparison) → `engine` → `solid-web`,
and `qualify` → `cli`. A test enforces these directions; [docs/WORKSPACE.md](docs/WORKSPACE.md) lists what each crate owns and may
depend on. All C++ and `unsafe` code stays in `crates/geometry-occt`, save the exports of the four wasm crates.

## Documents

- [PLAN.md](PLAN.md): the status, the one order of work ("Now and next") and the milestones.
- [docs/BACKLOG.md](docs/BACKLOG.md): every owner request and its stage, the findings, the owner's open questions.
- [docs/DECISIONS.md](docs/DECISIONS.md): accepted decisions and open questions, an index into `docs/decisions/`.
- [docs/WORKSPACE.md](docs/WORKSPACE.md): the crates, what each owns and may depend on, the workspace rules.
- [docs/PLANE.md](docs/PLANE.md): the 2D kernel and Ludwig's 2D commands, step by step.
  Finished steps: `docs/plane/`.
- [docs/KERNEL.md](docs/KERNEL.md): the own 3D kernel's stages, K0 to K6.
- [docs/SKETCHBOOK.md](docs/SKETCHBOOK.md): the pad's layers, its wasm bridge and its thin client.
- [docs/COMMANDS.md](docs/COMMANDS.md): the one command table and the operator, tool and aid lifecycle.
- [docs/AGENT-MODEL.md](docs/AGENT-MODEL.md): the agent's contracts and hosts.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): the foundation contracts (invariants, document model, proposals).
- [docs/MASTERPLAN.md](docs/MASTERPLAN.md): core modules, workflow blocks, Studio and hosting.
- [docs/PROCESS.md](docs/PROCESS.md): the design process, from brief to use, that every module serves.
- [docs/spec/README.md](docs/spec/README.md): the engineering specification, foundations, 2D drafting, exact solids, commands and the agent (01, 03, 04, 07, 15).
- [DEVELOPMENT.md](DEVELOPMENT.md): the commands for people; [AGENTS.md](AGENTS.md): the rules for every agent.
- [apps/fonts/](apps/fonts/README.md): the OFL outline faces both programs load.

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
