# Decisions: ART

Light, print, type, laser and paint: the tools of the Art mode and what they are made of. The index is
[DECISIONS.md](../DECISIONS.md).

## ART is a third kernel in a module of its own (V131, V135, 2026-12-23)

- **Status:** decided by the owner, 2026-12-23. It comes after both kernels are finished (PLAN, group 8).
- **Decision.** What paint does is a crate of its own, `paint`, in a module that loads on the first use, as solids do. It uses the same
  book, commands, papers, inks and undo, and no code is written twice. Its mathematics is ours, in Rust, from the published
  physics: contact with the paper's tooth, spray by distance and angle, a tuft of bristles, water in paper, pigments in layers.
- **Two sorts of tool.** Stencil, collage, neon, LEDs, type, screen print and laser are exact shapes with a look, and need the 2D kernel
  only. Chalk, spray, brush and wash need a surface of small tiles that holds pigment and water. The first sort comes first.
- **The mode (A1, 2026-12-23).** Art is a profile of the command table like the others: the media and the eraser are Sketch's own groups,
  the shapes and the construction line are Ludwig's exact ones. The pad offers it; Ludwig opens the pad. A tool that two modes list
  under different keys has one key in a mode of one's own, the first that lists it.
- **Paper (A2, 2026-12-23).** A piece of a collage is a hatch whose fill is paper: the outline is exact and kept, with what the paper is
  made of and which of its edges are torn; its colour is the pen's. So it moves, turns, prints and undoes as any hatch. The tear, its
  bare fibres, the grain and the shadow are derived. A tear strays by a field of the place alone, so two halves of one sheet fit, and a
  piece cut again keeps its old tear. Rejected: a kind of item of its own (each painter, file and tool would learn it).
  The cut is the 2D kernel's (`plane::snip`): one rule for a line across, in and out, or round. The largest piece stays the item and
  the others lie right above it. Only the uppermost paper is cut, as a hand would hold it. Drafting's guard goes to 560 KiB (550,923 to
  568,679 B gzip): the two tools, the cut and the look, with no part of it larger than 8 KB.
- **Light (A3, 2026-12-23).** A light is of the pen, as a dash is: what is lit stays an exact line, or a label in the lettering, and a
  copy, a cut and "match properties" keep it. The light on the wall is the sum over a long tube, or over a lamp, in closed form; a tube's
  very ends are drawn a little too bright. It is painted as 24 strokes over each other, so every painter and file has it with no mark
  of its own kind. Rejected: a blur by the page (print and files would lack it); an item of its own kind. The pad's guard goes to 352 KiB
  (940 KiB raw), drafting's to 576 (349,553 to 351,849 and 568,679 to 573,850 B gzip).
- **Type (A4, 2026-12-23).** What is typed is a label with one more word in its record. Its letters are the lettering's own strokes with a type
  bar's feet, one cell to each. A key sits askew the same way each time; strike and ribbon follow from the letter's place, never from chance, so
  a page looks the same everywhere. It is painted as at most 15 marks of plain pieces; a DXF gets the words. On paper a machine has one size whatever the zoom.
  The page's field gives only the cursor while the pad strikes the letters. Rejected: a font file (not ours, and even). Pad 351,849 to
  358,178 B gzip, drafting 573,850 to 580,483, files 237,377 to 241,793; no guard moves.
- **Screen print (A5, 2026-12-23).** A print is a hatch whose fill is ink through a screen: the stencil stays exact, and it moves, cuts and
  undoes as a hatch. One mark more, for every painter, says that what follows multiplies with what lies under it; on dark paper inks cover, as
  light ones there do. A whole ink lies up to 0.4 mm out of place, by its colour alone. A tone is dots, at most three quarters of the paper so
  that none is laid twice. Its rows are found from where the outline crosses them: a stencil of 2,000 corners took 170 ms and takes 0.15.
  Rejected: a real mix of inks over each other (A12's pigments); dots kept in the record. The pad's guard goes to 360 KiB, the files' to 248:
  pad 358,178 to 362,702 B gzip, drafting 580,483 to 588,752, files 241,793 to 246,175.
- **Laser (A6, 2026-12-23).** The job is a word of the pen, as a light is: the line stays exact and what is burnt is a look. No watts and no
  speed, which differ with every machine and wood; how deep an engraving goes is the pen's size. The machine's file is an ordinary drawing of
  the jobs written by the DXF writer we have: a layer a job, engraved first and cut last, the innermost cut first so that no part is loose
  while it is worked on. An outline is cut half a beam outside, a hole half a beam inside; an open cut runs on its line and is told.
  Collage, print and laser share one key, or Art's keys need a second column. Rejected: a file of machine steps (each maker has its own).
  Guards: drafting 592 KiB (588,752 to 595,575 B gzip), files 304 (246,175 to 297,961: the exact offset; it loads with the first file). Pad 364,544.
- **Measured (A7, 2026-12-23): paint is worked out in Rust, on the processor.** A wet patch of 512 × 512 cells, all wet, with water and three
  pigments, takes 2.50 ms a step with vector instructions (5.65 without) and 1.82 ms to colour; 1024 × 1024 takes 11.1 and 7.7. Four steps
  and the colour make 12 ms of the 16.7 a frame has. So a wash may be 128 mm wide with water cells of 0.25 mm, and the graphics chip is not
  needed. Water and pigment are whole numbers: none is made or lost, and native, wasm and vector builds give the same bits. One computer
  was measured, under Node, with no browser and no phone, and the builds we ship have no vector instructions yet: without them the four
  steps take 22.6 ms, so A11 turns them on or takes a smaller patch. Not yet as nature: the dark rim of a dried wash does not come by itself (A11).
- **Rejected:** a program apart (its papers, undo and files would be built again); paint as very many lines (no water, no depth).
- **Would reverse:** the speed test failing on both ways.

## Paint is worked out from the strokes; the document never holds pixels (A8, 2026-12-23)

- **Status:** agent choice, within "ART is a third kernel in a module of its own". The look waits for the owner's eye on a swatch.
- **Decision.** A stroke of chalk is a stroke like any other in the book: its samples, its kind, its size, its colour. What lies on the
  paper is worked out from the strokes in their order, by the crate `paint`, and is a cache. So undo, copies, two people's changes and
  the file need nothing new, and an old drawing can be painted finer some day.
- **What that asks.** The same bits everywhere: whole numbers, and of the others only the four operations and the square root. A test
  pins them, natively and on wasm.
- **The surface.** Cells of 0.125 mm, as fine as the finest grain of our papers, in tiles of 64 made only where paint lands. A cell has the
  paper's height, the amount of pigment and its colour.
- **The stick.** It sinks until the heights over its level carry the hand's force. A light hand marks the peaks, a firm one the hollows,
  and what full peaks do not take is rubbed into the hollows. Nothing else says how chalk looks. Chalk, pastel and charcoal differ in seven numbers.
- **Rejected:** tiles kept in the book (large, and two versions of a tile cannot be merged); a picture of chalk laid along the stroke (no second
  pass, no pressure, no mixing); the grain worked out in the page's shader (it could not know what already lies there).
- **Would reverse:** a drawing whose paint takes longer to work out than to load. Then tiles are kept beside the book, never in it.

**2026-12-23, the owner (V142):** the exact Art tools stay in the drafting module.
