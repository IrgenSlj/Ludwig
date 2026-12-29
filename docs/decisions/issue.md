# Decisions: issued drawings and files

What leaves Ludwig and what comes in: sheets, DXF, SVG and PDF, and the module that writes and reads them. The index is
[DECISIONS.md](../DECISIONS.md).

## Pages are issued as one file, checked against the model (5.2, 2026-12-29)

- **Status:** decided and built 2026-12-29: the first part of 5.2. Named sets, a window for plotting and a revision compared
  across a set are open in `PLAN.md`.
- **Decision.** An issue is one zip: a PDF for each page in the order of the book (the sheets of paper; tracing paper over one stays), and
  `issue.json`, its receipt. The receipt names the book by the digest of its text, each file by its size and digest, each row of a list with
  the parts and places it counts, and each solid's volume and surface with unit and method. `ludwig_book::issue` writes it for the page and
  for the command line, so both give the same bytes; measures stand in it to a tenth, as an engine says them to the page.
- **Nothing goes out in silence.** Before a set is written the engine cuts every view once more. A view that differs from that cut or was
  refused, a part without a solid, one that does not reach the part it is cut from or joined to, a dimension that lost what it measured, a
  page that cannot be written and a thing the file does not carry are each a line. The set is refused with those lines; a person can still
  choose it as it is, and then the receipt has them too.
- **Why a digest and not a revision number.** The session's counter begins again with each opening, so it cannot name a
  state of the book a year later. The digest can be taken from the file itself.
- **No time in it.** The same book gives the same bytes, so two issues can be compared; the date stands in the title block.

## A drawing goes to other programs as DXF of the year 2000, in millimetres (D2, 2026-12-22)

- **Status:** decided 2026-12-22 after research (`lab/research/dxf/`); a figure (D2a) and a page (D2b) are built. Two other
  programs read the figures at true size, and one of them the windows of a page, where the page prints them.
- **Decision.** The format AC1015, the oldest that states its unit and has a polyline with arcs. A figure lies in the model
  space at true size; a page is the paper space, with a window at 1:N for each placed view, which is our own model of
  figures and views. A path is one polyline, each arc by its bulge; a circle is a circle; text is text, so the other
  program can edit it, in a stroke font of our lettering's standard. Lines, text and dimensions have a layer each.
- **Behind a page** the model holds each figure it shows once, in a row, so far apart that no window shows a neighbour, and
  only what a view shows. A hatch's spacing belongs to the paper, so its lines lie there. A page with a scale of its own is
  drawn in the model at true size, under one window for the whole sheet. The windows' frames are not printed.
- **A solid area** (V114c, 2026-12-22) goes as one filled area in the model, its holes cut out and its arcs exact, behind a page too: it has no
  spacing, so it is true size like the lines round it. The format of 2000 cannot say how much shows through one, so a pale area has the colour
  it has on white paper, and that is told.
- **Losses are named, never silent:** a figure's hatch lines, ink and pictures are left out; a hatch on a page goes as its lines; a dimension goes as its lines and number;
  colours and the pen's look are not carried, line widths and dashes are.
- **Coming in** (D2c), a file's model becomes items of a figure: lines, arcs, circles, polylines in both forms, and text as
  labels. What is not read is counted by kind and reason, and so is what is read and changed. A file without a unit is
  refused until someone names it. A real file stated the wrong one, so an import tells the size it comes to. A site in national coordinates is moved near the origin by whole metres, and told. Things
  on a layer that is off or frozen stay out, as whoever drew the file does not see them. Layers are not kept, nor
  colours but those of solid areas.
