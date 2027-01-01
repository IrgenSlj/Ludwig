# Decisions: ART

Light, print, type, laser and paint: the tools of the Art mode and what they are made of. The index is
[DECISIONS.md](../DECISIONS.md).

## ART is a third kernel in a module of its own (V131, V135, 2026-12-23)

- **Status:** decided by the owner. It comes after both kernels are finished (PLAN, group 8).
- **Decision.** Paint is a crate of its own, `paint`, in a module that loads on first use, as solids do, with the same book, commands, papers,
  inks and undo. Its mathematics is ours, in Rust, from the published physics:
  the paper's tooth, spray by distance and angle, a tuft of bristles, water in paper, pigments in layers.
- **Two sorts of tool.** Stencil, collage, neon, LEDs, type, screen print and laser are exact shapes with a look, and need the 2D kernel only.
  Chalk, spray, brush and wash need a surface of small tiles that holds pigment and water. The first sort comes first.
- **The mode (A1).** Art is a profile of the command table like the others: the media and the eraser are Sketch's own groups, the shapes and the
  construction line are Ludwig's exact ones. The pad offers it; Ludwig opens the pad. A tool that two modes list under different keys has one
  key in a mode of one's own, the first that lists it.
- **Paper (A2).** A piece of a collage is a hatch whose fill is paper: the outline is exact and kept, with what the paper is made of and which
  edges are torn; its colour is the pen's. So it moves, turns, prints and undoes as any hatch. The tear, its bare fibres, the grain and the
  shadow are derived. A tear strays by a field of the place alone, so two halves of one sheet fit, and a piece cut again keeps its old tear.
  Rejected: a kind of item of its own (each painter, file and tool would learn it). The cut is the 2D kernel's (`plane::snip`): one rule for a
  line across, in and out, or round. The largest piece stays the item and the others lie right above it. Only the uppermost paper is cut.
- **Light (A3).** A light is of the pen, as a dash is: what is lit stays an exact line, or a label in the lettering, and a copy, a cut and
  "match properties" keep it. The light on the wall is the sum over a long tube, or over a lamp, in closed form; a tube's very ends are drawn a
  little too bright. It is painted as 24 strokes over each other, so every painter and file has it with no mark of its own kind. Rejected: a
  blur by the page (print and files would lack it); an item of its own kind.
- **Type (A4).** What is typed is a label with one more word in its record. Its letters are the lettering's own strokes with a type bar's feet,
  one cell to each. A key sits askew the same way each time; strike and ribbon follow from the letter's place, never from chance, so a page
  looks the same everywhere. It is painted as at most 15 marks of plain pieces; a DXF gets the words. On paper a machine has one size whatever
  the zoom. The page's field gives only the cursor while the pad strikes the letters. Rejected: a font file (not ours, and even).
