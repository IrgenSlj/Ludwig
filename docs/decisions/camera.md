# Decisions: a view of 3D

The camera, the scenes and walks, how a view is dressed and moved, and how a section cuts it open.
What a drawing of the building shows is in [views.md](views.md). The index is [DECISIONS.md](../DECISIONS.md).

## A section opens in 3D by its own plane (4.7, V400, 2026-12-31)

- **Decision.** `In 3D`, in the list of a section's or a floor plan's view, puts the solids in a view of 3D that stands before the drawing's plane,
  in perspective, and leaves out all that lies before it. It turns and zooms as any other view of 3D, and the cut stays where it is.
- **The faces on the cut are the drawing's.** The engine has worked them out for the sheet: the same outlines are filled and the same hatches drawn,
  at their place in the model (`ludwig_book::figures::section`). The painter never guesses a face from the pixels.
- **Depth begins 5 mm before the eye, or at a hundredth of the way to the middle of the view if that is more** (`View::begins`, 2027-01-02). It was the hundredth
  alone: close to a wall that is a fraction of a mm, and walls far behind it showed through in torn blocks, as the graphics tell 2^24 depths and most lie near the eye.
- **What is cut away is before the picture's depth.** One number for each corner says how far behind the plane it lies, and that is the depth of the
  view (`engine::view::cut`). So painting, picking and shadows leave out the same, and a click goes through what is not there.
- **From behind, the solids are whole:** there the cut would hide what is looked at. A shadow is still that of the whole house.
- **It is how a window is set up and nothing in the file:** the window remembers which sheet cuts it. A place of 3D ends it, and so does deleting the sheet.
- **Evidence:** `crates/engine/tests/engine/opened.rs`, `crates/solid-web/tests/host.rs`, `tools/pad-check/opened.mjs`.
- **Rejected:** a cut worked out in the painter by counting faces, which shows a face wherever a mesh has a gap and knows no material; and a box of six planes, for which nobody has asked.
- **Would reverse:** scenes that are to be shown cut; then the kept view names its sheet, a change of the saved file.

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
- **Evidence:** `crates/engine/tests/engine/walk.rs`, `crates/book/tests/book/walks.rs`, `tools/pad-check/walks.mjs` (a block, then into a house in one call).
- **Rejected:** a record of its own beside the views (two lists to sort and two shows), a time for each scene (the pace gives it), and a walk that steers round walls (the person draws the way).
- **Would reverse:** one walk with a different pace on its parts.

## A view has a look of its own, flat or in 3D (V153, V164, VC2, 2026-12-24; 4.12, V448, V452, 2027-01-02)

- **Decision (V620).** Four looks: Model, as 3D was from the start and as a project opens; White; X-ray; and By element. Lines alone is no look of its own any more but
  X-ray with no faces. By
  element goes by any fact of a part: its kind, material, layer, level or a property. A place that says its own has its own colour, and
  the key under the model says which is which. The colours follow the order things are first said in, so a new part changes none of them.
- **X-ray says by three numbers what it is (V620, 2027-01-02):** how much there is of each face (5 %), how white they are (0), and how much of the farthest is gone (50 %);
  `xray` in the dress. From 5 % of a face down the edges behind come forward, 18 % strong there and as strong as any other at 0, which is the full wireframe: it paints each edge
  once and no face, so it is the lightest look there is. The engine gives three numbers that tell for any point in clip space how far off it is, 0 at the solids' nearest
  corner and 1 at the farthest, evenly in perspective too (`View::distance`); a line there is down to 40 % as wide. What a file, a set-up or a call said before is
  read as what it is now (`Style::was`): `paper`, `see-through`, `lines`. Rejected: a wireframe beside X-ray, two looks for one scale; and fading by fog of one colour, which
  shows on any ground that is not of it.
- **A drawing of the solids has the same list (4.12).** Before it stands Drawing, its own lines alone, as it always was, and its usual look. In every other look the painter of 3D
  lays the solids under its lines, seen straight on and cut where the drawing is cut; the lines, hatches and widths stay the drawing's, as only it has a scale.
  The picture reaches 12 percent past the window; where that is not enough it is painted again at once, and sharp after a rest. Its shade on the ground is kept
  while the model is the same, and the canvas keeps its size: on a house of 197 solids a picture came from 40 to 130 ms down to 15 to 37.
  A drawing made by hand alone has no solids to show, and no looks.
