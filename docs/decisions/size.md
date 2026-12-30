# Decisions: how big the pages' modules may grow

Oldest first. The guards themselves stand in `tools/pad-check/common.mjs`.

## Ludwig Pad's module budget (V28, 2026-12-16)

- **Module budget (V28, 2026-12-16):** size is not a goal, speed is. The input gate (p99 under 1 ms) and the load gate (1.5 s)
  bind. The size ceilings only guard against unusual growth: pad 256 KiB gzip and 768 KiB raw, drafting 384 KiB, analysis
  64 KiB. Raise a guard when a feature needs it and the gates still pass, with a line here; no size pass is planned
  (`lab/research/pad-size/README.md`, "P1"). Sizes are measured at gzip level 9 with the system zlib (`tools/gzip.mjs`),
  because Node's own gave 1.6 KB more on CI than on a Mac for the same build.
- **Raised (V117, 2026-12-22):** the pad's gzip guard goes from 256 to 288 KiB, for layers in the book (265,822 B, 4.3 KB more), then
  blocks and families. After families a size pass, and the guard comes down to what is measured.
- **Raised (V122, 2026-12-22):** the drafting module's guard goes from 384 to 448 KiB. A view of part of a figure took it to 396,362 B, 3.8 KB more,
  with nothing wasteful found to cut; blocks, groups and families follow. It comes down with the pad's, after families.
