# Decisions: what a project holds

The modelling space, layers, the book with its pages and views, and the transaction that keeps linked parts together.
The index is [DECISIONS.md](../DECISIONS.md).

## One modelling space, and the sheets apart (V107, V108, 2026-12-22)

- **Status:** decided by the owner, 2026-12-22. Built (M1, M2). It changes what the window shows, not the book: figures on the
  plan already share one frame in model millimetres.
- **Decision.** Ludwig's 2D and 3D show one endless modelling space with its origin at 0,0,0. 2D looks at it from above.
  Pages are not in that space: they stand in a section of their own, **Sheets**, with the drawing sets made of them. A
  page shows the model through placed views, as now.
- **Look.** Simple and grounded: a small ink cross at the origin and, in 3D, a soft shade on the ground under the solids. The
  ground has no colour or edge of its own, so the space is endless. No grid, no coloured axes and no coordinate readout that is
  always there. Chosen by the owner from a picture of three (2026-12-22).
- **Built (M1, 2026-12-22):** a new book in Ludwig begins with a figure, Plan, with 0,0,0 in the middle of the window at
  1:50; the pad's begins on paper. A book begun in either stays as it is. The layers list Model and Sheets apart. A trace
  stands with what it is laid over.
- **Built (M2, 2026-12-22):** the engine's view gives where each part's foot falls at height 0 and where the cross lies; the
  page paints them. The cross is as large at every zoom. In 2D it lies over the drawing and is not in it, so no file or print
  has it. From below there is no shade. 3D stands on the plan's white.
- **The pad** always draws on sheets and traces, never in the empty space.
- **Why:** one models a building in one place and issues it on paper; today both kinds stand mixed in one list.
- **Would reverse:** a project whose drawings must not share one origin.

## 2D and 3D each have the whole window (V125 to V127, 2026-12-23)

- **Status:** decided by the owner, 2026-12-23. The whole window (W1) and the views to choose from (W2a, W2b) are built; how it splits is decided and built too (V133,
  2026-12-23), PLAN's W3a to W3d. It reverses "half the window each" (L5, fifth part).
- **Decision.** The switch of 2D and 3D changes the whole window; the project stays the same. 2D is worked from its set views:
  plans, sections, elevations. 3D has the space to itself and views of its own: from eye level, from above, a bird's eye.
  Each mode shows its own keys.
- **Splitting** is asked for, never the start: either mode can divide its window, and the person says what each part shows.
  A 2D view beside a 3D one is one such set-up, so what half the window each was good for, seeing an edit and its solid
  together, is kept.
- **Simple first.** Plain windows and views, then set-ups that fit a project and its phase.
- **Built (W1, 2026-12-23):** 3D lies over the drawing, which keeps its size, its tool, its selection and its place behind it. What is
  picked on the drawing (Extrude, Move edge, Section) has its key in 2D, and Extrude says that the part shows in 3D. No
  shortcut reaches the drawing unseen: the mode's table names what runs without one. The pad, which has no 3D, shows no Extrude.
- **Built (W2a, first part, 2026-12-23):** five places to look from, one tap each: top, front, side, bird's eye, and eye level. The
  first four are parallel. Eye level is in perspective: the eye looks level from 1,600 mm over the ground, about 46 degrees
  from top to bottom, and stands as far back as it takes to see all of the solids. One set of formulas serves both, so what
  is painted, picked and zoomed agrees in each (`engine::view`). A plane keeps one tone all over in perspective too: lit
  point by point, a wall showed bands.
- **Built (W2a, second part, 2026-12-23):** a view is kept in the book by a name no other has, versioned, undone and merged as a layer
  is (`ludwig_book::eye`). It holds the point in the middle, degrees round and above, the mm shown from top to bottom, and
  whether it is in perspective: the numbers a view is made of, so it comes back exactly, and nothing of the screen. Rejected:
  the camera a sheet can lie on (`Frame::Camera`: eye, forward, up), from which the angles would have to be worked out again
  and the point one turns about is missing; a sheet over a view will take its frame from the kept view. On a narrower window
  as much shows from top to bottom and less from side to side. The hand and a program keep, rename and remove one by the
  same row, `view`. A book without kept views has the same bytes as before.
