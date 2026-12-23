# Development plan

[Product map](docs/MASTERPLAN.md) · [Rust boundaries](docs/WORKSPACE.md#migration-boundaries) · [Contracts](docs/ARCHITECTURE.md#project-architecture) · [Requests](docs/BACKLOG.md)

**Status (2026-12-23).** Ludwig is one program on one site: Ludwig 2D at the root, the pad in front of it by the key at the
bottom left.

- **2D** is qualified through N11, with Offset and Array since: by hand, by typed call and over stdio MCP
  (`ludwig draft mcp BOOK`), down to the issued page (SVG and PDF at true size).
- **The agent** draws in a saved book or beside the hand in an open window (`ludwig draft open BOOK`). A local 9B model got
  four of five tasks right with no wrong save. A hosted model is replayed, not yet tried on a real server.
- **3D:** our own solid kernel makes, checks and measures bodies with flat, round and turned faces, joins and cuts them, hollows them and
  eases their edges, draws their sections and elevations, and runs the 3D mode (group 7).
- **The linked opening** is done but for L6, which waits for its first caller. DXF goes out and comes in. Families are built (R5), and
  group 4 is done: the owner tests it on the test site. S2 and S3 are done: our kernel joins and cuts bodies with flat and round faces. 3D has the whole window (W1) and both modes have views to choose from (W2). The owner answered W3 and ART on 2026-12-23. Modes of one's own are built (M1). A door is taken out of a wall by hand and by call (K2c). Elevations are drawn from the solids (K4), and a page lists the parts (K2g). Construction lines are built (F1). The lengths and shapes of F2 are built. Revolve turns an outline about a line, and turned parts are joined and cut like any other (K3b). Ellipses and smooth curves are drawn, cut, snapped to and exact in DXF (F3's 2D part). Round parts are seen at a slant, and all but rings are cut at one (F3, F3b). A part picked in 3D says what it clashes with and what is nearest (K5a). The solids leave as STEP (K5c). A part is hollowed out and the rims of its ends rounded or cut off (K5a, K5b). Level marks and leaders keep to their point, through a view too, and leaders come in from DXF (F4). An agent's proposal shows on the drawing and waits for a yes in the window (N3.7d). Flat faces cut cylinders at any slant (F3b). The pad has its Art mode, with the media, exact shapes and guides (A1), and there papers are cut, torn and parted with scissors (A2), lines and labels shine as neon and LEDs (A3), letters are typed (A4), shapes are screen printed (A5), and lines, labels and areas get a job for a laser (A6). A wet patch is fast enough (A7), and chalk is worked out but no key shows it yet (A8a). Next: chalk as a stroke of the book, then in the page (A8b, A8c).
