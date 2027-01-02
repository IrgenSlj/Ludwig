# Decisions: views of the building

Sections, elevations and floor plans, which the engine draws from the solids, and what a view shows and how it opens.
The index is [DECISIONS.md](../DECISIONS.md).

## A line behind a solid stays whole and is drawn in pieces (2.41, 2027-01-02)

- **Decision:** the engine says which stretches of a line lie behind the solids of its view (`KernelAdapter::behind`), from the same scene that
  gave the view its lines. The item keeps them as its veil (`ludwig_book::veil`), which no file and no step of the history has. Drawing, picking and DXF
  take the pieces; every command takes the whole line.
- **Asked only when it may have changed:** the line, the drawing it comes from, or what the view shows of the solids.
- **Measured** on a house (197 solids, 10,172 lines on its plan): a line drawn on Front takes 105 ms, 94 before; opening 1.85 s, 1.81 before.
- **Rejected:** cutting the line itself, as it would then be many lines to move and to measure; short straight pieces in place of arcs, which flicker
  along an edge; a picture with depth, which prints and exports nothing.
- **Left:** a copy of a block on a view is drawn whole.

## A line has a height of its own (2.43, 2.37, V436, V438, V443, V444, 2027-01-01)

- **Decision.** What is drawn lies on the plane of its drawing or so many mm over it, towards who looks at it: one number on an item, `high`. So Top
  holds every level line, and Trim, Fillet, Offset, Join and Dimension work on them as seen. Each line keeps its height; one made of two has the first
  one's.
- **From where.** From the plane of the drawing. A view that every project has goes with the solids, so there it is from the
  plane through 0,0,0 seen the same way. What is drawn on it stays put while the view goes on following the solids.
- **Where a new line lies.** As high as its first place, for hand, typed words and calls alike, and all of it is level.
  In 3D: on the solid, corner or line clicked, or by a third number typed. On a flat view: as deep as the nearest thing seen there, else on 0.
  A line of a solid has a depth where all of it lies as deep; one that goes away from the eye has none.
- **Who knows of it.** `section::plane_of` alone says where an item lies in the model. No drawing tool knows of heights: the session lifts what was
  made (`pad/height.rs`), and a call says its first place as the hand's is.
- **Move** along a view's upright changes the height of a line, and no Move takes a line out of its plane. A solid stands on the plane of its outline.
- **A solid that goes up takes its lines along** (2.50), by as much as it goes and not to where it stands, for a wall may begin lower than it is drawn.
  While one place of it, or a solid made from the same lines, stands where they are drawn, they stay. The steps of a stair, its opening and the profile
  of a bar are laid as high as they stand from the start (`solids/places.rs`, `extrude::lifted`).
- **An area in 3D** is found on the height nearest to the eye where lines go all round the pointer and no solid hides it, and only lines of that
  height bound it. On a drawing all lines bound it as they are seen (`Seeks::Area`, `pad/sight.rs`). An outline taken by a click inside it, as
  Extrude, Loft, Sweep, Revolve, Roof and Bar do, is found the same way, once no line is under the pointer (`Takes::Outline`).
- **Turned or mirrored out of its plane** (2.53, V443) a line goes to another drawing, in one step and under a new id, and the line in the page says to
  which. The first that looks at it from its front: the drawing in hand, a view that every project has (made if it is not there yet), a drawing of
  one's own in that plane, else a new one there, as Work plane makes it. Lines that are all on one straight line lie in many planes: they go to any
  of these that sees them whole, as no drawing is to lean for a line alone. Groups, and dimensions whose lines go too, go along. The outline of a
  solid goes with the solid only, and a scale that would tilt a line is refused (`drafting/src/away/out.rs`).
- **The file:** `high` is left out where nothing says it, so an older file reads and writes the same bytes, and an old line on a view that was pinned
  by it stays where it lay.
- **Rejected:** a drawing for each height, made in silence: a line from the corner of a box and one on the ground would be on two drawings, and Trim
  between them would refuse. And a plane for each line: every flat command would have to work across planes.
- **Evidence:** `heights.rs`, `depths.rs`, `upright.rs`, `in_space/drawn.rs` (drafting), `standing.rs` (engine), `walks.rs` (book).
- **Would reverse:** the owner wants lines of two heights not to trim each other as seen from above.