- **Opening a book (FH3, 2026-12-24, decided without the owner):** a book whose file is opened shows its work: the framing its sheet
  keeps, or else all of the sheet in the middle. One that keeps a view of its solids called Home, in any case, opens in 3D on it. The
  page's own copy, brought back at its start, stays as it was left.
- **The house has an address of its own (FH1, 2026-12-24, decided without the owner):** Ludwig has no start screen, and opening a book
  takes the place of the one that is there, with no way back. So the Farnsworth House stands in the file panel and opens in a tab
  of its own, at `?book=farnsworth-house`, which can also be sent to someone. The browser keeps its copy, settings and window apart from
  the person's own. Looked at only, nothing is kept, so the next look is at the newest house; drawn on, it is kept until "The house
  as it came" is pressed. The file is what its chapters build (`crates/cli/tests/house`), and a test holds the two together.
- **Built (W2b, 2026-12-23):** in 2D the plans, sections and elevations stand at the top right, a row for each kind, one tap each;
  one view alone is not listed. What a figure is comes from its plane: a section cuts the parts, a level one is a plan, any other
  is an elevation. No key makes an elevation yet, so that row waits for one. **The view worked on always shows:** two plans
  share one plane, and the paper of the upper one hid the lower. Now the stack of a view ends below the next one that would hide
  it. A faded one still shows over it, those below show through a faded one as before, and a new trace goes on what shows. Pages keep
  the old rule, where a paper on top hides.
- **Perspective (V133, 2026-12-23).** The owner renamed Bird's eye to Perspective. It was drawn with parallel lines, so under that name it is
  now in true perspective, from the same side, and is what 3D opens on. The parallel one is kept beside it as Axonometric, as its
  lengths can be compared.
- **How it splits (V133, owner, 2026-12-23).** Five set-ups: one, two beside, two above, three with one large, four. Every part has a
  key at its top right with the name of its view. On a hover, or a tap where nothing can hover, the set-ups, the views and Custom
  stand under it. Custom opens the views manager: set-ups of one's own, with a shape, a view for each part and a name. A
  double tap on the name gives the part the whole window, and again brings the last set-up back. The line between two parts
  drags; a double tap puts it back.
- **One part is worked in.** The pad stays the one writer with one tool. Every other 2D part follows: a sheet, a view and a
  scene of its own, fed from the same book. A press in another 2D part only chooses it, so no stray line is drawn. All 3D
  parts are painted by one graphics context from one upload. Rejected: a session for each part (two writers on one
  book), and free splitting by dragging corners (it does not show whether it will split or join).
- **Would reverse:** a person who misses a fifth part, or a choosing press that costs more than a stray line would.

## Layers hold kind, look and visibility (V112, V113, 2026-12-22)

- **Status:** decided by the owner, 2026-12-22. Built, DXF too.
- **Decision.** Ludwig has layers, one table for the project. A layer has a name and three options inside it. **Kind**: what lies
  on it (wall, door, dimension), or none. **Look**: line weight, dash and colour. **Visibility**: shown or hidden, and locked or not.
  An item lies on one layer or on none.
- **Look.** An item on a layer is drawn with the layer's weight, dash and colour. Any of the three can be the item's own instead,
  and the panel shows that it is. A change to a layer is one step of undo and changes no item.
- **Own or the layer's.** A restyled item keeps as its own only what differs from its layer; set back to the same, it follows the
  layer again. There is no switch to remember.
- **Deleted and locked.** The items of a deleted layer keep its look and count as on none, so nothing on the drawing jumps. The
  book itself refuses a change to an item on a locked layer, by hand and by call.
