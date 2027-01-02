# What a command does beyond its name

What holds for all of them, and their keys, stands in [COMMANDS](COMMANDS.md). `ludwig draft help ROW` tells what each takes.

**Lines and shapes**
- Trim and Extend take one line at a click or all that a drag crosses; Shift turns one into the other. Tab reckons with every edge as if drawn on (`drawn_on`). A number runs an end on by so much (`longer_by`).
- Fillet and Chamfer keep the corner sharp with Shift at the second pick. On a round corner they change its arc.
- Polyline: a call gives an edge as an arc through a point on the way (`arc_ends`), and with one two points close. By hand Arc draws it and Combine joins it.
- Offset goes a distance to the side picked, or `through` a point; a pick inside a region takes its islands too.
- Move edge moves an edge, straight or round, and those beside it follow on their own lines. Tab says what goes along: nothing, the opposite
  edge the other way, or the ring's other edge, which is that of the hole or the outline along it in the same solid, so that the ring stays as
  wide (3.15). A call names all edges that go, of one path or several, and is one step.
  A distance typed for it goes outward, below zero inward (V444); a pick says the side. A wall that gets another width
  stays of its type, and the answer says that they differ.
- Break cuts at a point or takes out what lies between two; Join makes one of lines whose ends meet; Equal parts sets a corner at each; Stretch moves the corners in a window, or one end of solids (Moving). Combine makes one of closed paths, the first without the others, or what they share (Tab).
- Spiral goes round in whole turns from its centre and two ends, or by its last radius or its `pitch`. It is made of arcs and says how far they lie from the true one.
- A construction line has no end, or one with Tab. It is snapped to and never printed.
- Hatch, Boundary and Area close a gap too small to see and say so (`gap`). In 3D they find the area that shows there, as high as its lines lie; so does a click inside an outline, for Extrude and the others that take one.

**Notes on a drawing**
- Dimension takes a whole circle or arc at a click; a second point makes it the distance between two. A level mark and a leader follow their line as a dimension does.
- `dimension`, `text` and `hatch` with an `item` change that one.
  By hand a press on the number of a picked dimension changes it.
- Measure keeps nothing: the hint says what was read until the next pick. Two places give a length with its share along each axis, in 3D from corner to corner; Tab gives the angle at the second of three places, and then whole things: a line's length, a closed one's area less its holes, a solid's volume and surface. What was selected is read at once. A call names `refs` on the sheet, `positions` in the project, `items` or a `part`, all of its places or one `place`. What shapes another solid is no solid of its own.

**Moving**
- Copy keeps its first point: each pick makes one more until Enter, and `copies 5` a row. While it runs undo takes the last one back; once it is done all of them are one step (V444). Rotate and Scale keep the original with `C` or `copy`; `R` in either takes a reference.
- Scale takes a factor, or a point and where it goes. Tab goes from all ways to along x, along y and, for solids, up; a call gives `[x, y]` or `[x, y, z]`.
  Then a circle becomes an ellipse, and back to round a circle again. Letters, notes and blocks keep one size all ways.
- **A solid that is scaled** gets new lines and a new depth, so all its places change, and `C` or `alone` makes the picked one a solid of its own. What it is
  made with goes along; a wall or rim keeps its thickness unless all ways grow alike. What can't have such sizes is refused by name: a cone wider one way only,
  a slab that leans and would lean over.
- **A solid that is stretched** (3D, or `parts` and two `positions`), or all that were picked before: pick a place near the end that goes, then where to, or type a length. What lies beyond the
  middle of all that is picked goes, what runs through it gets longer or shorter. So a frame gets wider with its posts as they are. Holes, windows and cuts
  keep their size and stay by their end; one that runs out at that end gets longer too. A pull goes along the figure or square to it, whichever is more.
- **How high a line lies** (2.43, V438): as its first place, and all of it level. In 3D that is what is clicked there, or a third number typed; on a flat view what is
  seen there, else 0, and the small line at the pointer says so where it is not 0: `600 behind`. Move by `0,0,500` changes it, and Trim, Fillet and Join work on lines as they are seen.
