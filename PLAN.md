# Development plan

[Product map](docs/MASTERPLAN.md) · [Rust boundaries](docs/WORKSPACE.md#migration-boundaries) · [Contracts](docs/ARCHITECTURE.md#project-architecture) · [Requests](docs/BACKLOG.md)

**Status (2026-12-27).** Ludwig is one program on one site: Ludwig 2D at the root, the pad in front of it by the key at the
bottom left. The two engines work and follow each other. The faults the review of 2026-12-23 found are mended, and seven
groups of features have one core each.

- **2D** (`plane`, `drafting`): lines, arcs, ellipses and smooth curves, snapped, cut, combined, dimensioned and placed on
  pages, by hand and by call; out as SVG, PDF and DXF, DXF in.
- **3D** (`kernel`, `engine`): extruded and turned bodies, joined, cut, hollowed, their ends rounded; sections,
  floor plans, elevations with hidden lines, distances, STEP out. A change of an outline rebuilds only the parts that rest on it.
- **The agent** draws in a saved book or beside the hand in an open window, over MCP or the command line. A proposal shows
  on the drawing and waits for a yes. A local 9B model got four of five tasks right with no wrong save.
- **The pad** has Sketch, Design, Art (A1 to A7) and modes of one's own.
- **Next step:** the first open row of [the next steps](#the-next-steps-in-groups-owner-2026-12-27-v265).
- **Waiting on the owner:** a look at the changes in [BACKLOG](docs/BACKLOG.md#waiting-on-the-owner). None of them holds the next step.

Finished steps and their receipts are in git (this file at `e2af387`; T1 to T10, DS1 to DS4, DS6, DS8, G6b to G10, LC2 to LC10 and OC15b to d at `b5af8c59`; OC15e and f at `fd9e9ec3`), the ledger and [PLANE](docs/PLANE.md#reviews).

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

**Checks.** Format and clippy first, as they take seconds. A change of the page runs all of `tools/pad-check.mjs` before its commit, 88 s, and not only the
parts beside it: a style's name reached two other windows on 2026-12-26. The full checks then run on the commit, in a copy of their own, while
the next part is written; the push waits for green.
About ten minutes in all, 2,040 tests of the workspace in 103 s of it (2026-12-24, other programs running).

### The next steps, in groups (owner, 2026-12-27, V265)

Before anything else in this file. Showing comes before shapes: the one real use so far stopped on showing, ten minutes for one orbit, and no shape was
missing. A group is what one kind of check covers, so a step runs that check and not all of them; the full check runs once a group, before its push.
Groups 1 and 2 are built: the faults (X24), and showing (CAM1, CAM5 a, LOOK1). Group 3 is for a test with the owner. Group 4 waits for what they say there.

| Group | Step | Done when |
|---|---|---|
| 3 With the owner | The looks in [BACKLOG](docs/BACKLOG.md#waiting-on-the-owner), CAM1, CAM5 a and LOOK1, the sketch pad inside Ludwig.app, and the questions on cameras | What they say has its row |
| 3b One Ludwig, first half | After the test, if it is merged: ON10, then what is open of ON2, ON3, ON5 and ON6 | |
| 4 Cameras (book, engine, then page) | CAM2, CAM3, CAM4 a; CAM4 b to CAM6 after 4b | |
| 4b One Ludwig, second half | ON4, ON7, ON8, ON9, in this order | |
| 5 Shapes (kernel; no owner) | OC15g a and b, OC15h a and b, OC15i | As their rows say |
| 6 Local models (at night; no owner) | Three models ranked on the same jobs, five runs each, then OC11g a | Each has a saved result; a is measured against it |

### One Ludwig (V267 to V279), on the branch `one-ludwig` until the owner has tried it

The pad becomes a mode, and one window lists what the project holds. This takes the place of "Ludwig is one program; the pad is its sketch supermode". The words: a **drawing** is the model seen in 2D at a size, a scale and a look, with 2D things on top; a **sketch** holds anything in 2D and is never bound to
the model; a **model** is one state of the building, the live one or a frozen one; a **phase** has models under it. A **view** looks, a **mode** only changes the keys,
and a **type** is never asked for: what has none stands, prints and is listed like the rest.

| Step | Work | Done when |
|---|---|---|
| ON1 | **Built.** A drawing goes and the solids drawn on it stay; two presses on a solid open its outline | Every drawing of the steel house is removed and all its solids stand, the same to the bit |
| ON2 | The words on the screen, in the help and in what an agent reads: project, drawing, sketch. The names inside the file stay. Open: page and "Sheet N" | No old word is left on the screen; an agent's jobs come out as before |
| ON3 | **Built**: one window with three signs, Sketches, Drawings, Layers; the mode says which comes first. Open: the eye of a layer hides it in the drawing touched alone, or in 3D alone if that was touched, and the window's title says which | The two lists are one code; a layer hidden in one drawing shows in the others |
| ON4 | Drawings in drawings. Live, to scale, cut to a box and with layers left out they are placed already; new is a drawing that holds others, a look for each placed one, a line that names the drawing it comes from, and Match between drawings (scale, look, layers, cut) | Five details on one overview without their dimensions, each still whole in its own drawing, all following one change |
| ON5 | Sketch is a mode of Ludwig. **Built**: a, the first mark lays a sketch over the drawing; b, Sketch pressed in 3D lays one over the model, which stays as it is now under it. c, a key keeps what is behind as a picture on it; Mirror carries a pencil's strokes. Open: the opacity of the sketch and of what is under it linked or apart, in Edit | A sketch lies over a drawing and over a camera's view; what was kept shows the same after the model changed |
| ON6 | The keys. **Built**: Sketch, 2D and 3D in one switch, with the order of V273; the mode follows the view that is touched. Open: Sketch: Select, Draw, Shapes, Instruments, Notes, Craft. 2D: Select, Draw, Change, Annotate, Solids. 3D: Select, Place, Solids, Shape | Every row has one home, a check counts them; each is found by its everyday word |
| ON7 | The file. Lines that are computed from the live model are made again and not saved; a frozen model is a packed part, read when opened; one damaged part never closes the project. `/research` first | The steel house with five frozen models is smaller than it is today alone, and opens as fast |
| ON8 | Models, the window's fourth key, as a list like the layers: the one in hand is live, a locked one is frozen, an eye shows another one faint beside it. To work in a frozen one, the live one is frozen first | Freeze, look, go on from an old one and come back, by hand and by call, each one undo |
| ON9 | Phases as headings over the models, and the first use of `check`: an agent gives the types that are clear, and the report names what is unidentified, missing or extra | A model without types gets them by one request; what is left is shown in 3D |

| ON10 | The pad of its own goes: the switch `LUDWIG` (204 times in 39 files), `pad.wasm`, and the page's old frame; the public page starts empty but for the Steel house. Room in the page's module, which has about 3,000 bytes left of 933,888 (gzip) | No switch is left and nothing in Ludwig changed: its page check as before. The module has room for the cameras, by smaller code or a limit the owner agrees to |

| ON11 | A sketch is a small project of its own (V284). **Built**: its background, a layer that hides and locks with it. It shows only with its sketch in hand. Open: layers of its own in its row, files, pictures and links attached to it, and that the background is renamed and deleted with its sketch | A sketch is hidden, locked, copied and deleted with all that belongs to it, and shows it in one place |

From the first test (V280 to V285), in this order. What takes minutes is mended while the owner tests and goes on the trial at once; these take longer:

1. **On round an instrument**, first and before ON10, as only a hand can judge it and the owner has it in hand now. A line drawn along an edge goes on along the next one past a corner. It
   turns once the pointer has gone about 10 px along the new edge (14 px for a finger) and is nearer to it. A stroke then remembers each edge from its sample on (`crates/book/src/outline.rs`), as
   strokes ended at each corner would thin there. Never through a lens. Done when a line round a set square has three sharp corners and one undo.
2. **No colour** for the ground of a hatch, so that what lies under it shows; after ON10. A line without a colour is no line. Done when a hatch without a ground shows the same on the page, in a DXF and for the laser.
3. **Own line types**, after ON10. A **+** in the line type key opens a small window with a strip of a few lengths: a tap makes a piece line, gap or dot, a drag its length, a slider how strong it
   is. Lengths go with the line's width, as `Dash::Own` has them; how strong each piece is, is new in the file. Done when one made on a phone in ten taps shows the same in a DXF.
4. **The scale placed on a page** as a bar of its own. The key and its window are built.
5. **The clean-up of the round**, before the merge: `exec` (`pad/command.rs`) grew past 100 lines and `read` (`pad/envelope.rs`) by 11; both go back to what they were on `main`.

The owner tests after ON3, ON6 and ON8. The order since 2026-12-27 (sharpened, the owner agreed): once it is merged, ON10 first, as every later step would be written round the switch and has no room; the cameras
before ON4 and ON7 to ON9, as they hang on none of these and showing live to a client comes first; a frozen model waits for the smaller file, and a phase for the models.

### Cameras, lenses and rails (V266), between the two halves of One Ludwig

A kept view is a camera already: a name, a place to stand and a look. So nothing new is stored beside it. A view just shows, and its camera stays out of
sight; the camera's window turns it on: its frame, its lens, the other cameras and the rails as thin marks in 3D. Closed, all of it is gone.
The owner's answers (2026-12-27): the cameras are in the view key's window; showing live to a client comes first, so CAM4 a before CAM5 b.

| Step | Work | Done when |
|---|---|---|
| CAM2 | A kept view has a lens in mm or degrees, a format, and upright lines that stay upright (a shift of the picture). The usual values are not written, so older files stay as they are. By call: one row, `camera` | A 24 mm view shows what the formula says; picking and snapping hold; a shifted wall is upright to rounding |
| CAM3 | The cameras in the view key's window: one tap looks through, a small key beside the name opens the camera's numbers. Open, the view and the camera move together; what was moved is kept by Save alone, and says so until then. Chosen again without Save, the camera is as it was last saved | Made, set, saved, renamed, sorted and deleted by hand and by call; a save is one undo, a move is none |
| CAM4 | Rails. a: along a drawn line. b: through cameras a person placed. A shot says which camera, along which drawn line, at what height, what it looks at (ahead, a point, a part), and how many seconds. Without a line: go to, orbit, come nearer, rise. It is walked by length, so its speed is even, and soft at both ends. Ludwig says where it goes through a wall or loses what it looks at | A walk along a curve through the steel house, by hand and in one call; the line changed, the walk follows |
| CAM5 | b: a shot as pictures or a film, by the browser's own recorder. a is in group 2 | The film has the length and the size asked for |
| CAM6 | Aperture and focus: what is nearer and farther grows soft, in the picture only | f 0 is all sharp, as now |

### The order since 2026-12-25 (V220): commands whole, kernel whole, then alone

| Step | Work | Done when |
|---|---|---|
| T11 | Scale in 1D, 2D and 3D, on lines and solids, and Stretch on solids (V252). Not before the owner says so | A circle scaled along one axis is an ellipse; a solid scaled along one axis keeps its other sizes and its holes |
| DS7 | Layers and systems (V237, V250). After the talk about G11 | As the pictures; one press shows one layer alone |
| DS12 | Later, when the owner says so (V260). Settings as the cockpit (V259), an almost full-screen window opened from the file key's window: one table of settings, as there is one of commands; the window, its search, the command line and agents read it. a: the table. b: the window made from it, with Reset and what was changed. c: all commands with their short names, sets for hands used to older programs (the common 2D program's first), one's own. d: what goes on now: saving, 3D, checks, agents. e: profiles. An agent may change all of it but its own limits, keys and models | a: a test finds no kept value without a row or its reason. b: no row by hand. c: a taken name is refused with what has it. d: each fault shows with its way out |
| G11 | Systems (V237), one level above the layers: structure, facade, circulation, electrical, mechanical, landscape, interior, there from the start, and one's own. A layer belongs to one system; they are the tabs of the layers window. A tab shows, hides, fades, locks or picks all of its system at once, and is a chip in G7b. What a thing is suggests its system (a column: structure), and a person can say otherwise. The first dependency is G8b's: what goes along with floors and grid lines is set for a system. Others wait until a real case asks for them. The owner's idea of 12-25 may be what lies under it (V250): a smart layer, which has all that a layer has and attributes of its own, as the traces, the structure, the facade and the grid's. **Talk with the owner before building: that idea, the list, and which dependencies** | An old file opens with its layers under no system and looks the same; a post drawn goes to structure by itself; hiding facade leaves the rest |
| B4 | A flat face cuts a cone, a ball or a ring anywhere, and a round face may be left with any number of sides ([needs](docs/KERNEL-NEEDS.md)) | A dome over a square room and a tapered column in a wall join; the random tests of turned shapes refuse nothing but what touches itself |
| B5 | Two round bodies that cross at an angle: the edge is a curve of the fourth degree, kept with a bound that is told. | Pipes of one size and of two, and crossing vaults, against their integrals; no gap wider than the bound |
| B6 | A solid's outline may hold an ellipse or a smooth curve | A curved wall drawn by hand stands, is cut by a plan and seen from a side; its volume is the outline's area times its height |
| B3 | Reading STEP: first what Ludwig writes, then parts from elsewhere, taken when they pass our check. Free surfaces last, when a building asks for them | What was written comes back the same; a part of a kind we lack is refused by name |
| C1 | Each comparison gets a test of our own: a closed form, an invariant, or another way to the same number (cuts, turned bodies, the arched frame, STEP read back) | A fault put in on purpose, which the comparison finds, is found by the new test too |
| C2 | The comparison kernel goes: its crate, its feature, its tests and every word that leans on it, and what is left of the time before our own kernel. The pad's instruments stay as they are | [KERNEL's gates](docs/KERNEL.md#retiring-the-comparison-backends) are met; a clean copy builds, tests and runs with none of it on the computer; git keeps the last commit that had it, named in `docs/decisions/kernel.md` |

### The owner's comments (V175 to V219), in this order

A new comment gets its row at once. One is built at a time, pushed and shown before the next. Shown means: a line with the
link and one thing to try. BACKLOG's list of looks is kept short: newer work takes the place of what it replaced (V261). A step
starts with what the person will press, on the page, then what lies under it (V203).

| Step | Work | Done when |
|---|---|---|
| OC11g | Ludwig's own loop minds the small model (V211). a: a model thinks as much as suits it, a thought that finds no end is cut short and asked again, and an answer has its time by the computer: of nine jobs that went wrong on this computer six ended by their limits, not by a wrong answer. b: it hands in the few commands that the request's words call for, sets the size of the model's memory, and gives time by the computer. A key in the AI window sets a local model to quick or thorough (V214) | The jobs of the bench for a model of 4B, 9B and 12B, each more often right than on 2026-12-24 |
| OC11c | A look says in words how the solids stand to each other (V209): what rests on what, what stands behind, beside, over and between, the rows, each measured by Ludwig, beside the table of exact numbers, short and the same for every model. In a test on this computer a 12B and a 9B model placed 16 of 18 things right with words and table, 12 and 3 with the table alone | The five tasks (FH6) and the request of V207, before and after, on both models: more right, no more read |
| OC4 | The keys beside a tool: match properties in three places and more colours (V188), and keys for what is selected (V189) | Each match key changes what it says and nothing else, the standing one the layer too; a key that can do nothing is not in sight |
| OC17a | An agent points at things in the window of the person it works beside (V210); what they have selected and hold, it is told already | "Turn this round" with a solid picked is done by a 12B model with no question back (OC11g) |
| OC11b | From the live test (V205): what an agent draws on a figure that is not open has the pen of the open page, far too thin; the pieces of one row of bars are one thing; a second "Post" goes on from the first one's numbers; "four views" finds the tool; the window says when a tab cuts an agent off | Each by a test that fails first |
| OC10 | What stands can be changed: height, depth, place, slope. A figure is raised to a level or stood upright, an empty plan or section is made to draw on (V169) | By hand and by call |
| OC16 | The drawing shown to others, beside the live view (V208). b: a clean window with one view or all, to pick in a call. c: a link that a site offers for embedding plays in a view, with its sound. The picture never goes into the file; a film service that protects its picture is told as such, with no way round it | b: the clean window follows the drawing. c: a link plays with its sound |
| OC17 | The modules and the features that are ready bound together, by hand and over MCP (V210). First a map: each module, what it knows, who hears it today, and what has to be asked twice. b: after each step everyone hears the same short record: what changed, what follows from it, and what 3D or the measures found wrong. c: a setting the page has and an agent can't read or change gets a row in the one table; from a thing it is one step to its settings, its command and the view that shows it best | b: no module keeps a list of changes of its own. c: the map has no empty place without a reason beside it |
| OC6 | The included houses in Ludwig's own file, detailed step by step as tests need them (V175): the steel house, whose "See it built" works on the public site again, the leaning tower for steel in space once its rights are clear (V196), and one of concrete by the rule of V193, in place of the one the tests build. | They open from the list; a build can leave them out; no test needs the concrete house of now |
| OC13 | The window for plotting, with drawing sets (V182) | With O4 |

### From the last comparison (LC, V230), between the steps of A3

Three rounds against two other programs, on design by numbers, what can be built, the interface, agents, the code and the command line. What was wrong
in Ludwig is mended (V229). LC2 to LC10 are built; this is left.

| Step | Work | Done when |
|---|---|---|
| LC1 | The rest of it: by hand, a press on a dimension's number changes it in Design. By call, and for Extrude and Revolve by hand, it is built | The same dimension with a new number, one undo |

Not taken, with the reasons in the lab's note: a history of features to roll back, a solver, a language of formulas, a `set` command for all, joints
between bodies, a script tool, a typed command line for agents, a part kept without its bad step. Round faces that cross at an angle are B5; a rail
that rises is OC15d's mitre.

### Shapes along a path, spirals, stairs and roofs (OC15, V195, V198)

What Ludwig has no command for, found by four questions: which rows have a name and nothing behind them, what the houses and the
leaning tower need, what K6 left for later, and what a modelling program is expected to have. How each is made:
[KERNEL](docs/KERNEL.md#shapes-along-a-path-k6a-designed). Every one makes a part with a body, never a skin without thickness.

| Step | Work | Done when |
|---|---|---|
| OC15g | Sweep along a path that climbs. a: the kernel carries an upright profile of lines along lines and arcs that climb evenly, or level in between; lines give slanted flat pieces, arcs the rising faces of OC15e. A corner where it climbs is refused by name, as the two pieces would lie at different heights beside the path: round it, or let it lie level there. b: by hand and by call, along Spiral's line too. Its field needs a name of its own: `rise` in Sweep is the height over the path already. c: between an inner and an outer path, where lines may widen and arcs keep one centre | a: one arc is Revolve's body with the same rise; the volume is that of the same sweep without the climb, to rounding, as each upright slice only moves up; cuts and views of the whole without a line where two pieces go on in each other. b: a ramp along a spiral of three turns, cut by a plan and seen from a side; its time and size told. c: a straight ramp that widens. One that widens on a turn has an edge we lack and waits for B5 |
| OC15h | From outline to outline. a: taper, and to a point: flat faces. b: Loft, straight from one outline to the next, first corners matched and one key turning the match; arcs round one axis give cylinders and cones. c: Roof, each side with its slope; first a note on how hips and valleys are found when sides vanish or split, as that is the hard part | a: volumes in closed form. b: a twisted face is refused by name. c: a roof over an L and over a court, slopes unlike each other: one face a side, each in its side's plane, with no gap and none over another, and their plans add up to the outline's |
| OC15i | Panel from lines: three or four corners, or a closed line in space, and a thickness | A glazed roof of flat panes; corners that are not in one plane are told, with how far off they are |
| OC15j | Any one edge of a solid rounded or cut (part of OC15h until 2026-12-26: another operation, with nothing of a loft in it). After B4, which gives it round faces with any sides | An edge between flat faces, and between a flat and a round one; where three meet it is made or refused by name |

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

None is open (2026-12-27).

### 2. Joints: the engines, the agent, the command line and the window

| Step | Gap | Done when |
|---|---|---|
| FH6 | An agent has not yet built any of the house (V151). Built: the chapters as a file of steps, the page that plays them, five tasks scored by what stands (`crates/cli/tests/house/tasks.rs`) | `rows` gives a chapter as a worked example when asked, and the first reading stays under 25 KB. One local model has run the five tasks without it and with it, and both scores stand in `docs/decisions/agent.md` |
| FH7 | The long tests grew one by one, each with shapes of its own (V151) | Those that walk through many commands are rebuilt on the house's chapters. An old one goes only after a fault put in on purpose, which it finds, is found by the new one too. The small tests stay: they say what broke, where a house's test says only that the house did |
| X13 | No drawing on a face of a solid: a face's name doesn't last through a change (L6), and `WORK_PLANE` has no binding | A picked face carries a figure, which stays on it when the solid changes; a name that is missing or stands for two blocks the write and says which |
| X14 | Rows without a binding: grid, site, setback, envelope, floors, compare, option, and more (loft and sweep are OC15) | Each is built, planned here with its use, or taken out of the table. Level is built (G2): a named height, which a floor plan could be cut at; it is made by call alone, so its way by hand comes with the floors |
| VC3 | A page's print look goes by layer and by kind of line, not by what a part says (left of G2), and a part's own colour (LOOK1) shows in 3D and in its picture alone, as a page paints no faces | A print look colours a cut or seen part by any fact of it, or in its own colour, as 3D does by element, and a check can ask the same question |

### 3. The keys and the agent's panel

| Step | Work | Done when |
|---|---|---|
| N3.7f | The order of the keys (V139, V16, V13): exact 2D and 3D from drawings first | The keys a working day uses most are reached first, in both modes; the owner looks |
| N3.7g | A proposal shown in 3D, where only its words show now | A person asks, sees the change in 2D and 3D, and says yes or no in one place. On another sheet than the open one an agent may propose, naming the sheet, and never write (V104) |
| N3.7h | Beside the hand the agent's work is hard to see (V166, V170). Built: the window goes along to its sheet, and an agent sets its views | What it reads or measures lights up for a moment, with one short line; a step comes in softly; its last steps are a list, each a key to its place; after a file is read in the window shows all that came in, and a hatch that was left out says where it lies. What the program tells an agent says: do what is asked, add nothing (V171) |
| N3.8a | Undo survives closing the file: what each step changed is a part of the project's own file | A file closed and opened takes its last steps back; what someone else changed since stays as it is, and the answer says so |
| N3.8b | With Never ask a deletion runs too, once N3.8a is there (V204; V146 changes for this key alone). The three keys are built | A deletion under Never ask is taken back after the file was closed; every step keeps Undo and a field for a word |
| N3.8c | The record: each request in the person's words, each step with one line from whoever draws it, and Ludwig's own: when, where, what changed | An agent over MCP gives its line with `propose`; a hundred requests take under 8,000 tokens to read whole |
| N3.8d | The chat: tabs for open talks, one list with search for all, follows only at its end: built, kept in the project's file as `talks.json`. Next: what is typed there reaches an outside agent with the answer to its next call | A talk of a day scrolls without a stop, and is there after closing; Share and Export leave it out unless ticked |
| N3.8e | "Back to before this" shows first what would go: built, by hand. Next: the same by call, and "Undo only this" where nothing of it was changed since | Both by hand and by call; the talk is never cut |
| N3.8f | Finding: one ranked search over pieces of three letters, for the person and for a model | Ten questions about a hundred requests: nine right, each under 1,500 tokens |
| N3.8g | What holds for this project: up to 20 lines, given to every agent at the start: built, the person writes them. Next: an agent proposes one | An agent adds a line only with the person's yes |
| N3.8h | The Local model page helps a person set up (V206): where no model server answers it says step by step what to install and start, and proposes models by this computer's memory out of those we tested. Where one answers, as at the owner's, it is there to talk to at once | Tried on a computer without one; each model it names has a saved result on Ludwig's own tasks, and fits the memory |
| N3.8i | **a and b done 2026-12-26 (V262), and c's words; f waits for the owner's word, then d and e.** One way in to the AI, without a terminal. The owner took the local model for lost: it answers only where the program opened the drawing. a: `draft open` shows the window itself and finds its page beside itself; the same drawing opened twice shows the window that is there; it ends some minutes after its last window. b: a small app for the Mac, made by the system's own tool (`tools/mac-app.sh`), that hands it the drawing that was double-clicked: 1.4 s to the window, ten models found, the same window the second time. c: a page opened alone says at once what it lacks and what to do. d: another program's models over MCP: a page of help with the lines to copy; tried with a local model, one rectangle right in five requests. e: a server elsewhere with the person's own key, over N3.6: the window names who gets the drawing and what they keep, asks once, sends only to those that store nothing unless told otherwise, and keeps the key where this computer's tokens are, never in the drawing. f: the published page reaches the model server of the person's own computer (V264): `crates/agent`'s loop as a module of ours, loaded only then, and a page of help with the one setting that lets our address in; no library | a, b: from the file to the first answer without a terminal, twice in a row. c: seen before a key is pressed. d: the five tasks through the open window, scored. e: one real server does the five tasks; a used-up day is told in words, and nothing is lost. f: the same rectangle from the published page; without the setting it says which one, with the line to copy |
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
