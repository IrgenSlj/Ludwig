# Development plan

[Product map](docs/MASTERPLAN.md) · [Rust boundaries](docs/WORKSPACE.md#migration-boundaries) · [Contracts](docs/ARCHITECTURE.md#project-architecture) · [Requests](docs/BACKLOG.md)

**Status (2026-12-23).** Ludwig is one program on one site: Ludwig 2D at the root, the pad in front of it by the key at the
bottom left. The two engines work and follow each other; the review of 2026-12-23 changed no code and found faults and
missing joints, which come first.

- **2D** (`plane`, `drafting`): lines, arcs, ellipses and smooth curves, snapped, cut, combined, dimensioned and placed on
  pages, by hand and by call; out as SVG, PDF and DXF, DXF in.
- **3D** (`kernel`, `engine`): extruded and turned bodies, joined, cut, hollowed, their ends rounded; sections,
  elevations with hidden lines, distances, STEP out. A change of an outline rebuilds only the parts that rest on it.
- **The agent** draws in a saved book or beside the hand in an open window, over MCP or the command line. A proposal shows
  on the drawing and waits for a yes. A local 9B model got four of five tasks right with no wrong save.
- **The pad** has Sketch, Design, Art (A1 to A7) and modes of one's own.
- **Next step: X1.** **Waiting on the owner:** a look at the changes in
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
Measured 2026-12-23: 1,767 tests in 40 s, 30 of them one test (X6).

### 1. Faults

| Step | Fault | Done when |
|---|---|---|
| X1 | No test feeds the whole program odd input. A trial did (`lab/drafts/odd-input/`): random calls of every row on growing books, damaged books, damaged DXF. The files held (204,000 tries, no crash); the calls found X2 and X3 | The test is in `crates/cli/tests`, with a few seconds in every run and minutes in the weekly one, a time limit for each call, and the failing input kept. It fails on X2 and X3 |
| X2 | **Boundary, Area, Hatch and Trim take from 5 seconds to minutes where two curves touch** (two ellipses side by side: 68 s). `Search::part` in `crates/plane/src/hit/free.rs` halves both curves by distance alone, up to 48 deep, so a touch costs thousands of halvings, each with a new nearest-point search | The kept books answer within 50 ms with the touch found, near a touch the search uses direction and bend, and a count of halvings ends in a refusal by name, never in a wait |
| X3 | **A very short line ends the program** in Hatch and LEDs: `plane/src/hit.rs:197` "a segment has length", `plane/src/curve.rs:118` "a segment is longer than its tolerance" | No row makes a segment shorter than the tolerance; where one could come out it is dropped or refused by name. X1 is green with ten times its minutes |
| X4 | After a fault in the solids' module the page keeps calling the broken one (`apps/pad/solid.js`: `follow`, `cut`); `wasm.js` does it right for the region search | A forced fault in the browser check: 3D says so, loads a fresh module and shows the parts again; the drawing is untouched |
| X5 | Saving widens a private drawing's rights, from its owner only to readable by all (`TempFile::stage` in `crates/local/src/saved_file.rs`) | A saved file keeps the rights it had; a new one is its owner's only |
| X6 | One kernel test takes 30 of the suite's 40 s (`seen_round::round_shapes_anywhere_seen`), and Shell can take 13 s on one part | The test is parts that run side by side, few cases each time and all of them weekly (`tests/slow`); the suite is under 15 s. Shell is measured, and is under 1 s or says what it refuses |
| X7 | The page's trap: `edit_paper` asks for a scale, its example gives 50, and then `place_view` refuses the page. A view may be placed off the paper without a word | The example leads to a page that takes a view; a view outside the paper is noted in the proposal |

### 2. Joints: the engines, the agent, the command line and the window

| Step | Gap | Done when |
|---|---|---|
| X8 | The command table is not true: 62 of 66 working commands stand as planned for Ludwig, `PRINT_LOOK` is missing from `ludwig::ROWS` and shares its short name PL with Polyline | A row's state follows from its binding, not from a typed word; a test fails on a missing row or a short name used twice |
| X9 | The book knows 43 kinds of edit, and some no surface can make: nobody can delete a solid but by undo (`DeletePart`), nor use `SetHome` and `Raise`; an agent can't delete, restyle, refill, undo, or hide a page | Rows for them, by hand and by call. **An agent's deletion always waits for a person's yes**, whatever the approval setting; restyling is like any change (V146). A test lists every kind of edit with its row, or the reason it has none |
| O11 | Ludwig's own file has no name of its own: the page saves `sketch.json` | **Ludwig saves `.mies`** (V147, for Ludwig Mies van der Rohe). First the name: page and command line write `.mies` with today's text inside, a double click or a drop opens it, and older `.json` books still open. Then the inside, researched first: one file with a list of its named parts (model, pad book, pictures), where a program keeps the parts it can't read. Today a part of a book that Ludwig doesn't know is dropped without a word (tried 2026-12-23: `draft normalize` returns the book without it): refuse the file or keep the part, before the name changes |
| X10 | The command line can't make a drawing or run one command without a script | `ludwig draft new BOOK` and `ludwig draft call BOOK ROW ARGS`, through the same table, checks and save as MCP |
| X11 | An agent reads 83 KB before it draws (57.7 KB of tools, 25 KB of rows, which are sent twice); 28 KB of it is `measure`, for one row | The five tasks score no worse at under 25 KB; research first (below) |
| X12 | No floor plan from the solids: a door cut out of a wall leaves the drawn plan as it was | **A cut view of its own** (V145): a plan is cut at a chosen height, such as 1.00 m, follows the solids, goes on a page and takes dimensions; the drawn outlines stay. By hand, by call and on the command line |
| X13 | No drawing on a face of a solid: a face's name doesn't last through a change (L6), and `WORK_PLANE` has no binding | A picked face carries a figure, which stays on it when the solid changes; a name that is missing or stands for two blocks the write and says which |
| X14 | Rows without a binding: loft, sweep, grid, level, site, setback, envelope, floors, compare, option, and more | Each is built, planned here with its use, or taken out of the table. Level comes with X12, as a named height |

### 3. The keys and the agent's panel

| Step | Work | Done when |
|---|---|---|
| N3.7f | The order of the keys (V139, V16, V13): exact 2D and 3D from drawings first | The keys a working day uses most are reached first, in both modes; the owner looks |
| N3.7g | The rest of the panel: the chat (O6), the platen (N3), a proposal shown in 3D, where only its words show now | A person asks, sees the change in 2D and 3D, and says yes or no in one place. On another sheet than the open one an agent may propose, naming the sheet, and never write (V104) |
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
- The pad's module is 0.4 % under its guard: raise the guard with a line in the decision when speed holds (V28), no size pass.
- Every check runs on Linux. The tests run once a week on macOS too, the system Ludwig is used on.
- Two random kernel tests (`slanting_bodies_add_up`, `turned_shapes_anywhere`) may rarely fail: `repeat.yml` finds the case,
  and it becomes a fixed test.

## Open research

Each closes with a note in the local lab before its step starts.

1. **Curves that touch** (X2): how a search near a tangency ends quickly and exactly, for ellipses and cubics alike.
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