- **Waiting on the owner:** a look at the changes listed in
  [BACKLOG](docs/BACKLOG.md#waiting-on-the-owner). None of them holds the next step.

## Now and next

This queue is the one order of work, and the one place for a step's state. [PLANE](docs/PLANE.md) (2D),
[KERNEL](docs/KERNEL.md) (solids), [AGENT-MODEL](docs/AGENT-MODEL.md) (the agent) and [BACKLOG](docs/BACKLOG.md) (requests)
point here. Done steps keep their receipts in git, BACKLOG and [PLANE "Reviews"](docs/PLANE.md#reviews).

**Each step.** Its exit only; types and the test first; one crate at a time; the diff reviewed; a three-line receipt (step,
exit, commit). A geometry step writes its exact invariants first: input order and reversal equal to the bit, Euler's count,
closed-form areas. A fix starts with a failing regression in the owning crate. A step that waits on the owner never holds
the next one. A step that reaches a client says what to try on the test site, checked on the published build.

**Checks.** The full checks run on the commit in the background while the next part is written; the push waits for green.
Measured 2026-12-22: 982 tests run in 15 s and a rebuild after an edit takes under 3 s, so no test is worth cutting. Waiting
on full checks took 95 minutes of 4.9 active hours. Measure again after the linked opening.

### The order: groups 1 to 6 (V123, owner, 2026-12-22); 7 and 8 follow (V135, V136)

Steps that open the same code are built together. The owner's testing of the look and the use starts **after group 4**; groups 5 and 6 change
little that shows, so they are built meanwhile. Each group: one design and research pass at its start, from the lab notes; one test scene that
grows, a small house with a door and a window, drawn, placed, printed, and sent out and back as DXF; small commits, each with its own tests and
breaks; one full check for each batch pushed. When only the timed check fails on a busy Mac, that check alone runs again, with the same limit.
At the end of group 4 the owner gets one list of what to try, with the looks that wait in BACKLOG; the answers are one round of work.

**Checked again for speed (V124, 2026-12-22).** The order holds: no step moves earlier without waiting on another. What is quicker is the
work round it. The full check starts warm in every session, lints and tests build side by side, and a timed check that fails runs
once more alone. Steps that share a file go in one commit, and one full check covers the commits of a group's part, while the next is
written. In groups 2 to 4 a thing drawn once and shown elsewhere is one mechanism, the placed view's, not three.

**1. Pages, finished** (the sheet's settings, a page's files). Done 2026-12-22: D1e, what is lettered or measured on a page stands in a
standard height (V103); V114d, a new page in Ludwig is A3, lying, until another size is chosen, and can be issued at once; V114e, an
agent reads a page's two corners with the sheets; P3, a legend of what a look prints otherwise, a word where layers told apart by
colour alone print the same, and Permit, Fire and Planting to start from. The sheet's settings now send an agent's own call.

**2. Blocks and groups, with DXF** (the placed view's code, picking, the DXF writer opened once). R3 is done 2026-12-22 (V109): a block is
made, placed, carried, changed in one place and taken apart, by hand and by call, and goes out to DXF and comes in as a block. V114c is done too: the 20 solid areas of the two real drawings
are in their pages' DXF files, as large as in the PDF. R4 is done too: items of several layers are tied, picked and moved as one, until
the group is dissolved; a copy of a group is a group of its own.

**3. A section of the model on a page.** S1b is done 2026-12-22: a line on a figure cuts the parts exactly, by hand and by call. The cut is a
figure that a page shows at 1:N and a dimension reads. It follows the drawing in the step of each change, in the page and in a saved book.

**4. Families, then the size pass.** R5 is done 2026-12-22: a door and a window made from blocks change by typed values, by hand and by call. Rules go
one way, from a value to the block's own edges; each type is drawn and checked before it is kept, and what breaks is named.

The size pass is done too: the pad and the drafting module are 2 % smaller, and their limits are down to what is measured.
The owner tests now.

**5. Solid cuts, flat and curved in one** (one design, one set of bodies, one comparison with OCCT; the flat cases pass before a curved one starts)

| Step | Work | Done when |
|---|---|---|
| S2 | Union, cut and common of flat faces, on bodies that may have curved ones elsewhere | Done 2026-12-23: the arched-frame qualification passes on our kernel, exchange files aside (K5); the frame cut from a box equals the swept one, edge by edge and by name; blocks a hair apart give a checked body or a named refusal ([KERNEL](docs/KERNEL.md#k2b-union-cut-and-common)). |
| S3 | Cuts through curved faces | Done 2026-12-23: a slotted round column and a curved wall with a door and a window match closed forms (1e-12) and OCCT (1e-9). Cuts that slant to a round face came with F3b. |
| S3b | A cut round face drawn | Moved to group 7. |

**The window** (V125 to V127, owner, 2026-12-23; after S3, before group 6). The basics first, set-ups for a project's phase only after them.
The owner approved the split's design on 2026-12-23 (V133).

| Step | Work | Done when |
|---|---|---|
| W1 | 3D has the whole window | Done 2026-12-23. The switch changes the whole window both ways and each mode keeps its place; 3D shows only keys that work there; an edit made in 2D shows in 3D after the switch. Extrude, Move edge and Section need a touch on the drawing, so their keys are in 2D. |
| W2a | Views to choose from in 3D | Done 2026-12-23. Top, front, side, bird's eye and eye level, one tap each, the last in perspective; a view can be named and kept. |
| W2b | Views to choose from in 2D | Done 2026-12-23. The plans, sections and elevations of the project, one tap each. An elevation is drawn by hand, or seen from the solids (K4). |
| W3a | Parts that follow (V133) | Done 2026-12-23: a `Pane` reads the book when it is painted, so the pad's own input does no more with four than with none; the page's part is W3b. A plan and a section are open at once: a change by hand in the worked one is in the other after the same call, each keeps its own place and zoom, and the worked part's input stays within its limit. |
| W3b | The view key and the five set-ups (V133) | Done 2026-12-23 (`apps/pad/windows.js`, `viewkey.js`, `setup.js`). At the top right of every part stands its view's name. Under it, on a hover or a tap: the five set-ups (one, two beside, two above, three, four), the views to choose from, and Custom. Bird's eye is called Perspective, and is one. A double tap on the name gives the part the whole window, and again the last set-up. The set-up is there again after a reload. |
| W3c | Edges that move (V133) | Done 2026-12-23. A drag of the line between two parts changes their sizes, a double tap puts it back. Four parts follow one edit in the browser check; four 3D parts share one upload of the solids. |
| W3d | Custom, the views manager (V133) | Done 2026-12-23 (`apps/pad/viewsets.js`). A person makes a set-up of their own: its shape, what each part shows, its name; changes, renames and removes it; and says which set-ups the view key offers. |
| M1 | Modes of one's own (V134) | Done 2026-12-23 (`apps/pad/modesets.js`). A mode is a named list of tools. The ones we give are presets; a person copies one, puts in any tool of 2D and the pad, names it, and finds it on the switch after a reload. It keeps the host of the one it was copied from, so a tool of both programs is by hand or exact as there. |

**6. Apart from the rest**

| Step | Work | Done when |
|---|---|---|
| N3.7e | An agent's address that stays (V105) | Done 2026-12-23. A second `ludwig draft open` of a drawing gives the same address and token, kept in the person's settings that only they can read. A taken port is said, and a flag makes a new token. |
| R5b | The agent guesses a family from examples (V111) | From two or three drawn sizes of one door an agent makes one block with values and types, checked as any family. Last. |
| D1d | Any language: a person's own fonts | The owner's idea (V102). Researched and designed; a font only fills in labels our lettering can't write (owner, 2026-12-22). A font file read in our own code, the outlines of the letters used kept in the book, and a small list to add and remove fonts. A label our lettering can write stays in it; one it can't goes, whole, to the first font with all its letters. A font that forbids embedding is refused by name. |

**7. The two kernels, finished** (V136, owner, 2026-12-23). "Finished" is this list and no more. The comparison with the reference kernel's
commands, and what NURBS, meshes, BIM and CNC need later, is in [KERNEL](docs/KERNEL.md#doors-kept-open). In this order:

| Step | Work | Done when |
|---|---|---|
| K2c | Join, cut and common as commands | Done 2026-12-23. A person and an agent take a door out of a wall, part from part, in one undo; the result follows both drawings, and a refusal names the part at fault (decision "A part may be made with others"). |
| K2d | Parts picked in 3D | Done 2026-12-23. A part is picked by any face where it is seen, for the same three commands, and the tool in hand in 2D is there again on the way back. |
| K2f | A part split in two | Done 2026-12-23. A straight line of the figure splits a part, each half with its own name; both follow the line and the outline. |
| K2e | What a part is | Done 2026-12-23. A part has a role (wall, door, slab and so on) and properties of its own, given and read by a person beside a part picked in 3D, and by an agent. |
| K2g | A list of parts on a page | Done 2026-12-23. A page lists the parts of one role, or all, with their size, count and properties; the list follows the model, prints, and goes out to DXF (decision "A page lists the parts, and keeps none of the rows"). |
| S3b | A cut round face drawn | Done 2026-12-23. A curved wall with a door and a window shows in 3D without gaps, every triangle within the bow asked for ([KERNEL](docs/KERNEL.md#k2b-union-cut-and-common)). |
| K4 | Elevations and hidden lines | Done 2026-12-23. A line picked on the plan and a side give an elevation of the solids: exact visible and hidden lines, each with the faces it came from, that a page shows at 1:N and a dimension reads (V137; decision "An elevation is seen from a line of the plan"). |
| F1 | Construction lines | Done 2026-12-23. A line without end, and one from a point on, that snap, carry dimensions and never print (decision "A construction line is an item without end"). |
| F2 | Shapes and lengths | Done 2026-12-23. Break, join, equal parts, stretch and align; union, cut and common of closed shapes; an offset of a region with islands. Dimensions follow each of them. |
| K3b | Turned solids | Done 2026-12-23. An outline turned about a line: cones, spheres and rings with exact volume, against closed forms and the independent kernel. The kernel makes, measures, cuts and draws them ([KERNEL](docs/KERNEL.md#k3b-turned-solids)), and Revolve turns them by hand and by call. Parts that touch one, or cut it level or through its axis, are joined to it, taken out of it or shared with it. Slanting cuts of cylinders came with F3b. |
| F3 | Ellipse and smooth curve | Real items with an exact ellipse and a curve through points, in snaps, trims and DXF. The first new kind of curve since arcs. Done 2026-12-23; in 3D the slants came with it and F3b. |
| F3b | The rest of the slants | Done 2026-12-23. A cone and a ball are cut by any plane. Joins and cuts may leave an ellipse as an edge, as a pin that goes at an angle through a wall (decision "A solid's edge may be a part of an ellipse"). Refused by name: two round parts that cross, and rings, cones and balls joined at a slant. |
| K5a | Wall layers and distances | Done 2026-12-23: the kernel makes a layer of a solid and measures how two stand to each other; a part picked in 3D says what it clashes with and what stands nearest (decision "A picked part says what it stands beside"). Shell makes a part hollow, open at either end or closed (decision "A shell and eased rims are values of the part"). |
| K5c | STEP out | Done 2026-12-23: every part leaves by its name, with named faces, in all its places; the independent kernel reads the same back. Export STEP in the file panel, and `ludwig draft step BOOK`. |
| K5b | Rounded and cut corners in 3D | Done 2026-12-23: the kernel rounds and cuts edges with a constant size (decision "Edges are rounded on the body itself"), and Rim does it round either end of a part, by hand and by call. |
| F4 | Leaders and level marks | Done 2026-12-23. By two picks and by call, in a figure or through a view on a page; out to DXF as lines, arrow and words, and both kinds of a file's leaders in (decision "A level mark and a leader are dimensions with one point"). |

**8. ART** (V131, V135, owner, 2026-12-23), after group 7: a crate `paint` and a module of its own, on the same book, commands and paper as the rest
(decision "ART is a third kernel in a module of its own"). From the easiest to the hardest. Where a tool has a real thing to
hold, it shows on the desk, as the instruments do. What the owner looks at stands in BACKLOG "Waiting on the owner".

| Step | Tool | Rests on |
|---|---|---|
| A1 | The mode, with pencil, pen, marker, shapes and construction lines in it | Done 2026-12-23: Art, the pad's third mode; its exact shapes load with their module on the first use |
| A2 | Collage: scissors, a torn edge, coloured and textured papers | Done 2026-12-23: Cut paper, from a drawer of twelve, and Scissors; both tear too |
| A3 | Neon and LEDs: tubes, points and strips with their light on the wall | Done 2026-12-23: Neon and LEDs draw a tube or a strip, or light a line or a label that is there |
| A4 | Typewriter on A3 | Done 2026-12-23: Typewriter strikes our letters on slab feet, ten to the inch, unevenly and through a worn ribbon |
| A5 | Screen print: one screen an ink, squeegee, dots, a hair out of place | Done 2026-12-23: Screen print pulls a squeegee across a shape, even or in dots; inks multiply |
| A6 | Laser: cut, score and engrave as three jobs | Done 2026-12-23: Laser gives lines, labels and areas a job; a sheet leaves as DXF for the machine, cuts half a beam aside |
| A7 | Speed test: how large a wet patch runs at 60 frames a second in Rust | Done 2026-12-23: 512 × 512 wet cells in 12 ms of a frame's 16.7 with vector instructions, 24.4 without, under Node; paint stays in Rust on the processor. A browser and a phone are still to be measured |
| A8 | Chalk, pastel, charcoal: (a) the surface and the sticks, (b) as strokes in the book, (c) in the page, (d) on a print | (a) done 2026-12-23, crate `paint`; no key shows it yet |
| A9 | Spray can and stencils: distance, tilt, speed, drips | A8's surface; A2's cut shapes |
| A10 | Brushes we generate, with ink | a tuft of bristles; first a check that no patent claim covers it |
| A11 | Ink wash and coffee, with a cup that leaves its ring | water in paper |
| A12 | Watercolour, with the palette and its empty wells | A11; pigments that mix as paint does |
| A13 | Oil, acrylic, palette knife | thickness with light on it |

### The ground first (V95 to V97)

Done 2026-12-22. G1: a book in the browser is kept in its database. G2: the document is a crate of its own (`book`), so the 3D
engine can read a book without the pad; the pad's module grew 3 % gzipped, over the 1 % aimed for. G3: the general specs are
gone, and the drawing book is the only project document described.

### The linked opening (Linked 2D, Linked opening and U5 in one)

One figure, one test scene that grows with the steps: the [flat frame](docs/KERNEL.md#flat-frame), shown at 1:50 and 1:10, six
copies in 3D, its opening widened to 1,000 mm. Rules: decision "The project is a book, and a page shows a figure through a
placed view". Done when [the acceptance test](docs/ARCHITECTURE.md#the-first-linked-project) passes by hand and by typed call.

Done 2026-12-22:
- L1, a placed view in the book, on screen and on the issued page, at the same line widths at every scale. A view of
  10,000 paths takes 4.5 ms to build again after an edit and 0.03 ms to press on.
- L2, a dimension through a view reads model millimetres, follows the figure and moves with its view. A span keeps its name
  through a cut. One edit on 10,000 paths with 1,000 dimensions takes 0.2 ms (80 before).
- L3, first part, **Move edge** (V96): the opening goes from 980 to 1,000 mm about its centre in one undo, the same bits by
  hand and by call, and an edge that would fold the shape is refused by its name.
- L3, second part, **Place view**: a figure, made with New figure in the sheets, goes on the page at 1:N, the same bits by
  hand and by call. Pages and figures show apart, each with its own place on the screen.
- L3, last part, **picking through a view**: a dimension on the page and Move edge take the figure's own curve, the same
  one from the 1:50 and the 1:10 view, by hand and by call. Widened in one view, the opening measures 1,000 in both.
- L4, first two parts, **parts in the book**: a solid is a record that names a figure's paths, a depth and its places,
  and the engine follows it. Each of six frames is 52,524,000 mm³, loses 2,124,000 mm³ when the opening is widened, and
  comes back with the drawing in one undo. An edit beside a wall of 900 openings costs it 0.6 ms (229 before).
- L4, last part, **Extrude**: the frame's outline and 90 mm make the part, the opening its hole, by hand and by call
  alike, in one undo.
- L5, first part, **what a change reaches**: the proposal for a wider opening names the two jambs, the frame in its six
  places and the two pages that show it. A hand edit makes it stale.
- L5, second part, **a program opens a figure**: over a saved book it draws the frame's figure, makes it solid and widens
  its opening with no window at all. Beside a person it stays on their sheet.
- L5, third to fifth parts, **3D in the page**: the 3D mode shows the parts beside the sheet, on our own kernel (136 KB
  gzip, fetched when 3D is first opened). In a real browser: 90 typed and a pick make the frame, Move edge widens its
  opening and the solid follows, undo brings it back, a tap names a face, and a reload opens 3D again. The old 3D page, its bridge, `ludwig serve` and the
  engine's own document are gone; the exact section and the arched frame's checks run on a book's parts.
- L5, last, **a program makes a figure**: over a saved book with one empty page it makes the figure, draws the frame,
  extrudes it and places the view, with no window and no hand.
- D1, first part, **small letters**: the lettering has a to z, a word space, ² and ³ and the marks of plain writing, on the
  standard's grid (7 high, tails 3).
- D1, last part, **a label**: the text key in 2D and the call `text` letter a label; it is changed the same two ways, scaled
  and moved as a note is, and issued as strokes. A figure is labelled on the page that shows it.
- D2a, **a figure as DXF**: `ludwig draft dxf BOOK FIGURE` writes it in mm at true size, arcs as arcs and text as text, and names
  what is lost. A program that is not ours read the arch, the circle and the unit back exactly.
- D2b, **a page as DXF**: the page is the file's paper. Each figure lies once behind it at true size, and each placed view is a
  window at 1:N. A page with a scale of its own is one window onto its drawing at true size.
- D2c, first part, **the DXF reader** (`book::dxf::read`): lines, arcs, circles, polylines and text of a file's model, in mm at true
  size. The unit is the file's or the caller's word, never a guess. Everything else is counted by kind and reason.
- D2c, last part, **many items in one edit**: 50,000 polylines go into a sheet in 0.09 s, where each used to look through the whole
  sheet and sort it again (54 s). Moving, undoing and refusing a long batch gain the same way.
- D2d, **DXF in, a command**: the row `import_dxf` and `ludwig draft import BOOK FILE` make a figure of a file in one undo, and the
  proposal's notes name what was not read, changed or moved. A file written by a modelling program on this Mac came in exact.
- D2b, its open check, **a page read by an independent reader** (2026-12-22): no errors, and its windows lie where the page prints them.
  It had put a turned window 10 mm off, as it takes no target beside a turn; windows are now aimed by their middle alone.
- D2e, **blocks**: a copy's lines, arcs and words lie where the format puts them, mirrored ones too, in copies of copies and in
  rows. In two drawings of a real project all 163 copies are drawn, and every point
  lies within 0.0000001 mm of where an independent reader has it.
- D2i, **the page's file writers in a module of their own**, `files.wasm`: the pad's module has 8.8 KB of room again, for the title
  block and more letters. The file panel exports DXF too, and says what a file lacks.
- D2g, **an import tells its size** and what its unit was taken to be. One of the two states millimetres and is drawn in metres: its
  house came in 37 mm wide without a word.
- D1b, **a title block**: a strip at a page's bottom right. Six words are typed in the sheet's settings, three of them once for the
  whole book; the drawing's name, the scale and the paper are read from the sheet. It is in every file the page is issued as.
- D2f, **DXF in by hand**: a file picked with Open file, or dropped on the page, first shows its size, its unit and what is not
  read; Import makes the figure in one undo. A 5 MB file shows in 0.9 s and is in after 0.7 s more, on this Mac.
- D2j, **the page reads a DXF file in the files module**, which hands the drafting module a drawing already read. That module
  has 19 KB of room again, for more of the format and more tools.
- D1c, **letters of Greek, German, French, Italian and Spanish**, with their marks and signs, in our own strokes: on the sheet, in SVG and
  PDF, and as text in a DXF file, which reads back as typed.
- D2h, first part, **paragraphs in**: a DXF file's MTEXT is one label to a line, each where the file has it: on the left, in the middle
  or at the right, turned, spaced and broken at its column. Its fonts and colours are dropped.
- D2h, second part, **free curves in**: an ellipse, a spline and a stretched circle are arcs within 0.01 mm of the curve at true size, and
  that is told. In two drawings of a real project they lie within 0.007 mm of where an independent reader has them.
- D2h, third part, **hatches in**: a DXF file's filled areas with their holes and islands, a pattern with its lines where the file has
  them, and a solid area in its own colour. In the same two drawings 20 areas are
  read, each as large as an independent reader has it; one hatch, open by up to 172 mm in the file itself, is left out and told.
- D2h, last part, **dimensions in**: a DXF file's dimension is the lines, arrows and number the file keeps for it, in one pen, and that is
  told, as they no longer follow what was measured. Areas filled by their corners come in with it. Leaders come in since F4.

| Step | Work | Done when |
|---|---|---|
| L6 | A name that is needed is there | With the first tool that writes from a pick in 3D: a missing or ambiguous face name blocks the write and says which. No step before S1 writes from such a pick, so it waits for one. |

### One real drawing, start to finish (V106)

Two drawings of a real project, read on the owner's Mac only, showed three faults at the first try.
Done: R1, an imported drawing is seen (2026-12-22). Import shows all of it; "Show selection or all" on the zoom key does so at any
time; a house that comes out 39 mm wide is doubted before Import, with its size in metres.
Done: M1, one modelling space, and the sheets apart (V107, 2026-12-22). A new book in Ludwig opens on the plan, 0,0,0 in the
middle; the layers list Model and Sheets apart; the pad keeps its sheets and traces.
Done: M2, the space looks grounded (V110, 2026-12-22). A small cross at 0,0,0 in 2D and 3D, and a soft shade under the solids.
Done: R2a to R2c, layers (V113, 2026-12-22). The book keeps them, and Ludwig lists them between the model and the sheets, each with
kind, look and visibility inside. What is drawn goes on the picked one; a page's view leaves out the ones you say. By hand and by call.
A DXF file's layers come in and go out with their look, and the import asks once, by colour, for the weights a file does not give.
Done: R2d, from a file to an issued page (V114, 2026-12-22). Both drawings are on pages at 1:100 with dimensions, a label and a title
block, and left as PDF and DXF. An independent reader finds no error in the DXF. What was missing is V114a to V114e in the ledger.
Done: P0, one plan or section a page (V114a, 2026-12-22). A placed view shows a part of its figure, by a box dragged over it or by call, and
is clipped to it on screen and in every file. The same two drawings are nine pages at 1:100, on A3 and A4.
Done: P1, a page prints in a look (V121, 2026-12-22): black, grey or as drawn, but for the layers and kinds its look names. The screen,
PDF and SVG show the same colours. An agent sets it by call; a new page in Ludwig prints in black.
Done: P2, the look by hand (2026-12-22): in the sheet's settings, with a touch on the page that says how a thing prints, and why.

### Drawings that can leave (V98)

### Solids with arcs, then cuts (K2b and K3 in one)

Done: S1, arcs in solids (2026-12-22). Outlines may have arcs and openings may be round; the arched frame gives its fixture's values
through the engine; what the check can't judge is refused by name. The default build runs our own kernel. The first comparison kernel
is gone with 113 packages of 191; OCCT stays as the independent check.

### After that

| Step | Work | Done when |
|---|---|---|
| Drawing sets | The shared plot (O4, O4a), Ludwig's views to trace in the pad (P4, V45): all three need K4 (group 7) | Issue pinned plans and sections. Verify a revision across the set and a repeatable offline job. |
| The agent's panel | N3.7d, the chat (O6), the platen (N3) and the key layout (V16, V13), in one round; the owner's look and ranking are here (V138, V139), so it may come earlier | The proposal on the drawing and the panel with its yes, no and words are built (2026-12-23, [AGENT-MODEL](docs/AGENT-MODEL.md#hosts)). Left: the chat, the platen, the key order, and a proposal shown in 3D, where only its words show now. Exact 2D and 3D come first among the keys. On another sheet than the open one an agent may propose, naming the sheet, and never write (V104). Later the owner's host links the crate, when the table has a versioned interface. |
| U7 | Optional cleanup and meaning (V57) | Preserve rough intent. Review a proposed repair independently of classification. Reopen, undo and replay with the agent disabled. |
| K6 | Later geometry: sweeps, lofts, free surfaces, reading STEP | Qualify by consuming use and independent checks under [KERNEL](docs/KERNEL.md#operations-and-queries-by-stage). Retire comparison code by capability. |

Kept in the backlog until linked views exist: Pad media and paper (S6.4 onward), cell patterns (material M2) and standalone
export. Product workflow selection stays with the owner. The milestones below give
scope and evidence.

## Follow-on architecture milestones

These milestones record scope and evidence. The queue above owns the order.

## 1. Qualify the 3D comparison backends

One neutral runner reads `fixtures/modeling/frame-detail.json` and drives any kernel through the same eight operations: sketch,
extrude, cut, instance, edit a shared dimension, section, STEP out and back. The values are derived by hand
([frame-detail.md](fixtures/modeling/frame-detail.md)); six failure cases and a near-coincident cut run in fresh documents.

- **OCCT 7.9.3 passes** 139 of 139 checks on one Mac (2026-12-09), volumes within 1e-6 mm³ (2e-5 through the metre file),
  with identical numbers on repeated runs. Without `--features occt` the command exits 3. Another program built on OCCT
  7.8.1 read both STEP files with the same bounds, volume and two R1275 edges.
- **Truck 0.6 failed** 22 of 88 checks and 5 steps, and went with step S1 (2026-12-22); its findings are in git, `crates/geometry-truck/README.md` at `2db1b58`.
- **Ours** gives both fixtures' values, the arched one too, through the engine, and since S2 passes the full run of steps but the exchange files (99 checks).
- The kernel runs on a worker thread; past `--timeout` seconds the report ends with a failing `watchdog` step.

Open:

- [ ] Exchange: losses on a second round trip through a receiving application, more fixtures, the supported subset.
- [ ] The better run repeated on a second machine or a clean build with the same numbers.
- [ ] The baseline recorded with timings and peak memory, and comparison code out of the product build as our own
  capabilities qualify. Independent fixtures and a separate test runner stay until the comparison work ends.

## 3D to try

On the test site, or locally (DEVELOPMENT "Test site"), with a browser that has WebGL2:

1. In the sheets make a figure with New figure, and draw a closed path on it, with another in it as its opening.
2. Tap 3D. Type a depth, then pick the outline: its solid stands beside the drawing, with its size and volume.
3. Take Move edge, choose "Opposite edge too", and pull a side of the opening. The solid follows; one undo brings both back.
4. Turn the solid by a drag, move it with Shift or two fingers, zoom with the wheel or a pinch. A tap names a face.
5. Reload. The drawing, the solid and 3D are there again.

A path may have arcs, and an opening may be round. `crates/cli/tests/cli/engine_occt.rs` checks the arched frame on the
independent kernel and `crates/engine/tests/engine/linked.rs` on ours: 63,457,819.06421 mm³, and 61,333,819.06421 mm³
after the opening is widened.

## 2. Establish the document and commands

Implement the minimum document for the fixture, typed modeling commands, expected-revision checks, preview, undo/redo and versioned save/reopen. Verify that changing a shared definition updates every instance, a failed edit preserves prior state, and a reopened document reproduces geometry and units. UI, MCP and the AI client submit the same commands through one validated dispatcher. See [the document and job contracts](docs/ARCHITECTURE.md) and [commands](docs/COMMANDS.md).

## 3. Qualify the native harness and MCP

During shared 2D, serve the drafting tools over stdio MCP (N2) and score saved drafting tasks through the same command session. After basic 3D, exercise drawing, snapping, sectioning, measuring and editing a solid in the native host. Run the same edit through local MCP and the built-in harness. Verify the proposed changes, final dimensions, rejection of a stale proposal and single-step undo from either client.

**What to test (MCP, N2):** add `ludwig draft mcp /path/to/book.json --approve ask` as a stdio server in an MCP
client that shows forms, and ask it to draw a line from (0,0) to (30,40) with a length check of 50. The client
shows a form, "Commit this drawing proposal? line on sheet-1: makes 1 item (length 50); 1 check passed.": untick
or decline it and the book stays as it was; tick it and the line is in the book when the pad opens it. A
headless client closes the form and is refused `not_answered`, nothing saved. With `--approve checked` the same
request commits once the client's own prompt allows the call.

Measure p95 frame time, snap latency and edit latency separately on the fixture and a larger instanced scene. Target a 16.7 ms frame budget for interactive orbit on the documented reference laptop. Establish edit and memory budgets from the first measurements.

Expose the implemented operators and commands to the AI client through a generated tool schema, bounded inspection and exact measurement, typed plans validated before execution, and propose/approve/commit with provenance. See [commands](docs/COMMANDS.md) and [AI and agent integration](docs/spec/15-ai-and-agent-integration.md).

## 4. Ship the offline desktop workflow

Package the browser editor and local engine for downloadable desktop builds. Validate on clean target machines. A user should open a DXF profile, model a part, save and reopen the project offline, then issue a STEP solid and a dimensioned vector PDF. Verify units, placement, curves and dimensions in independent receiving tools. Publish the subset of entities tested for each format.

## 5. Connect projects to construction workflows

Link IFC models, preserve source identities across revisions and issue BCF findings. Test a changed opening against its schedule and factory export. Open the issue in two independent viewers. Pilot the workflow with a work preparer and measure unaided completion, time per revision and accepted discrepancies.

## 6. Pilot the paid service

First run a pinned drawing job twice offline with no server or model provider. Compare it with the same
job in an isolated worker. Pass [publication and recovery](docs/ARCHITECTURE.md#headless-jobs-and-publication)
and the [Studio review](docs/PROCESS.md#studio-records). Pilot one repeated client handoff through a
separate subscription host. Require repeat use and reproducible delivery before expanding the service.