- **Blocks** go out and come in as blocks (R3, 2026-12-22; D2e laid them out, as Ludwig had none). Out, a block is written once in
  true mm and each copy names it; what is on no layer in it is on layer 0 there, which the format gives to the copy. A layer that is
  hidden is frozen in such a file, since one that is only off still shows what a copy holds on others. In, a block is read once, and again only for a copy that looks
  otherwise or for one so much larger that its curves would be coarse. A block drawn at its site's coordinates is moved near its
  own origin. **Laid out as before** where a copy of ours would not draw the same: a block with words in it, a copy stretched one way, and one that turns or
  scales a pattern of lines, as ours keep their slope and spacing. Both ways of reading are tested against each other line by line; in two
  drawings of a real house every line of 722 and 793 is where it was. A file whose blocks draw more than a million things is refused.
- **Paragraphs** (D2h) come in as one label to a line. A label of several lines keeps to the left and has our spacing, so a
  paragraph in the middle of a room, or one spaced to a form, would shift. The price is that its lines are edited one by one.
- **Free curves:** an ellipse, a stretched circle or arc, and a spline up to the third degree without weights come in and go
  out exactly (F3, 2026-12-23). A spline with weights or of a higher degree comes in as arcs that lie within 0.01 mm of it at
  true size (D2h), and that is told: every command knows arcs, so it can be trimmed, offset and sent on at once.
- **Hatches** (D2h) come in as ours. A solid area keeps its colour and how much shows through it, its own or its layer's: a real plan
  fills whole floors, and our black would bury what lies under them. A pattern keeps the file's own lines, so it
  stays where and as large as it was. Each area with its holes is a hatch of its own. Edges in any order are put end to end, and
  ends up to 1 mm apart are joined; an outline more open than that is left out, and told. A blend of colours becomes one, and told.
- **Dimensions** (D2h) come in as the picture the file keeps of them: lines, arrows and a number. Made ours, one would
  need the same points, style and rounding to say the same number, and a drawing that says another than its author's is worse than one
  that cannot follow. So it is told. Whoever needs a live dimension draws it on the points, which come in exact.
- **Rejected:** refusing free curves, as we first did, since a real plan is full of them; many short lines in their place, which would take
  far more pieces and have no tangent; guessing a missing unit from the drawing's size; the older format of 1992, which every program reads but which cannot say it is in millimetres; writing the
  page alone, at paper size, since whoever measures it would read 24 mm for a frame of 1200.
- **Would reverse:** a consultant's program that refuses the file, or needs true colours (a format of 2004).

## The page's files are written by a module of their own (2026-12-22)

- **Decision:** `files.wasm` (`crates/files-web`, on `book` alone) writes the open sheet as SVG, PDF or DXF from the book's text.
  The pad's and the drafting modules no longer hold those writers. It loads after first paint, so an export works where the
  network has gone since; one that did not come is asked for again at the next export.
- **Why:** the pad's module had 1.1 KB gzip left of its ceiling, and the title block and more letters need room in it. Drawing needs
  no file writer. DXF import by hand reads its file here too (D2j).
- **Also new:** the file panel exports DXF, and says what a file lacks: pictures, text in the hand's font, a dimension kept as lines.
- **Reading** (D2j): the row `import_dxf` takes a file's text, or the drawing already read from it (`dxf::drawing`, as text). The page's
  drafting module is built without the reader (feature `dxf`), as it is without the analysis. Paragraphs and free curves had taken it
  to 399,194 B gzip, over its ceiling of 393,216; now it is 374,070 and the files module 150,833. The price: a 5.5 MB file shows
  in 0.86 s, not 0.54.
- **Sizes, gzip:** pad 261,023 B to 253,302; drafting 382,889 to 375,650; files 123,753, its guard 160 KiB (192 KiB since it
  reads hatches, at 165,141 B: it comes after first paint, and dimensions are still to come).

## A title block is words on the sheet, and its strip is drawn from them (2026-12-22)

- **Decision:** a sheet of paper keeps six words (studio, project, drawn by, number, revision, date), and `book::title` makes
  the strip from them each time as plain lines and labels. The screen, SVG, PDF and DXF draw those like any other.