- **Visibility.** A layer hidden in the model is hidden while one draws. Each placed view keeps which layers it leaves out, so
  furniture hidden on one page still shows on another. The model's own choice does not change a page.
  With one view selected, the list's eyes are for that view, and its heading says so.
- **Where they are.** Under the same key as the pad's sheets and traces. In Ludwig the Model section lists the layers, each with its
  options in the row's Edit; pages stay in Sheets. The pad keeps sheets and traces and has no layers.
- **Drawing.** The layer picked in the list takes what is drawn. A tool whose work has a kind, such as a dimension, takes the layer of
  that kind when there is one.
- **DXF.** A layer comes in as a layer with its name, weight, dash, colour and lock, and goes out as one. A name that is there
  already is the same layer, in any case, and keeps the look it has here. A thing says in the file only what is its own. In a
  figure's file a hidden layer is off; in a page's file each window freezes the layers its view leaves out.
- **Weights a file does not give.** Many files leave them to a plot table outside, by colour. The import asks once, by colour,
  and draws at 0.25 mm what is not answered. What we write states every weight, so it needs no such table. The format has 255
  colours by number, two for some; another colour goes out as the nearest, and the export says so.
- **Not read:** what lies on a layer that is off or frozen in the file is counted and left out, our own hidden layers too.
- **Why:** one familiar place puts a crowded model in order. The research had proposed four things apart
  (`lab/research/layers`); the owner prefers layers that hold them. Visibility by view and the kind are what it kept.
- **Would reverse:** drawings that need two looks for one layer, such as existing and new, more often than a second layer can bear.

## The project is a book, and a page shows a figure through a placed view (V93, 2026-12-22)

- **Status:** decided 2026-12-22; the owner asked for the best solution after more research. It changes how "One
  transaction for a linked project" is built, not what it promises.
- **Decision.** The drawing book is the one project document. A figure is a sheet on a work plane in model millimetres
  (`Anchor::View`). A **placed view** is an item on paper: the figure's sheet, N of 1:N and a rigid place. Parts are
  plain records in the book that name closed paths, a depth and places; the engine evaluates them.
- **Rules.** A view lies on paper without its own scale and shows only a sheet on a plane, so no view can show a view.
  A curve seen through it is named by view, item and span. A dimension is read through one view, which it names: its
  number is in model millimetres, its constructions are the figure's own, and it moves with the view. A view shows
  paths and hatches, with pen widths and hatch spacing as on paper. Text and ink stay on their own sheet. A deleted
  figure leaves an empty view and unresolved dimensions.
- **Built (L2, 2026-12-22):** a dimension names its view once, not once a point, so one between two scales cannot be
  written down. Dragged off its curve it lets go of the curve and still reads the view's scale. When the curve, the
  figure or the view is gone it keeps its last place and says it is unresolved.
- **Built (L4, first part, 2026-12-22):** a part is a record beside the sheets: its figure, a closed path as outline,
  others as holes, a depth, and one plane for each place it stands. It is versioned, undone and merged as an item is.
  The book checks a part when it is written and never works out its shape. A path opened or deleted later leaves the
  part as written, and the engine says why it has no shape. A book without parts keeps its bytes.
- **Built (L5, 2026-12-22):** a program over a saved book makes a figure as the key in the sheets does (`new_figure`), so
  it goes from an empty book to a solid on a page alone. It is a row without a tool (`Kind::Instant`) and has no key on
  the rail. Beside a person it is not offered, by the same rule that keeps an agent on their sheet.
- **Built (L5, last part, 2026-12-22):** the engine's own document, commands, session and file are gone, with the old 3D
  page they served. What it did that a book needs moved over: the exact section of the parts where they stand
  (`Solids::section`, by any plane) and the arched frame's checks on the independent kernel. The local server and the
  file lock are the crate `local`. STEP export returns with our own writer (K5); the adapters still have theirs.