## Every project has nine views, and they are fixed (2.14, 2.35, 2.52, V395, V434, 2027-01-01)

- **Decision.** Perspective, axonometric, Top, four elevations and two sections are in the menu of a view from the start. The first two are places of
  3D. The sheet of each other one is made when it is first opened, so an unused one costs nothing.
- **Where they stand.** By the box round all visible solids: an elevation 1 m before it, a section through its middle, one lengthwise and one across.
  The coordinates are the model's own; only the depth moves.
- **Top** looks from over the highest solid, and its drawing lies on the ground for good: a box, a stair or a floor plan that is begun there
  stands on 0, as on any plan. It cuts nothing; a floor plan does.
- **A new project opens on Top** and has no drawing of its own. Top stays above the other views in the list, as a project opens on the topmost.
- **A solid is there by its own lines**, and the outline that it was made from is neither drawn nor picked, as in 3D (`Item::stood`, told after each
  change, never saved). Where a solid has no lines, as one that cannot be made, its outline stays in sight. On a drawing of one's own it always does.
- **They fit the window** when they are opened, and after a change of the solids for as long as no hand has moved the view.
- **Drawn on, one still goes with the solids** (2.43). Tracing paper over it, or a line of a file from before there were heights, keeps it
  where it is until that is gone.
- **Fixed.** None is renamed, put on another plane, made a sketch or deleted. One question says so, `views::free`, asked where the book is changed;
  hand, typed words and calls read the same sentence, and the page offers none of it. Move drawing says it as it is picked. How one looks is the
  person's own: hidden, its paper, what it shows beyond the cut, how it opens, its place in the list, and all that is drawn on it.
- **Older files** stay as they were: a view that was renamed keeps that name, and one that was moved is a drawing of the person's own. So is a section
  from the back or the left: two of the four showed the other side of the same cuts. It keeps its picture and follows the solids.
- **The file** has one new field on a sheet, `stands`: the side it is seen from. A project without it reads as before.
- **Evidence:** `crates/engine/tests/engine/standing.rs`, `a_view_that_every_project_has_is_made_once_and_stays_whole` (drafting),
  `fixed.rs` (book, drafting), `top.rs` (drafting), `tools/pad-check/standing.mjs`.
- **Rejected:** a mark in the table for those that are fixed, as all that are made from it are; seven sheets in every new file (they would be computed
  and listed to agents unseen), and views without a sheet (nothing could be drawn on them). For the outlines: a sheet of their own, as the dimensions
  on them and the ids that an agent knows would be lost.
- **Would reverse:** the owner wants four different cuts.

## Hatches and texts stand in 3D where they were drawn (2.33, V410, V413, V433, 2027-01-02)

- **Decision.** 3D shows a hatch as its lines or its filled area, and a text as letters of our own lettering in one stroke, both flat on the plane
  they were drawn on. They are picked, moved and deleted there like a line; an area also by a click inside it, after the lines on it.
- **Painted** by `figures::painted`: per plane its areas first, then all lines. An area hides what lies behind it, never a line on its own plane.
- **One outline.** A hatch's outline is its ring, not the two sides of a pen: at the width of a pixel they stood apart.
- **One blue.** What is picked has the blue of every view; `crates/qualify`, `views.rs`, holds the page, its shader and the drawing module to it.
- **Limit.** A letter that our lettering lacks gives the box of its text. Fine hatch lines are not faded when far away, as a drawing fades them.
- **Cost.** Four hatched rooms of 96 m² with 8,700 lines: 0.9 ms to make, 1.2 ms a frame here; the limit is 8.
- **Evidence:** `in_space/areas.rs` (drafting), `figures.rs` (book), `tools/pad-check/areas.mjs`.
- **Rejected:** letters as pictures laid on the plane, which blur when one comes near and would need the page's fonts in the module.

## A line stands in the views every project has, and is itself there (2.36, V413, V436, V437, 2027-01-01)

- **Decision.** A line, an arc or a block drawn on one drawing stands as an item in each view that every project has, under the id
  `line/<n>/<sheet>/<item>`, as the lines of solids do. What is picked there is the line itself: it is lit in every view, and moved, deleted,
  styled, grouped, matched and measured as one thing.
