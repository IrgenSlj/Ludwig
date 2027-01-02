# Ludwig

**A new tool for architects, designers, artists, builders and makers.**

Ludwig is becoming a complete design and production studio in one window: a sketchbook, exact drawings and solid models of the same thing, from the first pencil line to the page that is issued and, later, the piece that is made.

It is written in Rust, with its own lightweight 2D and 3D kernels. It is a few megabytes, runs natively in the browser, and stands alone on macOS and Linux; Windows is next. It is fully open source, open ended, and open to its users' imagination.

Agents are native to it, through the command line and MCP. And it stays loyal to the hand: to manual use, to mastery, and to what we have learned together, in our muscles and in our minds.

> **A working model, still in testing and development.** It changes with every push and may break, so it is not for real building work yet. Your work stays in your browser: save a file of what you want to keep. More soon.

### [Try it in your browser](https://irgenslj.github.io/Ludwig/)

![Villa Vergon in 3D: a steel house on a grid of four by four, with a green roof, a round patio, a timber deck and a pond](docs/pictures/house.webp)

*Villa Vergon, drawn in Ludwig and included with it: File, Villa Vergon.*

## Sketch on it

![Three sketches over the villa: sun shading drawn on a side of the house, the roof, stair and pond from above, and trees and furniture over the plan](docs/pictures/sketches.webp)

*Three of the sketches that made the villa. Each lies over the live model and leads to the next step of the design.*

Pencils, pens, brushes, markers, chalk, charcoal, watercolour and oil, on papers with a grain. Rules, set squares, templates and a compass lie on the desk. A sketch can lie over a drawing or over the model, or stay a sketch.

## Draw it, build it

![The window in four parts: the villa from above, its floor plan, its south elevation and a section from west to east](docs/pictures/views.webp)

*One model, four views. Plan, elevation and section are worked out from the solids and follow each change.*

- **2D.** Exact lines, arcs, ellipses and smooth curves; snaps, dimensions, hatches, blocks and layers; pages to scale. Out as SVG, PDF or DXF; DXF comes in too.
- **3D.** Solids drawn up, turned, swept, joined, cut, hollowed and rounded, with exact volume and area. Out as STEP.
- **Its picture.** Materials, sun and shadow, kept views and walks through them.
- **The commands you know.** Short names to type, typed distances, Enter, Esc and repeat work as experienced hands expect.

## With an agent, or without

Ludwig works offline and needs no agent. If you want one, it uses the same checked commands as your hand, with the same undo: over MCP, in a saved file or beside you in the open window. There each step waits for your yes, unless you say otherwise.

## Where it is going

Speed first: a large model has to feel as light as a small one. Then the everyday commands, the parts of a building, richer materials and looks, and making: print, laser, and the workshop's machines. The order is in the [plan](PLAN.md).

## Build and run

Rust 1.95.0 and Node.

```bash
tools/pad.sh && node tools/site.mjs && python3 -m http.server -d target/site   # the page, at localhost:8000
cargo run -p ludwig-cli -- draft open BOOK.mies --show                         # a saved drawing in a window, an agent beside the hand
tools/mac-app.sh                                                               # Ludwig.app, on a Mac
cargo test --workspace --locked                                                # the tests
```

More in [DEVELOPMENT.md](DEVELOPMENT.md). What it is for: [PRODUCT](docs/PRODUCT.md). How it is built: [ARCHITECTURE](docs/ARCHITECTURE.md), and by part the [sketchbook](docs/SKETCHBOOK.md), the [2D kernel](docs/PLANE.md), the [3D kernel](docs/KERNEL.md), the [commands](docs/COMMANDS.md), the [command line](docs/COMMAND-LINE.md) and the [agent](docs/AGENT.md). Why it is so: [DECISIONS](docs/DECISIONS.md). The rules for everyone who changes the code, people and agents: [AGENTS](AGENTS.md).

## From the same workshop

- **[Confustudio](https://github.com/IrgenSlj/Confustudio)**: a music studio in the browser. A groovebox, a DJ player and a mixer, built from scratch in Rust.
- **[Agora](https://github.com/IrgenSlj/agora)**: a software factory. It maps, checks and draws large Rust projects, for people and the agents they work with.
- **[June](https://github.com/IrgenSlj/JuneAI)**: a personal assistant that runs on your own computer, and keeps what it knows in files you own.
- **[Confufont](https://github.com/IrgenSlj/Confufont)**: a free typeface that builds letters like buildings, and that you can help draw.

## Licence

Either of [Apache License 2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option. A contribution you submit is licensed under both, without further terms.
