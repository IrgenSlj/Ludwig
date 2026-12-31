# Decisions: views of the building

Sections, elevations and floor plans, which the engine draws from the solids, and what a view shows and how it opens.
The index is [DECISIONS.md](../DECISIONS.md).

## Every project has ten views (2.14, V395, 2026-12-30)

- **Decision.** Perspective, axonometric, four elevations and four sections are in the menu of a view from the start. The first two are places of 3D
  as before. The other eight are listed always; the sheet of one is made when it is first opened, so one that nobody looks at costs nothing.
- **Where they stand.** The engine puts the plane by the box round all visible solids: an elevation 1 m before it, a section through its middle. The
  four sections are two cuts, lengthwise and across, each seen from both sides. The coordinates are the model's own; only the depth moves.
- **They fit the window** when they are opened, and after a change of the solids for as long as no hand has moved the view.
- **Drawn on, one stays.** A line, a dimension or tracing paper over it keeps its plane; with that gone it follows again. One that is put on
  another plane by hand is an ordinary drawing from then on, and the menu offers a new one.
- **Never deleted:** the edit is refused with the reason, for hand and agent alike. The eye hides it.
- **The file** has one new field on a sheet, `stands`: the side it is seen from. A project without it reads as before.
- **Evidence:** `crates/engine/tests/engine/standing.rs`, `a_view_that_every_project_has_is_made_once_and_stays_whole` (drafting),
  `tools/pad-check/standing.mjs`.
- **Rejected:** eight sheets in every new file (they would be computed and listed to agents unseen), and views without a sheet (nothing could be drawn on them).
- **Would reverse:** the owner wants four different cuts.

## A drawing goes to another plane by a command of its own (V169, OC10, 2026-12-29)

- **Decision.** Move drawing puts the drawing in hand on another plane. Work plane stays as V348 has it and moves nothing. Both take a plane the same
  ways, by one tool.
- **What goes along:** the tracing paper over it and the solids drawn on it, for a drawing and its solids are one (V224). They keep how they lie to it.
  A solid that shapes one of another drawing stays, or that one would lose its opening. `alone` leaves the solids, for a plan drawn at zero whose solids
  stand at their height already.
- **Its axes stay** when it is parallel to the plane already, whichever side the plane is seen from. So a plan on the underside of a slab is still a
  plan, and the number that was said is kept to the bit.
- **A view that the solids fill keeps its direction:** a plan that stands up would be listed as what it is not.
- **The file has nothing new:** the plane is the frame every drawing has (`Edit::PlaceSheet`).
- **Evidence:** `crates/drafting/tests/drafting/move_drawing.rs`, `a_drawing_steps_to_a_plane_that_is_parallel` (book), `tools/pad-check/work-plane.mjs`.
- **Would reverse:** nothing foreseen.

## A work plane opens a new figure (V348, 2026-12-29)

- **Decision.** Work plane never turns or moves the drawing that is open. It adds one figure on the plane picked and goes on in 2D there; one undo takes
  it away. The plane is the frame that every figure has, so the file has no new field.
- **Exact.** A face or an edge comes from the checked solid by its name. The display mesh only says which one lies under the pointer.
- **A flat face opens along world X** when its normal is level within `AXIS_TOL`, so the rounding of a turn cannot turn the drawing by 90 or 180 degrees.
  On any other face the drawing stands upright, seen from outside.
- **Tab is a key of 3D for a tool that works there.** At rest it stays off, as it would act on a drawing nobody sees.
- **Evidence:** `a_flat_face_off_by_rounding_opens_along_world_x` (book), `each_way_of_a_work_plane_agrees_with_its_call_to_the_bit` and
  `tab_is_a_key_of_3d_only_with_a_tool_that_works_there` (drafting), `tools/pad-check/work-plane.mjs`.
- **Would reverse:** nothing foreseen.

## A drawing shows the model, and a solid's outline is the model's own (V271, ON1, 2026-12-27)

- **Decision.** A drawing that goes takes no solid with it. Its lines, dimensions and cut views go; the outlines its solids are made from
  stay, on the same sheet with the same ids, so no solid changes. That sheet is no drawing any more: no list names it, no view shows it, and it
  goes with the last solid made from it.