- **Made by the book** (`book::across`, brought up by `edit::across` after each change), without the engine, and only for what changed.
- **Exact.** The planes of these views are parallel or square to each other. So a curve stays itself, turned or mirrored, or becomes one straight
  line. What lies on a plane at another angle is not shown yet, and a line seen end on is not there. A section shows what lies on its cut or beyond.
- **Saved once.** The file has the line where it was drawn; a reader makes the others. The module of the solids reads a book without them.
- **Changed where it is drawn.** Trim, Fillet and a call that names one of these items are refused, and the refusal names the drawing.
- **What makes a solid** is left to the solid, whose own lines stand there.
- **Limit.** The book knows no solids, so a line behind one shows through it on a flat view, as if the solid were glass.
- **Cost.** In a house of 197 solids, four views in sight, a part that is let go is in all four within 100 ms: 85 to 91 here, 107 before.
- **Evidence:** `across.rs` (book, drafting), `tools/pad-check/every-view.mjs`, `tools/pad-check/keeps-up.mjs`.
- **Rejected:** painting them beside the sheet, as no tool could pick, snap to or measure them; and saving them, as a file would have each
  line nine times and two could disagree.
- **Would reverse:** projects so large that bringing them up is felt.

## One table says what each view is (2.48, V425, 2027-01-01)

- **Decision.** `ludwig_book::views` lists the views that nobody has to make, in the order of every menu: id, name, the way the eye looks, and what its
  drawing shows. The engine's places of 3D, the session's sheets, the menus of the page, the call `view` and the agent's `views` read it.
- **One name for one side.** The place of 3D that was called Side is Right, as the elevation from there is.
- **Numbers that are kept.** A set-up of the window is kept in the browser with the number of its place in `From::ALL`. A new place goes to its end.
- **Rejected:** a list for the page written out as a file of its own (one more thing to keep in step), and a field for what nobody reads yet: a
  look comes with the one list of looks.
- **Evidence:** `view_table.rs` (book), `views.rs` (qualify), `a_call_opens_each_view_of_the_table_that_has_a_drawing` (drafting).

## A drawing goes to another plane by a command of its own (V169, OC10, 2026-12-29)

- **Decision.** Move drawing puts the drawing in hand on another plane; Work plane moves nothing (V348). One tool takes the plane for both.
- **What goes along:** its tracing paper and solids, keeping how they lie to it: a drawing and its solids are one (V224).
  A solid that shapes one of another drawing stays, or that one would lose its opening. `alone` leaves the solids, for a plan drawn at zero whose
  solids stand at their height already.
- **Its axes stay** when it is parallel to the plane already, whichever side the plane is seen from. So a plan under a slab is
  still a plan, and the number said is kept to the bit.
- **A view that the solids fill keeps its direction:** a plan that stands up would be listed as what it is not.
- **The file has nothing new:** the plane is the frame every drawing has (`Edit::PlaceSheet`).
- **Evidence:** `crates/drafting/tests/drafting/move_drawing.rs`, `a_drawing_steps_to_a_plane_that_is_parallel` (book),
  `tools/pad-check/work-plane.mjs`.
- **Would reverse:** nothing foreseen.

## A work plane opens a new figure (V348, 2026-12-29)

- **Decision.** Work plane never turns or moves the open drawing. It adds one figure on the plane picked and goes on in 2D there; one undo takes
  it away. The file has no new field: every figure has a frame.
- **Exact.** A face or an edge comes from the checked solid by its name. The display mesh only says which one lies under the pointer.
- **A flat face opens along world X** when its normal is level within `AXIS_TOL`, so the rounding of a turn cannot turn the drawing by 90 or 180
  degrees. Any other face gives an upright drawing, seen from outside.
- **Tab is a key of 3D for a tool that works there.** At rest it stays off, as it would act on a drawing nobody sees.
- **Evidence:** `a_flat_face_off_by_rounding_opens_along_world_x` (book), `each_way_of_a_work_plane_agrees_with_its_call_to_the_bit` and
  `tab_is_a_key_of_3d_only_with_a_tool_that_works_there` (drafting), `tools/pad-check/work-plane.mjs`.
- **Would reverse:** nothing foreseen.

## A drawing shows the model, and a solid's outline is the model's own (V271, ON1, 2026-12-27)