- **By material a part is as its material looks,** the same as in Model, and not a colour of a code.
- **A solid has a colour of its own where it was given one (LOOK1, 2026-12-27),** a place before its part, and Model shows it: "front door
  black". White and X-ray stay without colours. By element the colours say a fact, so there an own colour would lie; by layer
  they are the layers' own, where a layer has one. A pane takes the tint and is seen through all the same. A page draws a solid by its lines
  and hatches a cut by its material, so nothing on it changes: painted faces there come with VC3.
- **It belongs to the view,** not to the project: four views may show four looks. The window's set-up keeps it, and a kept view has it
  as it has where it stands. Dressed otherwise a view is no longer the kept one, as when it is turned.
- **Rust says what each place is painted with** and how the edges are (`book/src/dress.rs`); the page knows no look, only a colour, how
  much there is of it, and whether it hides the edges behind.
- **A look has a light (V291, V314):** soft, as from the start; as a drawing's shadows fall, from the upper left and before the picture, which goes with the
  eye, so a plan and an elevation both have theirs at 45°; or the sun, by where it stands and how high. Rust says the way and both matrices
  (`engine/src/view/light.rs`). On the ground a shadow is the part itself laid along the light, so it is as exact as an edge at any zoom; on
  another part it is read from what the light sees, 4,096 px wide (2,048 on a phone) over the model, or over a half, a quarter and so on of it as one comes nearer, laid by whole
  px from the model's zero, so an edge stands still while the view turns and shifts (2.30 a; before, the box was cut to what the screen shows and every edge crawled).
  Sixteen of its px are weighted for each point, which is looked up a little off its face, by their size: a wall that a sun of 5° grazes is clean, and an edge is
  straight to a px (2.30 b; with 2,048 px it was a stair of 1.5 px; a frame of the sample house costs the same). A post's shadow ends within 0.01 px of the formula in Rust, and
  within 1.5 px as painted. What is seen through and what lies below the ground throw none; X-ray, which has no shade, keeps the light and does not show it.
- **While a view with a light stands, its picture grows finer (4.11):** after 200 ms of rest the same painter paints it 64 times more (16 under a finger, 10.8), one a frame, each
  moved by a share of a px and lit from another spot of the sun's disc and from four of the sky (`settle3d.js`). The passes are added up in whole
  numbers of 16 bits, so the same view twice is the same to the bit; half-precision sums grow dark. It fades over in half of them, waits while a hand moves
  anywhere, and after the last nothing runs. It costs 24 bytes for each px of the view, held only while it stands. A view in soft light stays as it was.
  The 256 spots of the sky stand evenly on a whole ball (`light::spot`), so what lies open keeps its tone whichever way it looks, and only what
  others hide grows darker, by a quarter at most: at the foot of a long high wall the ground is half as dark, within 1.1 % of the sky. With 64 spots their single
  edges were seen. The sample house at 1,400 by 900 px was done in 1.2 s in the test browser, 4.8 ms a pass.
- **What leaves Ludwig is in full definition on every device (10.10, V583, 2027-01-02).** An image and a plot have all 64 paintings and a light's map of
  4,096 px, on a phone too (`full` in `picture3d.js`): of the villa, painted once as before, 16 % of the px were more than 8 of 255 off the view at rest, and
  now 0.002 %, the same to the bit from a phone's page as from a desk's. It is painted one pass a frame, in parts of 2,048 px (1,024 under a finger), so the
  page goes on answering and the graphics hold one part at a time; all is given back at the end. A view that is turned meanwhile does not change it, a
  model that changes begins it anew. All spots of the sky are asked for at once (`View::falls_each`), which walks the solids once: 46 ms for the
  villa's 3,670 places where one by one took 0.9 s, and a pass of the view at rest asks 3.7 ms and not 14. Small pictures in lists and those that an
  agent looks at are painted once, as they are made often and only looked at. The browser's own print command takes what the screen has: it does not wait.
- **A view says how wide its lines are (4.13, V586, 2027-01-02).** `lines` in its dress: px round the solids and px within them, 0 to 8; without it the look has its own. 0 round
  is no wider than within, 0 within is no edge at all: White with 0 and 0 is the ground that Rendered will stand on. Where no face is painted an edge stays, or nothing would be
  seen. Another look begins with its own widths, as 3 px chosen for Model say nothing of White.