- **Built (L5, fifth part, 2026-12-22):** 3D is a mode of Ludwig's page. The solids stand beside the sheet they are drawn
  on, half the window each, or under it in a tall window, so an edit and what it does are seen together. The sheet is
  never drawn in 3D. The readout says how a part was measured apart from whether its solid passed its checks. The page
  paints and passes the pointer on (`apps/pad/solid.js`). Reversed by the owner on 2026-12-23: each mode has the whole window.
- **Built (L5, fourth part, 2026-12-22):** the page's 3D is a module of its own, `solid.wasm` (`crates/solid-web`, our own
  kernel, 132 KB gzip), fetched when 3D is first opened. After each change it gets the parts and the few paths they name
  (`Book::of_parts`), never the ink, and gives back facts as JSON and meshes as bytes. It holds no book of its own.
- **Built (L5, third part, 2026-12-22):** the view of the solids is reckoned in `engine::view`: turn, move, zoom, fit,
  the painter's matrices and the face under the pointer, named by its curve. It is parallel, as a drawn axonometric is,
  so a zoom means mm per px as on a sheet and a pick is one straight line. All in f64 about the middle of the view, so a
  model 40 km from the origin stands still. Picking by line needs no read-back from the painter; it would be reversed
  for an id drawn per face if a model of many parts made a pick slow.
- **Built (L5, second part, 2026-12-22):** a program with a saved book opens the sheet it names, as a person selects one,
  and stays on it. In an open window the sheet is the person's: another is refused (`other_sheet`), since an agent does
  not widen its own scope ([spec 15](../spec/15-ai-and-agent-integration.md)).
- **Built (L5, first part, 2026-12-22):** a proposal says what it reaches: the edges it moves, by name; the solids made
  from them, with how many places each stands in; and the other sheets that show them. An edge has moved when it left
  its own line or circle, so a wider opening names its two jambs and not the sill, which only got longer.
- **Built (L4, last part, 2026-12-22):** Extrude makes a part from a picked or named outline and a typed depth. The
  closed paths directly in the outline are its holes; a path in one of them is not, nor one across the outline. A call
  may name the holes and stand several occurrences. The proposal lists the part it would make, so nobody approves one
  unseen. A program beside the hand may extrude on its own sheet, as a new part leaves every sheet as it is.
- **Built (L4, second part, 2026-12-22):** the engine follows the book and keeps no history of its own, so an edit, its
  undo, a merge and a reopened file are one case. It compares what a part is made from, not versions: a part is built
  again only when its paths or its depth change. A face is named by the figure's curve that swept it, the same name a
  dimension or a pick uses, so no second set of names is kept. A part that cannot be built says why; the rest stand.
- **Built (L3, last part, 2026-12-22):** a pick through a view is made in the figure, in model mm: the pointer is taken
  back through the view, so the 1:50 and the 1:10 view name the same curve and a target is as near on screen in both. A
  dimension begun in one view is finished in it, and its line lies on the page. Move edge changes the figure, so every
  view and dimension follows. A program working beside the hand may lay a dimension through a view, but not move the
  figure's edge from the page: it changes only the sheet it was given.
- **Built (L3, 2026-12-22):** Place view puts the middle of what a figure shows at a picked or typed point, at 1:N. A
  figure and a page have different units, so their points never meet: only the sheets that lie with the one worked on
  show, and each kind keeps its own place on the screen. A new figure lies on the plan and opens at 1:50. A trace made
  on a figure lies on it; paper made there is a page. Books of pages alone are as before.
- **Built (L1, 2026-12-22):** a view is touched on the lines it shows, never in the space between, so an eraser on a note
  over a view leaves the view. A figure hidden on screen still shows on paper. A hatch too fine to draw at N, and an
  empty view, show as a dashed outline; the issued page prints neither and names the view as incomplete.
- **Why.** The book has the writer, history, locked saving, references that follow, the 2D tools and the agent's ports.
  A second document needs each again. A scale kept as N is exact; a point on a projection has no way back to its source.
- **Cost.** A project is one file. Parts with separate owners will need links to a pinned revision of another file.
- **Would reverse:** such owners, or a figure that must exist without a sheet.