- **Decision.** A drawing that goes takes no solid with it. Its lines, dimensions and cut views go; its solids' outlines stay, same sheet and
  ids, so no solid changes. That sheet is no drawing any more (no list or view shows it) and goes with the last solid made from it.
- **It is a sheet put away, not a new kind of record** (`Edit::KeepOutlines`): it stands in a view of its own, `outlines:<sheet>`, as a block does in
  its own, on the plane it had. So the file format stays as it is, and an older program reads the project.
- **Two presses on a solid in 3D open its outline** in 2D, chosen, wherever it lies; on an empty place they still show the whole model. While open,
  the list calls it "Outlines · …"; an agent reads `"outlines": true`.
- **Nothing is put away by itself.** An older project keeps its solids' figures listed until someone removes them, which is safe now.
- **Evidence:** `crates/book/tests/book/put_away.rs`; `every_drawing_goes_and_the_house_stands` in `crates/cli/tests/house/main.rs` removes every
  drawing of a test house, and its solids stay the same to the bit, also read again from the file;
  `crates/drafting/tests/drafting/sheet.rs`; `tools/pad-check/house.mjs`.
- **Rejected:** outlines copied into the part (a second truth, and every solid of every old file rewritten); refusing to remove a drawing that has
  solids (it is what made people afraid to tidy up).
- **Would reverse:** solids that are mostly made without an outline.

## A simple shape is a usual solid, and its sizes are read from its lines (1.4, V320, V336, 2026-12-29)

- **Decision.** Box and Cylinder draw their outline on the figure and extrude it. Cone, Sphere and Ring turn half of their section about its
  own side (a ring about an axis). Nothing new is saved: no kind of solid, no sizes beside the lines.
- **The halves lie on one sheet of outlines, "Shapes"**, in a space of its own, and each solid stands by its place. A half on the plan would show as a
  triangle beside the cone, and move and turn the wrong way with it.
- **What a shape is, its lines say.** `ludwig_book::simple` reads the sizes from the half and draws it again from them; where the two are the same
  to the bit, it is that shape, and Properties shows its sizes. A half that someone changed by hand is a turned solid like any other.
- **New sizes** draw the half anew and keep its sides' names, so what is made on the solid holds. A half shared with another solid is copied for the
  one that changes.
- **Why a cone is turned, not tapered:** the kernel's taper makes flat sides only.
- **A call may write on a sheet of outlines** beside the figure it names, as the solids on it are the model's; a proposal says nothing of that sheet.
- **Evidence:** `crates/cli/tests/cli/simple.rs` (each volume by its formula, by hand and by call), `crates/drafting/tests/drafting/simple.rs`;
  `half_a_disc_is_a_ball_on_either_side_of_a_line_that_runs_either_way` (kernel): half a disc has both corners on its axis, so the kernel
  goes by its bow to tell on which side it lies.
- **Rejected:** a saved kind of solid with its sizes (a second truth beside the lines, and a new format); the half on the figure.
- **Would reverse:** a shape whose sizes its lines can't tell.

## A loft and a climb are records of their own, a panel is not (1.5, V367, 2026-12-29)

- **Decision.** A solid is made by a depth, a turn, a path or a `loft`: a height, and another path, a point or a lean (one command
  for the three). A sweep has one more number, `climb`, beside its `rise`.
- **A panel is a usual extruded solid.** Its outline lies on the sheet of outlines and its place says where the
  corners are, so a thickness is a depth and all that works on a solid works on it.
- **The match of the corners is kept, not found again:** the hand and the call take the nearest, and the record says which corner that is,
  so a top that is moved later does not turn the match over.
- **What cannot be is said before it is made:** unlike corners (since 6.2 only with an inward one), an arc, a side that would be twisted, a climb at a
  corner or on a closed path, corners off their plane with how far. The kernel refuses the same by itself.
- **The plane of corners in space** is found in `math` (`flat`), as commands need it too; the kernel's own `panel` is gone with it.
- **Evidence:** `crates/cli/tests/cli/lofted.rs` (a ramp of three turns cut by a plan, a glazed roof), `crates/engine/tests/engine/lofted.rs`,
  `crates/drafting/tests/drafting/in_space/panel.rs`.
- **Unlike corners (6.2, 2026-12-31):** two outlines without an inward corner have one flat way between them (the outside of the least body
  that holds both), so nothing is asked or twists. With equal corner counts the match above holds, and a twisted side is refused by name.
