# Development plan

[Product map](docs/MASTERPLAN.md) · [Rust boundaries](docs/WORKSPACE.md#migration-boundaries) · [Contracts](docs/ARCHITECTURE.md#project-architecture) · [Requests](docs/BACKLOG.md)

**Status (2026-12-24).** Ludwig is one program on one site: Ludwig 2D at the root, the pad in front of it by the key at the
bottom left. The two engines work and follow each other. The faults the review of 2026-12-23 found are mended, and seven
groups of features have one core each.

- **2D** (`plane`, `drafting`): lines, arcs, ellipses and smooth curves, snapped, cut, combined, dimensioned and placed on
  pages, by hand and by call; out as SVG, PDF and DXF, DXF in.
- **3D** (`kernel`, `engine`): extruded and turned bodies, joined, cut, hollowed, their ends rounded; sections,
  floor plans, elevations with hidden lines, distances, STEP out. A change of an outline rebuilds only the parts that rest on it.
- **The agent** draws in a saved book or beside the hand in an open window, over MCP or the command line. A proposal shows
  on the drawing and waits for a yes. A local 9B model got four of five tasks right with no wrong save.
- **The pad** has Sketch, Design, Art (A1 to A7) and modes of one's own.
- **Next step: OC11g**, small models: a model that thinks too long is what fails most, so its loop comes before the words (OC11c), which are written and are judged in it. The hand and the agent take turns (owner, 2026-12-25, V214): OC11g with OC11c and N3.8h, the keys beside a tool (OC4),
  pointing (OC17a), pop-ups (OC8), OC11b, OC9. After every third step the owner looks at five changes. The command line (OC14), the zoom keys (OC5), OC1 (no drawing is lost), the bar (OC15a), the three keys (N3.8b), what an
  agent sees (OC11a), short help (OC11e), one call to draw (OC11f), solids moved and copied (OC10a) and the live view (OC16a) are built; the owner looks. The owner's comments (OC1 to OC16) come first; the faults X21 and X22,
  which can turn a full check red by chance, go between them, then FH6's last part.
- **Waiting on the owner:** a look at the changes in [BACKLOG](docs/BACKLOG.md#waiting-on-the-owner). None of them holds the next step.

Finished steps and their receipts are in git (this file at `e2af387`), the ledger and [PLANE](docs/PLANE.md#reviews).

## Now and next

This queue is the one order of work, and the one place for a step's state. The owner's order (2026-12-24): their comments from the test
first, then faults, the joints, the order of the keys, and more Art last (V155). The seven groups that came first are done; their
receipts are in the [decisions](docs/DECISIONS.md).

**Each step.** Its exit only; types and the test first; one crate at a time; the diff reviewed; a three-line receipt (step,
exit, commit). A geometry step writes its exact invariants first: input order and reversal equal to the bit, Euler's count,
closed-form areas. A fix starts with a failing regression in the owning crate. Moving code and changing what it does never share a
commit; where the moved one is worse or slower, the old one stays. A step that waits on the owner never holds the next one. A step
that reaches a client says what to try on the test site, checked on the published build. A finished step leaves this file; its
receipt is the commit.

**Checks.** Format and clippy first, as they take seconds. The full checks then run on the commit, in a copy of their own, while the next part
is written; the push waits for green.
About ten minutes in all, 2,040 tests of the workspace in 103 s of it (2026-12-24, other programs running).

### The owner's comments (V175 to V203), in this order

A new comment gets its row at once. One is built at a time, pushed and shown before the next. Shown means: a line with the
link and one thing to try, and every third step the five oldest or weightiest looks of BACKLOG are walked through together. A step
starts with what the person will press, on the page, then what lies under it (V203).

| Step | Work | Done when |
|---|---|---|
| OC1 | Built 2026-12-24: no drawing is lost. Beside an agent the window names the right sheet. A second window has the step just made, for the first one saves before the drawing is handed on. In a program's window another file, or the house, opens in a window of its own | A window opened right after a step has that step; an included house opens beside the drawing and never in its file |
| OC15a | Built 2026-12-24: a bar between two points in space, and through a row of points (V195): the first of the shapes along a path, which needs nothing new of the kernel. Its profile is an outline, or round, or a tube by radius and wall. A rough leaning tower with two spirals stands on it, in short straight pieces (V196) | A bar at any slant has its profile's area times its length; the tower opens, turns, and is cut in a plan and an elevation |
| OC14 | Built 2026-12-25: the command line as a terminal (V191). An empty Enter does any last command again, not only a tool; the log scrolls and stays; arrows up and down through what was typed | A zoom repeated, a line called back and changed, a log read while the drawing goes on: by check (`line.mjs`), and the owner looks |
| OC5 | Built 2026-12-25: Z and a letter: all, selection, window, home (V190), for the view last touched, a drawing or 3D. Home is the view a drawing opens with: what the person set, else a page whole, else the main drawing of a model; in 3D the kept view named Home, else all the solids. A view that was never moved fits again when its part of the window changes size | The four by key, in the zoom key's menu and typed, two plans far apart opening on one: by tests and check (`shortcuts.mjs`, `windows.mjs`), and the owner looks |
| OC18 | A solid moved where it is seen (V215, V216). a: built, the place picked in 3D goes alone. b: the points of Move, Copy and Rotate are taken in a 3D view too, on the corners and edges of the solids, and a picked solid is dragged there: level in Top, Perspective and Axonometric, in the plane of the view in Front and Side | One of four posts moved and copied by clicks in 3D alone, the other three as they were, by test and check; the owner looks |
| OC19 | The pointer says what a click does (V217): ready to select, over a thing that can be selected, a command in hand with its own small sign, and holding the view. The same in the drawing and in 3D | Its look is chosen: an arrow and a thin open cross with the command's sign, in the style of the logo and the icons; by check in 2D and 3D |
| OC4 | The keys beside a tool: match properties in three places and more colours (V188), and keys for what is selected (V189) | Each match key changes what it says and nothing else, the standing one the layer too; a key that can do nothing is not in sight |
| OC11a | Built 2026-12-24: what an agent sees when it looks (V207). Each thing by what it is, how long and where; the solids, alike ones in one row with how many, whether they stand, and their ids; a long list in pieces, never refused; the same look twice says so. A model server that could not read its own model's call is asked again, twice at most | A 12B model on this computer reads a tower of 68 solids in one call, where it went round twelve times before |
| OC16 | A running call or a show in one of the views, and the drawing shown to others (V208). It grows from the pad's shared screen, with one key at the window's top right and Live in a view's menu. a, built 2026-12-24: a tab, a window or the screen shown in a view. b: a clean window with one view or all, to pick in a call. c: a link that a site offers for embedding plays in a view, with its sound. The picture never goes into the file; a film service that protects its picture is told as such, with no way round it | a: a view shows a running picture while the others are drawn in, by check; it stops, and another is chosen. b: the clean window follows the drawing. c: a link plays with its sound |
| OC17a | Built 2026-12-25, its first half (V210): an agent beside a person is told what they have selected, the solid they picked in 3D and the command in their hand, with each look. To do: it points at things in their window | By tests that failed first. "Turn this round" with a solid picked is done by a 12B model with no question back: not yet (OC11g) |
| OC17 | The modules and the features that are ready bound together, by hand and over MCP (V210). First a map: each module, what it knows, who hears it today, and what has to be asked twice. a: above. b: after each step everyone hears the same short record: what changed, what follows from it, and what 3D or the measures found wrong. c: a setting the page has and an agent can't read or change gets a row in the one table; from a thing it is one step to its settings, its command and the view that shows it best | b: no module keeps a list of changes of its own. c: the map has no empty place without a reason beside it |
| OC10a | Built 2026-12-24 (V207): solids moved, copied and turned, one, several or all of a name, by hand and by one call; Delete takes several solids | "Turn it round, set a copy beside it and take the uprights out of the copy" ends right with a hosted model. A 12B model on this computer finds the three commands and then runs out of its two minutes: OC11g |
| OC11d | Built 2026-12-24: no silent fault (V211). What is done to an outline is done to its solid: an outline that is copied, copied in a mirror or repeated has a solid of its own, one that is deleted takes its solid with it, and the answer says so | By tests that failed first. On the bench, the smallest hosted model: a beam copied 0 of 3 before, 3 of 3 now; the frame turned, copied and stripped 1 of 3 with a note alone, 3 of 3 now |
| OC11e | Built 2026-12-24: short help (V211). `rows` says each field of a command in one line; `find` gives the two likeliest commands whole and four more by what they do, and a command that is named comes first. A check reads what a call changes where it makes nothing, and says why when nothing measures; an outline left flat where most make solids is told | By tests that failed first. What Ludwig answers in a job, the smallest hosted model, middle of the runs: 16,627 characters before and 10,669 now on the first set of the bench, 9,132 and 5,671 on the second, a third less and not the half that was the goal; the rest is what `propose` answers and what is read twice: OC11f. Right: 26 of 27 before, 18 of 18 now. Without the last two parts the short help was worse: "put the missing beam in" 0 of 3 |
| OC11f | Built 2026-12-24: one call to draw (V211). `draw` checks a step, draws it and answers with what stands now and where to go on; it waits where a yes is needed, and never draws twice. A refusal says the way on: the sheet an id lies on, the fields a command takes, what makes a figure. `--steps two` keeps `propose` and `commit` | By tests that failed first. On the bench, the smallest hosted model, one call against two: 12 of 12 right both ways with 104,786 tokens against 176,722; on the jobs kept apart 6 of 6 both ways and no real difference |
| OC11g | Ludwig's own loop minds the small model (V211). a: a model thinks as much as suits it, a thought that finds no end is cut short and asked again, and an answer has its time by the computer: of nine jobs that went wrong on this computer six ended by their limits, not by a wrong answer. b: it hands in the few commands that the request's words call for, sets the size of the model's memory, and gives time by the computer. A key in the AI window sets a local model to quick or thorough (V214) | The jobs of the bench for a model of 4B, 9B and 12B, each more often right than on 2026-12-24 |
| OC11c | A look says in words how the solids stand to each other (V209): what rests on what, what stands behind, beside, over and between, the rows, each measured by Ludwig, beside the table of exact numbers, short and the same for every model. In a test on this computer a 12B and a 9B model placed 16 of 18 things right with words and table, 12 and 3 with the table alone | The five tasks (FH6) and the request of V207, before and after, on both models: more right, no more read |
| OC11b | From the live test (V205): what an agent draws on a figure that is not open has the pen of the open page, far too thin; the pieces of one row of bars are one thing; a second "Post" goes on from the first one's numbers; "four views" finds the tool; the window says when a tab cuts an agent off | Each by a test that fails first |
| OC11 | Any model works well with few words (V192): recipes by intention, each thing told once, short answers, one call to draw, help that grows with mistakes. A picture of any view as an answer. A file named by the agent is read from a folder the person allowed once (V168) | The five tasks (FH6), a small and a large model: as many right or more, half the calls and characters of 2026-12-24 |
| OC8 | Pop-up windows move, size and close in one way (V184) | One code for all of them, by mouse, pen and finger |
| OC9 | The logo key's window: Save, Save as, Export, Export as, Share, latest and included projects, with the files opened in a window of their own (OC1), the same list at the start (V176, V177, V179 to V181). A script of steps belongs to its own project: "See it built" shows only in a project that has one and plays that one, never another's (V202) | Every button there works; two projects are kept side by side; each plays its own steps, and one without steps, or a person's own drawing, has no such key |
| OC12 | The AI window (V178) | N3.8a to h below |
| OC10 | What stands can be changed: height, depth, place, slope. A figure is raised to a level or stood upright, an empty plan or section is made to draw on (V169) | By hand and by call |
| OC15 | Shapes along a path, spirals, stairs and roofs (V195) | OC15b to i below |
| OC6 | The included houses in Ludwig's own file, detailed step by step as tests need them (V175): the steel house, whose "See it built" works on the public site again, the leaning tower for steel in space once its rights are clear (V196), and one of concrete by the rule of V193, in place of the one the tests build. | They open from the list; a build can leave them out; no test needs the concrete house of now |
| OC13 | The window for plotting, with drawing sets (V182) | With O4 |

### Shapes along a path, spirals, stairs and roofs (OC15, V195, V198)

What Ludwig has no command for, found by four questions: which rows have a name and nothing behind them, what the houses and the
leaning tower need, what K6 left for later, and what a modelling program is expected to have. How each is made:
[KERNEL](docs/KERNEL.md#shapes-along-a-path-k6a-designed). Every one makes a part with a body, never a skin without thickness.

| Step | Work | Done when |
|---|---|---|
| OC15b | Array with a rise: each place as much higher as is said, in a row or round a point | The treads of a spiral stair are one part in many places |
| OC15c | Stair: straight, turning or spiral, from one level to another. The height gives the number of steps | A changed level changes the steps; a step too high or too short is told, not refused |
| OC15d | Sweep along a flat path of lines and arcs: a handrail, a gutter, a frame. The profile stands upright or follows the path; corners are mitred | The volume is the profile's area times the way its centre goes; OCCT agrees |
| OC15e | Revolve with a rise, by height a turn or by turns: a ramp, a round stair's rail, a spring | The volume is that of the same turn without the rise; what can't be cut yet is refused by name |
| OC15f | Spiral, drawn in 2D as arcs that run on into each other: first and last radius, turns or the way between them, left or right | Trim, offset, dimension and DXF work on it with no code of their own; how far it lies from the true curve is told |
| OC15g | Sweep along a path that rises, and between two paths, the inner and the outer edge | The leaning tower with smooth spirals; a ramp that widens as it climbs |
| OC15h | Loft: through two or more outlines, straight from one to the next, or to a point; taper is the short way to it. A roof with a slope for each side. Then rounding any one edge | Flat, cylinder and cone faces, exact; a twisted face is refused by name; the outlines' first corners are matched, and one key turns the match. With the first house of wood or brick |
| OC15i | Panel from lines: three or four corners, or a closed line in space, and a thickness | A glazed roof of flat panes; corners that are not in one plane are told, with how far off they are |

**With free surfaces (K6), when a building needs them:** a four-sided twisted panel, a smooth loft, a surface through a net of lines, and
a surface laid over points and height lines, such as the ground of a site. The last two never pass exactly through all they are
given, so each says how far off it is.

**A project is picked for what Ludwig can't do yet (V197).** Its missing commands come first in the queue, and it is their test.

| Project | What it brings |
|---|---|
| The steel house (there) | Extruded steel, sections, levels, properties |
| The leaning tower | Bars at any slant, spirals, sweeps that rise |
| A lattice tower | One bar in many places round a point, with a rise |
| The concrete house, still open | Frames, openings, stairs, upright outlines |
| A panel block of our own | Blocks with types, floors, long lists of parts |
| A house of wood or brick | Roofs, joints, walls in layers |

### 1. Faults

`crates/cli/tests/cli/odd_input.rs` feeds the whole program random calls, damaged books and damaged DXF, some in every run and
400,000 in the nightly one. What it or a random kernel test finds comes here first.

| Step | Fault | Done when |
|---|---|---|
| X21 | Refused, "face 6 and face 12 meet": the half space `Side` turned 2 degrees, joined with a `Ball` (z 4.157053808531669, r 3.3972753145311896), then with a `Ring` (z 4.243607070019589, wide 5.541946300739048, r 2.146416022591156), as `turned_booleans.rs` names them | A fixed test holds the case: it joins with the right volume, or the refusal names a limit written in `docs/KERNEL.md` |
| X22 | Refused as too near to tell its side: `Side` at 197.22686936427863 degrees joined with `Side` at 17.218511292663983, 0.008 degrees off one plane | The same |

Neither gives a wrong solid. Two finds in about 59,000 random cases; a full check runs 600, so by estimate one in fifty goes red for them.

### 2. Joints: the engines, the agent, the command line and the window

| Step | Gap | Done when |
|---|---|---|
| FH6 | An agent has not yet built any of the house (V151). Built: the chapters as a file of steps, the page that plays them, five tasks scored by what stands (`crates/cli/tests/house/tasks.rs`) | `rows` gives a chapter as a worked example when asked, and the first reading stays under 25 KB. One local model has run the five tasks without it and with it, and both scores stand in `docs/decisions/agent.md` |
| FH7 | The long tests grew one by one, each with shapes of its own (V151) | Those that walk through many commands are rebuilt on the house's chapters. An old one goes only after a fault put in on purpose, which it finds, is found by the new one too. The small tests stay: they say what broke, where a house's test says only that the house did |
| X13 | No drawing on a face of a solid: a face's name doesn't last through a change (L6), and `WORK_PLANE` has no binding | A picked face carries a figure, which stays on it when the solid changes; a name that is missing or stands for two blocks the write and says which |
| X14 | Rows without a binding: grid, site, setback, envelope, floors, compare, option, and more (loft and sweep are OC15) | Each is built, planned here with its use, or taken out of the table. Level is built (G2): a named height, which a floor plan could be cut at; it is made by call alone, so its way by hand comes with the floors |
| VC3 | A page's print look goes by layer and by kind of line, not by what a part says (left of G2) | A print look colours a cut or seen part by any fact of it, as 3D does by element, and a check can ask the same question |

### 3. The keys and the agent's panel

| Step | Work | Done when |
|---|---|---|
| N3.7f | The order of the keys (V139, V16, V13): exact 2D and 3D from drawings first | The keys a working day uses most are reached first, in both modes; the owner looks |
| N3.7g | A proposal shown in 3D, where only its words show now | A person asks, sees the change in 2D and 3D, and says yes or no in one place. On another sheet than the open one an agent may propose, naming the sheet, and never write (V104) |
| N3.7h | Beside the hand the agent's work is hard to see (V166, V170). Built: the window goes along to its sheet, and an agent sets its views | What it reads or measures lights up for a moment, with one short line; a step comes in softly; its last steps are a list, each a key to its place; after a file is read in the window shows all that came in, and a hatch that was left out says where it lies. What the program tells an agent says: do what is asked, add nothing (V171) |
| N3.8a | Undo survives closing the file: what each step changed is a part of the project's own file | A file closed and opened takes its last steps back; what someone else changed since stays as it is, and the answer says so |
| N3.8b | Built 2026-12-24 but for deletions (V204): three keys, Ask each time, Ask when it matters, Never ask, under MCP and Local model. The pad decides by rule; the key is kept on this computer, never in the file | Left, with N3.8a: with Never ask a deletion runs too (V146 changes for this key alone); every step keeps Undo and a field for a word |
| N3.8c | The record: each request in the person's words, each step with one line from whoever draws it, and Ludwig's own: when, where, what changed | An agent over MCP gives its line with `propose`; a hundred requests take under 8,000 tokens to read whole |
| N3.8d | The chat: tabs for open talks, one list with search for all, follows only at its end. What is typed there reaches an outside agent with the answer to its next call | A talk of a day scrolls without a stop, and is there after closing; Share and Export leave it out unless ticked |
| N3.8e | "Back to before this" shows first what would go; "Undo only this" where nothing of it was changed since | Both by hand and by call; the talk is never cut |
| N3.8f | Finding: one ranked search over pieces of three letters, for the person and for a model | Ten questions about a hundred requests: nine right, each under 1,500 tokens |
| N3.8g | What holds for this project: up to 20 lines, given to every agent at the start | An agent adds a line only with the person's yes |
| N3.8h | The Local model page helps a person set up (V206): where no model server answers it says step by step what to install and start, and proposes models by this computer's memory out of those we tested. Where one answers, as at the owner's, it is there to talk to at once | Tried on a computer without one; each model it names has a saved result on Ludwig's own tasks, and fits the memory |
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

- **K6**, geometry the kernel lacks: free surfaces, twisted lofts, reading STEP. Sweeps, spirals and edges are OC15 now. Each comes with its first use ([KERNEL](docs/KERNEL.md#operations-and-queries-by-stage)).
- **U7**, optional clean-up and meaning (V57): rough intent is kept, and the agent can be off.
- Pad media and paper (S6.4 onward), cell patterns (material M2), standalone export.

## Engineering, when a step opens the code

- Text cut by byte position (`string_slice`, 18 places: `book` 9, `cli` 5): each that can meet outside text takes `get`.
- `engine::solids::follow` looks parts up in a list for every part; fine at 400 walls (20 ms an edit), measure at 4,000.
- Seven functions are over the length limit; the first are `kernel/src/eased.rs:420`, `plane/src/graph/faces.rs:28` and
  `book/src/edit/change.rs:213`.
- 61 test files define their own `p(x, y)`: one test helper a crate, as `drafting` and `kernel` have in `rig`.
- Every check runs on Linux. The tests run once a week on macOS too, the system Ludwig is used on.
- Two random kernel tests (`slanting_bodies_add_up`, `turned_shapes_anywhere`) may rarely fail: `repeat.yml` finds the case,
  and it becomes a fixed test, as `a_corner_a_hair_off_a_pin_is_joined` did.

## Open research

Each closes with a note in the local lab before its step starts.

1. **Names that last** (X13): what a face is called after a cut splits it or a join swallows it, and what is asked of the person.
2. **Plans from solids**: what is seen above the cut, and how levels name the heights (X14).
3. **Exchange with other programs** (K6, IFC): which building files a studio is sent most, before any reader is written.
4. **Free surfaces**: whether a use in a studio's year needs them at all.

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
