# Decisions: what loads, is worked out and is painted when

Ludwig has to stay fast while it grows. Limits hold that, and four rules lead to it.
The index is [DECISIONS.md](../DECISIONS.md). Sizes: [size.md](size.md).

## Once, in sight, what changed, and then elsewhere (10.1, V565 to V567, 2027-01-02)

- **Decision.** In this order:
  1. What follows from the book is worked out once and kept until the book changes (`sketchbook/pad/once.rs`). A test build works it out each time and compares.
  2. What is in sight comes first, in the frame of the hand. All else waits until the hand rests, in slices under 50 ms, and is dropped when it is outdated.
     While 3D is in hand, a drawing is in sight only if it lies beside it; the sheet in hand follows as 3D is left.
  3. Only what changed goes from the session to the solids, to the screen and to the file.
  4. Only then work goes to a thread of its own: after the first three there may be none left for it.
- **The limits**, held by `tools/pad-check/speed.mjs` on Villa Vergon (391 parts, 15,875 lines), with what holds today beside the goal. Today's may only fall:
  a frame while the hand turns, pans or zooms 17 ms; the window held after a change 50 ms; a drawing opened in 150 ms; 3D checked in 1.5 s.
- **Evidence.** Ludwig's engine was not what made one wait. Three times it was something that had not changed, done again: the rows of a list, for each frame (50 ms);
  the whole model written as text to see that it was the same, after each line (74 ms); the shade on the ground, after each line on a flat drawing (up to 230 ms).
- **What the solids are made from has a sign** (`Book::made_from`): the id, version and nonce of each record in it. Where it is the same the solids, their cuts and
  their shade stay as they are. The solids' module counts how often it read another model, as a call that is only tried leaves one there.
- **What takes long is done ahead, a little at a time**: the solids before their module counts as here (`Host::grow`), and the drawings cut from them once 3D shows
  them (`Host::ahead`). What asks for all of it finds it ready, so nothing else knows of it. Until the solids are there a part is noted as not tried yet, as it was before.
- **A drawing too heavy for one go comes in several (10.2).** An engine is told how much work it may do (`math/effort.rs`), counted in boxes held against
  each other and not in time, so every machine stops at the same place and the lines are the same bits. What it found stays with the view (`seen/scene.rs`); asked again, it goes
  on there. The press that opens a drawing is one go, and the page asks for the next ones between two hands (`behind.js`). Until the last one the drawing stands as it was last
  seen: half the lines of a house say something false. The villa's heaviest sheet held a phone for 1 s at its first look, 0.3 now. Rejected: a clock, which stops elsewhere each time; the lines as they are found, for that reason; a worker first (10.4).
- **Only what changed travels (10.3).** Each side says what it has by a sign, and the session sends the records that are new to the other (`book/least/travel.rs`); where the
  two signs disagree, all of it. A book that is only tried is never what the next message is told against. The lines of the views come back as numbers and not as text
  (`section/sent.rs`), and one view is brought up in a go. A wall of the villa moved with four views open held the window for 101 to 120 ms, and now 51 to 77: a frame of 3D some 60,
  a view 50 to 65, the save 55 (10.5). What belongs to a sketch alone, as the layer of its background, is no part of the sign.
- **A machine that is too slow for the fine picture is left in peace** (`settle3d.js`). Without a graphics card each of the 64 paintings of the villa takes 4 s, and for minutes the
  page answered nobody. Now none is begun where one spot of the sky takes half of its room, or after two paintings of over 0.3 s. There a line beside 3D held the window for 17 s, and now 55 ms.
- **A picture is as fine as an eye sees (10.8, V576).** What bends both ways was cut to 0.05 mm whatever its size: the crowns of nine trees were 1.57 of the 1.63 million
  triangles of the villa, painted in each frame and for each spot of the sky, and the browser of a phone gave up. They lie within 1/1500 of the radius now
  (`Body::looked_at`), some 7,000 for a ball of any size. What is measured is as exact as before. 3D has two px to a point at most, where a phone has three. On a screen of
  a phone at half this computer's speed the villa stands after 2.6 s, 16.5 before; its surfaces take 6 MB of the graphics, 85 before.
- **A phone paints less, not worse (10.8, V581, `tools/pad-check/pocket.mjs`).** What a light sees is kept in 16 bits of depth and not 24, for every machine: no px differs by more
  than 4 of 256. Under a finger a still picture is the sum of 16 and not 64, and what the sun sees is 2,048 wide on a phone: its tones differ by 5 of 256 in one px of a hundred, and its shadows
  end a px elsewhere. Textures 121 → 57 MB, triangles after a turn 101 → 25 million. Rejected: the shade of the sky as the moving picture has it, which is off in three times as many px.
- **What the first look does not need comes after it (10.9, `tools/pad-check/again.mjs`).** A module comes when something first asks for it, or once all in sight stands, so
  that it works where the network has gone since. The session takes a `.mies` file apart itself (`book/file/message.rs`): the module for files, 509 KiB, came only to read a text
  out of a zip. The public page's scripts go without the lines that are only a comment, 461 → 377 KiB.
- **The public page keeps itself in the browser's store** (`tools/keep.js`): a second visit asks for the page alone, and it opens without a network. The page itself comes from
  the network first, for three seconds, so a new build is seen at once; a module that is the same in two builds is not fetched again, as its address says what is in it.
  Rejected: the kept page first and the new one at the next visit, which shows an old build to whoever tries the new one; icons of fewer points, 15 KiB for a change of all pictures.
- **A cost is fair where one would see, measure or later miss what it pays for.** All else is waste and goes, whatever its size. So measuring, the points and times of a stroke and the sharpness of a picture stay.
- **The graphics are timed a few times and then no more.** To time them the page has to wait for them.
- **Measured** before and after, on a Mac with a graphics card: the villa turned 50 → 17 ms a frame; its largest plan opened 600 → 182 ms; its solids all checked 5 → 2 s after the address; a line with one view 150 → 56 ms,
  with four 267 → 56; undo with four 217 → 53. Of what is left of a line nearly all is the save, which writes the whole book (10.5).
- **Rejected:** memory shared between threads, which needs headers that the public page cannot send; simpler solids far away, as the villa turns at 60 frames without.
- **What would change it:** a model of some 5,000 parts where a single view takes over 50 ms to work out.

| When | What is there | What joins it |
|---|---|---|
| Before the first paint | the page, the drafting module, the sheet in hand | settings, dark (2.9, 2.12) |
| Right after it, in sight | the solids in 3D, or the open views | two options beside each other (8.2) |
| When first asked for | files, chalk and paint, analysis | materials made from words (4.20), stamps (5.10), sets to plot (5.2), making |
| In the frame of the hand | snap, preview, pick, a view that moves | the window at the pointer (2.63), folders (2.60), hide and lock (2.62): they read lists that are kept |
| When the hand rests | other drawings, the fine shade, small pictures, the save | the rendered look (4.15), weather (4.24), a diagnosis (3.6) |
| When asked, with a way to stop | export, print, film | other file formats, tool paths |
