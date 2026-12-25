# Development plan

[Product map](docs/MASTERPLAN.md) · [Rust boundaries](docs/WORKSPACE.md#migration-boundaries) · [Contracts](docs/ARCHITECTURE.md#project-architecture) · [Requests](docs/BACKLOG.md)

**Status (2026-12-25).** Ludwig is one program on one site: Ludwig 2D at the root, the pad in front of it by the key at the
bottom left. The two engines work and follow each other. The faults the review of 2026-12-23 found are mended, and seven
groups of features have one core each.

- **2D** (`plane`, `drafting`): lines, arcs, ellipses and smooth curves, snapped, cut, combined, dimensioned and placed on
  pages, by hand and by call; out as SVG, PDF and DXF, DXF in.
- **3D** (`kernel`, `engine`): extruded and turned bodies, joined, cut, hollowed, their ends rounded; sections,
  floor plans, elevations with hidden lines, distances, STEP out. A change of an outline rebuilds only the parts that rest on it.
- **The agent** draws in a saved book or beside the hand in an open window, over MCP or the command line. A proposal shows
  on the drawing and waits for a yes. A local 9B model got four of five tasks right with no wrong save.
- **The pad** has Sketch, Design, Art (A1 to A7) and modes of one's own.
- **Next step: OC15d (B2), then OC15c2; DS4 once the owner has seen DS1 to DS3.** The owner tried the grid, zoom, the properties, Choose by, Trim, Polyline and Copy in the browser on 2026-12-25; the comments
  (V238 to V247) are sorted by place into T1 to T10 below and go first, faults before the rest; then the design system's parts in its own order, DS1 to DS11 (V253). Then the order A, B, C
  since V220. After every third step the owner looks at five changes.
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

### The order since 2026-12-25 (V220): commands whole, kernel whole, then alone

| Step | Work | Done when |
|---|---|---|
| A2 | Each command that runs now does its whole job (X14), by the owner's comments below: by hand in 2D, in 3D where it means something, by finger, and by call, with its options. First a list, tried and not guessed: each command and option of the classic programs against ours (V221), with one word for each: have, mend, build, agent or no. The faults go before anything new | Each line of the list is mended or has its step; the check walks every command that runs |
| A3 | The commands of the table with nothing behind them yet, and the list's "build", made on the same steps as those of A2: things, points, options, windows. First what the owner named (V222): the grid with its locks. Who works on what grows step by step and never as a wall of locks (V233): nothing is refused at first, it is only shown | No row waits as "not built": it is built, or out of the table until its step. A test holds the list |
| T1 | Fillet and Chamfer on a corner that has its arc already change that arc (V245), in one path and between separate lines; an arc that was only drawn there, or was taken out of a path, is left alone | Each corner of a rectangle takes 10, 20, 4 and 0 in turn, the closing one too. **Built 12-25**: `drafting/src/corner.rs`, `corner` on a path in the book; checks in `corner.rs` |
| T2 | Grid, its faults: the direction stays while the pointer is still; `6000,6000,4500` typed gives three lines; it has a key in the 3D section, lit while it runs (V249); the dots of a thin line show (V240) | Steps typed one after the other go on the same way; a dash-dot line shows its dots at every zoom. **Built 12-25**: `drafting/src/grid/hand.rs`, `book/src/dash.rs` (3D had left out every dot); checks in `grid_hand.rs`, `figures.rs`, `pad-check/grid.mjs` |
| T3 | Esc keeps what is drawn (V244), in every command that has something whole to keep | A polyline of three points stays after Esc; a line with one point leaves nothing. **Built 12-25**: `Tool::keeps` and `Input::Stop`; under an aid the line ends and the aid keeps its turn; checks in `step_back.rs` |
| T4 | The letters (V239), in one table and one change; a two-letter word works with the command line closed, or the program says why not | No letter means two things in one place; the list in COMMANDS is written by its test. **Built 12-25**: a second letter is Shift with the first one's key; Polygon, Ellipse and Export are typed only |
| T5 | Copy by a distance first, `H`, `V` and `C` (V243); the view before (V238) | A copy 3000 to the right by one point and one number. **Built 12-25**: `pad/lock.rs`, `pad/been.rs`, `Move::Keep` and `Move::Back` in `solid-web/src/host.rs`; checks `again.rs`, `zooming.rs`, `host.rs`, `windows.mjs` |
| T6 | Thickness typed within its range, and more to choose from (V240) | The same number by hand and by call. **Built 12-25**: fifteen sizes in `LayerDef::OFFERED`, any other from 0.07 to 2.11 mm typed; what no pen draws is refused with the range; `apps/pad/listed.js`, the field with its list; checks `properties.rs`, `props.mjs` |
| T7 | The right button's keys and Space (V246) | Each key shown does something to what is chosen; by two fingers too. **Built 12-25**: `pad/fitting.rs` tries each command and keeps nothing, `apps/pad/fits.js`; checks `fits.rs`, `aside.rs`, `fits.mjs` |
| T8 | The foot of the grid's window, and names in order (V241, V242) | A grid deleted after a yes leaves every thing where it was; one undo. **Built 12-25**: `run_past` and `in_order` in the grid's call, the foot in `apps/pad/properties.js`; checks `grid_chosen.rs`, `grid.mjs` |
| T9 | The lengths of line and gap, tied or not (V240) | The same in 2D, 3D, print and the exchange file. **Built 12-25**: `Dash::Own` in `book/src/{pen,dash}.rs`, `dashed 10 5` in the call; checks `dash.rs`, `dxf_layers.rs`, `grid_chosen.rs`, `props.mjs` |
| T10 | Zoom home when none is kept (V238), and the letters beside the keys (V247) | Each choice by hand; the setting holds after a reload. **Built 12-25**: `pad/zooming.rs` (`home_typed`), `dom.js` (`letters`); checks `zooming.rs`, `shortcuts.mjs`. In 3D home without one still shows all |
| T11 | Scale in 1D, 2D and 3D, on lines and solids, and Stretch on solids (V252). Not before the owner says so | A circle scaled along one axis is an ellipse; a solid scaled along one axis keeps its other sizes and its holes |
| DS1 | The design system's colours and sizes in one file, by its names | Every value stands once. **Built 12-25**: `apps/pad/tokens.css` |
| DS2 | Windows, buttons and the switch (V248): a clear ground, one line and corner as a key's, four kinds of button; a window folds to one line beside its key, opens under the pointer, stays open at a press on its name, is dragged away by its title and sized at its top and left; on a phone one at a time, half the height at most | As the pictures, at 1200 and 390 px, on white, blueprint and blackboard. **Built 12-25**: `tiles.js`, `panelframe.js`, `frames.js`; check `frames.mjs` |
| DS3 | What lies over the drawing: a free edge for the keys when the window is split, and a line about the parts that goes after 6 s and stays when one did not pass | As the pictures. **Built 12-25**: `setup.js`, `facts.js`; checks `frames.mjs`, `windows.mjs`. The owner looks at DS1 to DS3 before DS4 |
| DS4 | The command line and the proposal, in every state drawn | As the pictures; every state by mouse, by keyboard and by finger |
| DS5 | Properties, the grid's window and Choose by (V249): rows and lists, equal steps of the grid in one row, `7x7200`, the kept steps as a stair. T8's and T9's keys go in here | The eight points of each page hold; what a page leaves open is asked first |
| DS6 | The grid on the drawing: names in circles, a line pointed at, picked, moved and typed | As the pictures, in 2D and 3D; the names stay readable on a phone |
| DS7 | Layers and systems (V237, V250). After the talk about G11 | As the pictures; one press shows one layer alone |
| DS8 | The AI window: the chat, and what is asked before something is done | As the pictures; Yes and No within reach of a thumb |
| DS9 | The file window: OC9 below, as drawn | OC9's exit; what Share does is asked first |
| DS10 | The menu of a view made compact, and a key of its own for how a view looks (V251) | All that the nine rows do is reached in two presses at most; on a phone it takes half the height at most |
| DS11 | Marks and pointers in 3D while something is moved, and one order of a command's steps (V219) | As the pictures, by mouse and by finger |
| G6b | The properties window (V235): a key at the bottom right, over the AI key, there while something is chosen. It shows what the chosen things have in common (kind, layer, colour, line type, thickness, fill, size) and says "several" where they differ; a change is one undo step for all of them. Match properties has its key in it. In 2D and 3D, by finger too | Each kind of thing shows its main properties, a mix shows what is shared; each field does what the call does. **Built 12-25**: `book/src/chosen.rs`, `pad/chosen.rs`, `apps/pad/properties.js`; `PR` opens it too; checks `chosen.rs`, `properties.rs`, `props.mjs`, `about.mjs`. Limit: Match does not serve solids |
| G7 | The grid's properties in that window: a click on the grid opens them, with its look, names, size and font of the text, corner, turn, and each spacing as a number to change; lines added, renamed, held and taken out there | Each field does what the call does, one undo step each. **Built 12-25**: `book/src/chosen/grid.rs`, `after` in the grid's call; a second click on a thing that lies on a line takes the grid; checks `grid_chosen.rs`, `grid.rs`, `grid.mjs`. Limits: Ludwig has one lettering, so there is no font to choose; a click in 3D does not choose it |
| G7b | Choose by what things are (V234): on Select's key, a row of plain chips: where (this sheet, a floor, all), kind, layer, colour, line type, thickness, fill. Each chip only offers what is there, with its count, and narrows what the one before it left, as "Lines 48 › Red 12 › Dashed 5"; a chip taken away widens it again. It starts from what is chosen, if anything is. The same for a program in one call | The owner's own example works by three presses, and by one call. **Built 12-25**: `QS`, `book/src/sift.rs`, `sketchbook/src/pad/choose.rs`, `apps/pad/sift.js`, `like` in `inspect`; checks `sift.rs`, `choose.rs`, `in_space.rs`, `sift.mjs`. Limits: one choice is of one sheet, as every choice is, so "all" is all of a sheet, or all solids in 3D; a grouped thing may be chosen without its group |
| G8 | More than one grid in a project, each with its own corner, turn and look; a click and a call name the one they mean | Two grids side by side, one turned; old files open with their one. **Built 12-25**: `name` of a grid, `grid` in its call and in the window's rows; by hand C (New grid) lays one more and a click on a line takes its grid; `drafting/src/grid.rs` (`one_of`), `grid/hand.rs`; checks `grids.rs`, `grid.mjs`. Limits: one layer holds all grids, so Hide hides all; what goes along is one rule for all |
| G8b | Floors in the grid (V236): its window lists the building's levels, each with its name and height, beside the spacings, so one system holds places and heights. What goes along is said there: things with a role (wall, slab, column, roof…) by default, or all, or none; each single thing can be let loose. A thing without a role is never bound unless "all" is chosen. The rule for heights is LC3's, built here with the grid's own as one piece of code | A floor raised by 300 mm takes its walls, posts and slab along and leaves a box without a role; the same with a grid line; one thing let loose stays; one undo. **Built 12-25**: `binds` of the grid, `storey` and `alone` of level, `loose` of describe; `drafting/src/levels/leads.rs`, `solids/shift.rs`; checks `level_leads.rs`, `grid_leads.rs`, `told_solids.rs`, `grid.mjs`. A figure keeps its own height when a level moves; how the floors' rows look is DS7 |
| G9 | Explode turns a grid into lines and names on every plan that shows it, those of a plan in one group, so that one pick takes them all; that ends the grid. It is told before, as solids then no longer go along | The pieces lie where the grid showed them; one undo brings it back whole. **Built 12-25**: Take apart (`TA`, Explode) with `grid` in its call; by hand a pick on its line tells what ends and a second pick or Enter does it; Explode in the window's foot asks first. Sections and elevations that showed it keep their lines too. The group bears the grid's id, for G10. `drafting/src/grid/explode.rs`; checks `grid_explode.rs`, `pad-check/grid.mjs` |
| G10 | Restore (V232), one module for every command that dissolves something (Explode first, then the others as they are met): the group of the pieces keeps what they were, so the thing is built again from them, and what no longer fits is listed. Without that memory, plain rules offer a guess, and an agent only proposes it through the same command | A grid that was exploded and had one line moved comes back with that line's new place; a second kind of thing uses the module without a change to it. **Built 12-25**: `restore` (`RS`) on some of the pieces, or by a grid's name; `drafting/src/restore.rs` asks the kinds listed in `RESTORES`: `grid/restore.rs`, `block/restore.rs`. The memory is the deleted thing itself, which a project never drops. Checks `restore.rs`, `pad-check/grid.mjs`. The guess for lines that never were a grid is left: it needs a question first |
| G11 | Systems (V237), one level above the layers: structure, facade, circulation, electrical, mechanical, landscape, interior, there from the start, and one's own. A layer belongs to one system; they are the tabs of the layers window. A tab shows, hides, fades, locks or picks all of its system at once, and is a chip in G7b. What a thing is suggests its system (a column: structure), and a person can say otherwise. The first dependency is G8b's: what goes along with floors and grid lines is set for a system. Others wait until a real case asks for them. The owner's idea of 12-25 may be what lies under it (V250): a smart layer, which has all that a layer has and attributes of its own, as the traces, the structure, the facade and the grid's. **Talk with the owner before building: that idea, the list, and which dependencies** | An old file opens with its layers under no system and looks the same; a post drawn goes to structure by itself; hiding facade leaves the rest |
| B2 | OC15b to i below: arrays with a rise, stairs, sweeps, spirals, lofts, roofs, any one edge rounded, panels | As their rows say; each by a closed form or a bound of our own, and by the comparison kernel while it is here |
| B4 | A flat face cuts a cone, a ball or a ring anywhere, and a round face may be left with any number of sides ([needs](docs/KERNEL-NEEDS.md)) | A dome over a square room and a tapered column in a wall join; the random tests of turned shapes refuse nothing but what touches itself |
| B5 | Two round bodies that cross at an angle: the edge is a curve of the fourth degree, kept with a bound that is told. A ring cut and seen at a slant uses the same curve | Pipes of one size and of two, and crossing vaults, against their integrals; no gap wider than the bound |
| B6 | A solid's outline may hold an ellipse or a smooth curve | A curved wall drawn by hand stands, is cut by a plan and seen from a side; its volume is the outline's area times its height |
| B3 | Reading STEP: first what Ludwig writes, then parts from elsewhere, taken when they pass our check. Free surfaces last, when a building asks for them | What was written comes back the same; a part of a kind we lack is refused by name |
| C1 | Each comparison gets a test of our own: a closed form, an invariant, or another way to the same number (cuts, turned bodies, the arched frame, STEP read back) | A fault put in on purpose, which the comparison finds, is found by the new test too |
| C2 | The comparison kernel goes: its crate, its feature, its tests and every word that leans on it, and what is left of the time before our own kernel. The pad's instruments stay as they are | [KERNEL's gates](docs/KERNEL.md#retiring-the-comparison-backends) are met; a clean copy builds, tests and runs with none of it on the computer; git keeps the last commit that had it, named in `docs/decisions/kernel.md` |

### The owner's comments (V175 to V219), in this order

A new comment gets its row at once. One is built at a time, pushed and shown before the next. Shown means: a line with the
link and one thing to try, and every third step the five oldest or weightiest looks of BACKLOG are walked through together. A step
starts with what the person will press, on the page, then what lies under it (V203).

| Step | Work | Done when |
|---|---|---|
| OC11g | Ludwig's own loop minds the small model (V211). a: a model thinks as much as suits it, a thought that finds no end is cut short and asked again, and an answer has its time by the computer: of nine jobs that went wrong on this computer six ended by their limits, not by a wrong answer. b: it hands in the few commands that the request's words call for, sets the size of the model's memory, and gives time by the computer. A key in the AI window sets a local model to quick or thorough (V214) | The jobs of the bench for a model of 4B, 9B and 12B, each more often right than on 2026-12-24 |
| OC11c | A look says in words how the solids stand to each other (V209): what rests on what, what stands behind, beside, over and between, the rows, each measured by Ludwig, beside the table of exact numbers, short and the same for every model. In a test on this computer a 12B and a 9B model placed 16 of 18 things right with words and table, 12 and 3 with the table alone | The five tasks (FH6) and the request of V207, before and after, on both models: more right, no more read |
| OC4 | The keys beside a tool: match properties in three places and more colours (V188), and keys for what is selected (V189) | Each match key changes what it says and nothing else, the standing one the layer too; a key that can do nothing is not in sight |
| OC17a | An agent points at things in the window of the person it works beside (V210); what they have selected and hold, it is told already | "Turn this round" with a solid picked is done by a 12B model with no question back (OC11g) |
| OC8 | Pop-up windows move, size and close in one way (V184) | One code for all of them, by mouse, pen and finger |
| OC11b | From the live test (V205): what an agent draws on a figure that is not open has the pen of the open page, far too thin; the pieces of one row of bars are one thing; a second "Post" goes on from the first one's numbers; "four views" finds the tool; the window says when a tab cuts an agent off | Each by a test that fails first |
| OC9 | The logo key's window: Save, Save as, Export, Export as, Share, latest and included projects, with the files opened in a window of their own (OC1), the same list at the start (V176, V177, V179 to V181). A script of steps belongs to its own project: "See it built" shows only in a project that has one and plays that one, never another's (V202) | Every button there works; two projects are kept side by side; each plays its own steps, and one without steps, or a person's own drawing, has no such key |
| OC11 | Any model works well with few words (V192): recipes by intention, each thing told once, short answers, one call to draw, help that grows with mistakes. A picture of any view as an answer. A file named by the agent is read from a folder the person allowed once (V168) | The five tasks (FH6), a small and a large model: as many right or more, half the calls and characters of 2026-12-24 |
| OC12 | The AI window (V178) | N3.8a to h below |
| OC10 | What stands can be changed: height, depth, place, slope. A figure is raised to a level or stood upright, an empty plan or section is made to draw on (V169) | By hand and by call |
| OC15 | Shapes along a path, spirals, stairs and roofs (V195) | OC15b to i below |
| OC16 | The drawing shown to others, beside the live view (V208). b: a clean window with one view or all, to pick in a call. c: a link that a site offers for embedding plays in a view, with its sound. The picture never goes into the file; a film service that protects its picture is told as such, with no way round it | b: the clean window follows the drawing. c: a link plays with its sound |
| OC17 | The modules and the features that are ready bound together, by hand and over MCP (V210). First a map: each module, what it knows, who hears it today, and what has to be asked twice. b: after each step everyone hears the same short record: what changed, what follows from it, and what 3D or the measures found wrong. c: a setting the page has and an agent can't read or change gets a row in the one table; from a thing it is one step to its settings, its command and the view that shows it best | b: no module keeps a list of changes of its own. c: the map has no empty place without a reason beside it |
| OC6 | The included houses in Ludwig's own file, detailed step by step as tests need them (V175): the steel house, whose "See it built" works on the public site again, the leaning tower for steel in space once its rights are clear (V196), and one of concrete by the rule of V193, in place of the one the tests build. | They open from the list; a build can leave them out; no test needs the concrete house of now |
| OC13 | The window for plotting, with drawing sets (V182) | With O4 |

### From the last comparison (LC, V230), between the steps of A3

Three rounds against two other programs, on design by numbers, what can be built, the interface, agents, the code and the command line. What was wrong
in Ludwig is mended (V229). These are taken, each in its smallest useful form; each starts with the test its build note names. New features wait
for their turn here, faults do not.

| Step | Work | Done when |
|---|---|---|
| LC1 | What stands is changed by calling its maker again (OC10): `extrude` with a part and a new depth, outline or holes, `revolve` with new degrees, `dimension` and `hatch` with an item and new words or material. By hand, Extrude on an outline that has a part asks its new depth. **Built 12-25**; open: by hand, a press on a dimension's number to change it in Design | The same part with its places, joints and look; `inspect` tells the words, the material and the depth |
| LC2 | An answer tells each part it made or changed by volume, box and number of solids | **Built 12-25** (`told_solids.rs`). An agent sees a wrong depth, a lost step and a part in two pieces without a second call |
| LC3 | **Built 12-25 with G8b.** A level that moves takes along what stands at it: feet, tops, slabs and the roof over it. The same rule as the grid's lines (A3), so one piece of code | A small house grows by 300 mm in one call and one undo, its volume right to the mm³; what was at that height and stayed is listed |
| LC4 | **Built 12-25** (`checked_solids.rs`). Checks with a drawing: this point is filled, that one is empty, this volume, this box; one that fails draws nothing | A door a metre aside and a roof the wrong way round are refused, which volume and box alone let pass |
| LC5 | **Built 12-25** (`held_hands.rs`, `touch.mjs`; a real phone waits for the owner). No key is lost for a finger: the words never go blank, Shift gets a button, and the buttons stay while the command line is open | A test over every tool; tried on a phone |
| LC6 | **Built 12-25** (`limits.rs`). A refusal names the limit that would work (a radius, a wall, a depth), and an unknown command the nearest one | Each limit is tried and holds; the words stay short (OC11) |
| LC7 | **Built 12-25** (`refusals.rs`). The command line tells a refusal as data with its code and step, ends with 1 refused, 2 wrong use, 3 file, and shows the help of one command | One table of examples, tested |
| LC8 | **Built 12-25** (`plain.rs`). The meanings of a command's fields say only what holds for it, and answers leave out what is as always (OC11) | A sixth fewer characters over the bench's tasks, as many right |
| LC9 | **Built 12-25** (`stopped.mjs`). A module that stops says so: the page keeps the drawing saved and offers to open it again, instead of standing still | A stop put in from the check's side: the bar is there, the drawing whole after it |
| LC10 | **Built 12-25** (`graph/around.rs`). Areas of a very large drawing are found in one walk, not once for each line around: 57,604 lines in 0.17 s, before 0.90 s | The same answers to the bit; the steps counted grow with the drawing, not with its square |

Not taken, with the reasons in the lab's note: a history of features to roll back, a solver, a language of formulas, a `set` command for all, joints
between bodies, a script tool, a typed command line for agents, a part kept without its bad step. Round faces that cross at an angle are B5; a rail
that rises is OC15d's mitre.

### Shapes along a path, spirals, stairs and roofs (OC15, V195, V198)

What Ludwig has no command for, found by four questions: which rows have a name and nothing behind them, what the houses and the
leaning tower need, what K6 left for later, and what a modelling program is expected to have. How each is made:
[KERNEL](docs/KERNEL.md#shapes-along-a-path-k6a-designed). Every one makes a part with a body, never a skin without thickness.

| Step | Work | Done when |
|---|---|---|
| OC15b | Array with a rise: each place as much higher as is said, in a row or round a point | Built 12-25: the treads of a spiral stair are one part in many places |
| OC15c | Stair: straight or round a point, from one level to another. The height gives the number of steps. With a landing between two flights: OC15c2 | Built 12-25: a changed level changes the steps; a step too high or too short is told, not refused |
| OC15c2 | A stair that turns: two flights and a landing, or steps that turn round the corner | As OC15c, and the landing goes along |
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

None is open.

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
| N3.8b | With Never ask a deletion runs too, once N3.8a is there (V204; V146 changes for this key alone). The three keys are built | A deletion under Never ask is taken back after the file was closed; every step keeps Undo and a field for a word |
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
- Functions over 100 lines: `agora health` lists them; the first are in `kernel/src/eased.rs` and `plane/src/graph/faces.rs`.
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