- **Raised (R5, 2026-12-22):** the pad's guards go from 288 to 304 KiB gzip and from 768 to 800 KiB raw, the file writer's from 192 to 200 KiB.
  The pad draws what Ludwig drew, so it derives a copy at its own values too (304,648 B; 9 KB of it saved by writing lengths with the
  book's own number writer). The size pass comes right after families.
- **Raised (R5, 2026-12-22):** the drafting module's guard goes from 448 to 464 KiB: naming a value, types and a copy's values by hand and by
  call took it from 451,166 to about 462,000 B. The next step is the size pass, which sets it and the pad's down to what is measured.
- **The size pass after families (V117, V122, 2026-12-22):** lists are read from JSON in a plain loop, a field is matched arm by arm, a box
  takes its points in shared code, and words are split without the table of all letters. Pad 305,575 to 300,387 B, drafting 461,620 to 452,806 B,
  files 199,589 to 194,899 B, solid 182,292 to 178,283 B. The guards come down: pad 296 KiB gzip and 776 KiB raw, drafting 448 KiB, files 192 KiB.
- **Raised (S2, 2026-12-23):** the solid module's guard goes from 192 to 208 KiB: joining and cutting bodies took it from 178,283 to 201,913 B,
  after lists by number in place of maps took 10 KB off. It loads with 3D only.
- **Raised (M1, 2026-12-23):** modes of one's own took the pad from 302,979 to 307,526 B and the drafting module from 457,993 to 462,736 B: the
  list and its JSON, in both modules. The guards go to 304 KiB gzip and 800 KiB raw for the pad and 456 KiB for the drafting module.
- **Raised (K2c, 2026-12-23):** parts made with others took the solid module from 208,784 to 216,897 B and the drafting module from 462,736 to
  467,022 B. The guards go to 216 and 464 KiB. Both load after the first paint of the pad, which grew by 1 KB and keeps its guard.
- **Raised (K2f and K2e, 2026-12-23):** splitting a part and saying what it is took the drafting module from 467,234 to 474,633 B, the solid
  module from 216,908 to 221,086 B and the files module, which reads and writes the same record, from 195,883 to 196,785 B. Numbers in a sentence are written by the book's own writer: the standard one would have cost 9 KB.
- **Raised (K4, 2026-12-23):** bodies seen from a side took the solid module from 223,870 to 235,515 B, and the elevations the engine
  makes of them to 242,892 B. No new dependency: 25 KB of the raw code is the views' own.
- **Raised (K2g, 2026-12-23):** a page's list of parts, which the pad shows too, took it from 310,429 to 316,223 B and the drafting module from
  480,688 to 487,151 B. Drafting's guard goes to 512 KiB (F2: 490,560 to 513,063 B). Two calls of the standard library cost more than the list
  before they went: `to_lowercase` brings the case table of all scripts (8 KB), and `trim_end_matches` with a text a general search (5 KB).
- **Raised (K3b, 2026-12-23):** turned faces took the solid module from 243,752 to 255,558 B. The guard goes to 272 KiB. It loads with 3D only.
- **Raised (V28, 2026-12-24):** the pad's guards go from 940 to 1,024 KiB raw and from 360 to 392 KiB gzip. The right click that starts a tool again
  with its colour took it to 962,757 B raw and 366,388 B gzip. Input p99 0.40 ms and a load of 93 ms, both far inside their gates. Raw to 1,032 KiB (SC4), then 1,040 (O11: 1,055,225 to 1,056,478 B, and CI's build is 750 B larger).
- **The pad alone is built without Ludwig's commands (G4, 2026-12-24):** calls, layers, print looks and the search by everyday words had taken it over
  its guards. The feature `ludwig` of `ludwig-sketchbook` leaves them out: 1,060,137 to 1,037,395 B raw, 401,936 to 393,828 B gzip.
- **Raised (G4, 2026-12-24):** every change by hand and by a program, solids laid in many places and several rows in one call took the drafting
  module to 675,219 B gzip. The guard goes from 648 to 688 KiB. To 704 KiB on 2026-12-24, at 709,337 B: solids
  are moved, copied and turned (OC10a). To 712 KiB on 2026-12-25, at 725,616 B: the zoom keys (OC5) and one place
  of a solid taken alone (OC18a).
- **Raised (V185, 2026-12-24):** the size wheel that takes every size leaves the pad at 1,059,768 B raw and 402,135 B gzip. The guard goes from 392 to
  394 KiB gzip.
- **Raised (OC18b, 2026-12-25):** places taken in a 3D view. The drafting module comes to 730,365 B gzip and its guard goes from 712 to 720 KiB;
  the solid module, which says what lies under the pointer, to 403,554 B and from 392 to 400 KiB; the pad, whose tools can now show
  something in the model, to 403,610 B and from 394 to 395 KiB.
- **Raised (OC18c, 2026-12-25):** a place held to one line, upright, along x or along y, took the pad from 403,972 to 404,626 B gzip, 146 B
  over its guard, which goes from 395 to 397 KiB. Its raw guard goes from 1,040 to 1,048 KiB (1,065,777 B).
  R, a reference for Rotate and Scale, takes the drafting module from 734,360 to 737,463 B gzip and its guard from 720 to 728 KiB.
- **Raised (V225, 2026-12-25):** undo that takes back one point of what is being drawn took the pad to 1,073,354 B raw in GitHub's build, 202 B over
  its guard (1,072,948 B on a Mac), which goes from 1,048 to 1,052 KiB. Gzip stays under its own at 407,714 B; there input p99 is 0.48 ms and
  the load 137 ms.
- **Raised (V226, 2026-12-25):** every command works on what was selected before it, or says why not: the drafting module goes from 737,463 to
  752,305 B gzip, most of it new behaviour of 11 commands. What is locked never keeps the rest from changing: 753,940 B, and the pad from
  408,120 to 409,287 B gzip and from 1,073,145 to 1,076,226 B raw. The guards go to 744 KiB for the drafting module, and to 402 KiB gzip and
  1,056 KiB raw for the pad.
- **Raised (A2, 2026-12-25):** Send to back, words from elsewhere that run a command, and an answer that names the layer commands take the pad from
  411,168 to 411,729 B gzip and from 1,080,678 to 1,083,674 B raw. Its guards go to 404 KiB gzip and 1,064 KiB raw.
- **Raised (V228, 2026-12-25):** the building's grid, a record of the book with its edits, takes the pad from 411,729 to 414,055 B gzip and from
  1,083,674 to 1,093,669 B raw; its guards go to 408 KiB and 1,072 KiB. The call takes the drafting module from 777,279 to 784,936 B, and its guard to
  776 KiB. Read with the standard library's number reader the steps had cost 14.8 KB more; `json::from_str` is there already.
- **Measured (V228, 2026-12-25):** the grid as it is drawn takes the pad to 1,097,148 B raw and 416,014 B gzip, 580 B under its raw guard. Sine and
  cosine come from `ludwig_math`: the standard library's were 8 KB more.
- **Raised (V228, 2026-12-25):** what stands on a line goes along: the drafting module from 791,817 to 796,989 B, and its guard to 784 KiB. A set of
  borrowed names built in one go had cost 6 KB of sorting code; a plain list does for the few solids that shape others.
- **Raised (LC2, 2026-12-25):** an answer tells each solid it makes or changes by volume, box and pieces: the drafting module from 802,769 to
  803,661 B gzip, its guard to 792 KiB; the list in a proposal takes the pad from 1,097,711 to 1,097,800 B raw, 72 B over, its raw guard to 1,080 KiB.
- **The grid's own look** (G6, 12-25): the pad from 416,216 to 417,457 B gzip, 335 B under its guard, which goes to 412 KiB, as GitHub's build is a little larger
  than a Mac's; the drawing module from 803,661 to 806,473 B gzip.
- **A dash with lengths of its own** (V240, 12-25): the pad from 419,799 to 422,020 B gzip, 132 B over its guard, which goes to 416 KiB; every page
  paints such a line. A `trim_end_matches` by a text had brought 5 KB more, the search of whole texts: `strip_suffix` does without.
- **Left as it is:** the pad holds the changes only Ludwig makes (5.7 KB), as leaving them out would split one document's rules in two.
- **Raised (T9, 2026-12-25):** the 3D module reads a book's lines too, and those have a dash with lengths of its own: to 410,160 B, from
  400 to 408 KiB. No other code grew.
- **Checks on solids** (LC4, 12-25): the drafting module from 853,876 to 856,195 B gzip and the 3D module from 410,400 to 412,789 B, both within their
  guards; the pad alone reads only lengths and stays as it was.
- **Raised (G8b, 2026-12-25):** a floor that is made higher takes along what stands on it, and the grid's window lists the floors: the drafting
  module from 832,559 to 840,369 B gzip, from 816 to 824 KiB. By function it is the new rule and its window; no code of the standard library came in.
- **Raised (G8, 2026-12-25):** several grids, each by its name in the call, the window and the hand: from 840,369 to 844,502 B gzip, from 824 to 832 KiB.
  The grid's call grew most, by 1.2 KB before compression; no large piece of a library came in.
- **Raised (G10, 2026-12-25):** Restore, for a grid and a copy of a block: from 846,075 to 853,497 B gzip, from 832 to 840 KiB. Two numbers written
  with `{:.0}` had brought 9 KB more, the library's writing of decimals: whole numbers do without.
- **Raised (OC15b and OC15c, 2026-12-25):** arrays with a rise and stairs, which gain and lose steps when a level moves, take the drafting module
  from 857,587 to 865,676 B gzip, and its guard goes from 840 to 856 KiB. It loads after the first paint; the pad grew by 73 B.
- **Raised (OC15d, 2026-12-25):** Sweep, an outline carried along a path: the 3D module from 413,433 to 424,200 B gzip, from 408 to 420 KiB; the pad,
  which reads and writes such a part, from 424,643 to 425,996 B, from 416 to 420 KiB; the drafting module to 873,486 B, within its guard;
  the files module, which reads such a part too, to 336,125 B, from 328 to 332 KiB.
- **Raised (DS3, 2026-12-25):** the windows of the grid and of the layers, where several lines or layers change in one step and a layer fades or lies
  in a system: the drafting module from 873,486 to 881,528 B gzip, from 856 to 864 KiB. Cutting a name by its bytes had brought in a table of
  characters from the library: `get` does without.
- **Words joined by one helper** (DS4, 2026-12-25): the library's `join` stood in the pad twice, once for borrowed and once for owned words, at 1,083 B
  each. `card::joined` does it in 280 B: the pad from 1,122,518 to 1,120,326 B raw, where it was 214 B over its guard. The guard stays.
- **Raised (DS6, 2026-12-25):** the grid on the drawing, its lines chosen, dragged, typed and moved by an arrow key in 2D and 3D: the drafting module
  from 881,528 to 902,709 B gzip with the command line's step before it, from 864 to 884 KiB. The pad keeps its guard with 5 B to spare
  (1,122,299 of 1,122,304 raw), so whatever comes next there makes room first.
- **Commands that the plain pad does not read** (DS5, 2026-12-26): five commands of Ludwig's windows are refused by their name before their words are
  read: the pad from 1,122,514 to 1,121,446 B raw, where it was 210 B over its guard. The guard stays.
- **Raised (DS11, 2026-12-26):** a command names what it shows in 3D (what goes where, from where, how far, along which axis) and the page draws it, and
  a move says how far it went: the drafting module from 904,434 to 905,638 B gzip, from 884 to 888 KiB. Kept behind one pointer, the pad needs 1,121,172 B
  raw for it, 274 B less than before.
- **Raised (OC15c2, 2026-12-26):** a stair in two flights with a landing or winders, by hand, by call and when a level moves: the drafting module from
  905,888 to 913,505 B gzip, from 888 to 896 KiB. It loads after the first paint.
- **Raised (OC15e a, 2026-12-26):** a face that rises as it turns, its edges, checks, measures and triangles: the 3D module from 425,276 to 437,317 B
  gzip, from 420 to 432 KiB. It loads when 3D is first opened. The command that makes such a shape is not in it yet.
- **Raised (OC15e b, 2026-12-26):** the cut of such a face, and of a ring, by any plane: the 3D module from 437,317 to 444,717 B gzip, from 432 to
  448 KiB. The guard leaves room for the views of such a face, which come next.
- **Raised (OC15f, 2026-12-26):** Spiral, by hand and by call: the drafting module from 914,697 to 918,592 B gzip, from 896 to 900 KiB. It loads after
  the first paint.
- **Raised (X24, 2026-12-27):** the views of round parts ask no curve twice, and a proposal waits for no view: the 3D module from 458,412 to 459,440 B
  gzip, from 448 to 452 KiB, and the pad from 1,122,239 to 1,122,625 B raw, from 1,096 to 1,100 KiB.
- **The pad's own module is gone (ON10, 2026-12-27),** and with it the feature `ludwig` (G4 above) and the pad's two guards: only the checks ran it.
  The pen's times are now taken on `drafting.wasm`, which the page loads.
- **Raised (agents, 2026-12-27):** a sketch laid by a program, the pen of a drawing that is not open, a sheet's picture in part and a person's early
  answer: the drafting module from 931,506 to 933,892 B gzip, from 912 to 916 KiB. It loads after the first paint.
- **Raised (the owner, V336, 2026-12-28):** the drafting module's guard goes from 916 to 960 KiB, ahead of the commands in 3D (PLAN, group 1): 1,111 bytes
  were left. It loads after the first paint.
- **Building types (V358, 2026-12-29)** bring the files module from 339,817 to 340,974 B gzip as it reads
  the project's types and the references on its parts. Its guard rises from 332 to 336 KiB. It loads after first paint.
- **Raised (1.7 and 1.8, 2026-12-29):** Move drawing, a solid's sizes in Properties and Measure bring the drafting module from 971,048 to
  982,330 B gzip, 710 bytes under its guard, which goes from 960 to 1,024 KiB ahead of the rest of the plan. It loads after the first paint, and
  the times to load and to answer the hand stay the gates (V28).
- **Raised (5.2, 2026-12-29):** pages issued as one file bring the files module from 340,974 to 363,767 B gzip: it compares each view with a new cut
  and writes the lists with their parts into the receipt. Its guard rises from 336 to 360 KiB. It loads when a file is first written or read.
- **Raised (6.3, 2026-12-29):** a part that is lofted or goes along a way in space brings the files module from 363,767 to 371,404 B gzip: it reads
  those records and tells how far such a part reaches, as it does for every other. Its guard rises from 360 to 376 KiB. It loads when a file is
  first written or read.
- **Raised (1.3a, 2026-12-30):** a solid scaled along each axis, and one end of solids stretched, bring the drafting module from 1,024,662 to 1,058,395 B
  gzip: about 40 KB of new code before packing, no function of it over 9 KB. Its guard rises from 1,024 to 1,056 KiB. The times to load and to
  answer the hand stay the gates (V28).