- **It is a sheet put away, not a new kind of record** (`Edit::KeepOutlines`): it stands in a view of its own, `outlines:<sheet>`, as a block does in
  its own, on the plane it had. So the file format stays as it is, and an older program reads the project.
- **Two presses on a solid in 3D open its outline** in 2D, chosen, wherever it lies; on an empty place they still show the whole model. While such
  a sheet is open the list calls it "Outlines · …"; an agent reads `"outlines": true`.
- **Nothing is put away by itself.** In an older project the figures its solids are made on stay in the list until someone removes them, which is
  safe now. The steel house of the site has put its own twelve away: seven drawings are left of nineteen.
- **Evidence:** `crates/book/tests/book/put_away.rs`; `every_drawing_goes_and_the_house_stands` in `crates/cli/tests/house/main.rs` removes every
  drawing of the steel house, and its solids are the same to the bit, in the session and read again from the file; `crates/drafting/tests/drafting/sheet.rs`; `tools/pad-check/house.mjs`.
- **Rejected:** outlines copied into the part (a second truth, and every solid of every old file rewritten); refusing to remove a drawing that has
  solids (it is what made people afraid to tidy up).
- **Would reverse:** solids that are mostly made without an outline.

## A simple shape is a usual solid, and its sizes are read from its lines (1.4, V320, V336, 2026-12-29)

- **Decision.** Box and Cylinder draw their outline on the figure and extrude it. Cone, Sphere and Ring turn half of their section about its
  own side, or for a ring about an axis. Nothing new is saved: no kind of solid, no sizes beside the lines.
- **The halves lie on one sheet of outlines, "Shapes"**, in a space of its own, and each solid stands by its place. A half drawn on the plan would
  show there as a triangle beside the round that the cone is, and would move and turn the wrong way with it.
- **What a shape is, its lines say.** `ludwig_book::simple` reads the sizes from the half and draws it again from them; where the two are the same
  to the bit, it is that shape, and Properties shows its sizes. A half that someone changed by hand is a turned solid like any other.
- **New sizes** draw the half anew and keep its sides' names, so what is made on the solid holds. Where another solid was made from the same half,
  the one that changes gets a half of its own.
- **Why a cone is turned, not tapered:** the kernel's taper makes flat sides only.
- **A call may write on a sheet of outlines** beside the figure it names, as the solids on it are the model's; a proposal says nothing of that sheet.
- **Evidence:** `crates/cli/tests/cli/simple.rs` (each volume by its formula, by hand and by call), `crates/drafting/tests/drafting/simple.rs`;
  `half_a_disc_is_a_ball_on_either_side_of_a_line_that_runs_either_way` (kernel): half a disc has both corners on its axis, so the kernel
  now goes by its bow to tell on which side it lies.
- **Rejected:** a saved kind of solid with its sizes (a second truth beside the lines, and a new format); the half on the figure.
- **Would reverse:** a shape whose sizes its lines can't tell.

## A loft and a climb are records of their own, a panel is not (1.5, V367, 2026-12-29)

- **Decision.** A solid is made by a depth, a turn, a path or, new, a `loft`: a height, and one of another path, a point or a lean. One
  command has the three, as they differ in one word. A sweep has one more number, `climb`, beside its `rise`.
- **A panel is a usual extruded solid.** Its outline lies on the sheet of outlines that no drawing shows, and its place says where the
  corners are, so a thickness is a depth and everything that works on a solid works on it.
- **The match of the corners is kept, not found again:** the hand and the call take the nearest, and the record says which corner that is,
  so a top that is moved later does not turn the match over.
- **What cannot be is said before it is made:** unlike corners (since 6.2 only with an inward one), an arc, a side that would be twisted, a climb at a corner or on a closed path,
  corners off their plane with how far. The kernel refuses the same by itself.
- **The plane of corners in space** is found in `math` (`flat`), as commands need it too; the kernel's own `panel` is gone with it.
- **Evidence:** `crates/cli/tests/cli/lofted.rs` (a ramp of three turns cut by a plan, a glazed roof), `crates/engine/tests/engine/lofted.rs`,
  `crates/drafting/tests/drafting/in_space/panel.rs`.