- **Screen print (A5).** A print is a hatch whose fill is ink through a screen: the stencil stays exact, and it moves, cuts and undoes as a
  hatch. One mark more, for every painter, says that what follows multiplies with what lies under it; on dark paper inks cover, as light ones
  there do. A whole ink lies up to 0.4 mm out of place, by its colour alone. A tone is dots, at most three quarters of the paper so that none
  is laid twice. Its rows are found from where the outline crosses them, which is about a thousand times faster on a large stencil.
  Rejected: a real mix of inks over each other (A12's pigments); dots kept in the record.
- **Laser (A6).** The job is a word of the pen, as a light is: the line stays exact and what is burnt is a look. No watts and no speed, which
  differ with every machine and wood; how deep an engraving goes is the pen's size. The machine's file is an ordinary drawing of the jobs
  written by our DXF writer: a layer a job, engraved first and cut last, the innermost cut first so that no part is loose while it is worked on.
  An outline is cut half a beam outside, a hole half a beam inside; an open cut runs on its line and is told. Collage, print and laser share one
  key, or Art's keys need a second column. Rejected: a file of machine steps (each maker has its own).
- **Measured (A7): paint is worked out in Rust, on the processor.** With vector instructions, four steps and colour of a wet 512 x 512 patch take
  12 ms of a 16.7 ms frame, so a wash may be 128 mm wide with 0.25 mm water cells and needs no graphics chip. Water and pigment are whole
  numbers: none is made or lost, and all builds give the same bits. Only one computer was measured, under Node; shipped builds have no vector
  instructions yet (22.6 ms for the four steps), so A11 turns them on or takes a smaller patch. The dark rim of a dried wash is open (A11).
- **Rejected:** a program apart (its papers, undo and files would be built again); paint as very many lines (no water, no depth).
- **Would reverse:** the speed test failing on both ways.

## Paint is worked out from the strokes; the document never holds pixels (A8, 2026-12-23)

- **Status:** agent choice, within "ART is a third kernel in a module of its own". The look waits for the owner's eye on a swatch.
- **Decision.** A stroke of chalk is a stroke like any other in the book: its samples, kind, size and colour. What lies on the paper is worked
  out from the strokes in their order, by the crate `paint`, and is a cache. So undo, copies, two people's changes and the file need nothing
  new, and an old drawing can be painted finer some day.
- **What that asks.** The same bits everywhere: whole numbers, and of the others only the four operations and the square root. A test pins them,
  natively and on wasm.
- **The surface.** Cells of 0.125 mm, as fine as the finest grain of our papers, in tiles of 64 made only where paint lands. A cell has the
  paper's height, the amount of pigment and its colour.
- **The stick.** It sinks until the heights over its level carry the hand's force. A light hand marks the peaks, a firm one the hollows, and what
  full peaks do not take is rubbed into the hollows. Nothing else says how chalk looks. Chalk, pastel and charcoal differ in seven numbers.
- **On the page (2027-01-01).** At true size a cell is 0.125 mm; a stroke drawn from nearer or farther has cells in steps of two, so it is as
  fine as the hand saw it, and strokes of one zoom share a grid whatever their width. Strokes that follow each other with such cells are a run,
  in which a later one fills what an earlier one left; anything between them ends it. The module `paint-web` works a run out tile by tile: a
  growing stroke costs only its new end, and the page keeps the tiles as pictures. Without the module a stroke is a plain line.
- **The eraser (2027-01-01)** is a stroke too, so an undo, a copy and another person's change need nothing new. It takes a share of what lies over a
  trace, the more the harder the hand, and the hollows of the paper keep more. It acts on the paint below it on its layer, and on that of no other, as a layer can be
  locked, hidden or moved alone. So paint mixes on one layer only. Rejected: strokes cut in pieces (chalk has no edge to cut at). Known limit: a stroke
  that is moved alone leaves its rubbed place behind.
- **Paper tape (2027-01-01)** is an item in the order, and so is taking it off: a mark between the two shows nowhere under the strip. Nothing is cut and no item names
  another, so an undo and two people's changes need nothing new. It acts on its own layer, as the eraser does. Rejected: strokes cut at its edge (chalk would begin anew there, and an undo of
  the tape alone could not bring them back); a list of marks kept in the tape (two versions of a list cannot be merged).
- **Stencil (2027-01-01)** is tape in card with a hole, so it needed no new kind in the file. Its card shows over what was sprayed on it, clean: paint that stays on the card is left out, and so is the
  little that creeps under a card that does not lie flat.
- **Washes (2027-01-01).** A wet stroke says when it came down, and the water is played by that clock in whole steps: 60 a second, in cells of 0.5 mm, whole numbers only. So two washes run
  together if the first was wet when the second came, on every screen and print alike, and nobody has to save the water. Measured: cells of 0.25 mm cost sixteen times as much and look the same;
  cells of 1 mm lose the dark rims. Nothing dries within about two centimetres of where the brush was in the last three seconds: else each row of a field had its own dark
  line, twice as dark as the field, before the next row came. What is late (an undo, a change further back) goes back to the last time all was dry. Rejected: water that only the screen has (a print would differ); a wash
  saved as a picture (no undo, no finer drawing later); edges that grow as polygons (they have no rims of their own). Known limits: a pencil line between two washes parts
  them; along tape the edge is 0.5 mm coarse.