- **Typed once:** studio, project and drawn by, left empty, are those of the book's first sheet that has them. The drawing's
  title is the sheet's name. Scale (the page's own, or its views', up to three) and paper are read, so they cannot be wrong.
- **Rejected:** a strip of ordinary items. It would be rubbed out by accident, stay behind when the paper changes size, and
  say an old scale. A strip as a block a person draws: later, if one asks; the words stay the same.
- **By hand and by call:** the sheet's settings, and the row `title_block`, whose answer says all the strip then says.
- **Fields:** one is done when it is left. The rows are not built anew under a field or between a press and its release.
- **Cost, gzip:** pad 253,302 B to 257,703 of 262,144; drafting 375,650 to 383,040 of 393,216.

## What a page holds: one drawing, at a scale that fits its detail (V114a, V120, 2026-12-22)

- **Status:** decided by the owner, 2026-12-22. A view of a part is built (P0); the table is kept, and nothing enforces it yet.
- **Decision.** A plan or a section has a page of its own, however many a model or an imported file holds. The scale says what the drawing is for:

| Scale | For |
|---|---|
| 1:500 | the plot and the massing in the town |
| 1:250 | the plot, the site, the ground |
| 1:100, at most 1:50 | plans and sections of a concept, on A4 or A3 |
| 1:25 | a part of the building, such as a kitchen or a stair |
| 1:10 | an assembly |
| 1:5 | a production detail |

- **A view shows a part.** A placed view may keep a box in its figure's own millimetres. Nothing outside is drawn, and what is inside
  stays where it lies when the box changes. The box follows the figure at any scale and turn, and dimensions read through it as before.
- **Clipped, not cut.** The screen, PDF and SVG clip to the box, so a line's dash runs on and nothing of the figure is copied. In DXF the
  view's window is the box; a hatch lies on the paper as lines, so those end at the edge. A window there is never turned by an odd angle: such a view shows
  more at its corners, and the export says so.
- **By hand and by call.** With Place view, a tap places all of a figure; a box dragged from a placed view leaves that part, with all of it shown while one
  drags. The call takes `within`, in the form a measurement gives.
- **Rejected:** splitting a file into figures at import: the model would no longer be one, and a wrong split could not be undone later.
- **Would reverse:** views whose edge is not a box, such as a detail in a circle: then the box becomes an outline.

## A page prints in a look: a ground rule and exceptions by layer or kind (V114b, V121, 2026-12-22)

- **Status:** decided by the owner, 2026-12-22, after research (`lab/research/print-looks`). The record, the call and the settings are built (P1,
  P2), and so are the small helps (P3).
- **Decision.** The project keeps print looks, and a page names the one it uses. A look has a ground rule, black, grey or as drawn, and
  exceptions, one line each: a layer or a kind of layer, and its own colour or a given one. A layer's line beats its kind's, and a kind's beats
  the ground rule. A new page prints in black.
- **Grey** is as light as the colour drawn, but a line is no lighter than reads on white. An area keeps its lightness.
- **A page's DXF** has the colours drawn, as a window has no look in that format; the export says so for each item it touches.
- **An item's own colour** follows the ground rule too, so nothing prints in colour by accident. Weights and dashes stay the layers'.
- **For a person** the page on screen is what prints. One picks a look in the sheet's settings, and touches a thing on the page to say how its
  layer prints: the press goes through a view to the line it shows, and the settings say what decides. A new look begins as the page's own. **For an agent** one command changes a look, as a proposal. It never recolours the drawing.
- **Small helps,** each told and undone in one step: a legend drawn from the exceptions; a warning where two layers told apart by colour alone
  now print the same; looks to start from (permit, fire, planting), which a person can change.
- **As built (P3).** The legend is a switch on the page, drawn like the title block, above it: a row for each layer that is on the page and
  prints otherwise than the rest, its sample on that layer, so it cannot say anything else than what prints. A look to start from finds
  its layers by words of their names, in the lettering's languages; a call says which it found none for. It makes no layer.
