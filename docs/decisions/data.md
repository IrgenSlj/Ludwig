# Decisions: what is known of a part

A part's record, the levels of a project, the one question asked of the parts, and what answers it: lists, the panel and hatches.
The index is [DECISIONS.md](../DECISIONS.md).

## A material is a record of the project, and shows in Paper at once (V291, V375, 2026-12-30)

- **Decision.** The project has materials: name, kind, colour, gloss, metal, clearness. A part, a place or a building type says one, or only a
  kind, which gives the hatch where cut. 25 are in the program's library, copied into the project at first use, so a later library changes no old book.
- **In Paper at once** (the owner's choice, V375, over a look of its own): a solid shows its material's colour unless the part has its own. A kind
  alone has a usual colour. Gloss and metal show in a view that has a light.
- **One way to give it.** `describe` gives a material by name, `material` makes and changes one. Two rows that give one would be two ways.
- **What is used stays.** A material goes only once nothing is of it; a part given it meanwhile in another copy of the book keeps its look.
- **The library's colours** were set by eye and the owner corrects them on a board: `crates/material/src/look.rs`.

## A part keeps the id of its building type and its own sizes (V358, 2026-12-29)

A wall made today must keep its thickness when tomorrow's needs another. Each building type is a project record with a stable id, and its
sizes, layer and material are the starting values for the next part. A part keeps its own outline and depth and that id. So a list finds
related parts after a rename, and changing a type rebuilds no solid. An ordinary solid can be drawn and counted without a type.

## A step that leaves a part without a solid (V229, 2026-12-25)

- **Decision:** a program's step is tried on the engine while it is still a proposal (`Pad::unbuilt`); if a part has a solid now and would have
  none, the step is refused with the reason. The hand's step is kept and the page says what was lost.
- **Why:** a program reads only the answer, and "ok" was false. A person sees the 3D, and may be half way through a change of an outline.
- **Rejected:** a warning in the answer (a model passes over it, and the book is saved by then); refusing the hand as well (an outline often
  makes no solid between two moves of its points).
- **Costs:** the parts are made once more for each step that touches one; only what changed is made anew. A program's first step waits for the
  engine to load; where it does not come, the step is accepted with a note that it was not tried.
- **Would reverse:** a book so large that the trial is felt; then the trial covers the parts in reach alone.

## A grid of the building is a record of the project (V228, V231, 2026-12-25)

- **Decision:** a book holds its grids beside its levels, mostly one, each by a name of its own: a corner, an angle, and two rows of named
  lines. Each line has a key that is never given again. It is not lines on a sheet.
- **Why:** the owner wants one grid on all plans, in 3D and in sections, changed once; lines on a sheet would be copied and drift apart.
  A key lets a dimension or wall name a line that is renamed or gets a neighbour.
- **Shown:** `grid/shown.rs` derives lines, circles and names per figure, sized for the view's scale: plans show all, what stands shows the
  lines it sees end on, 3D shows them once on the ground. One layer, Grid, has the look and hides it.
- **Clear of what is built (2.49, V477):** `grid/clear.rs` reckons at each look, and keeps nothing: the field of the lines grows by each solid
  in sight that lies in it or so near that a name would stand on it, and the lines end 10 mm on paper past that, or as far as `run_clear`
  says, in mm in the model. What stands apart, as another house, makes no line longer. A grid of before keeps its `run_past`, mm on paper past
  the last line, until it is given the other. On the ground both ends go as far, for in 3D either may have the name.
- **By hand:** each step is its own line and undo, so uneven steps need no typed list. A click finds lines as a tool's temporary curves
  (`shown::near`), so a crossing is kept as a point: what stands on a line is found when it moves.
- **It leads:** `drafting/src/grid/leads.rs` finds what stands on a moving line, keeping no tie: a solid centred on it that does not reach the
  neighbouring lines. So posts and walls go, each place by itself, and a slab over three lines stays. A held line and a solid on a locked layer
  do not move, and the answer names what went. `solids/shift.rs` carries the steps (a moving level will too, LC3). Weak spot: what lies there
  by chance goes too; the preview shows it, `alone` leaves it, one undo takes it back.
- **A solid on every crossing** is a way of Array (`drafting/src/grid/crossings.rs`), not a command: its middle on each where none stands,
  so the call fills up after a new line. One drawn beside the grid goes to the nearest crossing first.
- **Several (G8):** a call and the window name the grid only where there are several, so calls and files of one grid stay. What goes along
  (`binds`) is said alike in all: a post on two grids would else follow two rules.
- **On the drawing (DS6, V257, V258):** the page paints the names (`gridnames.js` on a plan, `gridspace.js` in 3D), so they stay in sight and
  off the keys; the session says where they may stand (`grid/shown.rs`) and prints them at the lines' ends. Moving a line is Move with lines in
  hand (`drafting/src/grid/slide.rs`), for drag, M, Enter, number, arrow key and 3D alike; with nothing to catch it goes in round steps by zoom.
  A finger moves only a chosen line, else it would take one when it means to pan. What stands on two lines does not stretch. Names with no room
  in three rows are left out until one zooms in.
- **Explode (G9)** writes what `shown::of` gives into each figure that shows it, sections too, so nothing seen changes; each group has the
  grid's id for Restore (G10). A program's call may only edit its own sheet: these marks are the one exception, tied to the grid that ends in
  the same call, and the person says yes first, as for every deletion.
- **Restore (G10)** keeps no memory: the deleted grid, or copy of a block, is still in the file. A grid's pieces are known by their ids, which
  run on as made, and by the names among them, so they need not be in their group; a block's by lying as the block has them. A call may take
  pieces off another sheet only from the group of the grid that comes back in that call.
- **Rejected:** a field on every item that says what it was part of: a new kind of bond to keep true, for what the file knows already.
- **Rejected:** lines written into each sheet on a locked layer (every tool that walks a sheet's items would need an exception); a figure shown
  under the others (its lines would be items like any other, to be trimmed or deleted by accident); a grid for each building on a site (nobody
  asked; the list in the file has room for it).
- **Would reverse:** a project with two buildings on two grids.

## An exact pen is as wide as its paper says (G3, V155, 2026-12-24)

- **Decision.** What is exact (line, dimension, lettering, hatch pitch) is sized in mm on the printed paper, never by the zoom it was drawn at.
  One rule serves hand, call and agent: `book/src/nib.rs`, asked through `Cx::nib`.
- **A page** is its own paper. **A figure** is drawn for 1:N: that of its first exact thing, so its lines go together; else of the first view
  that shows it; else the standard scale nearest the zoom.
- **Lettering on a figure** has the same standard heights as on a page (V103), at the figure's scale.
- **A number starts** at a length on that paper: offset, fillet and chamfer 5 mm (250 mm at 1:50), a shell's wall 1 mm, a rim 0.5 mm. What is
  typed stays.
- **Sketch keeps its feel:** in the pad, and for freehand strokes everywhere, a pen is as wide as it looks under the hand.
- **Old books open as they were.** Nothing in the file changes; a new line on an old figure is as wide as the first one there.
- **Evidence:** `crates/book/tests/book/nib.rs`, `crates/drafting/tests/drafting/sizes.rs`; `crates/qualify/tests/qualify/sizes.rs` keeps the zoom out.
- **Rejected:** the figure's scale kept in its record (one more value to go stale); the scale of its view first (lines drawn after it was placed
  would differ from those before).
- **Would reverse:** one figure shown at two scales with other line widths on the figure itself.

## G3, sizes: its receipt (V155, 2026-12-24)

- **Done:** see "An exact pen is as wide as its paper says"; a number asked for also says its unit, mm or degrees. The file needed no change.
- **A new command** touches no more files for it: it asks `Cx::nib`, and `crates/qualify/tests/qualify/sizes.rs` fails when it asks the zoom.

## G2, data with one core: its receipt (V156, 2026-12-24)

- **Done:** the part's small record and a place's own; levels; measured numbers; one question for lists, agent and panel; cuts hatched by
  material; glass seen through; 3D looks by any fact. The entries below and "A 3D view has a look of its own" (`views.md`) say how.
  `crates/qualify/tests/qualify/facts.rs` keeps every reader of a part's record at one place.
- **Left:** a print look goes by layer and kind of line, not yet by a fact (PLAN VC3). No older book says a material, so none looks otherwise.

## A cut is hatched by the material of its part (V162, G2, 2026-12-24)

- **Decision.** What a view cuts of a part that says its material is filled with that material's hatch. A place may say another. A part that
  says none stays empty: nothing is guessed.
- **It is an item of the view,** written with the cut's lines in one step, so page, legend, PDF and DXF read it as any hatch. It follows the
  part: no hand removes or refills it. Its pen and layer are the person's, and stay.
- **One material is spaced one way over a view,** as suits its largest face, else walls of one concrete look like several. A page keeps the
  spacing in paper mm at any scale. The lines are 0.18 mm, finer than any seen line.
- **One builder** makes the hatch of a cut and that of the hand (`book/src/hatch.rs`, `section`).
- **Evidence:** `crates/engine/tests/engine/hatched.rs`.
- **Rejected:** painted by the page and kept nowhere (each writer would have to know it, and nobody could give it a pen).
- **Would reverse:** layers inside one part, such as a wall’s plaster and brick, each with a hatch of its own.

## What is of glass is seen through (2026-12-24)

- **Decision.** Whether one sees through a part is told from its material, at each of its places (`Part::clear`). In a section, an elevation and
  a floor plan such a part hides nothing behind it; its own edges are drawn as any. Where it is cut it is closed, as any cut.
- **The exact solid stays as it is,** with its volume, its checks and its file: only what is hidden is found otherwise.
- **It has no switch.** A part of glass that should hide what is behind it, such as a blind pane, says another material at that place.
- **Evidence:** `crates/kernel/tests/kernel/seen.rs`, `crates/engine/tests/engine/elevations.rs`; the elevations of a house of glass walls.
- **Rejected:** a mark of its own on a part (two answers to one question, and one of them forgotten).
- **Would reverse:** glass that is milky or coloured, and has to say how much is seen.

## One question finds parts (G2, V156, 2026-12-24)

- **Decision.** Each fact of a part is read in one place (`Fact::of`), and one question, facts with their values, finds the parts and places
  that answer. Lists, panel, looks, hatches, checks and programs ask it, so all mean the same by "concrete columns on level 1". Null asks for a
  fact that says nothing.
- **A place answers first,** then its part, then the drawing: the layer of the outline, the level under the foot.
- **A misspelt fact is refused,** as one passed over would find every part. Layers and levels are kept by id, so a list still finds them under
  another name.
- **Evidence:** `crates/book/tests/book/facts.rs`, `list.rs`, `crates/agent/tests/agent/pad.rs`.
- **Would reverse:** questions that need "or", "more than" or a sum; the list of facts then becomes a tree.

## A part's record is small, and a place says only what differs (G2, V156, 2026-12-24)

- **Decision.** A part says a number, a role, a material, a layer, a level and properties of its own. Each of its places may say the same
  things, and says only where it differs. Size, area, volume and count come from the shape and are never typed.
- **A number may carry its unit,** one of a fixed list (`crates/book/src/measure.rs`), kept as it was given and compared across units.
- **The panel is told by the book** (`card.rs`): the rows, their choices and what holds where nothing is said. The page paints it.
- **Evidence:** `crates/book/tests/book/card.rs`, `tools/pad-check/about.mjs`.
- **Rejected:** a record for each place (the house has 765; said once is changed once); units of the person's own (two could not be compared).
- **Would reverse:** parts that take what they say from a type of the project, as a door type does.

## A project names its levels (G2, X14, 2026-12-24)

- **Decision.** A level is a name and a height. Two of one name or one height are refused. A part stands on the highest level at or under its
  foot, a slab goes by its top, and below all of them it stands on none. A part or a place may say another level.
- **Rejected:** a level typed on every part (it would be wrong as soon as the part moves).
- **Would reverse:** buildings with split floors, where one height has two names.

## A part says what it is, and has properties by name (K2e, V135, 2026-12-23)

- **Decision:** a part has a role (wall, slab, roof, column, beam, stair, railing, door, window, opening, covering, furniture, ground, water;
  since 2027-01-02 also plate, fastener, shading, plant, sanitary, machine, which 19 parts of the villa were without) or none, and properties of its own: a name, and text, a number, or yes or no. Both are fields of the part's record, so one undo takes them
  back, and no solid is built anew for them.
- **Read and written** by a person beside a part picked in 3D, and by a program with `describe` and `inspect`. Lists on a page (K2g) read them.
- **From the drawing:** a part extruded from an outline on a layer of walls, doors, windows, stairs or furniture starts as that.
- **The names** match the element classes of the building exchange standard one to one, so a file can carry them later.
- **An older Ludwig** refuses a file with a role it does not know, by its name, and leaves the file as it is. A file without one is written back unchanged.
- **Rejected:** a table of properties fixed for each role (each office has its own); numbers with units in the record (a unit is said in the
  name until a list has to add them up); roles of the person's own (an exchange file could not say them; a property can).
- **Would reverse:** a list that must sum a property across units. **Turned in part (G2, V156, 2026-12-24):** a number may carry its unit,
  `30 min` or `0.18 W/m²K`, kept as it was given and compared across units; one without a unit stays as it is.

## A stair's opening is a solid of its own (6.12, V402, 2026-12-31)

- **Decision:** a part with the role opening cuts the floor, drawn dashed in the stair's group on its figure. The existing cut does the work,
  the plan shows the opening's line, and move, turn or delete of the stair takes it along. A moved level draws it anew.
- **Which steps:** those with less than 2000 mm between their top and the floor's underside, from the first of them up. Beside a flight that
  comes back it is one rectangle.
- **Rejected:** a hole in the floor's own outline: it would stay behind when the stair goes, and a floor made by a loft or a sweep has none.
- **Not cut:** a floor on a locked layer, and one solid standing in several places, where the cut would show in all of them. Both are named when
  the stair is made.

## A line type made by hand is lines on top of one another (2.5, V281, V282, 2026-12-31)

- **Decision:** a line type is a value of the pen, and a line keeps its own pieces (the project keeps its name since 2.18, below): up to eight pieces in line widths, each with a strength. One with a
  usual line type's pattern is that one. Each strength is painted as its own line over the same way, the others' pieces as gaps, so no painter
  or file needs a word for strengths. A drawing file has the faint ones paler, and says so.
- **Decision:** a hatch without a fill is a kind of outline, `alone`, beside none and a colour. So neither fill nor outline cannot be said, and
  no colour is lost: a new one fills it again. It is picked by its line, since what lies inside shows.
- **Would reverse:** projects that change one line type everywhere at once. Then a line names the record, as it names its layer.

## The project keeps line types by name, and a line keeps its pieces (2.18, V403, 2026-12-31)

- **Chosen (owner):** a line type of one's own goes into the project's file, not one browser: a record beside the levels with a name and pieces,
  as a style says them. No two share either. `line_types` is left out when empty, so an older file is written back unchanged; an older Ludwig
  refuses a file that has them, by the field's name, and loses nothing.
- **Chosen:** a line holds its pieces itself, not the record's name. A type that is changed or removed changes no drawing; what changes many
  lines at once is their layer. A copy into another book needs nothing beside it.
- **Rejected:** a reference from each line. Every painter, file and copy would have to look it up, and a removed type would leave lines without one.

## A place of a part keeps its number (G2, V156, 2026-12-24)

- **Decision.** Each of a part's places has its own number, from 0 in order made. It keeps it when others go, and no other place of the part
  ever gets it. A cut line, pick or distance names a place by it, so a look, dimension or word on one copy never lands on the next.
- **In the file** a place says its `id` only where that is not its order in the list, and the part says `next_place` only where the numbers that
  are there do not tell it. Every book made before reads as it did, and is written to the same bytes. Two places with one number are refused.
- **Evidence:** `crates/book/tests/book/parts.rs`, `crates/engine/tests/engine/cuts.rs`.
- **Rejected:** ids made as those of items are (they are long, and stand in the id of every line of every view); a list of numbers beside the
  list of planes (the two could disagree).
- **Open:** a part made with others is made as they stand at its first place. Whoever takes that place away changes the solid. Array only adds
  places, after the first; a row that takes them away has to refuse it or say so.
- **Would reverse:** places that move from one part to another and must be known there.

## A page lists the parts, and keeps none of the rows (K2g, 2026-12-23)

- **Decision.** A sheet keeps which parts it lists (one question) and the list's top left corner. Rows are made from the parts at each drawing,
  like the title block and legend, so screen, PDF and DXF agree and none is out of date.
- **A row** is a name, a count, a size and every property a listed place has; a number, a material and a level where one is said. Places that say
  the same in all of them are one row, counted together. What the list asks for is in its heading. A door taken out of a wall is still a door,
  and is counted.
- **The size is as drawn:** along the outline's longest straight side, across it, and the depth, without what a line splits off. No engine is
  asked, so the pad and a program see it too. A part joined with others, or left with what they share, has no size: the cell has a dash.
- **Place.** One list of a question on a page; put down again it moves. It stays within the margins, and is drawn smaller where it has no room.
- **Evidence:** `crates/book/tests/book/list.rs`, `crates/drafting/tests/drafting/part_list.rs`, `tools/pad-check/list.mjs`.
- **Rejected:** a list as an item of its own kind (every painter, writer and tool would have to know it); rows kept in the book and filled by the
  engine (the page would need the 3D module to print a list of doors).
- **Would reverse:** lists whose columns a person chooses, orders or sums; or volumes and areas, which are the engine's.