- **Unlike corners (6.2, 2026-12-31):** two outlines without an inward corner have one flat way between them, the outside of the least body that holds both, so
  nothing is asked and nothing can twist. With as many corners as each other the match above holds, and a twisted side stays refused by name.
- **Rejected:** a command of its own for a taper; the corners of a panel kept in space beside its outline (a second truth).
- **Would reverse:** panels whose corners must follow other solids.

## A roof is a record of its own: one slope, and the sides that differ (6.2, V373, 2026-12-31)

- **Decision.** A solid may be a `roof`: the slope that all sides of its outline and courts share, and a list of the sides with one of their own. The outline is the
  edge of the roof, as the owner chose. A side at 90° is a gable. Hips, valleys and ridges are worked out from that each time and never kept.
- **Not a kind of loft.** A loft says its height and goes to a second outline; a roof's height and its upper lines follow from its slopes, and their number changes as they do.
- **How.** The plan's sides move in, each as fast as its slope says, and `plane::roof` follows them until none is left: it says every corner with its height and one face
  a side. Where two sides in one line meet, the faster one goes on. The kernel makes flat faces of that and checks them as it checks every body.
- **Refused by reason:** arcs, more than 256 sides, upright sides that leave a side with nothing to lean on, and a plan where the way on is not clear. No guess is drawn.
- **By hand** a click on a side turns it to a gable and back; a number gives picked sides another slope. That a click means a gable is our choice, as most sides that differ are.
- **Evidence:** `crates/plane/tests/plane/roof.rs`, `crates/engine/tests/engine/roofed.rs` (an L, a court, gables, unlike slopes, each volume against its formula),
  `crates/drafting/tests/drafting/roof.rs`.
- **Would reverse:** roofs with a flat top or an eave at two heights: they need a height or a level for each side in the record.

## A way in space is kept as it is said, from the solid's own place (6.3, V320, 2026-12-29)

- **Decision.** A solid may go along a `pipe`: where its way starts, its legs, and one radius that every corner between two straight legs is bent to. A leg goes straight
  to a point, or round an axis by degrees, climbing on the way. Lines, arcs and helices are worked out from that once, in `book::pipe`, as the maths crate's `Way3`, and pass unchanged to the kernel.
- **Why as said:** a handrail is changed by its bend and a spring by its turns. Arcs kept with their ends would have to be guessed back into that.
- **Why from its place:** no drawing holds a way in space, so no line can move it, and every place of the solid turns or mirrors it whole. Where on its sheet the outline
  is drawn does not count: its middle runs on the way, its y goes up, or along the place's y where the way starts upright.
- **No command of its own.** Bar takes rows of points and every outline already, so a `bend` makes a row one bar, and a spring is the Helix among the simple
  shapes. The outline stands at the row's start as in a straight bar, and each corner turns it no further than it turns the bar. A way that starts upright takes
  its up from the first leg that isn't, so a rail between two posts of its own lies flat on them.
- **Rejected:** a new item for a curve in space: every painter, file and tool of the drawing would have to know a curve that lies on no sheet. A second path in an
  upright figure, both read as one curve: a coil has no such two.
- **How far it reaches** is told without the solid, like that of the others; not across the axis of a coil, where no closed form is short.
- **Evidence:** `crates/book/tests/book/piped.rs`, `crates/engine/tests/engine/piped.rs`, `crates/cli/tests/cli/bent.rs`: handrail and spring, round, flat and hollow, to a billionth of their volume.
- **Would reverse:** a way that has to follow lines of a drawing, such as a handrail that goes where its stair goes.

## A kept view is a camera (4.3, CAM2, 2026-12-30)

- **Decision.** The kept view (`ludwig_book::eye`) gets a camera's fields, each left out of the file while it is the usual one: the lens in mm, whether upright
  lines stay upright, the format of the picture, and the layers it leaves out. There is no second record beside it, so older files open the same and are written back the same.
