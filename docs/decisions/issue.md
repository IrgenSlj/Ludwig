# Decisions: issued drawings and files

What leaves Ludwig and what comes in: sheets, DXF, SVG and PDF, and the module that writes and reads them. The index is
[DECISIONS.md](../DECISIONS.md).

## Pages are issued as one file, checked against the model (5.2, 2026-12-29)

- **Status:** decided; the first part of 5.2 is built. Named sets, a window for plotting and a revision compared across a set are open in
  `PLAN.md`.
- **Decision.** An issue is one zip: a PDF for each page in the order of the book (sheets of paper; tracing paper over one stays), and
  `issue.json`, its receipt. The receipt names the book and each file by digest and size, each list row with the parts and places it counts, and
  each solid's volume and surface with unit and method. `ludwig_book::issue` writes it for page and command line, so both give the same bytes;
  measures stand in it to a tenth, as an engine says them to the page.
- **Nothing goes out in silence.** Before a set is written the engine cuts every view once more. A view that differs or was refused, a part
  without a solid or not reaching what it is cut from or joined to, a dimension that lost what it measured, an unwritable page and a thing the
  file does not carry are each a line. The set is refused with those lines; a person can still choose it, and the receipt has them too.
- **Why a digest and not a revision number.** The session's counter begins again with each opening, so it cannot name a state of the book a
  year later. The digest can be taken from the file itself.
- **No time in it.** The same book gives the same bytes, so two issues can be compared; the date stands in the title block.

## A drawing goes to other programs as DXF of the year 2000, in millimetres (D2, 2026-12-22)

- **Status:** decided after research (`lab/research/dxf/`); a figure (D2a) and a page (D2b) are built.
- **Decision.** The format AC1015, the oldest that states its unit and has a polyline with arcs. A figure lies in model space at true size; a
  page is paper space, with a window at 1:N for each placed view. A path is one polyline with bulges for arcs; text stays editable text, in a
  stroke font of our lettering's standard. Lines, text and dimensions have a layer each.
- **Behind a page** the model holds each figure it shows once, only what a view shows, so far apart that no window shows a neighbour. A hatch's
  lines lie on the paper, as its spacing belongs there. A page with its own scale is drawn in the model under one window. Window frames are not
  printed.
- **A solid area** (V114c) goes as one filled area in the model, its holes cut out and its arcs exact, behind a page too: it has no spacing.
  The format of 2000 cannot say how much shows through one, so a pale area has the colour it has on white paper, and that is told.
- **Losses are named, never silent:** a figure's hatch lines, ink and pictures are left out; a hatch on a page goes as its lines; a dimension
  goes as its lines and number; colours and the pen's look are not carried, line widths and dashes are.
- **Coming in** (D2c), a file's model becomes items of a figure: lines, arcs, circles, polylines in both forms, and text as labels. What is not
  read is counted by kind and reason, and so is what is read and changed. A file without a unit is refused until someone names it. A real file
  stated the wrong one, so an import tells the size it comes to. A site in national coordinates is moved near the origin by whole metres, and
  told. Things on a layer that is off or frozen stay out, as whoever drew the file does not see them. Layers are not kept, nor colours but
  those of solid areas.
- **Blocks** go out and come in as blocks (R3). Out, a block is written once in true mm; what is on no layer in it is on layer 0 there, which
  the format gives to the copy. A hidden layer is frozen, since one only off still shows what a copy holds on others. In, a block is read again
  only for a copy that looks otherwise or is so much larger that its curves would be coarse; one drawn at site coordinates is moved near its own
  origin. **Laid out as before** where our copy would differ: words in the block, a copy stretched one way, or one that turns or scales a line
  pattern (ours keep slope and spacing). A file whose blocks draw more than a million things is refused.
- **Paragraphs** (D2h) come in as one label to a line. A label of several lines keeps to the left and has our spacing, so a paragraph in the
  middle of a room, or one spaced to a form, would shift. The price is that its lines are edited one by one.
- **Free curves:** an ellipse, a stretched circle or arc, and a spline up to the third degree without weights come in and go out exactly (F3).
  A spline with weights or of a higher degree comes in as arcs within 0.01 mm of it at true size (D2h), and that is told: every command knows
  arcs, so it can be trimmed, offset and sent on at once.