- **The sun on computers only (10.11, V586, 2027-01-02).** Where a finger is the hand, a view in the sun is painted in soft light until Sun is pressed (`Solids.sunny`, one for the page,
  gone with it). Only what the module paints with is another: the view keeps the dress of its file, so nothing is saved by it, and an export has the sun. The villa on a phone holds
  10 MB of textures as it opens and paints nothing after a turn, in the sun 57; a view that moves takes 16 more for the sky's map in either. Drawing light, which one chooses by hand, is shown.
- **The shade on the ground belongs to the model (2.30 c, 2026-12-31).** What the solids take of the sky is counted once in a square of the ground seen from
  above (`Host::over`, `ground3d.js`), by 256 spots, and each view lays the square where it sees it: as wide from near and from afar, in soft light and in a
  sun, moving and at rest. It is made again when a solid changes; while one is dragged, 32 spots stand for all, and on letting go the shade changes by 2 of
  255 on the mean, 15 at most. Edges of single spots are smoothed, those of the shade itself stay: a high wall's foot is half as dark, within 2 %. The sample house, 763 places: 18 ms once after a change, 6 to 7 ms a frame while dragging, of which the shade is 4, and one frame in
  twenty over 10 on a busy computer (a square half as wide saves 0.5 ms: the cost is the 32 passes), nothing more while the view turns.
  Rejected: the footprint blurred on the screen, a rim as wide in px at any zoom that a sun's picture lacked until it stood still; 64 spots, whose
  single edges were seen; a place's lean worked out in the page for each spot, 108 ms after a change. A solid dragged far out of the square has no shade until it is let go.
- **Nothing grows darker once the view rests (2.30 d, 2027-01-01).** In a light the picture that moves has the shade that the solids give each other too:
  32 maps of what the sky sees, made once for a model (`View::skies`, `sky3d.js`) and read by each px of a face. They are 16 spots and the 16 straight
  opposite, so a face sees one of each two and no step is lost. From moving to rest the sample house changes by 0.2 of 255 on the mean, 4.1 before. What is
  dragged leaves the maps, so it leaves no shade where it stood; what it gives to others comes back when it is let go. 16 MB for each view with a light.
  A frame of it, 1,400 by 900 px: 3.4 ms while the view turns (2.3 before), 6.7 while a solid is dragged (as before), 22 once after a change (18). At
  2,800 by 1,800 px 7.3 (4.3), 10.2 (8.4) and 26 (20). Rejected: 16 spots, 1 ms less there, but single ones show as wedges on a slab's front; painting
  the depth first, which saved nothing; 32 spots without opposites, 8.7 ms.
- **The shade takes what the machine has (2027-01-01).** Without a graphics card a spot of the sky takes 12 ms, here 0.1: the sample house stood still for 3.1 s
  after each change, and GitHub's page checks took 20 minutes, 6 before. So a few spots are timed after a change (`pace3d.js`), as many follow as fit into 64 ms, and
  the others once the view stands and no hand moves. Where not even 32 fit, the ground has no shade until all are counted then. A machine on which a spot
  takes over 0.5 ms (0.25 under a finger) leaves out the shade that solids give each other until the picture grows finer. That is said once for a
  model (V613): before, the same Mac, found a little quicker on a later try, began to paint it under the hand that turned the view, and the white
  model grew darker. A picture that is kept always has all. Without a card, after a change, dragging and turning: 147, 139 and 148 ms (3,984, 826 and
  380 before; 91, 95 and 106 without any shade); the house is played in 30 s (26 without any). Rejected:
  asking for the name of the graphics, which says nothing of an old tablet; 8 spots at once there, which made the house's play 90 s.
- **Soft light comes from above (4.13, 2027-01-02).** On Paper, in White and by element what lies flat is lightest, a side has 0.86 of its colour and what
  looks down 0.64, and walls that look to the south-west a little more, so two that meet are told apart (`SOFTLY`, `sky3d.js`). Before, a face was as light as it
  looked at the eye, so a floor was darker than the wall on it. A corner is darker by what the sky does not see of it, up to a third, from the same 32 maps as in a
  light; the sliders for shadows reach it. Nothing grows finer here, so sixteen px next to each other look up sixteen places, six texels round their own:
  twice to four times as wide, and the steps of a stair were dotted; half as wide, and a wall had wedges. Glass in White is clear, not blue. On Paper and by element an
  outline is 2 px wide: each edge is painted once more, wide and a hundredth of the depth further back, so only what has nothing near behind it shows it.
  A house of 197 solids at 1,200 by 780 px: 4.2 to 5.8 ms a frame, 3.0 to 3.4 before; at 2,800 by 1,800 px 6.7 in White and
  8.1 to 8.5 on Paper, whose outline is the difference.