- **A lens is told before a picture 24 mm high,** as on a full-frame camera; the usual one is 28 mm, which is what 3D showed before. Changed, the eye stays where it stands.
- **Upright lines stay upright by a shift, not by a trick of the picture:** the picture's plane stands upright and the eye looks at it aslant. That is one more number in the same
  formulas, so painting, picking, snapping and a sketch laid over the view agree (`engine::view`). It holds to 60 degrees up or down; beyond that the picture is all stretched.
- **The format is a thin frame in the view,** and what lies round it stays in sight and can be picked. A place to look from (Top, Perspective) is always alike: usual lens, no frame, all layers.
- **A view changed so is no longer the kept one,** as when it is dressed otherwise or turned; keeping it is the person's own step.
- **Evidence:** `crates/engine/tests/engine/camera.rs` (what a lens shows is what the formula says; what is painted is what is picked, whatever the camera), `tools/pad-check/camera.mjs`.
- **Rejected:** aperture and focus, which blur the picture and tell nothing about a building; a roll of the camera.
- **Would reverse:** several cameras in one film with cuts between them; then a list of shots stands beside the views.

## A scene is a kept view, and their order is the show (4.4, CAM3, 2026-12-30)

- **Status:** built 2026-12-30, by hand and by call.
- **Decision.** There is one list, of kept views, and no second record of scenes. Its order is the order key that each has had in the file from the start, so
  sorting (`Edit::MoveEye`) leaves the format as it was. The window of the scenes has all that is done to them; the menu of a view only goes to one and keeps one.
- **Moving is no change.** A view that is moved is no scene any more, but remembers which it came from: Save makes that one stand so, in one step, and in the show the next is the one after it.
- **The show is presenting,** no mode of its own: with a view of 3D in sight the arrow keys go through the scenes, whichever way presenting began. At either end it stays.
- **Two kept apart may have one key** after a merge. The call then puts those behind the place it asks for after it again, in their order.
- **Evidence:** `crates/book/tests/book/eyes.rs`, `crates/drafting/tests/drafting/kept_view.rs`, `tools/pad-check/scenes.mjs` (a show of five; a save is one undo, a move none).
- **Rejected:** saving a scene as the view leaves it, which changes a scene by looking around; times on each scene, which a walk says better (4.5).
- **Would reverse:** two shows of one project in different orders; then a show is a record that names scenes.

## A walk is a kept view that goes along (4.5, CAM4, 2026-12-30)

- **Status:** built 2026-12-30, by hand and by call.
- **Decision.** A walk is a scene like any other: it has a name, a look, the layers it leaves out and a place in the show. What it has more is one optional field, what it goes
  along: a drawn line with the height of the eye, or other kept views in an order; and its pace. A file without walks is written as before.
- **The line stays the drawing's.** The walk names its sheet and its item and copies nothing, so a line that is changed changes the walk, and one that is deleted leaves a walk that says so.
- **One speed** by the length of the way, 1.4 m a second unless said, with one second to start and one to stop. Along a line the look is the way's own direction over 2 m behind and ahead, so a corner
  is turned and not snapped. Through views the place, the turn and the tilt go on one smooth curve.
- **What it goes through is worked out, not seen:** the way of the eye against the checked solids, those on layers it leaves out aside. A door that is drawn shut counts. It is told in the row and in an agent's note, and stops nothing.
- **Shown is gone.** A scene that is a walk goes when it is shown, by a tap, an arrow key or a call; with a system set to less motion it is at its end at once.
- **Evidence:** `crates/engine/tests/engine/walk.rs`, `crates/book/tests/book/walks.rs`, `tools/pad-check/walks.mjs` (a block, then into the steel house in one call).
- **Rejected:** a record of its own beside the views (two lists to sort and two shows), a time for each scene (the pace gives it), and a walk that steers round walls (the person draws the way).
- **Would reverse:** one walk with a different pace on its parts.

## A 3D view has a look of its own (V153, V164, VC2, 2026-12-24)