- **A line that lies behind a solid** is hidden on a flat view, as in 3D, and dashed where the view shows hidden lines (2.41). It stays whole: a click, a window and a DXF have what is drawn of it, its length and Trim all of it. A copy of a block is not hidden.
- Select moves by a drag: Alt copies, Shift holds level, upright or diagonal.
- **Solids** move, copy and turn too, by a pick in 3D or by `parts`. A solid's own lines go along, up and down too, unless another solid stands on them or they are locked; an outline that is moved, copied or deleted takes its solid along. An outline that is moved, turned or mirrored by itself also takes its window along, be it a hole or a solid that cuts the wall; one that shapes another solid too stays. Of a solid in many places the picked one goes alone (`place`).
- In 3D, Array repeats the picked places. Tab switches between a grid and a ring. A call names the solid with `part` and optionally one `place`. Array goes in rows, round a point, or onto every crossing of the grid (`crossings`); with `rise` each place stands higher than the one before.

**Solids**
- On a figure, press `T` in 3D for Types. Pick the two ends of a wall's centre line. Tab changes the type.
  Beams also take two ends, columns take one centre, and slabs, roofs and finishes take opposite corners.
  The first wall is 200 mm thick and 2,700 mm high. A beam starts at 200 × 400 mm and a column at
  300 × 300 mm with a height of 2,700 mm. Slabs and roofs start at 200 mm thick, finishes at 15 mm.
  The first part of each type takes the active layer and concrete, or plaster for finishes.
  Type a size before placing a part to keep it for the next one in this project. Existing parts keep their sizes.
  A call to `types` gives `base`, `target` (omit for a column), and optionally `element`, `sizes_mm` and
  `level` in mm from the figure. The level sets the top of a slab or the foot of any other part.
- In 3D, Rotate starts with its usual turn about a point. After choosing lines or solids, use Tab for Axis, pick its start and end, then type the angle. A call gives `axis_points` as two world points in mm in place of `base`. A line that leaves the plane of its drawing goes to the view that looks that way, else to a drawing in its new plane; Mirror does the same. Positive angles follow the right hand from start to end. The check for a turn and its inverse allows a nanometre at the test points. Undo restores the original inputs exactly.
- Mirror reflects a solid across the plane through the picked line perpendicular to the current figure. Tab keeps the original too. Each new place shares the part and its openings. Align puts the first point on its target and turns the solid towards the second, keeping its size. Both take `parts` and an optional `place` by call.
- Work plane opens a new, empty figure on a plane picked in 3D and goes on in 2D. Existing drawings stay where they are. The plane is a flat face, a straight edge and a point, three points, or level or upright through one point. Tab goes through the ways. The points and edge already picked stay marked until Escape, a change of way or the final pick. A figure on a face opens with a faint outline of that face and its openings. This guide lasts only for the session and never prints. A program gives `positions`, with a `normal` for one point, or a whole `frame`.
- Move drawing takes a plane the same ways, and the drawing in hand goes there: a plan to its height, an elevation or a section upright beside it. The tracing paper over it goes along, and so do the solids drawn on it with all they are made with; "Leave its solids" moves the drawing alone. A solid that shapes one on another drawing stays with that one, and the line says so. The drawing keeps its coordinates and its axes where it is parallel to the plane already; three points say new axes. A number typed is the height, or how far along X or Y; one that stands upright takes no height, as it would fall over. A program gives `level` in mm, or the plane as for Work plane, and `alone`. A floor plan or a section made from the solids keeps its direction, and a view that every project has stays where it is.
- Extrude, Loft, Roof, Sweep, Revolve and a bar of an outline take the closed path that is clicked or typed: a place on it, at its corner, or inside it, where the innermost one counts (V398).
- Extrude, Loft, Box, Cylinder, Cone and Helix show the solid while the pointer says how high (V419). In 3D it goes up and down with the pointer, along its upright, and as high as a corner or a level edge that is near; on a drawing, and seen from straight above, it is how far away the pointer is.
- Extrude: closed paths in a closed path are its holes, but for the outline of a solid that stands in many places, such as a stair's step or a row of posts: it is drawn
  where the first stands, and a hole there alone would be wrong, so there is none and the answer says so. A call may name it in `holes`. Revolve: the axis is a line beside the outline or a side of it; with `rise` it climbs, up to 100 turns. On an outline that has one solid both ask its new size, and the solid keeps its places, joints and name. A solid picked in 3D has its depth, or its turn and rise, in Properties: it stays picked while it is made anew.