- **In a light a material shines (V291, 4.11):** a gloss mirrors a little of the white around, and more where a face is seen aslant, with a bright streak
  toward the light; a metal mirrors all in its own colour. What stands around is made up: a light sky over ground as light as paper, no other
  solids. What is matt is as it was, to the bit, and in soft light nothing shines. A new material of the kind metal starts as one.
- **A look says how strong and how warm its shadows are (2.54, V492, 2027-01-01).** One number for strength, 0 to 200 percent, and one for warmth, -100 to 100,
  in any light; 100 and 0 are as before, and only another choice is kept (`Shine::shadows`). Strength is for all shade alike: on the ground, on
  another part and where solids take the sky from each other. Warm is brown, cool is blue: it takes more of one colour from what lies in
  shadow, and what the light reaches keeps its own. Nothing is counted again when only the light of a look changes, so a step of a held slider costs the sample
  house 6 ms, as a frame does. Rejected: one strength for the ground and one for faces, two sliders for what reads as one thing; a slider that lights the
  faces that the sun only grazes, which changed what lies in no shadow.
- **What is not painted stops no hand (2.45, V448, 2026-12-31).** In the wireframe a click goes through faces, since one that is not seen cannot be meant.
  The engine lists the solids there (`View::under`) and the session steps through them as through lines. With faces painted a click takes the first, as before.
  X-ray with faces keeps them, so there a face is still taken. **Tab goes through painted faces too (V511, 2027-01-01):** it asks for what cannot be seen, as a click does not,
  so the engine tells the hidden solids apart (`View::all_under`) and a second click still stays in front. Lines behind a face are not among them. Evidence: `crates/engine/tests/engine/{sight,window}.rs`, `tools/pad-check/through.mjs`.
- **What is of glass is seen through in every look,** and has no colour of an element (see `data.md`). A project that says no material looks as before.
- **The drawing and 3D show one model (owner, V224, V227, 2026-12-25).** A solid that is moved or turned in 3D takes its lines along, so the drawing has
  it where it stands, as the same solid (`solids/places.rs`, `settled`). A place without lines of its own, such as a copy, is drawn there from the
  solid (`length.rs`). Lines that make no solid are in 3D as it opens (`figures::loose`). What differs is only how a view is set.
- **All that is drawn is one switch beside the looks** (`figures` in `dress`), off as a project opens: areas, dimensions, texts and the cut views too. Every line of a plan, section or elevation
  then stands where it lies in the model, in its colour and with its dashes, and hidden by what is before it. A dot, a picture and hand
  lettering have no line, so they are not there. The 2D module gives the points, as it has the whole book; the 3D module knows only the parts.
- **Evidence:** `crates/book/tests/book/dress.rs`, `crates/book/tests/book/figures.rs`, `crates/drafting/tests/drafting/same_model.rs`, `crates/solid-web/tests/host.rs`, `tools/pad-check/looks.mjs`, `drawn-looks.mjs`. Four views of a house with glass walls
  in four looks paint in 9 to 15 ms, one in about 5.5 ms, the same with its figures.
- **In one plane the solid face shows (4.12).** What is seen through lies a hair further back than a solid face does, so water let into a slab does not flicker
  (`tools/pad-check/flush.mjs`).
- **Rejected:** looks made of loose switches for faces, lines and shade (sixty mixes, most of them ugly); a tint for smoke that is sorted by depth
  (one tint looks the same in any order).
- **Would reverse:** a look of one's own, with its own colours; the five are then the ones to begin with, as the print looks are.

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
- **Decision.** The same painter paints it, bare: no mark of the origin, nothing picked. The building's grid is in it as on the screen; for an
  agent, which reads them, with its names (2.49). It is painted at its own size on the
  canvas the views share and copied off within one frame, so the window shows nothing of it. An agent names any view of 3D; one that
  is not in sight is seen as when it is opened, and the person's window stays.
- **As wide lines at any size.** The px of an edge go by the view, not by the picture: a print of 4,000 px is the screen, only finer.
- **Limits.** 24 million px and 8,192 px a side by hand; 2,048 px a side for an agent, as models take in no more.
- **How it travels.** The answer to an agent holds it as an image beside the text, never as text; a model that reads text alone is told that it
  was left out.
- **Rejected:** a picture of the window as it is (keys and picks lie in it, and it is as small as the window), and a second painter on the
  server (another picture than the person's).
- **Would reverse:** pictures for a book that no window shows.