- **Decision.** Five looks: paper, as 3D was from the start and as a project opens; white; see-through; lines alone; and by element. By
  element goes by any fact of a part: its kind, material, layer, level or a property. A place that says its own has its own colour, and
  the key under the model says which is which. The colours follow the order things are first said in, so a new part changes none of them.
- **A solid has a colour of its own where it was given one (LOOK1, 2026-12-27),** a place before its part, and paper shows it: "front door
  black". White, see-through and lines stay without colours. By element the colours say a fact, so there an own colour would lie; by layer
  they are the layers' own, where a layer has one. A pane takes the tint and is seen through all the same. A page draws a solid by its lines
  and hatches a cut by its material, so nothing on it changes: painted faces there come with VC3.
- **It belongs to the view,** not to the project: four views may show four looks. The window's set-up keeps it, and a kept view has it
  as it has where it stands. Dressed otherwise a view is no longer the kept one, as when it is turned.
- **Rust says what each place is painted with** and how the edges are (`book/src/dress.rs`); the page knows no look, only a colour, how
  much there is of it, and whether it hides the edges behind.
- **A look has a light (V291, V314):** soft, as from the start; as a drawing's shadows fall, from the upper left and before the picture, which goes with the
  eye, so a plan and an elevation both have theirs at 45°; or the sun, by where it stands and how high. Rust says the way and both matrices
  (`engine/src/view/light.rs`). On the ground a shadow is the part itself laid along the light, so it is as exact as an edge at any zoom; on
  another part it is read from what the light sees, 2,048 px wide over what the screen shows. A post's shadow ends within 0.01 px of the formula in Rust, and
  within 1.5 px as painted. What is seen through and what lies below the ground throw none; see-through and lines, which have no shade, keep the light and do not show it.
- **While a view with a light stands, its picture grows finer (4.11):** after 200 ms of rest the same painter paints it 64 times more, one a frame, each
  moved by a share of a px and lit from another spot of the sun's disc and from four of the sky (`settle3d.js`). The passes are added up in whole
  numbers of 16 bits, so the same view twice is the same to the bit; half-precision sums grow dark. It fades over in 32 passes, waits while a hand moves
  anywhere, and after the last nothing runs. It costs 24 bytes for each px of the view, held only while it stands. A view in soft light stays as it was.
  The 256 spots of the sky stand evenly on a whole ball (`light::spot`), so what lies open keeps its tone whichever way it looks, and only what
  others hide grows darker, by a quarter at most: at the foot of a long high wall the ground is half as dark, within 1.1 % of the sky. With 64 spots their single
  edges were seen. The sample house at 1,400 by 900 px was done in 1.2 s in the test browser, 4.8 ms a pass.
- **In a light a material shines (V291, 4.11):** a gloss mirrors a little of the white around, and more where a face is seen aslant, with a bright streak
  toward the light; a metal mirrors all in its own colour. What stands around is made up: a light sky over ground as light as paper, no other
  solids. What is matt, and every view in soft light, is as it was, to the bit. A new material of the kind metal starts as one.
- **What is of glass is seen through in every look,** and has no colour of an element (see `data.md`). A project that says no material looks as before.
- **The drawing and 3D show one model (owner, V224, V227, 2026-12-25).** A solid that is moved or turned in 3D takes its lines along, so the drawing has
  it where it stands, as the same solid (`solids/places.rs`, `settled`). A place without lines of its own, such as a copy, is drawn there from the
  solid (`length.rs`). Lines that make no solid are in 3D as it opens (`figures::loose`). What differs is only how a view is set.
- **All that is drawn is one switch beside the looks** (`figures` in `dress`), off as a project opens: areas, dimensions, texts and the cut views too. Every line of a plan, section or elevation
  then stands where it lies in the model, in its colour and with its dashes, and hidden by what is before it. A dot, a picture and hand
  lettering have no line, so they are not there. The 2D module gives the points, as it has the whole book; the 3D module knows only the parts.
- **Evidence:** `crates/book/tests/book/dress.rs`, `crates/book/tests/book/figures.rs`, `crates/drafting/tests/drafting/same_model.rs`, `crates/solid-web/tests/host.rs`, `tools/pad-check/looks.mjs`. Four views of the glass house
  in four looks paint in 9 to 15 ms, one in about 5.5 ms, the same with its figures.