- **Hatches** (D2h) come in as ours. A solid area keeps its colour and transparency (its own or its layer's): a real plan fills whole floors,
  and our black would bury what lies under. A pattern keeps the file's own lines. Each area with its holes is a hatch of its own. Edges are put
  end to end and ends up to 1 mm apart joined; a more open outline is left out, and told. A blend of colours becomes one, and told.
- **Dimensions** (D2h) come in as the picture the file keeps (lines, arrows, number), and that is told. A dimension of ours would need the same
  points, style and rounding, and a number other than the author's is worse than one that cannot follow. The points come in exact.
- **Rejected:** refusing free curves, as we first did, since a real plan is full of them; many short lines in their place, which would take far
  more pieces and have no tangent; guessing a missing unit from the drawing's size; the older format of 1992, which every program reads but
  which cannot say it is in millimetres; writing the page alone, at paper size, since whoever measures it would read 24 mm for a frame of 1200.
- **Would reverse:** a consultant's program that refuses the file, or needs true colours (a format of 2004).

## The page's files are written by a module of their own (2026-12-22)

- **Decision:** `files.wasm` (`crates/files-web`, on `book` alone) writes the open sheet as SVG, PDF or DXF from the book's text; the pad's and
  drafting modules hold no such writers. It loads after first paint, so an export works once the network has gone; one that did not come is asked
  for again.
- **Why:** the pad's module was near its size ceiling, and drawing needs no file writer. DXF import by hand reads its file here too (D2j).
- **Also:** the file panel exports DXF, and says what a file lacks: pictures, text in the hand's font, a dimension kept as lines.
- **Reading** (D2j): the row `import_dxf` takes a file's text, or the drawing read from it (`dxf::drawing`). The drafting module is built without
  the reader (feature `dxf`) to stay under 393,216 B gzip; a 5.5 MB file then shows in 0.86 s, not 0.54.
- **Size guard:** the files module 192 KiB gzip, dimensions still to come.

## A title block is words on the sheet, and its strip is drawn from them (2026-12-22)

- **Decision:** a sheet of paper keeps six words (studio, project, drawn by, number, revision, date), and `book::title` makes the strip from
  them each time as plain lines and labels. The screen, SVG, PDF and DXF draw those like any other.
- **Typed once:** studio, project and drawn by, left empty, come from the book's first sheet that has them. The title is the sheet's name.
  Scale (the page's, or up to three of its views') and paper are read, so they cannot be wrong.
- **Rejected:** a strip of ordinary items. It would be rubbed out by accident, stay behind when the paper changes size, and say an old scale. A
  strip as a block a person draws: later, if one asks; the words stay the same.
- **By hand and by call:** the sheet's settings, and the row `title_block`, whose answer says all the strip then says.
- **Fields:** one is done when it is left. The rows are not built anew under a field or between a press and its release.

## What a page holds: one drawing, at a scale that fits its detail (V114a, V120, 2026-12-22)

- **Status:** decided by the owner. A view of a part is built (P0); the table is kept, and nothing enforces it yet.
- **Decision.** A plan or a section has a page of its own, however many a model or an imported file holds. The scale says what the drawing is
  for:

| Scale | For |
|---|---|
| 1:500 | the plot and the massing in the town |
| 1:250 | the plot, the site, the ground |
| 1:100, at most 1:50 | plans and sections of a concept, on A4 or A3 |
| 1:25 | a part of the building, such as a kitchen or a stair |
| 1:10 | an assembly |
| 1:5 | a production detail |

- **A view shows a part.** A placed view may keep a box in its figure's own millimetres. Nothing outside is drawn, and what is inside stays
  where it lies when the box changes. The box follows the figure at any scale and turn, and dimensions read through it as before.
- **Clipped, not cut.** The screen, PDF and SVG clip to the box, so a line's dash runs on and nothing of the figure is copied. In DXF the view's
  window is the box; a hatch lies on the paper as lines, so those end at the edge. A window there is never turned by an odd angle: such a view
  shows more at its corners, and the export says so.
- **By hand and by call.** With Place view, a tap places all of a figure; a box dragged from a placed view leaves that part, with all of it shown
  while one drags. The call takes `within`, in the form a measurement gives.
- **Rejected:** splitting a file into figures at import: the model would no longer be one, and a wrong split could not be undone later.
- **Would reverse:** views whose edge is not a box, such as a detail in a circle: then the box becomes an outline.

## A page prints in a look: a ground rule and exceptions by layer or kind (V114b, V121, 2026-12-22)

- **Status:** decided by the owner, after research (`lab/research/print-looks`). The record, the call, the settings (P1, P2) and the small helps
  (P3) are built.
- **Decision.** The project keeps print looks, and a page names the one it uses. A look has a ground rule (black, grey or as drawn) and
  exceptions, one line each: a layer or a kind of layer, and its own colour or a given one. A layer's line beats its kind's, and a kind's beats
  the ground rule. A new page prints in black.
- **Grey** is as light as the colour drawn, but a line is no lighter than reads on white. An area keeps its lightness.
- **A page's DXF** has the colours drawn, as a window has no look in that format; the export says so for each item it touches.
- **An item's own colour** follows the ground rule too, so nothing prints in colour by accident. Weights and dashes stay the layers'.
- **Technical and Concept (4.14, 2027-01-02).** A look may also say its manner: how it draws what a section, a plan or an elevation shows. Technical: hatch lines
  0.13 mm and coloured by material, cut lines 0.25 to 0.70 by what they bound, 0.18 behind, metal solid black. Concept: what is cut is solid in the look's
  own colour, the ground light grey, cut glass white, every line 0.13. The widths are those on paper at any scale. An item's id says what it is and its solid what
  it is made of (`manner.rs`), so the drawing, the screen and every file follow without more, and a changed material shows at once. A line of the look
  for a layer or kind beats the manner's colour. Lines drawn by hand keep their layer's weight. This is the reverse named below, for what an
  engine draws only. Rejected: widths typed into each look, as no one could say why a line prints as wide as it does.
  Hatch lines are as far apart on paper at 1:50 as at 1:200. In Concept a dimension is simple: its line, ends and number, without the lines that lead to what it
  measures (decided without the owner, who hasn't seen it).
- **Too short for paper (5.11, 2027-01-02).** What gets shorter than 1e-6 mm at the page's scale leaves no ink, so it is left out and counted ("Too short to print at
  this scale: 3"); before, one such line stopped the whole page. An arc made larger is put back on its circle. A PDF begins with white paper, as a converter that
  found none gave a picture clear all over, which many programs show black.
- **For a person** the page on screen is what prints: one picks a look in the sheet's settings, and touches a thing on the page to set how its
  layer prints. A new look begins as the page's own. **For an agent** one command changes a look, as a proposal. It never recolours the drawing.
- **Small helps,** each told and undone in one step: a legend drawn from the exceptions; a warning where two layers told apart by colour alone
  now print the same; looks to start from (permit, fire, planting), which a person can change.
- **Legend** (P3): a switch on the page, drawn like the title block: a row, sampled on its layer, for each layer on the page that prints
  otherwise than the rest, so it cannot say other than what prints. A look to start from finds layers by words of their names, tells which it
  found none for, and makes no layer.
- **One way in:** the settings change a look by the row `print_look`, as an agent does, so its rules are in the drafting module alone.
- **Why:** where a colour stands for a pen, it cannot also say what a thing is, and the table that explains it lies outside the file. Rules by
  any criterion need an order that few can follow. Permit rules give colours by meaning: new, existing, taken down, or by material.
- **Rejected:** a table from colour to pen; rules by any criterion; a style language; looks set on single items.
- **Would reverse:** looks that must change the weights of lines drawn by hand, or a state such as new and existing that no layer holds.

## A level mark and a leader are dimensions with one point (F4, 2026-12-23)

- **Chosen:** two more kinds of the dimension's one body: a level mark (its point, a zero, its place) and a leader (arrow end, words' place).
  Both keep their point on its
  curve and are read through a placed view. The dimension's own code follows, types, paints and writes them.
- **The number:** the height of the point in the figure's own coordinates, in metres to the millimetre with its sign, `±0.000` at the zero. It
  is measured again whenever the figure, the view or the mark changes. The zero is the figure's origin, or a point of a curve picked first
  (Tab, or `zero` in a call), which must be on a curve so that it stays there. A page has no zero of its own: a height picked there, off every
  view, is refused, or typed.
- **The look:** an open triangle whose tip is on the level, the number over a line on top of it, on the side away from the point. A leader's
  words stand upright over a line, whichever way the drawing was turned (after ISO 128-22). When its curve is gone, a height says UNRESOLVED
  as a dimension does; a leader keeps its words, which are still true.
- **In files:** they leave as lines, arrow and words. A file's leaders come in the same way and say they no longer follow, or that their block
  is not there.
- **Why not:** a body of their own (the following, the views, the typing and the files a second time); a height typed as text (it goes stale in
  silence).
- **Would reverse:** a leader with several arrows or with words in several lines; a national level sign (a second look, not a kind).

## Ludwig 2D goes the shortest way to an issued drawing (V8–V10, 2026-12-15)

- **Status:** accepted by the owner (Q-B, Q-C, Q-D of the plan review).
- **Decision:**
  - After the arrangement (M8) comes boundary and area (M11), dimensions (M12), lettering (M13), the issued page (M14) and the 2D acceptance;
    offset (M9) and array (M10) follow it.
  - Drawing text is our own single-stroke lettering after ISO 3098 type B, made of `plane` segments and arcs: an exact vector on screen, in SVG
    and in PDF, with no font file or font reader (PLANE D4).
  - A dimension takes the current pen, like any mark.
- **Rejected:** keeping PLANE's numeric order (offset and array are not on the way to the acceptance); an outline face through a font reader (a
  dependency or about 600 lines of our own, and curves to convert); a fixed fine line for dimensions (the owner's choice).
- **Would reverse:** an owner request for a typeface on drawings; a dimension style setting in the display record.
- **Built (D1):** a label is a lettered note (`Note::lettered`); its box comes from the lettering, never from a client. Text in a drawing mode
  and the call `text` make labels; Sketch keeps the hand's font. A character the lettering lacks keeps a hand-typed label in the hand's font,
  and the person is told, since losing text is worse; a call is refused. A figure's label stays on the figure,
  as text has one height and a figure shows at several scales.
- **Five languages (D1c):** the lettering writes Greek, German, French, Italian and Spanish, in our own shapes; an accent is a mark in the 4d
  the standard keeps for it.