- Box, Cylinder, Cone, Sphere, Ring, Helix (V320, V336): a corner or the middle, how wide, then how high or how thick, by clicks or typed; sizes typed alone make it at 0,0, and those typed by name leave one click. A helix goes
  round five times unless `turns` is typed, its bar as thick as leaves the turns apart, and Tab turns it clockwise. They
  stand on the figure, upright on it, or in 3D at the height that was clicked. Their sizes stay theirs: Properties shows them while the solid is still such a shape, and by call the command changes them with `part`. Of a box
  `wide` and `long` are the sides of its foot, left to right and the other way; its middle stays.
- What stands is changed in place (3.15): a call of Extrude, Revolve, Loft, Sweep or Roof with `part` and `origins` sets all places of a solid at once. A place that is where it was stays as it is, the others go in their order, more get a
  new number, and fewer is a deletion, asked about as one. `shifts` says places from where the outline is drawn, in that drawing's own directions. Rectangle, Polygon, Circle, Ellipse and Polyline with `item` draw a
  path anew under its own id, so what is made of it follows. A rectangle or a circle that is picked has its sides or its radius in Properties.
- Bar: the word Round, Tube, Rectangle or Outline says its section, and the last one stays. Between two places it lies level, twice at one place it stands,
  3000 high unless `Height` says otherwise, and it leans only between two heights: places typed or picked with their height, or `End height`, which is for
  one bar alone (V426). A program gives a whole lattice in `lines`, and equal bars are one part in many places.
  With `bend` it is one bar round as many corners as are picked, each bent to that radius and 0 for sharp ones: a handrail, a pipe. By hand, Enter or the
  last corner again ends it. Corners between climb evenly from the start height to the end height, unless they are picked at heights in 3D. Its outline
  stands at the start as in a straight bar, as high as that.
- Sweep: a closed path stands upright on another and follows it; `rise` is its height over the path, Tab turns it over. `climb` is how
  much higher it ends than it starts, evenly along the path: a ramp along a spiral. Such a path is open and has no corners.
- Loft: a closed path of straight lines goes up to another one drawn over it, to a point, or with every side leaning; Tab goes through the
  three. Each corner goes to the nearest, and `shift` turns that match on. A side that would be twisted is refused.
  An outline with more or fewer corners goes too, by flat faces of three and four corners, where neither has an inward corner.
- Roof: the outline is the edge of the roof, and every side leans in by one slope until it meets the others in hips, valleys and ridges, which show
  in the plan and in 3D before it is made. A click on a side makes it a gable and a second one slopes it again; with a number for "A picked side" it
  takes that slope instead of 90°. Enter, or a click beside the sides, makes it. Closed paths inside are courts. Of straight sides only, 256 at most.
- Site: ground over a closed outline, and water in one. For ground, pick the outline, then click places; a typed number is how high the ground lies at
  the last place, and at those that come until another is typed. Between the places it is even, and its faces show before it is made. A place that is
  clicked again gets the new height. Enter makes it, going down by "Depth" under its lowest place. Tab turns to water: a level, and how deep.
  Ground that is there already is changed by picking its outline again, or by a call with `part`.
- Panel: a flat pane by its corners in the model, picked in 3D on what stands there, and its thickness. A corner off the plane of the others by
  more than 0.01 mm is refused, with how far; Tab puts the thickness on the other side.
