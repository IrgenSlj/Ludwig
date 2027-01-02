# Architecture

How Ludwig is built: what is true, which crate owns what, how a change happens, what the file holds. A crate's public items are its contract; this page has what
no single crate can say. Why it is so: [DECISIONS](DECISIONS.md).

## In one paragraph

A project is one **book**: sheets with drawings and sketches, parts, layers, views, all plain data with lasting ids. One **session** writes it, for the hand and for an agent alike. Everything
else follows the book and can be made again from it: solids, sections, elevations, pictures, pages, files. Rules live in Rust under test; the page forwards input and paints.

## The crates

`crates/plane` is the package `ludwig-plane`, and so on. A crate uses only its own layer or a lower one. The third column has its normal imports in the workspace, "test" those of its tests alone.

| Crate | Layer | Uses | Owns |
|---|---|---|---|
| `math` | 0 | – | Numbers, tolerance, exact predicates, intersections, integrals, angles, the one stable sort |
| `plane` | 0 | math | [The 2D kernel](PLANE.md): curves, snaps, constructions, regions, lettering |
| `paint` | 0 | – | Paint on paper: the papers' grain, a surface of cells, and what a stick leaves on its tooth |
| `ops` | 1 | – | [The command table](COMMANDS.md): ids, names, keys, modes, lifecycle, display settings |
| `geometry` | 1 | math, plane | The contract of a solid kernel (`KernelAdapter`): checked profiles, places, budgets, what made each face |
| `material` | 2 | math | Section hatches and their exact clip; how materials look, and the library of them |
| `kernel` | 2 | geometry, math | [Our solid kernel](KERNEL.md) |
| `geometry-occt` | 2 | geometry | The comparison kernel behind the feature `occt`; tests only |
| `local` | 2 | – | A host on this computer: the loopback server with its token, the file that one writer at a time replaces |
| `llm` | 2 | – | A model's stream: request, events, assembled message. No transport |
| `book` | 3 | material, math, paint, plane | The document: model, codec, edits with history, merge, inspection, the issued page, DXF |
| `qualify` | 3 | geometry; test: kernel | The fixtures' runner and report, and the tests about the repository itself |
| `engine` | 4 | book, geometry, math, plane; test: kernel | The solids of a book's parts, their sections and views, the eye they are seen from. It saves nothing |
| `sketchbook` | 4 | book, material, math, ops, paint, plane | [The session](SKETCHBOOK.md), the book's one writer: gestures, tools, instruments, the scene |
| `drafting` | 5 | book, material, math, ops, plane, sketchbook | The exact commands of 2D and 3D, by hand and by call |
| `agent` | 5 | book, llm, ops, sketchbook; test: drafting | [The agent's port and tools](AGENT.md), proposals, our own loop |
| `mcp` | 6 | agent; test: drafting, sketchbook | The tools over the Model Context Protocol, no I/O |
| `cli` | 6 | nearly all; test: math, plane | The program `ludwig`: saved books, hosts, comparison |
| `sketchbook-web` | 6 | drafting, sketchbook | The page's main module |
| `analysis-web` | 6 | plane; test: math | The page's region search, loaded after the first paint |
| `paint-web` | 6 | paint | The page's chalk, pastel, charcoal and washes, loaded after the first paint |
| `files-web` | 6 | book | The page's files: SVG, PDF, DXF, a laser's jobs, all pages issued as one |
| `solid-web` | 6 | book, engine, kernel; test: math, plane | The page's 3D, loaded when it is first opened |

`crates/qualify/tests/qualify/layering.rs` holds this table; change both together. Three edges matter most:

- `sketchbook` and `paint` never use `drafting`, `kernel` or `engine`, so a sketch pad of its own can still be made from them.
- `book` names no command, session or tool, so an engine, a job or a check reads and issues a book without the pad.
- A kernel's handle or index never leaves its crate. Outside, a shape goes by a name that says what made it.

The page is `apps/pad`: ES modules without a build step or anyone else's code. The first lines of each file say what it is for.

## What is true

| Question | Where it stands | What is made from it |
|---|---|---|
| What did the designer say? | The book: lines, parts with their outline, depth or turn, places, layers, views, notes, properties | Lists, search, selections |
| What is the shape? | The kernel's checked solids and exact curves, at one revision | Sections, measures, names of faces |
| What is on paper? | A placed view of a figure, the page's size and look | Lines, hatches, SVG, PDF, DXF |
| What is being tried? | The session: selection, tool in hand, proposal | Ghosts and previews |

- **A drawing shows the model.** A solid's outline is the model's own; a section, a plan or an elevation is a figure that the engine fills. Taking a drawing away takes away no solid.
- **A line lies in the model:** on the plane of its drawing, or so high over it (`high`, mm towards who looks at it). `section::plane_of` alone says where.
- **A view is said once.** `ludwig_book::views` has each view that nobody has to make: its id, its name, which way it looks and what its drawing
  shows. The session, the engine, the page and a program read it, and no other source names one (`qualify`, `views.rs`).
- **Paper ink is on paper.** It lies in paper mm and never becomes geometry by itself. A sketch lies over a drawing or over the model and never lands on it.
- **Exact stays exact.** Measures, sections and snaps come from curves and checked solids, never from triangles or pixels. What can only be approached says how near it is.

## One change, from either side

1. **Read.** A pick or an agent's reference is resolved against exact geometry, at a revision.
2. **Prepare.** The command runs on a copy. Preview and proposal come from the same result, with everything that would follow: other sheets, solids, dimensions.
3. **Decide.** A gesture is a yes. An agent's step is one by the person's setting.
4. **Commit.** One writer checks the base again and publishes one revision and one step of undo.
5. **Follow.** Solids, sections, dimensions and views are made again, and a line stands anew in the views that show it; what can't follow says so.

What always holds:

- **One writer.** Hand, agent, command line and tests go through the same table, checks and session.
- **All or nothing.** What is refused leaves the book, its revision and its history as they were, and the refusal names the cause and the way on.
- **A stale base is refused,** never merged in silence. Undo makes a new revision; a name is never given twice, and a new one has at most 200 characters.
- **The same input gives the same bits,** natively and on wasm. Records are in a fixed order, so files compare line by line.
- **A result of a revision that has passed is dropped.**

## Names that last

A thing has an id for the life of the project. A path's span keeps its name through Trim, Extend, Fillet and Chamfer, and a cut says which spans went on in another path. A solid's face is named by the line
that made it, and keeps that name through joins and cuts as long as it stays one piece. A dimension keeps the construction of its points and finds them again after each edit. One that can't be found shows UNRESOLVED; one with
two candidates is asked about, never guessed.

## The file

- The optional `part_types` table holds the name, role and sizes in mm of each building type, with its material
  and layer where given. A part can name one by `part_type`. All its places share that reference. The part keeps
  the geometry it was drawn with when the type changes. An untyped book keeps its original form.
- The optional `materials` table holds the project's materials: a name, a kind (which gives the hatch of a cut), a colour, gloss,
  metal and how clear it is. A part, a place of it or a building type names one by its id, or a kind alone, such as `LW-RC`. One
  that something is of can't be removed. A reader that predates the table refuses it by name.
- The optional `recipes` table holds the project's recipes: a name, what it makes, its steps as an agent's call says them, a base point, and its values with
  the numbers that go along. They are data: one from a stranger's file does nothing until it is run, and then only what its rows can. A reader that predates the table refuses it by name.
- The optional `uses` table holds what recipes were run for: the recipe, its values, the drawing, the place, and the ids of the lines, solids and
  drawings that came of it, in their order (`crates/book/src/used.rs`).
- An item has `high` where it says how high it lies: over the plane of its drawing, or over the one through 0,0,0 on a view that every project has.
  Without it, as in an older file, it lies on the drawing's own plane.
- A line is in the file once, on the drawing where it was made. What stands for it in the other views (`line/…`) is never written; a reader makes it.
- A solid's place keeps its plane and, only when reflected, `"mirrored":true`. Its local axes are then −u, v and u × v.
  The part, its profile and its cutters are shared by all its places. A reader that predates the field refuses it by name.
- **`.mies`** is a zip of stored parts: `mimetype`, `manifest.json` (its version, the oldest version that may read it, and each part's name, type, size and SHA-256), `book.json`, then the others by name: `media/<SHA-256>` for a picture, and what a program adds. An unknown part
  is kept when the file is saved, save one under `cache/`. In a packed file (version 2, `ludwig draft pack`) each part but the first two is packed where that is smaller. A part that differs from its line in the list refuses the file.
- **A book is read whole or not at all.** An unknown field is refused with its place, for the next save would lose it. An older file is read, and written back unchanged where nothing changed.
- **Saving.** A program stages the new bytes, checks its base under the file's lock, replaces the file in one step and syncs the folder. The browser keeps its own versions in its database, and of two tabs on one book the first to save has it.

## Precision

- Millimetres in `f64`, within ±10 km of a local origin; a place on the earth is a record beside it. Resolution 1e-6 mm.
- The aperture on screen, the tolerance of the model and the scale of a print are three different numbers. A tolerance is handed to each decision; there is no global one.
- `f32` only on the way to the screen, after a local origin is taken off. Where a painter needs short lines they stay within 0.5 px of the curve.
- Only a number that is shown is rounded.

## Other programs' files

One adapter for each format, at the edge, never part of the document. It states its units, names the subset it is tested for, and says what was kept, changed, approximated and lost. Each export is
opened again by an independent reader in a test. DXF goes both ways, SVG and PDF and STEP go out.

## Rules for crates

- Start with a module. A crate comes when it guards an edge of the table or another program needs it.
- `math` is the one place for numbers: sines, roots and sorts go through it, so that results are the same on every computer.
- Unsafe code is denied, but for the comparison bridge and the wasm exports. No panic on what a person or a file can cause: typed errors that name the thing.
- Every crate passes its tests alone. The default build needs no native library.
- `Cargo.toml` names a crate's layer. A source file stays under about 600 lines.
- **Dependencies** are rare and the owner's yes comes first: purpose, licence, cost in build and size, and what writing it ourselves would take. `deny.toml` has the licences we accept. No crate for product logic: kernels, tools, pages, protocols
  and painters are our own.