## One transaction for a linked project (V53, V65, 2026-12-19)

- **Accepted by the owner.** Keep independent books and the comparison preview working. When a planar feature first
  drives a solid and two placed views, let one session own their common revision, references and undo: the
  book's (V93). Leave the Pad book independent. [Design and acceptance case](../ARCHITECTURE.md#project-architecture).
- **Evidence.** V51 reproduced a dimension jumping to a different span, ambiguous names on aligned openings
  and a save acknowledging another writer's geometry. All three need identity checks at the point of change.
- **Alternatives.** Synchronizing separate commits would require recovery from partially applied edits.
  Moving every book and tool into a shared model immediately would couple the standalone Pad to 3D work.
- **Review.** Prove the shared opening edit, retry, undo, old-file migration and clean rebuild. Revisit
  the boundary if an independent project link needs its own revision or the shared model pulls 3D into Pad.

## A block is a figure, and a copy is a view of it (R3, 2026-12-22)

- **Status:** built 2026-12-22 (the owner's V109; the research is `lab/research/blocks-and-families`). DXF follows.
- **Decision.** A block is a sheet of its own, drawn like any figure, its origin the base it is placed by. A copy is a placed view that
  lies on a figure: the block, a size, mirrored or not, and a rigid place. There is no second mechanism: painting, hits, snaps, boxes,
  the cache, dimensions and undo are those of views.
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

- **Status:** built 2026-12-22, by hand and by call (the owner's V109 and V111; the research is `lab/research/blocks-and-families`).
- **Decision.** A block may have named values. A value is measured on the block's own edges: the distance of two parallel ones, or the radius
  of an arc or circle. So the block is always drawn at its values, and no number beside it can go stale. The value says what goes along
  when a copy has another: an edge by a share of the change (as Move edge moves it), the free end of a line or a whole item along a direction.
- **One way.** Nothing solves. Each rule goes from a value to an edge of the same block; the moves of all values add up and happen at once, so
  their order changes nothing.
- **Types** are named sets of values on the block. A copy keeps which type it is and only the values it has of its own; its own come first,
  then the type's, then what is drawn. What it shows is derived each time, as for every copy.
- **Checked before it is kept.** The writer draws the block at each type and at the ends of each range, one at a time and all together, and then
  measures each value again. A copy's own values are drawn before they are kept too. What breaks is named: "at width 1200: edge 1 of
  `leaf` would fold over", "width measures 850 and not 800". A type or a value that a copy uses is not taken away.
- **Drawn again since.** A change in the block is never refused for a rule's sake: an item whose rule fails then shows as drawn.
- **What goes along is worked out from the drawing** (`crates/drafting/src/family.rs`). Two picks, the edge that stays and the one that goes: what lies
  past the middle slides, what crosses it stretches, a small thing in the middle stays in the middle, and a door's swing and leaf grow about the
  hinge. It is kept as plain rules, so a program can say each one otherwise (`moves`).
- **On paper** a view shows the block as drawn. **DXF:** each set of values that is used is a plain block, `door 800`, as other programs
  read no named values.
- **Rejected:** a two-way solver (it breaks when a nested part changes, the common complaint about such systems); a family as a kind of
  its own with its own editor; formulas from one value to another (say so when a real door needs one).
- **Would reverse:** a drawing the owner needs whose value turns something, or repeats it, as the bars of a railing.

## A group is a name its items share (R4, 2026-12-22)

- **Status:** built 2026-12-22 (the owner's V109; the research is `lab/research/blocks-and-families`).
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

## A section is a figure the engine fills (S1b, 2026-12-22)

- **Status:** built 2026-12-22, by hand and by call, in the page and over a saved book.
- **Decision.** A section is a figure whose plane is the cutting plane. It is as wide as the model: a view's part (`within`) shows
  less of it. The engine cuts the parts by that plane exactly, and the lines are kept in the book as ordinary paths. So a page at
  1:N, a dimension, the PDF and the DXF read them as any other line, and a reader without an engine still has them.
- **It follows the drawing.** A host with an engine gives its session a follower. After each change the engine cuts again, in the same
  step and the same revision, so one undo takes the drawing and its section back. The page's 3D module comes for this when a
  book has a section, with 3D closed or open; while it is on its way the old cut stays, and it is brought up when the module is there. A line that is still there keeps its look, its layer, its group and the names of its spans,
  so what is measured on it goes on.
- **Not by hand.** No edit moves, reshapes or deletes a cut line, and no edit makes one: only the host hands in what the engine cut.
  What a person draws beside the lines is theirs.
- **The side.** The line runs from its first point to its second, and the section is seen from the right of it, x along the line and y up. It
  shows what lies on the plane and to the left of it.
- **No stale line.** Where the engine can't cut exactly (a slant through a ring), the section is empty and says why.
- **Since G1** it also shows what lies beyond its cut (decision "A view is one record").
- **Not yet:** the line of the section is not marked on the figure it was cut from, and a cut has no hatch, as a part has no material yet.
- **Rejected:** the cut made when a page is painted (the pad, the CLI and the files would each need the engine, and a dimension would have
  nothing to stand on); a view that holds the plane (two views of one section would be two sections).
- **Would reverse:** a model whose cuts are too large to keep in the book.

## A part may be made with others (K2c, V135, 2026-12-23)

- **Decision:** a part's record lists the other parts it is made with, in order: joined with, cut by, or left with what both have. The
  record names them; the engine makes the solid. It then follows every drawing in it, and one undo gives each part its own solid again.
- **Used up.** A part that another one is made with is seen, measured and cut for a section in that one alone. It keeps its record, its
  drawing and its id, and is a solid of its own again when the other lets go of it or is deleted. One part may serve several, as one row of
  openings cuts two leaves of a wall.
- **Where they stand.** The others are taken in all their places, as seen from the first place of the part. Its other places show the
  same solid: a definition is built once. What is left in common is asked of a part in one place only.
- **Names.** A face that another part left is that part's face: "the end of the door, in the wall". The name says which drawing moves it.
- **Said, not hidden.** A part that does not touch is named beside the solid. A solid that can't be made names the part at fault and why.
- **Never with itself,** by way of others too: the book refuses it. Two people's changes may still meet in such a circle; the engine then
  says so and makes neither.
- **Evidence:** `crates/engine/tests/engine/joined.rs`: a wall less its door is 1.782 m³ to nine digits, before and after each drawing
  moves; nothing is left in the kernel when a part goes.
- **Rejected:** a third part made of two (three names for one wall, and its places and kind would have to be chosen again); a new kind of
  part without an outline (every reader of a part would need the second kind); a copy of the door's outline in the wall (two drawings to keep).
- **Would reverse:** a need for one part cut differently in each of its places.

## A part is split by a line of its figure (K2f, V135, 2026-12-23)

- **Decision:** each half is a part of its own that names the whole outline, the line and the side of it that is kept. The line is one
  straight path of the figure; it goes on past its ends and cuts upright. Splitting changes the part and adds the other half in one step.
- **Both follow.** A moved line moves the joint of both, a moved outline both halves; the joint's face is called after the line. What the
  part was made with stays with both halves, so a door that lies across the joint is out of each.
- **By hand** the half on the side where the part was picked keeps the name and the id; by call `keep` says left or right of the line as it
  runs. Of two halves with one outline, a pick means the one on that side.
- **Refused:** a line that does not run through the part; a part that another is made with, since only half of it would be left there.
- **Evidence:** `crates/engine/tests/engine/joined.rs`: the two halves are 1.782 m³ together to nine digits, the line upright or leaning.
- **Rejected:** two new outlines drawn in place of the one (the halves would not follow it); a cut by any path (a curved joint can come
  later as another kind of line in the same list).
- **Would reverse:** nothing yet; Union makes one solid of the two again.

## A part says what it is, and has properties by name (K2e, V135, 2026-12-23)

- **Decision:** a part has a role, one of twelve (wall, slab, roof, column, beam, stair, railing, door, window, opening, covering,
  furniture) or none, and properties of its own: a name, and text, a number, or yes or no. Both are fields of the part's record, so one
  undo takes them back, and no solid is built anew for them.
- **Read and written** by a person beside a part picked in 3D, and by a program with the row `describe` and `inspect` of the parts. A list
  of parts on a page (K2g) will read the same fields.
- **From the drawing:** a part extruded from an outline on a layer of walls, doors, windows, stairs or furniture starts as that.
- **The names** match the element classes of the building exchange standard one to one, so a file can carry them later.
- **Rejected:** a table of properties fixed for each role (each office has its own); numbers with units in the record (a unit is said in the
  name until a list has to add them up); roles of the person's own (an exchange file could not say them; a property can).
- **Would reverse:** a list that must sum a property across units.

## An elevation is seen from a line of the plan (K4, V137, 2026-12-23)

- **Decision.** Two picks on a figure name an upright plane and a third the side to look at, as for a section; a program gives the line alone.
  The engine fills the figure with the lines of the parts behind that plane, exact lines and arcs, seen or hidden. It follows the
  drawing, is held against a change by hand, and is shown by a page at 1:N, as a section is (decision "A section is a figure the engine fills").
- **A part the line goes through is cut,** and what lies before the line is left out. A line along a part's own face only touches it.
- **Names.** Each line is named by its part and the faces it lies between, and runs from its left or lower end, so what is measured on it
  stays when the drawing moves.
- **Looks.** What is cut 0.50 mm, what is seen 0.25 mm, what is hidden 0.13 mm and dashed. Hidden lines are off until they
  are switched on in a view (decision "A view is one record"); then they have the layer "Hidden lines", one for the project.
- **Width in its own figure.** The lines of sections and elevations are as wide there as on paper at the finest standard scale at which the
  whole is within 150 mm. They were 0.50 mm of the model before, which nobody sees on a house. A page keeps their own width.
- **At a slant (F3):** ellipses for circles, a cone's two sides, a ball's outline. **Refused by name:** a ring.
- **Evidence:** `crates/kernel/tests/kernel/seen.rs` and `seen_round.rs`, `crates/engine/tests/engine/elevations.rs`, `tools/pad-check/elevation.mjs`.
- **Rejected:** the four sides of the model given at once (a plan at an angle has other sides, and each costs its lines in the book); lines
  taken from the 3D view's triangles (no arcs, and no names to measure on).
- **Would reverse:** a model whose lines are too many to keep in the book.

## A page lists the parts, and keeps none of the rows (K2g, 2026-12-23)

- **Decision.** A sheet of paper keeps which parts it lists, one role or all, and where the list's top left corner was put. The rows are made
  from the parts each time the page is drawn, as the title block and the legend are, so the screen, the PDF and the DXF show the same
  and none can be out of date.
- **A row** is a name, a count, a size and every property a listed part has. Parts that say the same in all of them are one row, counted
  together, in all the places each stands. A door taken out of a wall is still a door, and is counted.
- **The size is as drawn:** the outline along its longest straight side, across it, and the depth, without what a line splits off. No engine is
  asked, so the pad and a program that opens the book see it too. A part joined with others, or left with what they have in common, has
  no size of its own, and the cell says so with a dash.
- **Place.** One list of a role on a page; put down again it moves. It stays within the margins, and is drawn smaller where it has no room.
- **Evidence:** `crates/book/tests/book/list.rs`, `crates/drafting/tests/drafting/part_list.rs`, `tools/pad-check/list.mjs`.
- **Rejected:** a list as an item of its own kind (every painter, writer and tool would have to know it); rows kept in the book and filled by
  the engine (the page would need the 3D module to print a list of doors).
- **Would reverse:** lists whose columns a person chooses, orders or sums; or volumes and areas, which are the engine's.

## A construction line is an item without end (F1, 2026-12-23)

- **Decision.** A construction line is an item of its own kind: a point, a direction, and whether it runs both ways or from its point on. Its
  curves are made when asked for: a segment from its point to the edge of model space (10 km), and one before it when it runs both ways.
  So snaps, crossings and dimensions read it as they read any segment, its point is an end, and no false middle lies in sight.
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
- **Evidence:** `crates/plane/tests/plane/shapes.rs`: random shapes against what "covered" and "nearer than" mean at 400 and 900 points each;
  `crates/drafting/tests/drafting/shapes.rs`; `tools/pad-check/shapes.mjs`.
- **Would reverse:** a need for a region as one item that holds its own holes.

## A picked part says what it stands beside (K5a, V136, 2026-12-23)

- **Decision:** a part picked in 3D tells every part it clashes with, with the volume both take up, and the nearest of the others with
  the distance. Other places of the same part count. Nothing is saved: it is measured on the exact solids each time.
- **Why no command:** the question comes with looking at a part, and a second pick would only be needed to ask about one far away.
- **Refused by name:** how much is in both, when the kernel does not make their common shape (two pins that cross).
- **Left:** an agent works on the book, where no solid is, so it cannot ask this yet.

## A floor plan is cut from the solids (X12, V145, 2026-12-24)

- **Decision (owner, 2026-12-23):** a view of its own at a chosen height, which follows the solids; the drawn outlines stay.
- It is a section whose plane lies level, so the engine fills it with the same code, and it goes on a page and takes dimensions as one does.
- **Decided without the owner:** the height counts from the figure in hand, 1000 mm until said otherwise; what lies below the cut is drawn
  thin, and what is hidden isn't drawn; it is refused on a page, on another cut and in a book without parts.
- **Evidence:** `floor_plans.rs` (engine), `floor_plan.rs` (drafting), `tools/pad-check/floor-plan.mjs`.

## A view is one record (V155, G1, 2026-12-24)

- **Decision (the owner's plan of seven groups):** a section, an elevation and a floor plan are one thing: a plane, which is where the view looks
  from and where it cuts, and `Shows`, which says what is drawn: what lies beyond the cut, and the lines hidden there. The engine reads
  those alone. What a view is called says only where it is listed.
- **Decided without the owner:** the record stands on the sheet, not in the name of its anchor. An older file named its views `section:`,
  `elevation:` and `floor:`; the reader turns each into the record of what it drew, so an old book opens as it was.
- **What a new one shows (PLAN G1):** a section shows what lies beyond its cut, thin; hidden lines are off everywhere. Each is switched in the
  view itself, under the view key, or by the row `view` with `beyond` and `hidden_lines`. Hidden lines lie beyond the cut, so they come
  and go with it. An elevation is what lies beyond its line, so it has the one switch.
- **What begins at the plane is seen, not cut,** as in an elevation. A section drawn along a wall's face showed the wall as cut before; it
  does so still when it shows its cut alone.
- **Decided without the owner:** a section in an older file keeps showing its cut alone, and an elevation its hidden lines, until someone
  switches them. The layer "Hidden lines" comes with the first view that shows them, not with the first elevation.
- **Where what lies beyond can't be drawn** (a ring seen at a slant) the cut stays, and the notice says "shows only its cut" and why.
- **Speed:** the kernel keeps the views it drew and finds again only the lines over what changed. Four views of the Farnsworth House
  follow a change in 47 ms, 725 ms before (commit "After a change a view finds again only the lines that lie over it").
- **Rejected:** a camera record beside the sheet's own plane: the same plane would be written twice.
- **Evidence:** `a_view_of_an_older_file_shows_what_it_showed` (book), `what_a_view_is_called_changes_no_line_of_it` and
  `a_section_keeps_its_cut_when_what_lies_beyond_cannot_be_drawn` (engine), `kept_view.rs` (drafting), `villa.rs` (cli), `seen/scene.rs`
  (kernel), `tools/pad-check/{section,elevation}.mjs`.
