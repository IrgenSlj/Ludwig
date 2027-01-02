# Decisions: blocks, parts and edges

What a drawing's blocks, families and groups are, how parts are made of one another, and what follows an edge.
The index is [DECISIONS.md](../DECISIONS.md).

## A block is a figure, and a copy is a view of it (R3, 2026-12-22)

- **Status:** built (the owner's V109; research in `lab/research/blocks-and-families`). DXF follows.
- **Decision.** A block is a sheet of its own, drawn like any figure, its origin the base it is placed by. A copy is a placed view that
  lies on a figure: the block, a size, mirrored or not, and a rigid place. There is no second mechanism: all works as for views.
- **Rules.** A copy lies on a figure and a view on paper. A copy's lines are as wide as in the block, at any size. What is on a hidden
  layer is hidden in a copy; what is on no layer in the block goes with the layer of the copy, and keeps its own look. Copies lie in
  blocks, never in themselves, through others either; a deleted copy counts, as undo brings it back. A mirrored area keeps the slope
  of its lines. A copy shows lines, areas and copies, as a view does: text and dimensions stay on the block's sheet.
- **Its own space.** A block lies with no other figure, though on the same plane: its origin is its own. A trace over it lies with it.
- **Made and taken apart.** What is drawn keeps its ids in the block, so a dimension on it reads on through the copy; taken apart, it
  reads the lines again. The agent may take off what a row replaces; the page shows it before the person says yes.
- **Not yet:** a line in a copy has no name of its own on a page or in another block, so nothing snaps to it there. A dimension that
  names a line in the block and one outside it lets go.
- **Rejected:** a list of definitions apart from the sheets (a second editor, and a second reader for each file); a copy of the items
  that is brought up to date (two truths).
- **Would reverse:** families (R5) that need more than named values on such a sheet.

## A family is a block with named values, and its rules move its own edges (R5, 2026-12-22)

- **Status:** built, by hand and by call (the owner's V109 and V111; research in `lab/research/blocks-and-families`).
- **Decision.** A block may have named values. A value is measured on the block's own edges: the distance of two parallel ones, or the radius
  of an arc or circle. So the block is always drawn at its values, and no number beside it can go stale. The value says what goes along
  when a copy has another: an edge by a share of the change (as Move edge moves it), a free line end or a whole item along a direction.
- **One way.** Nothing solves. Each rule goes from a value to an edge of the same block; all moves add up and happen at once, so their order
  changes nothing.
- **Types** are named sets of values on the block. A copy keeps which type it is and only the values it has of its own; its own come first,
  then the type's, then what is drawn. What it shows is derived each time, as for every copy.
- **Checked before it is kept.** The writer draws the block at each type and at the ends of each range, one at a time and all together, and
  measures each value again. A copy's own values are drawn before they are kept too. What breaks is named: "at width 1200: edge 1 of
  `leaf` would fold over", "width measures 850 and not 800". A type or a value that a copy uses is not taken away.
- **Drawn again since.** A change in the block is never refused for a rule's sake: an item whose rule fails then shows as drawn.
- **What goes along is worked out from the drawing** (`crates/drafting/src/family.rs`), from two picks: the edge that stays and the one that
  goes. What lies past the middle slides, what crosses it stretches, a small thing in the middle stays there, and a door's swing and leaf grow
  about the hinge. It is kept as plain rules, so a program can say each one otherwise (`moves`).
- **On paper** a view shows the block as drawn. **DXF:** each set of values that is used is a plain block, `door 800`, as other programs
  read no named values.
- **Rejected:** a two-way solver (it breaks when a nested part changes, the common complaint about such systems); a family as a kind of
  its own with its own editor; formulas from one value to another (say so when a real door needs one).
- **Would reverse:** a drawing the owner needs whose value turns something, or repeats it, as the bars of a railing.

## A recipe is steps with named numbers, run where nothing else is (3.3, V463, 2027-01-01)

- **Decision.** A recipe keeps the rows of a call as they were sent. A value says which numbers in them go along with it and by what share of
  its change, as a family's value does for edges. At its drawn values it gives its own steps to the bit.
- **Run apart.** It runs on a copy of the book without the project's own lines and solids, then all that it made is moved, raised and turned to the
  place. Run among them, its first point took the height of a line that lay there, and a name meant somebody else's solid.
- **Its own drawings go first**, by the same motion as the solids: then a solid stands where its lines are, and they stay as they are on it.
- **Tried before it is kept:** as drawn, and with each value at both its ends, alone and all at once. A recipe may run others, never itself: 16 deep, 10,000
  steps and 64 values at most, asked again before each run, as a file may come from anywhere.
- **No new language.** No formulas and no loops: a step that repeats is an array, and a number that depends on two values goes along with both.
- **Rejected:** a script (a file from a stranger would then be a program); a history of the whole project that is rolled back (it breaks when an early step
  changes); names for the numbers inside the steps (the steps would no longer be a call that runs).
- **By hand the same row runs** (3.3 c): a click fills in the arguments and the row does the rest, so both make the same. What follows the pointer
  is one run of the row in a copy of the project, moved along until something of it changes. Measured in the page (2027-01-01): 100 steps
  take 20 ms, and 45 in a project of 400 solids; 320 steps take 125 and 325, so above 100 only the place shows.
- **A run is remembered** (3.16): its recipe, values and place, and the ids of what came of it in their order. The same run makes the same things in the
  same order, so a run at other values says what each of them becomes, and what differs from a run at the same values was changed by hand: no
  seal is kept. What the project has once (layers, levels, grids) is none of it. A recipe kept anew lets go of the runs that would come out
  otherwise, and says so: what is there stays.
- **A value of a run is changed in place** (3.16 b): the recipe runs twice apart, as before and at the new values, and each thing of the project is held
  against both, field by field. As it came, it takes the new; changed by hand, it stays, and is told where the recipe changes the same field, until
  it is to be taken (`take`). A thing keeps its id. Which thing is which, the steps that led to it say, so more or fewer of one change nothing for the
  rest. A solid and the lines it is drawn by are one: what stays keeps both. 2,000 places take 20 ms, 1,000 boxes 0.8 s.
- **Known limits:** where the number of places changes and a person moved one, the places stay as they are and are told. A layer or a material that
  a recipe sets is not changed with its values.
- **A run goes along with its things** (3.16 c): nothing is written down when a thing is moved. Where more than half of what a run made went by one same
  motion (a shift, a turn about the normal of its drawing, a rise) from where the recipe puts it, the run is there now, and the new value is made
  there. Otherwise the run stays and what was moved is told. By hand: with all that is picked of one run, its values stand beside the tool, and
  *As the recipe* takes back what was changed.
- **A line of the grid is no value of a run:** when one moves, what is centred on it goes along (3.20), and what lies between two lines keeps its size.
- **Not yet:** a value is named by hand (3.3).

## What is drawn is kept as a recipe by writing it as rows (3.3, V463, V489, 2027-01-01)

- **Decision.** Lines and solids that are picked are written as the rows that make them: lines, heights, solids, what is done to them, what is said of
  them. So it works for all that is there, whoever drew it and in whatever order.
- **Proof, not trust.** The rows are run apart, and each record that comes of them is held against the one it was written from. What differs is told by
  name, so a field that a later step adds to a record is told too before anybody has written it here. What has no row at all is refused.
- **A value is shown by example:** the thing is changed with any command, and the numbers that are others go along by their share. The recipe keeps
  its steps as they were first drawn, and it is run at the value shown and held against the changed thing.
- **Rejected:** each of some 120 tools telling its own call as the hand uses it (what was tried and undone would come along, and every new tool
  would owe one); a list of numbers to tick (a width stands in several corners, and nobody knows a corner by its number).
- **Limits:** half of a split solid, a solid that is no extrusion, a smooth curve, a hatch, words and dimensions have no row here yet.

## A group is a name its items share (R4, 2026-12-22)

- **Status:** built (the owner's V109; research in `lab/research/blocks-and-families`).
- **Decision.** An item says which group it is in, and nothing else holds the group: no list, no definition. To take the name off its items
  dissolves it. Each item stays on its own layer. A group has a new name each time, so what an item leaves behind never joins it.
- **Picked as one.** A tap, a press, a window and a loop take the whole group. A second tap at the same spot, or Tab, takes the one item
  under it, so one can be changed without dissolving the group.
- **A call carries what it names,** as a program can name every item; it is told when part of a group stays where it is.
- **What is made of a group:** copies are a group of their own and follow nothing. What a cut, the eraser or a corner between two of its
  items leaves is in it. In a block the groups stay, and each copy taken apart has its own. A copy of a block in a group leaves
  its lines there.
- **One group at a time.** An item is in one group: groups do not lie in groups. A thing made of things is a block.
- **All or nothing.** A group with an item on a locked layer does not move.
- **Rejected:** a group as an item that holds others (every reader and painter would have to open it, and a layer could not be the item's own).
- **Not yet:** groups do not go out to DXF.
- **Would reverse:** an owner who needs groups in groups.

## A part may be made with others (K2c, V135, 2026-12-23)

- **Decision:** a part's record lists the other parts it is made with, in order: joined with, cut by, or left with what both have. The
  engine makes the solid. It then follows every drawing in it, and one undo gives each part its own solid again.
- **Used up.** A part that another one is made with is seen, measured and cut for a section in that one alone. It keeps its record, its
  drawing and its id, and is a solid of its own again when the other lets go of it or is deleted. One part may serve several, as one row of
  openings cuts two leaves of a wall.
- **Where they stand.** The others are taken in all their places, as seen from the first place of the part. Its other places show the
  same solid: a definition is built once. What is left in common is asked of a part in one place only.
- **Names.** A face that another part left is that part's face: "the end of the door, in the wall". The name says which drawing moves it.
- **Said, not hidden.** A part that does not touch is named beside the solid. A solid that can't be made names the part at fault and why.
- **Never with itself,** by way of others too: the book refuses it. Two people's changes may still meet in such a circle; the engine then
  says so and makes neither.
- **Evidence:** `crates/engine/tests/engine/joined.rs`.
- **Rejected:** a third part made of two (three names for one wall, and its places and kind would have to be chosen again); a new kind of
  part without an outline (every reader of a part would need the second kind); a copy of the door's outline in the wall (two drawings to keep).
- **Would reverse:** a need to cut one part differently in each of its places.

## A part is split by a line of its figure (K2f, V135, 2026-12-23)

- **Decision:** each half is a part of its own that names the whole outline, the line and the side of it that is kept. The line is one
  straight path of the figure; it goes on past its ends and cuts upright. Splitting changes the part and adds the other half in one step.
- **Both follow.** A moved line moves the joint of both, a moved outline both halves; the joint's face is called after the line. What the
  part was made with stays with both halves, so a door that lies across the joint is out of each.
- **By hand** the half on the side where the part was picked keeps the name and the id; by call `keep` says left or right of the line as it
  runs. Of two halves with one outline, a pick means the one on that side.
- **Refused:** a line that does not run through the part; a part that another is made with, since only half of it would be left there.
- **Evidence:** `crates/engine/tests/engine/joined.rs`.
- **Rejected:** two new outlines drawn in place of the one (the halves would not follow it); a cut by any path (a curved joint can come
  later as another kind of line in the same list).
- **Would reverse:** nothing yet; Union makes one solid of the two again.

## A construction line is an item without end (F1, 2026-12-23)

- **Decision.** A construction line (an item of its own kind) is a point, a direction, and whether it runs both ways or from its point on. Its
  curves are made when asked for: a segment from its point to the edge of model space (10 km), and one before it when it runs both ways.
  So snaps, crossings and dimensions read it as any segment, its point is an end, and no false middle lies in sight.
- **It is for the drawing alone:** no page, view, copy, plot or PDF shows it, and nothing says it is missing there. It has no box, so all of
  a sheet still fits the window by what is drawn. A DXF file holds it as that format's own line without end, on a layer that does not print,
  and one is read back so.
- **Painting.** The page gets its point and direction and draws what the window shows, one pixel wide at any zoom. A segment 10 km long
  handed to the browser lies pixels off close by, and its dashes cost time off the screen.
- **A transform turns and moves it;** it has no size and no sides, so a mirror and a scale do no more.
- **Evidence:** `crates/book/tests/book/construction.rs`, `crates/drafting/tests/drafting/construction_line.rs`, `tools/pad-check/construction.mjs`.
- **Rejected:** a very long path with a flag (each reader of paths would have to know the flag, and a move would push its ends out of model
  space).
- **Would reverse:** trimming one to a segment, which would turn it into a path.

## What is kept on an edge follows the stretch of it (F2, 2026-12-23)

- **Decision.** An edit that cuts, joins or parts a path says for each old edge which stretch of it is which new edge, by the old edge's
  parameters at the new one's ends. The writer then finds each point of a dimension on the piece where it lies. So a wall broken in two, or
  parted in ten, keeps its overall dimension, and one joined again gets it back.
- A point whose stretch was taken away stays where it was, and its dimension says so. An end or a middle that is no longer one is kept as a
  place on the new edge.
- **Join makes one edge of two** that lie on one line or one circle and run on, so breaking and joining leaves the wall as it was. The first
  path named keeps its id, its look and its way. Ends that do not meet are refused, and so is a point where more than two ends meet.
- **Equal parts puts corners on the path** and leaves it one item: every tool snaps to them, and nothing drawn changes.
- **Evidence:** `points_follow_the_stretch_of_a_cut_span_they_lie_on` (book), `crates/drafting/tests/drafting/pieces.rs`,
  `tools/pad-check/pieces.mjs`.
- **Rejected:** finding the nearest edge again after each cut (with two edges close by it may take the wrong one, and nobody is told); loose
  division marks (one more kind of item for what a corner says already).
- **Would reverse:** a wish for parts as items of their own; `break` makes those.

## Closed shapes are combined by one rule on one arrangement (F2, 2026-12-23)

- **Decision.** Union, cut and common of closed paths, and the offset of a region with its islands, are one function (`plane::shapes`): cut
  all edges where they meet, then keep the faces by how often each path runs round them. Combine is one command with three ways, not three:
  the solids have Union, Subtract and Intersect already, and those act on parts.
- The first shape keeps its id and look, the others are used up, and dimensions on any of them follow (the entry above). A hole is a path of
  its own. A full circle stays one, to the bit.
- **Offset takes a region too:** a pick inside it, away from any line, then the side. Its outline and islands move together, may run into
  each other, and an island it closes over is gone.
- The page asks its analysis module, as for an offset.
- **Evidence:** `crates/plane/tests/plane/shapes.rs` (random shapes),
  `crates/drafting/tests/drafting/shapes.rs`, `tools/pad-check/shapes.mjs`.
- **Would reverse:** a need for a region as one item that holds its own holes.

## An inward offset can follow neighbouring sides (2026-12-29)

A polygon of 65,535 sides, found by random calls, took longer to offset inwards than the command allows.

For straight sides turning one way through one full turn, with no acute corner, intersect each moved side with its two neighbours.
They bound how much of that side can survive. If every side still runs forwards, the intersections give the whole outline.
If none has any length left at the working tolerance, the polygon disappears. When only some sides vanish, other neighbours
may take their place, so the usual arrangement decides. A hole follows the same rule.

## An offset gives way by a hair rather than refuse (6.12, 2027-01-01)

Where an outline changes its shape, a few millionths of a millimetre on either side leave pieces no longer than the tolerance. Their
direction says nothing, so the arrangement refuses them. Halving towards such distances on random stars, 1 in 9 tries beside them was refused.

An offset that is refused for this alone now takes the nearest distance beside it that resolves, at most 32 tolerances away (0.00003 mm),
farther from the line first. So the answer is an exact offset, checked like any other, and a path run backwards gives the same.
At an almost straight corner the two moved ends close on the tip between them when it lies within the tolerance of both: that band grows with the
distance, and giving way would not leave it. A distance within the tolerance moves nothing.

Not taken: a looser tolerance for the arrangement. It would join points that are truly apart, and everything that fills or cuts rests on it.

## A picked part says what it stands beside (K5a, V136, 2026-12-23)

- **Decision:** a part picked in 3D tells every part it clashes with, with the volume both take up, and the nearest of the others with
  the distance. Other places of the same part count. Nothing is saved: it is measured on the exact solids each time,
  once the hand rests: round parts that overlap take tens of ms, and the pick itself waits for none of it.
- **Why no command:** the question comes with looking at a part, and a second pick would only be needed to ask about one far away.
- **Refused by name:** how much is in both, when the kernel does not make their common shape (two pins that cross).
- **Left:** an agent works on the book, where no solid is, so it cannot ask this yet.

## Ground is heights at places over an outline; water is a solid up to a level (4.16, V476, V489, 2027-01-02)

- **Decision.** A solid may be `ground`: places on its drawing, each with a height over its plane, and how far it goes down under the lowest. Water is no
  new kind: it is a solid by its depth with the role Water, standing so that its top is the level.
- **Why.** Ground changes by its heights, so those are what is kept; its faces are worked out each time and never kept. Water is flat on top, and all that
  works on a solid by its depth works on it.
- **How.** `plane::terrain` lays triangles between the places and the corners of the outline, and joins those that lie in one plane to one face. The kernel
  closes them with upright sides and a level bottom, and checks the body as any other.
- **Refused by reason:** two heights at one place, a curved side, and more than 500 heights. No guess is drawn.
- **Evidence:** `crates/engine/tests/engine/grounded.rs` (volumes against the formula, a basement cut out), `crates/drafting/tests/drafting/site.rs`,
  `tools/pad-check/site.mjs`.
- **Would reverse:** ground from a survey of many thousand points, which needs a form of its own in the file.