- Union, Subtract, Intersect: the part to change first, then the others; `apart` in a call makes each whole again. Split cuts along a line that is there, or through two places, whose line it draws; the name stays on the side picked. Shell and Rim: the size, Tab for the way, then the parts; zero takes it off.
- Stair: from the figure's level to the next, or between two `levels`; steps as near 175 mm as the height allows, each as deep as walks well. `turn` makes two flights with a landing or `winders`. A level that moves counts the steps anew. It cuts its opening in the floor of the level it leads to, over every step with
  less than 2000 mm to the floor's underside: a solid of its own, drawn dashed in the stair's group, so it goes where the stair goes and is drawn anew when a level moves. A floor on a locked layer, or one solid standing in several places, stays whole and is named (V402).
  In 3D it starts at the height where its foot is picked, as on a platform. A click takes the whole stair, with its landing or winders; one more click takes the step alone.
- Delete is one command in 2D and in 3D (V453): it takes the lines and the solids that are picked. With none picked the letter and the
  word ask which, and the keys Delete and Backspace do nothing. Delete solid, typed whole, takes solids alone; a call names one `place` of a solid, or several as `places`.
  The outline that a command drew for its solid, as Box does, goes with it; one that was there before stays, and so does one that another solid stands on.
  What a Subtract, a Union or an Intersect used up goes with the result.
- **Of a solid in several places, the first counts** (V539): what is joined to it or taken out of it is so as it lies at the first place, and every place shows the same. The words at the pointer and the answer of a call say so.
- **Save as, Packed** (V586): a file much smaller, for a very large project. It opens as any other, and is packed again when it is saved, until it is saved as a plain one. `ludwig draft pack BOOK NEW` and `unpack` do the same.
- **Save as, Clean copy** (V539): a file to hand on, without what was deleted, the pictures only that showed, and the talks. What is deleted stays where something in sight names it, as a layer whose look its lines keep. The open project stays as it is, with all it has. `ludwig draft clean BOOK NEW` does the same.
- **A cut can keep its cutter** (3.21 c): "Stays in sight" among the values of Subtract, by call `"stays": true`. The column stays a solid of its own in every view, the beam is cut to it, and each is moved,
  copied and deleted by itself. Without it the cutter is used up and goes along with what it cuts. `"apart": true` without `with` undoes all cuts of a solid.
- Section, Elevation and Floor plan draw the solids along a line, from a line, and cut level at a height. They follow every change.
  A line there is its solid for every command that takes solids: Move, or a drag, carries it along the plane of the drawing, so up and down in a section, Subtract takes it out of another, Delete deletes it. It shows on the way. The look of the line is the drawing's own. By hand a floor plan can be asked for from a page, a section or an elevation: it is cut over the plan the parts are drawn on, and it opens.
- `In 3D`, in the list of a section's or a floor plan's view, shows the solids cut open by its plane, in perspective, with the drawing's own faces and hatches on the cut. A place of 3D shows them whole again.
- Every project has Top, four elevations and two sections beside 3D's perspective and axonometric. They stand in the menu of a view, show what is
  visible, whole, and are hidden but never deleted. A new project opens on Top. There, and on the others, a solid is its own lines and not the
  outline it was made from. A call to `view` opens one by `standing`: `top`, `front` or `section_front`. One that is drawn on still goes with the solids, unless tracing paper lies over it or it holds a line from before lines had a height.

**What a part is**
- Describe gives a name, number, role, material, layer, level and properties, to all places of a part or to one. By hand it is the panel beside a picked part.
- A level that moves takes along what stands on it. Walls and columns that reach it grow, those that begin there shrink, slabs, beams and windows keep their size. `storey` changes a floor's height and all over it goes along; `alone` moves the level alone.
- **Grid** (`GR`, V228): 1 2 3 across, A B C up, laid by its steps (`3x6000 4500`). A building may have several, each with name, corner, turn and look. A click on a line or its name takes that line, the next one all of the grid; it goes by a drag, a number or an arrow key, and what is centred on it goes along where it has a role in the
  building (`alone` and `loose` say no, `binds` says who). Its window lists every line with its distance and a lock; a step that changes pushes the lines behind it, up to the first locked one. Explode makes plain lines of it, Restore a grid again of those lines as they lie now. It guesses one from three plain lines or more that lie square to each other, with the short texts at their ends as names, and says what it guessed (V402).
