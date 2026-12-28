# Ludwig

Ludwig is a 2D and 3D precision modelling application for architects, engineers, designers and makers, with a
sketchbook in front of it. It runs in the browser; the exact work is done in Rust.

**Work in progress: this is a preview for testing only, not for real building work.** It changes with every push and
may break. There is no release yet.

![The pad with a small house drawn in perspective by pen, pencil and marker, the draw tools open on the left and a scale rule below](docs/pictures/pad.webp)

*The pad: a sketch on paper, the draw tools open, a scale rule on the desk.*

## Try it

Every push to main publishes a test build to this repository's GitHub Pages site, under `/Ludwig/`. Your work is kept
in the browser, so save a file of anything you want to keep.

- **2D**, at `/Ludwig/`: exact drafting.
  - Draw and change: lines, shapes, circles, arcs, ellipses and smooth curves, over construction lines; trim, extend, fillet, chamfer, offset and array; move, copy,
    rotate, mirror and scale; dimensions, leaders, level marks, section hatches and areas.
  - Organise: layers, groups, blocks, and block types whose sizes are named values.
  - Issue: drawings placed to scale on a page with a title block, out as SVG, PDF or DXF. DXF files come in too.
- **3D**, by the switch at the top: a closed outline and a depth make a solid, or a turn about a line does; it follows the drawing and its undo.
  A part is taken out of another, hollowed out, or gets rounded rims.
  Look from the top, the front, the side, above or eye level, and keep a view by its name. A section through the solids,
  an elevation and a floor plan of them are drawn in 2D. The window splits into two, three or four views, 2D and 3D side by side.
- **Sketch**, by the switch at the top: pencil, pen, technical pen, brush and marker
  on paper; hatches, text and sticky notes; a rule, set squares, a drafting head, a protractor, templates and a compass.
  It cuts and tears paper, lights lines as neon and LEDs, types, prints through a screen, and gives lines and areas a job
  for a laser cutter.

![The window split in two: on the left the plan of a small house, on the right the same walls in 3D, with a door opening, a low wall under a window, and the measured size and volume of each part](docs/pictures/solid.webp)

*A plan and its walls in 3D side by side, each wall measured on its exact surfaces.*

## Where it stands

| Part | Today |
|---|---|
| 2D | Exact lines, arcs, circles, ellipses and smooth curves, the same bits on native and wasm. The drawing commands work by hand and by typed call |
| 3D | Our own solid kernel: outlines with arcs and holes made into solids or turned about a line, checked before use, with exact volume and area; bodies joined, cut, hollowed and rounded. The parts of a book leave as one STEP file for other programs |
| Agent | An AI agent uses the same checked commands as the hand, over MCP: on a saved book, or beside you in an open window. There each change shows on the drawing first and waits for your yes |
| Comparison | A test frame is checked on our kernel and on an independent one ([the fixture](fixtures/modeling/frame-detail.md)). The STEP files we write are read back by the independent one |

Planned: chalk, spray, brushes and watercolour in the Art mode, 3D files from other programs, and later work shared
by a studio. The order of work is in [PLAN.md](PLAN.md).

## Build and run

Rust 1.95.0 (`rust-toolchain.toml`), edition 2024.

```bash
cargo test --workspace --locked                                     # Rust only, on our own kernel
tools/pad.sh && node tools/site.mjs && python3 -m http.server -d target/site   # Ludwig 2D and the pad
cargo run -p ludwig-cli -- draft open BOOK.mies                     # a saved book in a window, an agent beside the hand
tools/mac-app.sh                                                    # Ludwig.app in ~/Applications: a double click on a .mies file does the same
tools/mac-app.sh --trial                                            # "Ludwig Trial.app" beside it, for a branch: it keeps nothing where Ludwig does
```

The gates every change passes are in [AGENTS.md](AGENTS.md); OCCT, the MCP server, icons and focused replays in
[DEVELOPMENT.md](DEVELOPMENT.md).

## Layout

2D: `math` → `plane` → `book` → `sketchbook` → `drafting` → `agent` → `mcp` → `cli`, with `ops` and `material` beside, and `paint` begun.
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
- [docs/COMMAND-LINE.md](docs/COMMAND-LINE.md): what can be typed, and what it means.
- [docs/AGENT-MODEL.md](docs/AGENT-MODEL.md): what a drawing means to an agent, and the evidence.
- [docs/AGENT-HOSTS.md](docs/AGENT-HOSTS.md): the agent's tools and the programs that serve them.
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
