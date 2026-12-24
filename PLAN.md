# Development plan

[Product map](docs/MASTERPLAN.md) · [Rust boundaries](docs/WORKSPACE.md#migration-boundaries) · [Contracts](docs/ARCHITECTURE.md#project-architecture) · [Requests](docs/BACKLOG.md)

**Status (2026-12-23).** Ludwig is one program on one site: Ludwig 2D at the root, the pad in front of it by the key at the
bottom left. The two engines work and follow each other. The faults the review of 2026-12-23 found are mended; its missing
joints come first now.

- **2D** (`plane`, `drafting`): lines, arcs, ellipses and smooth curves, snapped, cut, combined, dimensioned and placed on
  pages, by hand and by call; out as SVG, PDF and DXF, DXF in.
- **3D** (`kernel`, `engine`): extruded and turned bodies, joined, cut, hollowed, their ends rounded; sections,
  elevations with hidden lines, distances, STEP out. A change of an outline rebuilds only the parts that rest on it.
- **The agent** draws in a saved book or beside the hand in an open window, over MCP or the command line. A proposal shows
  on the drawing and waits for a yes. A local 9B model got four of five tasks right with no wrong save.
- **The pad** has Sketch, Design, Art (A1 to A7) and modes of one's own.
- **Next step: T1**, the command line; then FH1, the showpiece, with FH4 and FH5. **Waiting on the owner:** a look at the changes in
  [BACKLOG](docs/BACKLOG.md#waiting-on-the-owner). None of them holds the next step.

Finished steps and their receipts are in git (this file at `e2af387`), the ledger and [PLANE](docs/PLANE.md#reviews).

## Now and next

This queue is the one order of work, and the one place for a step's state. The owner's order (V144, 2026-12-23): the faults, then
the joints between 2D, 3D, the agent and the command line, then the order of the keys, then more Art.

**Each step.** Its exit only; types and the test first; one crate at a time; the diff reviewed; a three-line receipt (step,
exit, commit). A geometry step writes its exact invariants first: input order and reversal equal to the bit, Euler's count,
closed-form areas. A fix starts with a failing regression in the owning crate. A step that waits on the owner never holds
the next one. A step that reaches a client says what to try on the test site, checked on the published build. A finished
step leaves this file; its receipt is the commit.

**Checks.** The full checks run on the commit in the background while the next part is written; the push waits for green.
Measured 2026-12-23 while other builds ran: 1,776 tests in 70 s; measure again on a quiet machine.

### 1. Faults

Those of the review (X1 to X7) are mended. `crates/cli/tests/cli/odd_input.rs` now feeds the whole program random calls,
damaged books and damaged DXF, some in every run and 400,000 in the nightly one; what it finds comes here first.

| Step | Fault | Done when |
|---|---|---|
| X17 | Area and Hatch on many outlines that all overlap are slow: 34 ellipses over each other take 2 s in release, 26,000 parts, and each asks five times for the nearest point | Under 0.3 s: a part that is halved keeps the two looks of its parent that it shares, and the count of asks is in a test |
| X18 | Two free curves of which one folds back close to itself take long to meet: the worst of 20,000 random pairs 0.38 s in release, 0.18 s before the missed meetings were mended; the middle one 0.6 ms | The worst under 0.05 s with the same meetings, both ways round: ask nearest only on the lengths that are near |

### 1b. The command line, the shortcuts and the AI window (V150)

Ahead of the joints, as the owner asked for it while testing. Functions first; the look is designed once they are there. One
table owns a command's name, short name, key and options: neither window keeps a list of its own.

| Step | Work | Done when |
|---|---|---|
| T1 | **The command line's window:** a key with `>_` at the bottom right in 2D and 3D, off in Sketch and Art but for a setting. A small floating window as the layers' is, which stays until its key is pressed. Names and short names run by Enter; Enter on an empty line runs the last command again; Esc cancels. While it is open, letters go to it and the one-key shortcuts rest; chords such as undo work in both. Space works as Enter; closed at the first start, then as it was left (owner, 2026-12-24) | Every command a hand can start starts by its typed name and its short name; a wrong word says what is near; the hand and the line take turns inside one command |
| T2 | **A command talks back:** the line says what it wants next, and its options with their values, such as Fillet's radius and whether Mirror keeps the original; an option is typed by its short name or clicked, and starts as it was last chosen (owner) | The options come from the command's own fields; a test fails on a field with no option or reason |
| T3 | **Typed places and lengths:** `3000`, `500,200`, `@500,200`, a length and an angle | The same drawing by hand, by line and by call is the same to the bit |
| T4 | **Shortcuts in two states:** with the line closed one key acts at once, by mode and program | A row owns its key and its modes; a test refuses one key twice in a mode; the keys on the screen follow the state |
| T5 | **The AI window:** a key above the line's, an old computer with a keyboard; a floating window at the right, about a quarter wide and as high as the screen, full width on a phone. Tabs No AI (the start), Local model, MCP. It takes in the panel of proposals | With No AI nothing is loaded, asked or sent, and a test counts the requests; MCP shows whether a program is connected and its proposals, with yes, no and a word back |
| T6 | **The local model's tab:** a person chats, through the loop that `ludwig draft open` and `draft agent` have. The public page says in one line that it has no such process | A question changes the drawing after a yes, with a model on this computer. Hosted services come after the owner says T5 and T6 work |

### 2. Joints: the engines, the agent, the command line and the window

| Step | Gap | Done when |
|---|---|---|
| X9 | The book knows 43 kinds of edit, and some no surface can make: nobody can delete a solid but by undo (`DeletePart`), nor use `SetHome` and `Raise`; an agent can't delete, restyle, refill, undo, or hide a page | Rows for them, by hand and by call. **An agent's deletion always waits for a person's yes**, whatever the approval setting; restyling is like any change (V146). A test lists every kind of edit with its row, or the reason it has none |
| O11 | Ludwig's own file has no name of its own: the page saves `sketch.json` | **Ludwig saves `.mies`** (V147, for Ludwig Mies van der Rohe). First the name: page and command line write `.mies` with today's text inside, a double click or a drop opens it, and older `.json` books still open. Then the inside, researched first: one file with a list of its named parts (model, pad book, pictures), where a program keeps the parts it can't read. Today a part of a book that Ludwig doesn't know is dropped without a word (tried 2026-12-23: `draft normalize` returns the book without it): refuse the file or keep the part, before the name changes |
| FH1 | Nothing shows all of Ludwig in one project, and each test makes its own small shapes | **The showpiece is the Farnsworth House** (Ludwig Mies van der Rohe, 1951), faithful first, a variation later (V148), as a book that opens from the start screen. Its measured survey is public domain, and its sizes are in [the fixture](fixtures/modeling/farnsworth-house.md). It is built only through the command table, by a script kept with the tests, in chapters: steel, floors, glass, core, stairs, then plan, section, elevations and an issued page. Each chapter is a test of its own, which names the commands it proves. It opens outside, looking over the terrace (owner). What the house needs and Ludwig can't do yet becomes a step here. Each new ability that suits it is added to it, and a test opens it, compares its sizes and volumes, and times it |
| FH4 | A solid can't be seen through, so the glass house looks closed | A part has a see-through look, told from its material, in 3D and in the drawings; the exact solid stays the same |
| FH5 | One call takes 16 KiB, so the house's 392 paving stones need 14 calls | Array takes a solid's places, by hand and by call |
| FH6 | Nobody sees what Ludwig can do without drawing it themselves (V151) | The house's chapters play in the page one command at a time, each shown in the command line; a person stops anywhere and draws on. An agent reads the same chapters as its worked example, and has tasks from them with a known answer, such as the terrace, scored by their sizes and kept as a number |
| FH7 | The long tests grew one by one, each with shapes of its own (V151) | Those that walk through many commands are rebuilt on the house's chapters. An old one goes only after a fault put in on purpose, which it finds, is found by the new one too. The small tests stay: they say what broke, where a house's test says only that the house did |
| X10 | The command line can't make a drawing or run one command without a script | `ludwig draft new BOOK` and `ludwig draft call BOOK ROW ARGS`, through the same table, checks and save as MCP |
| X11 | An agent reads 83 KB before it draws (57.7 KB of tools, 25 KB of rows, which are sent twice); 28 KB of it is `measure`, for one row | The five tasks score no worse at under 25 KB; research first (below) |
| X12 | No floor plan from the solids: a door cut out of a wall leaves the drawn plan as it was | **A cut view of its own** (V145): a plan is cut at a chosen height, such as 1.00 m, follows the solids, goes on a page and takes dimensions; the drawn outlines stay. By hand, by call and on the command line |
| X13 | No drawing on a face of a solid: a face's name doesn't last through a change (L6), and `WORK_PLANE` has no binding | A picked face carries a figure, which stays on it when the solid changes; a name that is missing or stands for two blocks the write and says which |
| X14 | Rows without a binding: loft, sweep, grid, level, site, setback, envelope, floors, compare, option, and more | Each is built, planned here with its use, or taken out of the table. Level comes with X12, as a named height |

### 3. The keys and the agent's panel

| Step | Work | Done when |
|---|---|---|
| N3.7f | The order of the keys (V139, V16, V13): exact 2D and 3D from drawings first | The keys a working day uses most are reached first, in both modes; the owner looks |
| N3.7g | The rest of the panel: the chat is T6 now; a proposal shown in 3D, where only its words show now | A person asks, sees the change in 2D and 3D, and says yes or no in one place. On another sheet than the open one an agent may propose, naming the sheet, and never write (V104) |
| D1d | Any language: a person's own fonts (V102). Designed: a font only fills in labels our lettering can't write | A font file read by our own code, the outlines of the letters used kept in the book, a list to add and remove fonts. A font that forbids embedding is refused by name |
| O4 | Drawing sets: the shared plot (O4a), Ludwig's views to trace in the pad (P4, V45) | Pinned plans, sections and elevations are issued as a set; a revision is checked across it; the same job gives the same files twice |
| R5b | The agent guesses a family from two or three drawn sizes (V111) | One block with values and types, checked as any family |

### 4. ART (V131, V135), after the owner's tests of A1 to A7

The exact Art tools stay in the drafting module (V142). Where a tool has a real thing to hold, it shows on the desk.

| Step | Tool | Rests on |
|---|---|---|
| A8 | Chalk, pastel, charcoal: (b) as strokes in the book, (c) in the page, (d) on a print | (a), the surface and the sticks, is the crate `paint`; the start of (b) is in the local lab |
| A9 | Spray can and stencils: distance, tilt, speed, drips | A8; A2's cut shapes |
| A10 | Brushes we generate, with ink | a tuft of bristles; first a check that no patent claim covers it |
| A11 | Ink wash and coffee, with a cup that leaves its ring | water in paper; A7's speed measured in a browser and on a phone |
| A12 | Watercolour, with the palette and its empty wells | A11; pigments that mix as paint does |
| A13 | Oil, acrylic, palette knife | thickness with light on it |

### Later

- **K6**, geometry the kernel lacks: sweeps along a path, lofts, free surfaces, reading STEP, edges other than round one
  end. Each comes with its first use ([KERNEL](docs/KERNEL.md#operations-and-queries-by-stage)).
- **U7**, optional clean-up and meaning (V57): rough intent is kept, and the agent can be off.
- Pad media and paper (S6.4 onward), cell patterns (material M2), standalone export.

## Engineering, when a step opens the code

- Text cut by byte position (`string_slice`, 18 places: `book` 9, `cli` 5): each that can meet outside text takes `get`.
- `engine::solids::follow` looks parts up in a list for every part; fine at 400 walls (20 ms an edit), measure at 4,000.
- Seven functions are over the length limit; the first are `kernel/src/eased.rs:420`, `plane/src/graph/faces.rs:28` and
  `book/src/edit/change.rs:213`.
- Nobody uses `DEFAULT_BACKEND` (cli), `vec::max_abs` (math) or `Pad::aids_mut` (sketchbook).
- 57 test files define their own `p(x, y)`: one test helper a crate, as `drafting` and `kernel` have in `rig`.
- Every check runs on Linux. The tests run once a week on macOS too, the system Ludwig is used on.
- Two random kernel tests (`slanting_bodies_add_up`, `turned_shapes_anywhere`) may rarely fail: `repeat.yml` finds the case,
  and it becomes a fixed test.

## Open research

Each closes with a note in the local lab before its step starts.

1. **Many outlines at once** (X17): how the areas of some hundred overlapping curves are found without asking for each nearest point five times.
2. **Names that last** (X13): what a face is called after a cut splits it or a join swallows it, and what is asked of the person.
3. **What an agent must read first** (X11): schemas a row at a time, or groups of rows; scored on the five tasks with a small model.
4. **Plans from solids** (X12): what is cut, seen below and seen above, and how levels name the heights.
5. **Exchange with other programs** (K6, IFC): which building files a studio is sent most, before any reader is written.
6. **Free surfaces**: whether a use in a studio's year needs them at all.

## Milestones beyond the queue

1. **The comparison kernel.** OCCT passes 139 of 139 checks on one Mac and stays an independent check outside the product.
   Open: losses on a second round trip through another program, the numbers repeated on a second machine, a baseline with
   times and peak memory.
2. **The offline desktop.** A download opens a DXF, models a part, saves and reopens it without a network, and issues STEP and a
   dimensioned PDF, checked in independent programs on clean machines.
3. **Construction workflows.** IFC models linked, their names kept across revisions, issues as BCF; tried with a work preparer.
4. **The paid service.** One pinned job runs twice offline with the same result, then in an isolated worker, under
   [publication and recovery](docs/ARCHITECTURE.md#headless-jobs-and-publication) and the
   [Studio review](docs/PROCESS.md#studio-records). Repeat use comes before growth.
