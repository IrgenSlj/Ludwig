# Development plan

[Product map](docs/MASTERPLAN.md) · [Rust boundaries](docs/WORKSPACE.md#migration-boundaries) · [Contracts](docs/ARCHITECTURE.md#project-architecture) · [Requests](docs/BACKLOG.md)

**Status (2026-12-24).** Ludwig is one program on one site: Ludwig 2D at the root, the pad in front of it by the key at the
bottom left. The two engines work and follow each other. The faults the review of 2026-12-23 found are mended; seven
groups of features get one core each now.

- **2D** (`plane`, `drafting`): lines, arcs, ellipses and smooth curves, snapped, cut, combined, dimensioned and placed on
  pages, by hand and by call; out as SVG, PDF and DXF, DXF in.
- **3D** (`kernel`, `engine`): extruded and turned bodies, joined, cut, hollowed, their ends rounded; sections,
  floor plans, elevations with hidden lines, distances, STEP out. A change of an outline rebuilds only the parts that rest on it.
- **The agent** draws in a saved book or beside the hand in an open window, over MCP or the command line. A proposal shows
  on the drawing and waits for a yes. A local 9B model got four of five tasks right with no wrong save.
- **The pad** has Sketch, Design, Art (A1 to A7) and modes of one's own.
- **Next step: G1**, views with one core. The command line and the one-key shortcuts by mode are in (`docs/COMMANDS.md`). **Waiting on the owner:** a look at
  the changes in [BACKLOG](docs/BACKLOG.md#waiting-on-the-owner). None of them holds the next step.

Finished steps and their receipts are in git (this file at `e2af387`), the ledger and [PLANE](docs/PLANE.md#reviews).

## Now and next

This queue is the one order of work, and the one place for a step's state. The owner's order (V155, 2026-12-24): the seven groups, then the faults and
joints that are left, the order of the keys, and more Art last.

**Each step.** Its exit only; types and the test first; one crate at a time; the diff reviewed; a three-line receipt (step,
exit, commit). A geometry step writes its exact invariants first: input order and reversal equal to the bit, Euler's count,
closed-form areas. A fix starts with a failing regression in the owning crate. A step that waits on the owner never holds
the next one. A step that reaches a client says what to try on the test site, checked on the published build. A finished
step leaves this file; its receipt is the commit.

**Checks.** The full checks run on the commit in the background while the next part is written; the push waits for green.
Measured 2026-12-23 while other builds ran: 1,776 tests in 70 s; measure again on a quiet machine.

### 1. Seven groups, each with one core (V155)

The owner's order of 2026-12-24. An outside test of every tool, then a whole house (the Villa Savoye, `crates/cli/tests/house/villa.rs`), found the
two kernels exact and the features round them grown side by side. So its some fifty comments are mended inside seven groups, and each group gets one
shared core first. The kernels grow; they are not written anew. The comments, and where each group's code lies, are in the local lab: `lab/drafts/groups/`.

**The method, the same for each group.** (1) What it does today is held by tests, on the Farnsworth House and the villa. (2) The core is built in the
lowest module that fits, with fast tests. (3) One feature moves to it and comes out equal. (4) The others move and the old code goes. (5) One test keeps
the old way from coming back. (6) Then the group's comments are mended, it is published, and the owner hears what to look at. Moving code and changing
what it does never share a commit. If the third is worse or slower, stop and keep the old. The receipt adds three numbers: the files a new command
touches (29 for the floor plan; under 12 is the goal), the tests' time, the lines gone.

| Group | Now | Done when |
|---|---|---|
| G1 Views | Section, elevation and floor plan are three kinds, told apart by yes or no questions | A view is a camera, a cut and a look, in one record. A section shows what lies beyond its cut; hidden lines are off, with a switch in the view; sheets stand in the list of views, a view opens fitted, a new sheet starts at 0, 0. Then VC1; views lay themselves out on a sheet; and FH1 gets its floor plan, section, elevations and issued page |
| G2 Data | A part has a name, one of twelve kinds and free properties; no material, no layer; a material is only a hatch. Its places are a list without names: take one out and the next takes its number | First each place gets a name that lasts. Then one small record: name, number, kind, material, layer, level, properties; said once for all places, and a place says only what differs. A number knows what it measures (this turns K2e's "a unit is said in the name", whose reason to reverse has come). Size, area, volume and count come from the shape and are never typed; the level is offered from the height. One question, such as "all concrete columns on level 1", serves looks, hatches, lists, print looks, checks and the agent. Cuts filled by material; then FH4 and VC2 |
| G3 Sizes | Exact lines and dimensions keep the screen's zoom they were drawn at; start values are 10 mm | Exact drawing is in mm on paper, start values follow the drawing's scale; Sketch keeps its feel. Old books open as they were |
| G4 Commands | One new command touched 29 files | A command says once what it needs, does and answers; the hand, the command line, the agent and the help are made from that. X9, X10, X11 and FH5; many steps in one call, all or nothing; orbit, fit and new sheet as commands; words offered while typing. An agent opens any view freely; a change on a sheet that is not open waits for a yes, a deletion always does. Then T5 and T6 |
| G5 Hand tools | 39 exact tools run steps of their own; the reach is 10 px in some, 6 or 4 in others | A tool lists its steps; one part picks, hints, takes numbers and says what happened, with a finger's own reach. Three tools move first and are compared, then the other 36 are decided on. Tried by touch on a tablet and a phone, where nothing rests on a pen or on hovering |
| G6 Inside | Three pieces of code say what lies inside an outline | `plane` answers for every exact shape. Extrude names its holes; a hatch on a ring with faces that share its edge works |
| G7 Curves | One arc is described in at least four ways between 2D and 3D | In one. This opens X13, X14's loft and sweep, and K6 |

G1 to G3 change the file, so they come before the inside of `.mies` (O11). After G7 come the small comments that are left, then sections 2 to 5 in order.

**The steps the groups take in:**

| Step | Work or gap | Done when |
|---|---|---|
| VC1 | A view of the model is a camera, but a section, an elevation and a floor plan are drawn again whole after each change: 370 to 400 ms each on the house (V152) | Four views, such as plan, perspective, section and elevation, follow a change together. The solids' own picture shows it at once, cut where the view cuts; the exact lines follow, only for the parts that changed and the views in sight first. Measured on the house |
| FH4 | A solid can't be seen through, so the glass house looks closed | A part has a see-through look, told from its material, in 3D and in the drawings; the exact solid stays the same |
| VC2 | 3D has one look (V153) | A view takes a named look from the same record as a page's print look: faces, see-through, lines and their widths, hidden lines, shade on the ground. Paper, ink and soft colours. **The owner's answers (2026-12-24):** the edges first, and one switch that adds the drawn figures in their place; the first looks are white, see-through, lines only and by element; "by element" goes by any label: kind, material, layer or a property. FH4 is its see-through part |
| X9 | The book knows 43 kinds of edit, and some no surface can make: nobody can delete a solid but by undo (`DeletePart`), nor use `SetHome` and `Raise`; an agent can't delete, restyle, refill, undo, or hide a page | Rows for them, by hand and by call. **An agent's deletion always waits for a person's yes**, whatever the approval setting; restyling is like any change (V146). A test lists every kind of edit with its row, or the reason it has none. The other way round, nine fields that only a call can set get a way by hand, such as a part's name (`MISSING` in `crates/drafting/tests/drafting/options.rs`) |
| X10 | The command line can't make a drawing or run one command without a script | `ludwig draft new BOOK` and `ludwig draft call BOOK ROW ARGS`, through the same table, checks and save as MCP |
| X11 | An agent reads 83 KB before it draws (57.7 KB of tools, 25 KB of rows, which are sent twice); 28 KB of it is `measure`, for one row | The five tasks score no worse at under 25 KB; research first (below) |
| FH5 | An agent can't lay the house's 392 paving stones in one call: the call is small, but the record that answers it names every place and may take 16 KiB | Array takes a solid's places, by hand and by call; a record says how many places there are, and the house is built through the agent's own port |
| T5 | **The AI window:** a key above the line's, an old computer with a keyboard; a floating window at the right, about a quarter wide and as high as the screen, full width on a phone. Tabs No AI (the start), Local model, MCP. It takes in the panel of proposals | With No AI nothing is loaded, asked or sent, and a test counts the requests; MCP shows whether a program is connected and its proposals, with yes, no and a word back |
| T6 | **The local model's tab:** a person chats, through the loop that `ludwig draft open` and `draft agent` have. The public page says in one line that it has no such process | A question changes the drawing after a yes, with a model on this computer. Hosted services come after the owner says T5 and T6 work |

### 2. Faults

Those of the review (X1 to X7) are mended. `crates/cli/tests/cli/odd_input.rs` now feeds the whole program random calls,
damaged books and damaged DXF, some in every run and 400,000 in the nightly one; what it finds comes here first.

| Step | Fault | Done when |
|---|---|---|
| X17 | Area and Hatch on many outlines that all overlap are slow: 34 ellipses over each other take 2 s in release, 26,000 parts, and each asks five times for the nearest point | Under 0.3 s: a part that is halved keeps the two looks of its parent that it shares, and the count of asks is in a test |
| X18 | Two free curves of which one folds back close to itself take long to meet: the worst of 20,000 random pairs 0.38 s in release, 0.18 s before the missed meetings were mended; the middle one 0.6 ms | The worst under 0.05 s with the same meetings, both ways round: ask nearest only on the lengths that are near |
| X19 | A join is refused where a piece is too narrow to tell its side: a box's corner 4 millionths of a mm outside a pin (`31ece262`) | The piece takes its side from its neighbours: over an edge of its own body that lies off the other body, the side stays, and all neighbours agree or it is refused. `a_corner_a_hair_off_a_pin_is_refused_by_name` becomes a join, and the random test accepts no such refusal. Not urgent |

### 3. Joints: the engines, the agent, the command line and the window

| Step | Gap | Done when |
|---|---|---|
| O11 | Ludwig's own file has no name of its own: the page saves `sketch.json` | **Ludwig saves `.mies`** (V147, for Ludwig Mies van der Rohe). First the name: page and command line write `.mies` with today's text inside, a double click or a drop opens it, and older `.json` books still open. Then the inside, researched first: one file with a list of its named parts (model, pad book, pictures), where a program keeps the parts it can't read. Today a part of a book that Ludwig doesn't know is dropped without a word (tried 2026-12-23: `draft normalize` returns the book without it): refuse the file or keep the part, before the name changes |
| FH1 | Nothing shows all of Ludwig in one project, and each test makes its own small shapes | **The showpiece is the Farnsworth House** (Ludwig Mies van der Rohe, 1951), faithful first, a variation later (V148), as a book that opens from the file panel at an address of its own. Its measured survey is public domain, and its sizes are in [the fixture](fixtures/modeling/farnsworth-house.md). It is built only through the command table, by a script kept with the tests, in chapters. Built: steel, floors, glass, core, stairs, the view it opens on, and its drawings on an issued A1 sheet. Each chapter is a test of its own, which names the commands it proves. It opens outside, looking over the terrace (owner). What the house needs and Ludwig can't do yet becomes a step here. Each new ability that suits it is added to it, and a test opens it, compares its sizes and volumes, and times it |
| FH6 | Nobody sees what Ludwig can do without drawing it themselves (V151) | The house's chapters play in the page one command at a time, each shown in the command line; a person stops anywhere and draws on. An agent reads the same chapters as its worked example, and has tasks from them with a known answer, such as the terrace, scored by their sizes and kept as a number |
| FH7 | The long tests grew one by one, each with shapes of its own (V151) | Those that walk through many commands are rebuilt on the house's chapters. An old one goes only after a fault put in on purpose, which it finds, is found by the new one too. The small tests stay: they say what broke, where a house's test says only that the house did |
| X13 | No drawing on a face of a solid: a face's name doesn't last through a change (L6), and `WORK_PLANE` has no binding | A picked face carries a figure, which stays on it when the solid changes; a name that is missing or stands for two blocks the write and says which |
| X14 | Rows without a binding: loft, sweep, grid, level, site, setback, envelope, floors, compare, option, and more | Each is built, planned here with its use, or taken out of the table. Level is a named height, which a floor plan could be cut at |

### 4. The keys and the agent's panel

| Step | Work | Done when |
|---|---|---|
| N3.7f | The order of the keys (V139, V16, V13): exact 2D and 3D from drawings first | The keys a working day uses most are reached first, in both modes; the owner looks |
| N3.7g | The rest of the panel: the chat is T6 now; a proposal shown in 3D, where only its words show now | A person asks, sees the change in 2D and 3D, and says yes or no in one place. On another sheet than the open one an agent may propose, naming the sheet, and never write (V104) |
| D1d | Any language: a person's own fonts (V102). Designed: a font only fills in labels our lettering can't write | A font file read by our own code, the outlines of the letters used kept in the book, a list to add and remove fonts. A font that forbids embedding is refused by name |
| O4 | Drawing sets: the shared plot (O4a), Ludwig's views to trace in the pad (P4, V45) | Pinned plans, sections and elevations are issued as a set; a revision is checked across it; the same job gives the same files twice |
| R5b | The agent guesses a family from two or three drawn sizes (V111) | One block with values and types, checked as any family |

### 5. ART (V131, V135), after the owner's tests of A1 to A7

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
  and it becomes a fixed test. `a_corner_a_hair_off_a_pin_is_refused_by_name` came that way: a join there could be made, not refused.

## Open research

Each closes with a note in the local lab before its step starts.

1. **Many outlines at once** (X17): how the areas of some hundred overlapping curves are found without asking for each nearest point five times.
2. **Names that last** (X13): what a face is called after a cut splits it or a join swallows it, and what is asked of the person.
3. **What an agent must read first** (X11): schemas a row at a time, or groups of rows; scored on the five tasks with a small model.
4. **Plans from solids**: what is seen above the cut, and how levels name the heights (X14).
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