- **One way in.** The settings change a look by the row `print_look` (`{"do": "row"}`), as an agent does, so its rules are in the
  drafting module alone. Pad, gzip: 281,300 B to 285,615, not 290,350.
- **Why:** where a colour stands for a pen, it cannot also say what a thing is, and the table that explains it lies outside the file. Rules
  by any criterion need an order that few can follow. Permit rules give colours by meaning: new, existing, taken down, or by material.
- **Rejected:** a table from colour to pen; rules by any criterion; a style language; looks set on single items.
- **Would reverse:** looks that must change weights, or a state such as new and existing that no layer holds.

## A level mark and a leader are dimensions with one point (F4, 2026-12-23)

- **Chosen:** two more kinds of the dimension's one body. A level mark has the point it is about, a zero and the place it stands at;
  a leader has its arrow's end and the place of its words. Both keep their point on its curve, are read through a placed view,
  followed by the writer, typed, painted and written to every file by the dimension's own code.
- **The number:** the height of the point in the figure's own coordinates, in metres to the millimetre with its sign, `±0.000` at
  the zero. It is measured again whenever the figure, the view or the mark changes. The zero is the figure's origin, or a point of a
  curve picked first (Tab, or `zero` in a call), which must be on a curve so that it stays there. A page has no zero of its own:
  a height picked there, off every view, is refused, or typed.
- **The look:** an open triangle whose tip is on the level, the number over a line on top of it, on the side away from the point. A
  leader's words stand upright over a line, whichever way the drawing was turned (after ISO 128-22). When its curve is gone, a
  height says UNRESOLVED as a dimension does; a leader keeps its words, which are still true.
- **In files:** they leave as a dimension does, as lines, arrow and words. A file's leaders come in the same way and say that they no
  longer follow. One that ends in a block says that the block is not there.
- **Why not:** a body of their own (the following, the views, the typing and the files a second time); a height typed as text (it
  goes stale in silence).
- **Would reverse:** a leader with several arrows or with words in several lines; a national level sign (a second look, not a kind).

## Ludwig 2D goes the shortest way to an issued drawing (V8–V10, 2026-12-15)

- **Status:** accepted by the owner (Q-B, Q-C, Q-D of the plan review).
- **Decision:**
  - After the arrangement (M8) comes boundary and area (M11), dimensions (M12), lettering (M13), the issued page
    (M14) and the 2D acceptance; offset (M9) and array (M10) follow it.
  - Drawing text is our own single-stroke lettering after ISO 3098 type B, made of `plane` segments and arcs: an
    exact vector on screen, in SVG and in PDF, with no font file or font reader (PLANE D4).
  - A dimension takes the current pen, like any mark.
- **Rejected:** keeping PLANE's numeric order (offset and array are not on the way to the acceptance); an outline
  face through a font reader (a dependency or about 600 lines of our own, and curves to convert); a fixed fine line
  for dimensions (the owner's choice).
- **Would reverse:** an owner request for a typeface on drawings; a dimension style setting in the display record.
- **Built (D1, 2026-12-22):** a label is a note that is lettered (`Note::lettered`), so typing, moving, cutting and undo are
  the note's own; its box is reckoned from the lettering, never from what a client measured. Text in a drawing mode and
  the call `text` make labels; Sketch keeps the hand's font. By hand a character the lettering lacks keeps the whole
  label in the hand's font, and the person is told, since losing typed text is worse; a call is refused. A figure's label
  stays on the figure, as text has one height and a figure shows at several scales.
- **Five languages (D1c, 2026-12-22):** the lettering writes Greek, German, French, Italian and Spanish, with their quotes, dashes
  and signs. An accent is a mark set on the letter's own strokes, in the 4d that the standard keeps for it above a small letter or
  a capital; a Greek capital that looks like a Latin one is that one. The shapes are ours. The pad grew by 2,810 B gzip
  to 260,513 of 262,144: a stroke keeps its points in whole sixteenths of the grid, which made room for them.