- **Blocks:** a block is a drawing, and each copy shows it. Lines that solids are made of stay where they are, for the solids would go with them. With named values it is a family whose copies differ by numbers.
- **Recipes** (`RC` runs one, `KR` keeps one): steps under a name, and values that say which of their numbers go along. A run makes the same wherever it
  goes, at a place, turned and raised, as one step for Undo. The project's other lines and solids lend it nothing. What is there is kept too, written as steps, and a value is shown by changing the thing. Its own drawings go along; a line on a view that every project has stays there, and the answer says so.
  By hand, `KR` keeps what is picked with the base you click, and `RC` places the one in hand where you click: its values, its turn and its rise stand in the strip, Tab takes the next one, and what it makes
  follows the pointer (of one with more than 100 steps, only the place shows). The list of drawings has the recipes: there one is renamed, its values get their least and most, and it is placed or removed.

**On a sheet**
- Place view shows a figure or the model at 1:N. Dimension and Move edge reach through a view to the figure's own lines. A list of parts counts a role, or all.

**Sketch**
- Tools for hatch, text and dimension leave marks in the hand's way; a plain dimension takes its number from the scale, or typed.
- The eraser takes whole things, a circle, or a window: dragged right what lies inside, left the ink inside, cut at its edge. Chalk, pastel and charcoal it rubs, and a trace stays; its window takes them like ink. A wash goes whole.
- Wash (ink) and Coffee run together while they are wet and dry with a dark rim some seconds after the hand has gone on; a second wash on a dry one lies over it.
- Watercolour is the same brush with a palette at the foot of the window: press a pan to take its paint, press and stir in a slot to leave it there and take up the mix, press the glass for a clean wet brush, which thins a slot or lays clear water on the sheet. The sponge wipes the slots you press.
- Spray can: it sprays for as long as you press, so a slow hand gives more, and where you stay too long the paint runs down. A wider cloud is a can held farther off: softer and thinner. A pen held over sprays a long oval.
- Oil paint and Acrylic: a brush whose hairs leave furrows with light on them, and that runs out of paint on a long stroke; lift it to take more. Oil stays wet, so a colour drawn through another mixes with it: blue through yellow is green. Acrylic is dry when the next stroke comes, and covers. Palette knife spreads oil thick and flat; when its paint is gone, after a hand's width, it scrapes: what lies there goes before the blade and to its sides. The palette is there for all three, with slots for thick paint, where white lightens. Where the light on the paint and on the paper comes from is set under EDIT of the sketch: Light from, round the sheet, and Its height.
- Hair brush and Bristle brush: ink from a tuft. Soft hair spreads under the hand, from a fine line to nearly twice its size, and comes to a point where you lift it; bristles are flat and as wide all along. Strand by strand they run dry on a long stroke, which ends in streaks on the paper's hills; lift the brush to take more.
- Paper tape: a drag lays a strip, as wide as the circle eraser is set; what is drawn over it stays off the paper there. A tap takes it off and leaves a clean edge.
- Stencil: tap in a closed shape, or draw round one, and a card lies there with that shape cut out of it. Spray or draw over it; a tap with the stencil takes the card off. Where shapes nest, Tab steps through them.
- Scissors cut a piece out of one of twelve papers, or a paper that lies there; Tab tears. Neon and LEDs light a line, a click puts it out. The typewriter gives each letter a cell. Screen print fills a shape with ink that multiplies, Tab in dots. Laser gives a line or area a job: cut, score, engrave.