- **Rejected:** looks made of loose switches for faces, lines and shade (sixty mixes, most of them ugly); a tint for smoke that is sorted by depth
  (one tint looks the same in any order).
- **Would reverse:** a look of one's own, with its own colours; the five are then the ones to begin with, as the print looks are.

## Views lay themselves out on a page (V161, G1, 2026-12-24)

- **Decision:** "Lay out views" (`lay_out`) puts the page's views, or on a page without one all plans, sections and elevations, in reading
  order at one scale: the largest standard one at which all are clear of each other, the edges, the title block and the lists. By hand it is a
  key in the sheet's settings. It is one step for undo, and run again it moves the same views and makes no second ones.
- **Rows.** A row starts with the next drawing. Beside it stand the first that fit, one over the other where the first is high, as short
  elevations beside a plan. Single drawings of a row have the ground, z = 0, at one height.
- **A scale asked for is kept or refused,** and the refusal names the largest that fits. Nothing is laid off the page.
- **Decided without the owner:** 10 mm at least and 40 mm at most between two drawings; what is over is left round them all.
- **Rejected:** the fixed places of a projection, with the elevations folded round the plan (a long house then takes twice the paper); every
  order tried for the best fit (a new drawing would move all the others).
- **Evidence:** `lay_out.rs` (drafting), `tools/pad-check/section.mjs`.

## A placed view says its name and its scale (V160, G1, 2026-12-24)