- **Rejected:** a command of its own for a taper; the corners of a panel kept in space beside its outline (a second truth).
- **Would reverse:** panels whose corners must follow other solids.

## A roof is a record of its own: one slope, and the sides that differ (6.2, V373, 2026-12-31)

- **Decision.** A solid may be a `roof`: the slope that all sides of its outline and courts share, and a list of the sides with one of their own. The
  outline is the edge of the roof, as the owner chose. A side at 90° is a gable. Hips, valleys and ridges are worked out from that each time and never
  kept.
- **Not a kind of loft.** A roof's height and upper lines follow from its slopes, and their number changes with them.
- **How.** The plan's sides move in, each as fast as its slope says, and `plane::roof` follows them until none is left, giving every corner's
  height and one face a side. Where two sides in one line meet, the faster one goes on. The kernel makes and checks flat faces of that.
- **Refused by reason:** arcs, more than 256 sides, upright sides that leave a side with nothing to lean on, and a plan where the way on is not clear.
  No guess is drawn.
- **By hand** a click on a side turns it to a gable and back; a number gives picked sides another slope. That a click means a gable is our
  choice, as most sides that differ are.
- **Evidence:** `crates/plane/tests/plane/roof.rs`, `crates/engine/tests/engine/roofed.rs` (an L, a court, gables, unlike slopes, each volume against
  its formula), `crates/drafting/tests/drafting/roof.rs`.
- **Would reverse:** roofs with a flat top or an eave at two heights: they need a height or a level for each side in the record.

## A way in space is kept as it is said, from the solid's own place (6.3, V320, 2026-12-29)

- **Decision.** A solid may go along a `pipe`: a start, legs, and one bend radius for every corner between two straight legs.
  A leg goes straight to a point, or round an axis by degrees, climbing on the way. Lines, arcs and helices are worked out once, in
  `book::pipe`, as the maths
  crate's `Way3`, and pass unchanged to the kernel.
- **Why as said:** a handrail is changed by its bend and a spring by its turns. Arcs kept with their ends would have to be guessed back into that.
- **Why from its place:** no drawing line can move it, and every place of the solid turns or mirrors it whole. Where on its
  sheet the outline is drawn does not count: its middle runs on the way, its y goes up, or along the place's y where the way starts upright.
- **No command of its own.** Bar already takes rows of points and every outline, so a `bend` makes a row one bar; a spring is the simple shape Helix.
  The outline stands at the row's start, and each corner turns it no further than it turns the bar. A way that starts upright takes its up from the
  first leg that isn't, so a rail between two posts of its own lies flat on them.
- **Rejected:** a new item for a curve in space: every painter, file and tool of the drawing would have to know a curve that lies on no sheet. A
  second path in an upright figure, both read as one curve: a coil has no such two.
- **How far it reaches** is told without the solid, like that of the others; not across the axis of a coil, where no closed form is short.
- **Evidence:** `crates/book/tests/book/piped.rs`, `crates/engine/tests/engine/piped.rs`, `crates/cli/tests/cli/bent.rs`: handrail and spring, round,
  flat and hollow, to a billionth of their volume.
- **Would reverse:** a way that has to follow lines of a drawing, such as a handrail that goes where its stair goes.

## Views lay themselves out on a page (V161, G1, 2026-12-24)

- **Decision:** "Lay out views" (`lay_out`) puts the page's views, or on a page without one all plans, sections and elevations, in reading
  order at the largest standard scale at which all are clear of each other, the edges, title block and lists. By hand it is a key
  in the sheet's settings. One undo step; run again it moves the same views and makes no second ones.
- **Rows.** A row starts with the next drawing. Beside it go the first that fit, stacked where the first is high.
  Single drawings of a row have the ground, z = 0, at one height.
- **A scale asked for is kept or refused,** and the refusal names the largest that fits. Nothing is laid off the page.
- **Decided without the owner:** 10 mm at least and 40 mm at most between two drawings; what is over is left round them all.
- **Rejected:** the fixed places of a projection, with the elevations folded round the plan (a long house then takes twice the paper); every
  order tried for the best fit (a new drawing would move all the others).
- **Evidence:** `lay_out.rs` (drafting), `tools/pad-check/section.mjs`.

