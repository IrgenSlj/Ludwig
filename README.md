# Ludwig

Ludwig is a precision modelling program for architects, engineers, designers and makers: a sketchbook, exact drawings and solids in one window. It runs in the browser, on a computer, a tablet or a phone; the exact work is done in Rust.

**[Try it](https://irgenslj.github.io/Ludwig/)**. This is a preview for testing, not for real building work. It changes with every push and may break. Your work stays in your browser, so save a file of what you want to keep.

![Villa Vergon in 3D: a steel house on a grid of four by four, with a green roof, a round patio, a timber deck and a pond](docs/pictures/house.webp)

- **Sketch.** Pencils, pens, brushes and markers on paper, with rules, set squares, templates and a compass that lie on the desk. Sketch over a drawing or over the model.
- **2D.** Exact lines, arcs, ellipses and smooth curves; dimensions, hatches, blocks and layers; pages to scale, out as SVG, PDF or DXF. DXF files come in too.
- **3D.** Solids drawn up, turned, swept, joined, cut, hollowed and rounded by our own kernel, with exact volume and area. Plans, sections and elevations are worked out from them and follow each change. They leave as STEP.
- **An agent, if you want one.** It uses the same checked commands as the hand, over MCP, in a saved file or beside you in the open window. There each step waits for your yes, unless you say otherwise.

![The window in four parts: the villa from above, its floor plan, its south elevation and a section from west to east](docs/pictures/views.webp)

*One model, four views. The villa comes with Ludwig: File, Villa Vergon.*

## Build and run

Rust 1.95.0 and Node.

```bash
tools/pad.sh && node tools/site.mjs && python3 -m http.server -d target/site   # the page, at localhost:8000
cargo run -p ludwig-cli -- draft open BOOK.mies                                # a saved book in a window, an agent beside the hand
cargo test --workspace --locked                                                # the tests
```

More in [DEVELOPMENT.md](DEVELOPMENT.md).

## Where things are

- [PLAN.md](PLAN.md): where it stands and the one list of open work.
- [docs/PRODUCT.md](docs/PRODUCT.md): what it is for. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): what is always true, and the crates.
- By part: [sketchbook](docs/SKETCHBOOK.md), [2D kernel](docs/PLANE.md), [3D kernel](docs/KERNEL.md), [commands](docs/COMMANDS.md), [command line](docs/COMMAND-LINE.md), [agent](docs/AGENT.md).
- [docs/DECISIONS.md](docs/DECISIONS.md): what was decided, and why.
- [AGENTS.md](AGENTS.md): the rules for everyone who changes the code, people and agents.

## Licence

Either of [Apache License 2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option. A contribution you submit is licensed under both, without further terms.