- **Decision (the owner's answer, 2026-12-24):** a newly placed view writes the figure's name and 1:N under what it shows. It is taken off or
  brought back view by view: over the list of layers while the view is selected, or by `place_view` with `titled`.
- **How:** the view keeps only whether it has a title (`View::titled`, in the file only where it is so). The words are made beside the page's
  drawing, as the title block is, so they follow a new name, a new scale and a move, and every painter and file writes them.
- **Older pages** stay as they are: their views have no title until someone switches it on.
- **Decided without the owner:** 3.5 mm letters for the name and 2.5 mm for the scale, from the view's left edge, 5 mm under its lowest line.
- **Rejected:** a label drawn with the view: it is out of date after a rename, and it has to be moved and deleted with the view.
- **Evidence:** `view_title.rs` (book), `a_new_view_has_its_title_until_it_is_switched_off` (drafting), `tools/pad-check/layers.mjs`.

## A page starts at 0, 0 and lies on no other (V155, G1, 2026-12-24)

- **Decision:** paper that Ludwig makes has its lower left corner at 0, 0. All pages start there, so they are no stack: each shows alone
  with its traces and keeps its own view. The pad's sheets lie where they are made and stay a stack.
- **How it is told apart:** by the paper alone (`SheetHead::in_set`): cut to a size, its corner at exactly 0, 0. Nothing new is in the file, and
  a page made before lies where it lay.
- **Its corner stays.** Another size keeps it. Cut by hand at the lower or left edge (Edit paper), the drawing and the view move, so
  nothing moves on the screen; dragged whole, it stays.
- **What is opened is fitted.** The first time a drawing or a page is opened, all that is on it is in sight, unless it keeps a framing;
  after that it is where it was left. The pad's sheets still open at their actual size.
- **The list of views** (view key and set-ups) has a row "Sheets".
- **Rejected:** a sheet anchor of its own for pages (a page's scale, 1:N, lives in the anchor it has); a flag in the file (a second
  way to say where the page lies).
- **Evidence:** `new_page.rs` (drafting), `a_drawing_opens_with_all_of_it_in_sight` (sketchbook), `tools/pad-check/section.mjs`.

## A view is one record (V155, G1, 2026-12-24)

- **Decision (the owner's plan of seven groups):** a section, an elevation and a floor plan are one thing: a plane, which is where the view looks
  from and where it cuts, and `Shows`, which says what is drawn: what lies beyond the cut, and the lines hidden there. The engine reads
  those alone. What a view is called says only where it is listed.
- **Decided without the owner:** the record stands on the sheet, not in the name of its anchor. An older file named its views `section:`,
  `elevation:` and `floor:`; the reader turns each into the record.
- **What a new one shows (PLAN G1):** a section shows what lies beyond its cut, thin; hidden lines are off everywhere. Each is switched in the
  view itself, under the view key, or by the row `view` with `beyond` and `hidden_lines`. Hidden lines lie beyond the cut, so they come
  and go with it. An elevation is what lies beyond its line, so it has the one switch.
- **A part that begins at the plane is seen, not cut,** as in an elevation. A section drawn along a wall's face showed the wall as cut
  before; it does so still when it shows its cut alone. A part that goes through the plane is cut just beyond it, as before: along an
  opening's side, that takes in the side where it lies beyond.
- **Views of an older file** show the same as new ones, from when the file is opened (the owner's answer, 2026-12-24: "Change them all"). A
  page that such a view is placed on changes with it.
- **Decided without the owner:** the layer "Hidden lines" comes with the first view that shows them, not with the first elevation.
- **Where what lies beyond can't be drawn** (a ring seen at a slant) the cut stays, and the notice says "shows only its cut" and why.
- **Speed:** below, "Every view follows a change at once".
- **Rejected:** a camera record beside the sheet's own plane: the same plane would be written twice.
- **Evidence:** `a_view_of_an_older_file_shows_what_a_new_one_does` (book), `what_a_view_is_called_changes_no_line_of_it`,
  `a_section_along_an_openings_side_cuts_what_is_beyond_it` and `a_section_keeps_its_cut_when_what_lies_beyond_cannot_be_drawn` (engine), `kept_view.rs` (drafting), `concrete.rs` (cli), `seen/scene.rs`
  (kernel), `tools/pad-check/{section,elevation}.mjs`.

## Every view follows a change at once (V152, VC1, 2026-12-24)

- **Decided without the owner:** the exact lines themselves follow, all views in one step with the change. The plan was to show the solids'
  own picture at once, cut where the view cuts, and to let the exact lines follow for the views in sight first. With the numbers below
  there is no wait left for such a picture to fill, and it would have been a second way to draw a section.
- **How:** the kernel keeps the views it drew. Of a body that changed it compares the faces and edges of the two states: a flat face
  matters only along the edges that are seen elsewhere, and to what lies between its old depth and its new one. A line wholly
  behind another on the very same line of the view, as in rows of tiles, is left out from the start. What is found is equal to the
  bit to a first look.
- **Measured** in the browser on the steel house with other programs running, an edge of the floor moved by 10 mm: the plan, the stair section and the
  south elevation follow in 44 ms, 247 to 255 before; all six drawings in 62 ms, 608 to 680 before. Painting adds about 20 ms. The book opens in
  0.3 s, 2.5 before (in Node).
- **A view that would take minutes shows its cut alone and says why (X24 c, 2026-12-27).** The work is counted before it begins, from all of the
  view, so that the same project gives the same answer on every computer and after every change: two lines whose boxes meet count one, four
  where one is an ellipse or a cubic. The most is 8,000,000. The steel house comes to 10,149, a building of 1,010 parts to 46,858, a stair of 21
  round treads to 1,953,639, one of 40 to 6,002,642 (10.7 s for its four views, 16.3 before their curves were made ready once); one of 60 is refused in
  the views where most of its rims lie over each other. A clock would have refused on a slow computer what a fast one draws.
- **Reason to reverse:** a project whose views take more than 100 ms. Then the views in sight go first, and the others follow.
- **Evidence:** `a_moved_edge_is_looked_at_and_not_the_whole_body`, `a_face_that_comes_nearer_hides_no_more_than_it_did` and the random
  `a_view_of_shapes_that_change_is_the_view` (kernel); `a_change_reaches_every_drawing_in` (cli, run by hand) measures.

## A floor plan is cut from the solids (X12, V145, 2026-12-24)

- **Decision (owner, 2026-12-23):** a view of its own at a chosen height, which follows the solids; the drawn outlines stay.
- It is a section whose plane lies level, so the engine fills it with the same code, and it goes on a page and takes dimensions as one does.
- **Decided without the owner:** the height counts from the figure in hand, 1000 mm until said otherwise; what lies below the cut is drawn
  thin, and what is hidden isn't drawn; it is refused on a page, on another cut and in a book without parts.
- Made by hand it opens, all of it in sight, and an undo goes back to the drawing it was made from. A call opens nothing.
- **Evidence:** `floor_plans.rs` (engine), `floor_plan.rs` (drafting), `tools/pad-check/floor-plan.mjs`.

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

## A view on its way is worked out in the engine (CAM1, 2026-12-27)

- **Status:** built 2026-12-27, by hand and by call. The first step of the camera system (V266).
- **Decision.** The engine knows two ways: from one stand to another, and round a point (`ludwig_engine::trip`). The page gives the share
  of the time that has gone and paints; it never works out where the eye is. A slow page shows fewer pictures of the same way, and the
  end is the place itself, not the last step of a sum.
- **Softly or evenly.** A way to a place takes 0.6 s; once round takes 24 s, about what is picked or all of the solids. The point is
  fixed when it sets out. By the key it goes on until it is stopped, as fast at the seam as elsewhere.
- **Who stops it.** A touch, the wheel or Escape: the view stays where it is, and is called by what it is then. A system set to less
  motion has every view there at once.
- **An agent's call.** `views` takes `orbit`, `about` and `seconds`. What only moves in a view of 3D that is in sight waits for nobody, and
  looking in 3D is not the person's hand on the drawing.
- **Rejected:** the page mixing the matrices of two pictures (the model shears on its way), and a turn by many small steps (it ends beside
  where it began).
- **Would reverse:** a way that depends on what lies in it, such as a walk that does not go through walls.

## A picture of a view is painted aside, by the painter of the window (CAM5 a, 2026-12-27)

- **Status:** built 2026-12-27: `Image` in the export window, as wide as asked, and `picture` in an agent's `views`.
- **Decision.** The same painter paints it, bare: no grid, no mark of the origin, nothing picked. It is painted at its own size on the
  canvas the views share and copied off within one frame, so the window shows nothing of it. An agent names any view of 3D; one that
  is not in sight is seen as when it is opened, and the person's window stays.
- **As wide lines at any size.** The px of an edge go by the view, not by the picture: a print of 4,000 px is the screen, only finer.
- **Limits.** 24 million px and 8,192 px a side by hand; 2,048 px a side for an agent, as models take in no more.
- **How it travels.** The answer to an agent holds it as an image beside the text, never as text; a model that reads text alone is told that it
  was left out.
- **Rejected:** a picture of the window as it is (keys and picks lie in it, and it is as small as the window), and a second painter on the
  server (another picture than the person's).
- **Would reverse:** pictures for a book that no window shows.

## The mode follows the view that is touched (V271, ON6, 2026-12-27)

- **Status:** decided by the owner; built 2026-12-27.
- **Decision.** A mode is a set of keys, not a view. In a window of several views the mode is that of the one in hand: 3D, a sketch or a
  drawing. Pressed on the switch, a mode goes to a view of its kind that is in sight, and the window stays. Only with none in sight
  does the window become that mode's alone, as before.
- **What was in hand stays as it lies.** A drawing left for 3D goes on a canvas of its own with the very view it had, and back the same
  way (`pane_show`, then `pane_work`, which changes the two).
- **What is begun goes on.** The pad says when the command in hand has something begun (`begun`: a first point, or what was selected),
  or waits for a place (`aims`) or a solid (`picks`): a touch of 3D then turns the view, gives the place or picks, and the mode stays.
  That holds for a turn of the view. A click into 3D goes over and gives up what was begun, unless the command took something from it: Line is in hand
  from the start, so a click on the plan and one on the house left the keys of 2D (found by walking the test, 2026-12-27).
  The other way, a command begun in 3D goes on in the drawing that is touched, and a line in another view of the same drawing.
- **Rejected:** changing the mode at every touch (a line lost its first point when the model was turned to look at it), and a wheel that
  takes a view in hand (one zooms beside what one draws).
- **Would reverse:** keys of two views in sight at once.