- **On a print (2027-01-01).** A page that is saved works the same runs out and holds each as a picture, a cell a pixel: 0.125 mm is 203 to the
  inch. The packer and the PNG are our own, 150 lines; codes made for each picture would save an eighth and are twice the code.
- **The papers' hills (2027-01-01)** are a field of slopes on a lattice that lies askew, another way for each size. Heights on a lattice along the
  sheet showed its squares in every field of chalk. From here a change to these rules changes saved drawings: it comes as a new edition that a
  book names, and a book that names none has this one.
- **Speed (2027-01-01).** 200 strokes of 900 px took 16.5 s to work out, which opening a book, or a change to an old stroke, asks for; now 1.7 s.
  The module is built for speed (2.3 times), a row of cells has no branch and uses vector instructions (1.9), and cells are never under
  0.45 px (2.3). The page gives it 8 ms of a frame and shows the old picture until the new one is there. A stroke's own frame takes 1.6 ms.
- **Rejected:** tiles kept in the book (large, and two versions of a tile cannot be merged); a picture of chalk laid along the stroke (no second
  pass, no pressure, no mixing); the grain worked out in the page's shader (it could not know what already lies there).
- **Would reverse:** a drawing whose paint takes longer to work out than to load. Then tiles are kept beside the book, never in it.

**2026-12-23, the owner (V142):** the exact Art tools stay in the drafting module.
- **Watercolour and its palette (2027-01-01).** Paints mix by what each takes from red, green and blue light, in the slots as on the sheet: lemon and blue are green. That is right for paint that light goes
  through. Paint that covers needs what it scatters too; that comes with oil (A13). The brush has one colour, and takes one up from a slot, never from the sheet: a stroke then says all
  there is to know of it, and a page needs no palette to be drawn again. Rejected: pigments by name in the book (a second number for each, and nothing that shows would differ); a brush that carries many
  colours at once. Known limit: a colour that settles in grains, as some blues do, does not do so here.
- **Spray can (2027-01-01).** The cloud is a formula for each cell of the paper, with the speckle from a hash of the cell, so that a stroke is the same bits however often the page asks. The width says
  how far off the can is: one number that a hand already knows how to set. Rejected: drops thrown one by one (slower, and their number would hang on the frame rate); a spray that builds up in the page alone
  (a print and another computer would differ). Known limit: runs go down the sheet, whichever way a turned view shows it.
- **Oil and acrylic (2027-01-01).** The brush carries no paint back: what it has left is a formula, and colours mix in the paper's cells. So a stroke says all there is to know of it, as with every other pen.
  Two paints stirred together take the mean of what each swallows (the harmonic mean of their light), which needs no logarithm: lemon and blue are green. Oil mixes, acrylic is dry when the next stroke comes.
  Rejected: a brush that gets dirty from the sheet (its state would be a picture of its own, and the next stroke would hang on it); hairs with springs (slow, and no better to look at in a sketch).
  Known limits: a stroke laid on thick paint does not stand on top of it, and acrylic comes off under a knife as if it were wet.
- **The palette knife, and mixing with white (2027-01-01).** The knife keeps nothing: what it scrapes lies on the sheet in every moment, before it or beside it. Rejected: a blade that carries paint (the same
  trouble as a brush that gets dirty). Of two thick paints stirred together 35 in 100 of the light is the plain mean and the rest the harmonic one, on the sheet and in the slots alike: so yellow and blue are
  still green, and white lightens a dark colour. In a slot both means are sums, so stirring loses nothing. The share was set by eye.
- **Ink brushes are a row of strands by formula (2027-01-01).** How full a strand is follows from its number and its way; strands are never shapes, in a print neither. Rejected: bristles that bend by forces (slow, and the simple tuft looks
  right), a share of the opacity for each bristle (a brush of more hair is no paler).
- **Each sketch has a sun of its own (2027-01-01).** Its height goes from 15 to 75 degrees: lower, a grain of chalk would darken all behind it, and higher nothing has a shade. Flat paint is as bright under any
  sun, so turning it changes no colour. Rejected: the sun of the 3D view for all sketches (a sketch lies on a desk as often as on a wall, and turning the model's sun would change every drawing).