## A placed view says its name and its scale (V160, G1, 2026-12-24)

- **Decision (the owner's answer):** a newly placed view writes the figure's name and 1:N under what it shows. It is switched view by
  view: over the list of layers while the view is selected, or by `place_view` with `titled`.
- **How:** the view keeps only whether it has a title (`View::titled`, in the file only where it is so). The words are made as the title block is,
  so they follow name, scale and moves, and every painter and file writes them.
- **Older pages** stay as they are: their views have no title until someone switches it on.
- **Decided without the owner:** 3.5 mm letters for the name and 2.5 mm for the scale, from the view's left edge, 5 mm under its lowest line.
- **Rejected:** a label drawn with the view: it is out of date after a rename, and it has to be moved and deleted with the view.
- **Evidence:** `view_title.rs` (book), `a_new_view_has_its_title_until_it_is_switched_off` (drafting), `tools/pad-check/layers.mjs`.

## A page starts at 0, 0 and lies on no other (V155, G1, 2026-12-24)

- **Decision:** paper that Ludwig makes has its lower left corner at 0, 0. So pages are no stack: each shows alone with its traces and keeps its own
  view. The pad's sheets lie where they are made and stay a stack.
- **How it is told apart:** by the paper alone (`SheetHead::in_set`): cut to a size, its corner at exactly 0, 0. Nothing new is in the file, and
  a page made before lies where it lay.
- **Its corner stays** at another size. Cut by hand at the lower or left edge (Edit paper), drawing and view move, so nothing moves
  on screen; dragged whole, it stays.
- **What is opened is fitted.** The first time a drawing or a page is opened, all that is on it is in sight, unless it keeps a framing;
  after that it is where it was left. The pad's sheets still open at their actual size.
- **The list of views** (view key and set-ups) has a row "Sheets".
- **Rejected:** a sheet anchor of its own for pages (a page's scale, 1:N, lives in the anchor it has); a flag in the file (a second
  way to say where the page lies).
- **Evidence:** `new_page.rs` (drafting), `a_drawing_opens_with_all_of_it_in_sight` (sketchbook), `tools/pad-check/section.mjs`.

## A view is one record (V155, G1, 2026-12-24)

- **Decision (the owner's plan of seven groups):** section, elevation and floor plan are one thing: a plane (where the view looks from and cuts) and
  `Shows` (what lies beyond the cut, and the lines hidden there). The engine reads those alone. What a view is called says only where it is listed.
- **Decided without the owner:** the record stands on the sheet, not in the name of its anchor. An older file named its views `section:`,
  `elevation:` and `floor:`; the reader turns each into the record.
- **What a new one shows (PLAN G1):** a section shows what lies beyond its cut, thin; hidden lines are off everywhere. Each is switched in the view
  itself, under the view key, or by the row `view` with `beyond` and `hidden_lines`. Hidden lines come and go with what lies beyond; an elevation,
  being all beyond its line, has the one switch.
- **A part that begins at the plane is seen, not cut,** as in an elevation; a section along a
  wall's face that shows its cut alone still shows the wall cut. A part that
  goes through the plane is cut just beyond it: along an opening's side, that takes in the side where it lies beyond.
- **Views of an older file** show the same as new ones once opened (the owner's answer: "Change them all"). A page that
  such a view is placed on changes with it.
- **Decided without the owner:** the layer "Hidden lines" comes with the first view that shows them, not with the first elevation.
- **Where what lies beyond can't be drawn** (a ring seen at a slant) the cut stays, and the notice says "shows only its cut" and why.
- **Speed:** below, "Every view follows a change at once".
- **Rejected:** a camera record beside the sheet's own plane: the same plane would be written twice.
- **Evidence:** `a_view_of_an_older_file_shows_what_a_new_one_does` (book), `what_a_view_is_called_changes_no_line_of_it`,
  `a_section_along_an_openings_side_cuts_what_is_beyond_it` and `a_section_keeps_its_cut_when_what_lies_beyond_cannot_be_drawn` (engine),
  `kept_view.rs` (drafting), `concrete.rs` (cli), `seen/scene.rs` (kernel), `tools/pad-check/{section,elevation}.mjs`.

## Every view follows a change at once (V152, VC1, 2026-12-24)

- **Decided without the owner:** the exact lines themselves follow, all views in one step with the change. Rejected: showing the solids' own picture
  first and letting the lines follow (no wait is left to fill, and it would be a second way to draw a section).
- **How:** the kernel keeps the views it drew. For a changed body it compares faces and edges of both states: a flat face matters
  only along edges seen elsewhere, and to what lies between its old and new depth. A line wholly
  behind another on the very same line of the view, as in rows of tiles, is left out from the start. The result equals a first look to the bit.
- **Measured** on a house of 197 solids in the browser: all six drawings follow a moved edge in 62 ms.
- **A view that would take minutes shows its cut alone and says why (X24 c, 2026-12-27).** The work is counted before it begins, from all of the view,
  so every computer and every change gives the same answer: two lines whose boxes meet count one, four where one is an ellipse or a cubic. The most is
  8,000,000 (a stair of 40 round treads comes to 6,002,642; one of 60 is refused in the views where most of its rims lie over each other). Rejected: a
  clock, which refuses on a slow computer what a fast one draws.
- **Reversed for a large project (10.8, 10.2):** a window has those in sight cut, a heavy one in goes, and the others when someone asks: [speed.md](speed.md).
- **Evidence:** `a_moved_edge_is_looked_at_and_not_the_whole_body`, `a_face_that_comes_nearer_hides_no_more_than_it_did` and the random
  `a_view_of_shapes_that_change_is_the_view` (kernel); `a_change_reaches_every_drawing_in` (cli, run by hand) measures.

## A floor plan is cut from the solids (X12, V145, 2026-12-24)

- **Decision (owner, 2026-12-23):** a view of its own at a chosen height, which follows the solids; the drawn outlines stay.
- It is a section whose plane lies level, so the engine fills it with the same code, and it goes on a page and takes dimensions as one does.
- **Decided without the owner:** the height counts from the figure in hand, 1000 mm until said otherwise; what lies below the cut is drawn
  thin, and what is hidden isn't drawn; it is refused on another cut and in a book without parts.
- **From a page, a section or an elevation** the height counts from the plan that the first part is drawn on, by hand (V398) and by call (2.65). A book made by calls
  has no drawn plan, only the outlines its solids stand on, so there it counts from those. The refusal on another cut names the sheet to do it from.
- **A sketch over a cut lies on the cut's own 0,0** (7.8, 2027-01-02). Sheets show together where their planes are equal. Another program had moved a model and left the
  sketches' 0,0 behind, so they lay on empty paper; a book now puts such a sketch on the drawing's 0,0 as it is read, and each mark stays where it is in the model.
  Rejected: sheets that show together at a distance, as every pick, snap and export would have to count it in.
- Made by hand it opens, all of it in sight, and an undo goes back to the drawing it was made from. A call opens nothing.
- **Evidence:** `floor_plans.rs` (engine), `floor_plan.rs` (drafting), `tools/pad-check/floor-plan.mjs`.

## An elevation is seen from a line of the plan (K4, V137, 2026-12-23)

- **Decision.** Two picks on a figure name an upright plane and a third the side to look at, as for a section; a program gives the line alone.
  The engine fills the figure with the exact lines and arcs of the parts behind that plane, seen or hidden. It follows the drawing, refuses
  changes by hand and goes on a page at 1:N, as in "A section is a figure the engine fills".
- **A part the line goes through is cut,** and what lies before the line is left out. A line along a part's own face only touches it.
- **Names.** Each line is named by its part and the faces it lies between, and runs from its left or lower end, so what is measured on it
  stays when the drawing moves.
- **Looks.** What is cut 0.50 mm, what is seen 0.25 mm, what is hidden 0.13 mm and dashed. Hidden lines are off until they
  are switched on in a view ("A view is one record"); then they have the layer "Hidden lines", one for the project.
- **Width in its own figure.** The lines of sections and elevations are as wide there as on paper at the finest standard scale at which the
  whole is within 150 mm: 0.50 mm of the model is not seen on a house. A page keeps their own width.
- **At a slant (F3):** ellipses for circles, a cone's two sides, a ball's outline. **Refused by name:** a ring.
- **Evidence:** `crates/kernel/tests/kernel/seen.rs` and `seen_round.rs`, `crates/engine/tests/engine/elevations.rs`, `tools/pad-check/elevation.mjs`.
- **Rejected:** the four sides of the model given at once (a plan at an angle has other sides, and each costs its lines in the book); lines
  taken from the 3D view's triangles (no arcs, and no names to measure on).
- **Would reverse:** a model whose lines are too many to keep in the book.

## A section is a figure the engine fills (S1b, 2026-12-22)

- **Status:** built, by hand and by call, in the page and over a saved book.
- **Decision.** A section is a figure whose plane is the cutting plane. It is as wide as the model (a view's `within` shows less).
  The engine cuts the parts exactly and the book keeps the lines as ordinary paths, so pages, dimensions, PDF, DXF and readers without an
  engine have them.
- **It follows the drawing.** A host with an engine gives its session a follower. The engine cuts again in the same step and revision as the
  change, so one undo takes both back. The page's 3D module comes for this when a
  book has a solid and a view of it, as Top is, with 3D closed or open; while it is on its way the old cut stays, and it is brought up when the module is there.
  A surviving line keeps look, layer, group and span names,
  so what is measured on it goes on.
- **Not by hand.** No edit moves, reshapes or deletes a cut line, and no edit makes one: only the host hands in what the engine cut.
  What a person draws beside the lines is theirs.
- **The side.** Seen from the right of the line (first point to second), x along it and y up; it
  shows what lies on the plane and to the left.
- **No stale line.** Where the engine can't cut exactly (a slant through a ring), the section is empty and says why.
- **Since G1** it also shows what lies beyond its cut ("A view is one record").
- **Not yet:** the line of the section is not marked on the figure it was cut from.
- **Rejected:** the cut made when a page is painted (the pad, the CLI and the files would each need the engine, and a dimension would have
  nothing to stand on); a view that holds the plane (two views of one section would be two sections).
- **Would reverse:** a model whose cuts are too large to keep in the book.

## A mode is keys alone, and the view in hand is a thing of its own (V411 to V413, 2026-12-31)

- **Status:** decided by the owner while testing; built. It takes the place of "The mode follows the view that is touched".
- **Decision.** The session knows two things apart: the mode, which is keys and nothing else, and which view is in hand, 3D or a drawing
  (`Pad.in_space`, set by `in_view`). A view that is touched, opened or shown is in hand, and the keys stay. The switch, or a drawing
  command typed in 3D, changes the keys, and no view and no camera moves.
- **Why.** One works on lines and solids at once. While the mode stood for the view, a touch changed the keys and the switch changed the view.
- **What asks which.** What can be picked, what a place means, zoom, the window of what fits: the view in hand. What a key or a typed word
  starts, and what the rail shows: the mode.
- **What is in hand stays there** between 2D and 3D: a command that is begun, one that waits for its things, and what is selected. A command waiting
  for a place takes it from any view, so 3D clicks draw on the drawing in hand.
- **Sketch is the exception:** it is a flat sheet laid over a view, so its keys come with it and go with it, and the view from before is in hand
  again.
- **A view keeps what it shows** while another is in hand: a drawing goes on its own canvas (`pane_show`, `pane_work`).
- **Rejected:** keys that follow the view (V271): the owner used it for four days and it was in the way.
- **One selection** (V408, V410, V412). The session holds lines and solids in one set, and each command takes from it what it works on, so a Move
  takes both. On a drawing a click still takes the line that is there: the outline of a solid moves with its solid. An undo keeps what is picked,
  for both kinds. It may hold lines of several drawings (V437). One function asks for each of them where the command takes the plane it lies
  in (`drafting/src/away.rs`), so no command has rules of its own, and a line that leaves its plane is laid on another drawing, never flat. A command
  of one drawing refuses lines of two in place of leaving some out: who picked both meant both. A group stays on one drawing, for it is a
  name that things of one drawing share, and one over several would change the saved file.
- **Every command works in the view in hand** (V428). A tool says what its step looks for, a place, a line or a side (`Tool::seeks`), and the
  session finds it by the line of sight (`pad/sight.rs`), so no tool says of itself whether it works in 3D. What stays flat stands in the command
  table with its reason (`Needs.seen`). `every_view.rs` runs the same hands over every command on a drawing and in 3D, and compares what is made.
- **Would reverse:** people who press 3D on the switch and look for the solids there.
