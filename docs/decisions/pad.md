# Decisions: Pad tools, instruments and interaction

How the Pad's tools, instruments and keys behave in the hand. The index is [DECISIONS.md](../DECISIONS.md).

## The command line forgives, and its window keeps still (V322, 2026-12-28)

- **Found:** the owner felt it slower than two classic programs. A letter is on the screen 15.5 ms after its key in an empty drawing and
  18.2 ms in the steel house, a command 16 to 22 ms (medians, a test browser of 1600 by 1000). What one felt was the window: each key
  rolled it to another height, seven heights for `line` and Enter, 128 to 195 ms a time. And what those programs read was refused: `3m`,
  `1000/3`, a pasted `line 0,0 3000,0`; Tab threw one out of the word.
- **Decision:** what is typed is answered in the next picture, at a place that stays: the window opens at once, only grows while a word is
  typed, and folds when the sheet is pressed. After the change it is still 15 to 48 ms after a key, at one height or two.
- **Lengths** are read by one reader (`measure::worked_out`): a number, a unit, a sum. It moves the decimal point instead of multiplying, so
  `1.005m` is 1005 to the bit. A setting that is no length refuses a unit (`Step::Bare`).
- **Several words** are split only where a number stands among them: a pasted sentence starts nothing.
- **Kept different on purpose:** one key without Enter while the line is shut; a word starts another command inside one; `500,200` counts from
  the sheet's zero.
- **Rejected:** a shorter rolling, which still moves what is read; a window always at full height, which covers the drawing.
- **Would reverse:** what is typed shown at the pointer, which would leave the window for the log.

## In Sketch a mark never lands on a drawing (V267, V274, V278, ON5, 2026-12-27)

- **Status:** accepted by the owner in words, and merged after their first test (2026-12-27).
- **Decision:**
  - One just draws. The first mark in Sketch lays a sketch over the drawing or page in hand, or takes up the topmost unlocked one that lies
    there; the next marks go on with it (`pad/sketch.rs`). Back in 2D the drawing under it is in hand.
  - A new sketch leaves a margin of 5 % of the window's shorter side all round (V284) and hides half of what is under it. The drawing itself stays as it is.
  - The first mark and its sketch are one step. A sketch that nothing came onto goes when it is left, and is no step either.
  - A hatch on a sketch finds the closed shapes of what shows under it too. What changes a mark that is there works where that lies.
- **Why:** the owner's direction: nothing to set up before a line, and no drawing changed by a pencil.
- **Not changed:** a file without a veil keeps the 45 % it always had. In the pad, a program of its own later, a mark lies on the sheet in hand.
- **Would reverse it:** people who look for their pencil lines on the drawing itself.
- **Tests:** `crates/drafting/tests/drafting/sketching.rs`, `tools/pad-check/modes.mjs`.

## One window lists the sketches, the drawings and the layers (V268, V274, V276, ON3, 2026-12-27)

- **Status:** accepted by the owner in words, and merged after their first test (2026-12-27).
- **Decision:**
  - One key and one window (`lists.js`) take the place of three keys: the list of sheets, the layers and the grid. Three large signs at its foot
    choose the list, the chosen one with an outline as a key has it.
  - A mode only decides which list shows first: Sketch the sketches, 2D the drawings, 3D the layers. What a person chose stays for that mode.
  - A sketch keeps all its settings in its row, as it had on the pad, and the share of a screen stands with them. A drawing's row is its name,
    eye, lock and Edit; its opacity and its place in the stack are under Edit. Blocks and sheets are listed under the drawings.
  - **The words** (V268, V402, 2026-12-31): a person reads project, drawing, sketch, and sheet for the paper that drawings are issued on. "Page"
    is gone. The file and the agents' fields keep `sheet` and `figure`, as renaming them would break kept books and calls for no gain.
  - The grid is a row among the layers, for its lines lie on one. The row opens the grid's window beside this one.
  - A drawing that is pressed comes to the view, from 3D as well.
- **Why:** the owner's direction, and the corner: with four keys at the foot the switch of the modes stands at the same place in every mode, down to
  a screen 780 px high.
- **Rejected:** the signs over the list (they moved up and down with its length, under the pointer).
- **Would reverse it:** a person who needs the layers and the drawings in sight at once.
- **Tests:** `tools/pad-check/model.mjs`, `layers.mjs`, `grid.mjs`.

## G6, one answer to what lies inside: its receipt (V155, 2026-12-24)

- **Done:** `plane/src/nest.rs` says how one closed outline lies to another, for lines, arcs and free curves: out, inside (touching or
  not) or the same. The inner outline is cut where it meets the outer one, and one point of each run tells its side. Hatch, cut
  paper, Extrude and Revolve ask it. 2,000 random pairs agree with the faces of the arrangement.
- **Mended by it:** a ring is hatched when the faces in its hole share the hole's edge, where nothing was kept and nothing said; a hole
  hatched already is cut out once, not twice.
- **A hole is called by the part that stands on the same path**, to the hand and to a program. Extrude still finds its holes itself.
- **Not moved, with reasons:** the face under a point is the arrangement's own question. A DXF file's outlines overshoot each other a
  little, so its reader goes by most corners. `crates/qualify/tests/qualify/inside.rs` lists who asks about points alone.
- **Files a new command touches:** 11, as after G4. **Speed:** a hover over 37 outlines of 200 points takes 2.3 ms, 2.2 before. **Tests:** 154 s in the
  full check, with other programs running. **Lines:** 523 in and 88 out, tests counted in.

## G5, hand tools with one core: its receipt (V155, V163, 2026-12-24)

- **Done:** a tool that picks lists its steps (`drafting/src/steps.rs`): what it takes next, and what it does with it. One part
  finds, shows, takes numbers and lets go, so Tab, a typed number, Enter, Esc and undo act alike in every tool. All that pick moved in
  groups, each held before by a file of what it shows at every step (`tests/drafting/held/`). Six keep their own way, each with
  its reason in `crates/qualify/tests/qualify/hands.rs`: they are drawn in one stroke, or pick nothing.
- **One reach** (`sketchbook/src/taps.rs`): 6 px for what lies under the pointer, 10 for what a tool looks for, 20 for a finger.
- **The hint and the drawing (V440, 2026-12-31):** the hint beside a tool lies over the drawing, so a pointer that passes over it goes through:
  a click there is a place, and the hint shows faintly. Where the pointer rests for a third of a second, the key or field under it lights and takes the
  press, until the pointer leaves the hint. A finger presses its keys at once. `apps/pad/makesway.js`, checked by `makes-way.mjs`.
- **A finger:** two fingers zoom in the middle of a tool and keep its picks; where a hint names a key of the keyboard, a small key
  stands there (Done, Cancel, Close, Next, Level, Upright), also in the open command line; Shift's stays down until it is pressed
  again or the tool names it no more, and words that begin with a key keep the rest (LC5). On a narrow screen the hint wraps. `tools/pad-check/touch.mjs` drives a phone
  and a tablet with fingers alone.
- **It says what the drawing does not show:** section, elevation, floor plan, break, equal parts, boundary and laser. Mirror needs no
  words, as its image is seen.
- **Files a new command touches:** 11, as after G4; the held steps are written again by one line. **Lines:** 1,741 out and 1,591 in,
  tests counted in. **Speed:** one step of all the tools 176.6 µs before, 177.3 after.

## Measure is a plain dimension in the pad (G4, 2026-12-12)

The pad's measure is a dimension, an item that stays: a drag lays a dimension line between its two points, with
short extension lines and slashed ends, and its number above the line, read from below or from the right. It is
kept at once. Where the sheet is to scale its number is the length (at the scale of the page under a trace), shown
as it is dragged; where it is not, the number is left empty and opens to be typed, an undo step of its own. A tap on
a dimension opens its number again; Enter, a press elsewhere or another tool keeps it, on one line. The pad's length
readout (the chrome's `reading`) went with the measure. Its marks are in the pen (the ticks twice the line), its
number in the pen's colour at the note size the size key gives, fixed to the paper. A dimension does not follow the
points it measures; a later step may bind it.

- **Rejected:** keeping a measure that leaves nothing beside it (the owner asked for the plain dimension, and two
  tools that read a length would differ only in what stays); refusing the dimension where there is no scale (a
  dimension by hand is how a sketch without a scale is given its sizes).
- **Would reverse it:** the owner wanting a quick reading back, as its own key, beside the dimension.
- **Size:** G4 took the pad to 164,170 B gzip, 330 B over the 160 KiB budget; the reader's own float parser ("JSON
  floats round-trip exactly", amended) took 11.5 KB gzip off: 152,699 B.

## Size and opacity by Alt + drag on the paper (C2, 2026-12-12)

While the tool in hand reads a size, an Alt press on the paper (Option on a Mac) sets values instead of drawing
(`pad/tune.rs`). The press keeps its place and shows the line there at its size. Right is larger, one ladder stop
(a quarter octave) every 24 screen px; down is more opaque, the whole range in 400 px. A drag changes one value, the
one its first clear movement (6 px) points to: size when at least twice as horizontal as vertical, opacity when more
than three times as vertical, neither on a diagonal. The drag is one change of the pad's style; with a selection,
one restyle of it. Esc puts the values back and keeps the rest of the contact from the tool. Shift with `[` `]`
(the keys give `{` `}`) steps the opacity by tenths, as the digits set it.

- **Range:** the size keeps C3's ladder, an eighth to sixteen times the medium's own width (a marker 0.6–81 mm, a
  pencil 0.07–9.5 mm on the paper at full zoom); opacity keeps C6's 10–100 %. The research's absolute 0.1–40 mm and
  5 % floor predate C3 and C6; widening to them changes the file format for little.
- **Rejected:** Shift + drag (Shift draws on the quick rule, D1); the size following the pointer's distance
  (a 2 px pencil passes its largest size within 20 px); Shift `[` `]` by quarters (the digits already step tens).
- **Without a keyboard:** the size key's wheel already turns by drag; a drag off the key onto the paper waits.

## Circle hatch and window hatch take whole regions (H8, 2026-12-12)

The hatch command has two more ways beside the tap and the lasso, as the eraser has: circle hatch and window hatch
(`tool/sweeper.rs`, `Kind::Sweep`). When the contact begins, every distinct closed ring on the sheet becomes a region
with the outermost rings inside it as holes (`Region::all`), so nested regions tile and never overlap. The circle
takes a region when its centre lies in it or its path comes within the radius of one of its edges; the window takes
by A12, dragged right the regions wholly inside, dragged left those it touches. Each region taken is hatched whole,
with its holes; the gesture is one undo step. The circle reads the radius the circle eraser reads, so the wheel and
`[` `]` size it.

- **Rejected:** clipping the hatch to the circle or the window (its edge would follow the gesture, not a line of
  the drawing); finding the regions again on every move (the hatches the gesture lays would become regions).
- **Size:** H8 took the pad to 162,014 B gzip of the 163,840 B (160 KiB) budget; making `json::Error` one pointer
  wide (it boxes its record) took 4.1 KB gzip off: 157,904 B.

## Match properties is a tool that gives a style mark by mark (H6, 2026-12-12)

A tap on an item takes its pen (and a hatch's pattern); each later tap on another item gives it, as one undo step
(`Edit::Restyle`, and `Edit::Repattern` for a hatch's pattern). The size goes over only between two notes or two
marks, since a note's size is its lettering; `Body::keeps` drops the outline from anything but a hatch. A tap on
empty paper, on the item it took from, or Esc lets the style go. It is a tool, not an operator: it stays in hand
for as many taps as needed, so the lifecycle table lists it with the tools. What it takes is
also set for the pen in hand, with its layer, so what is drawn next looks the same (V188, 2026-12-31).
In Ludwig the item also goes on the layer the style came from; in the pad it does not, as the pad has no layers (V119,
2026-12-22).

- **Two keys take a look for the hand alone** (V188): one under a tool's values, one in the window of a colour. They are no tools:
  they wait for one click (`pad/dropper.rs`), so the tool in hand and a line in progress go on. Pen values are shared by all tools,
  so the look is set for all of them, as turning a value key does.
- **A line has the look that is set when it is laid** (2026-12-31), as every other mark. It kept the one of its first point, so a
  colour or dash chosen half way was ignored.
- **Size:** an `expect` on a result whose error holds text links string escaping and its Unicode tables into the
  pad (about 5 KB gzip); the first sheet's commit asserts instead, and `tools/pad-check.mjs` fails when the module
  links them.

## A hatch has an outline; pen changes are one type; the drawing values' keys follow common design editors (H10, A15, A9, 2026-12-12)

The pen carries `pen::Outline`, none or a colour (`"medium"`, `"#rrggbb"`), written only when set. Only a hatch keeps
it (`Body::keeps`); every other mark drops it on add and on restyle. A new hatch is outlined in its medium's colour.
The painter draws each ring of the boundary as a closed solid line at the pen's size, over the fill. Every change to
the pen is a `pen::Change` (colour, opacity, outline, swap, defaults). With something picked it changes that alone, as one
edit (`Act::Restyle`), and the keys show the look of the first thing picked; else it applies to the style (V155: before, the
next mark took it too). Marks it leaves unchanged get no new version. X swaps the fill and outline colours
(nothing to swap without an outline), D sets both to the medium's own, `/` takes the outline off, `[` `]` step the size
the tool reads, and a digit sets the opacity in tens (0 is full). They are rows of the command table, so the keys
list carries them, and `run` takes the chord that ran it. Tool letters stay out: H, L and T are the owner's hatch,
line and text aliases. A drag on a selection moves it, Alt copies, and Shift held keeps the move level, plumb or at
45°, as common editors do (Shift copied before).

- **Rejected:** two-digit percents (two quick digits), which add a timer to the keys for a value the opacity key
  already sets; and a second colour on every mark, which would put an outline on strokes that are already lines.
- **Would reverse:** a mark other than the hatch that needs an outline (a sticky note's edge).

## A right click finishes or repeats in every mode; the keys rest only in the flow (B25, B26, V149, 2026-12-24)

- **Status:** accepted (the owner passed on an architect's words, 2026-12-23) and built.
- **Decision:** the secondary press is told by its length: let go before `HOLD_MS` it is `Gesture::Aside`, held it is
  `Gesture::Values`. The quick one finishes and leaves the command, or starts the last one again, with the colour
  and width it had: a colour given to a selection in between stays with the selection. Sketch and Art first kept the
  value keys on the quick click; the owner chose one meaning in every mode (V149, 2026-12-24). A two-finger tap on
  glass brings the value keys in every mode.
- **Keys:** they rest once four presses or keys came close together, not by the clock alone, so a person who looks for
  a tool still finds it. Times stay the display settings'.
- **Dragged with a mouse (V287, 2026-12-27):** past the slop of a tap it neither finishes nor opens anything. **One job for each button
  (V318, V319, 2026-12-28):** the left one picks, draws and takes places, and moves no view: a drag in 3D that turned the view spoilt every second
  window that was to pick. The right one held turns 3D and scrolls a drawing, straight, the way the last 24 px of the hand went (`Straight`); the wheel
  pressed moves either freely, and twice it shows all. Fingers and pens stay as they were. A trackpad, which has no right button to
  hold with ease, turns 3D with two fingers and comes closer with a pinch.
- **A menu after all, at the wheel (V393, V394, 2026-12-30):** the owner asked for commands at the pointer. A click of the wheel opens the window of the
  keys that fit with twelve usual commands of the mode over them and the latest ones below; dragged the wheel moves the view and twice it shows all, as
  before. On glass one tap of two fingers brings it: a double tap would make the single one wait. It is low and wide, and has groups, blocks and layers whether
  or not something is chosen (V396). Rejected: a round menu (more to learn, and
  the signs need names at first).
- **One's own, and snaps (V402, 2026-12-31):** the owner wants favourites in it, and the snaps while a command runs. Change turns the window itself into its editor, so
  there is no second place to learn; each mode has its own set, as the commands differ. A snap taken there holds for one place and beats what is on in Assist: a press
  with none of that kind near is refused, for a place beside the wanted one is worse than none.
- **The right click repeats again (V418, 2026-12-31):** since the window of what is chosen came (V246) a right click beside everything opened a window too, and since the wheel opens that
  one (V393) both did the same. With nothing chosen it took the last command at once; with something chosen it still opened what fits (V289).
- **With something chosen too (V438, 2026-12-31):** that half was still wrong in the owner's hand: a right click is the last command and the wheel is the window, whatever is chosen. So one hand has one meaning, and `Move`, then `Move`
  on the next thing, is one click. Two fingers keep the window, as glass has no other way to it.
- **Rejected:** a menu at the right click (never a menu of commands, C7); the value keys coming up by themselves when the
  tool starts again.
- **Would reverse:** people at the owner's tests who miss the value keys on a quick click.

## Opacity is a pen value; flow waits for the strip painter; the value keys come to the pointer (C6, C7, 2026-12-12)

A mark's opacity is `pen::Opacity`, a percent from 10 to 100, written only when not full; the painter takes the
medium's alpha at that share. Flow (passes that build up) cannot differ from opacity while a stroke is one filled
outline that covers each pixel once, so it comes with the S6 WebGL2 strip painter. A secondary press (two-finger
click, right button) or a two-finger tap on glass (≤ 350 ms, within the touch slop) is `Gesture::Values`: the tool's
value keys float beside that point (`chrome.values_at`) until a press on the sheet, Esc (first), another tool or full
screen sends them back. That press and its tap series draw nothing and never put the pen down (a secondary press
drew like a primary one before; no requested gesture used it). On a short window the value keys wrap as one block.

## A sheet has an opacity; the paper is edited by hand on the sheet; pop-ups are one template (F12, F13, L18, 2026-12-12)

- **Status:** accepted (owner, R7: "an opacity slider in the layers window", "a button EDIT that opens up the sheet
  artboard settings window", "the paper edges and corners become adjustable and the whole paper movable by click
  and drag", "a pop up windows design template"). Built in the sketchbook (`SheetHead.opacity`, `tool/framer.rs`,
  `scene::Framing`), `ops` (`shared::EDIT_PAPER`) and `apps/pad/popup.js`, `sheetlist.js`, `sheet.js`.
- **Decision:**
  - A sheet's opacity (0.1 to 1, stored only when not 1) is its own value, set with hidden and locked in one
    `SheetState` edit. It is not the veil: the veil washes the sheets below, opacity fades the sheet itself. A sheet
    covers what lies under it only when it is paper at full opacity, so a faded paper no longer hides the sheets
    below from the cover check.
  - A layer row is name, opacity slider, eye, lock, up, down and Edit. Edit opens the sheet's settings in a
    pop-up; the rest of a sheet's settings left the row, so more rows show at once.
  - Edit paper is a tool (`edit_paper`, a shared row, planned in Ludwig): its handles show as soon as it is in hand
    (`Tool::refresh`, asked at the end of every call while nothing is in progress) and follow undo, the sheet and
    the zoom; a corner or an edge resizes, a press inside moves the paper; one drag is one undo step. While it is
    in hand the paper takes a press before the instruments on the desk (`Tool::before_desk`), since a rule often
    lies over a corner. A page moves with its ink; a model sheet moves its paper only, since its drawing is placed
    in model mm. The drag shows by the layer's shift (`scene::Framing`), so nothing is rebuilt until it ends.
    Esc, or its key again, puts it down and its handles go with it. The rail does not show it: it sits in a group
    of its own (`Group::Sheet`, outside `Group::RAIL`), reached from the sheet's pop-up.
  - Every pop-up is rows of controls bound to commands, with a title, a close key and one spacing scale, drawn by
    one renderer (`popup.js`); Escape closes the top one first.
- **Rejected:** an opacity on the ground only (the marks would stay dark on a faded paper); the paper's frame
  dragged by the client (a rule in JavaScript); sheet settings left in the row (the owner asked for room).

## A size is a number turned on a wheel (C3, 2026-12-12)

- **Status:** accepted (owner, 2026-12-12: "adjustable with a sliding rotating wheel instead of dedicated thickness
  buttons"). Built in `pen::Size`, `Kind::sized`, `pad::WheelView` and `apps/pad/wheel.js`.
- **Decision:** `Size` is a factor on what the tool draws at size 1, kept in thousandths so a pen stays `Eq`, from
  1/8 to 16. A wheel turns through all of them, past 29 stops a quarter octave apart (2^(k/4), k = -12..=16); a command
  may set any value in range.
  - Files write the factor (`"size":0.55`) and still read `fine`, `medium` and `bold` as 0.55, 1 and 1.9.
  - What the three sizes set beside the width (hatch density, letter height) runs on straight lines through their
    old values (`Size::through`), so nothing drawn before changes. Density is held between 0.25 and 4, letters
    at 6 px or more.
  - The chrome carries one `wheel` for the tool in hand: its control (size or the eraser's radius), the stops,
    and what the current size draws on the screen (px) and on the paper (mm, at the current zoom). The tool kind
    decides what that is: a line's width at half pressure, a hatch line's, the letters, the circle across.
  - The Pad shows it as the line itself beside the rail, no roller (owner, 2026-12-12: "remove the wheel
    graphically and keep the rest"): a wedge at the width each stop draws (`WheelView.widths`), fading at its
    ends, under a red hairline at the stop in use, and a sample of the line at its width, dash and colour
    (`WheelView.line`, from `dash::sample`). Holding the key and sliding turns it, as does a drag along it, the
    scroll wheel over it or over the key (a notch a stop), or the arrow keys. The key shows the millimetres.
  - It is smooth (owner, 2026-12-24: "feels very stiff with few increments, shall we make more increments and smoothen it
    giving also option for fine picking"). The drum follows the hand from the third pixel, and the page sends the place it
    stands at, in stops with any part of one (`turn`, `Size::at`); the pad says which size that is. Within a tenth of a stop
    it rests on a size worth finding again: in the pad the stops, in Ludwig the layer's own weight and the eight line weights
    of drawing practice, which the stops never hit (0.25 mm lay between two). The drum stays with the hand meanwhile and comes
    to rest when it lets go. The Fine key under the wheel, or Shift, makes the drum ten times as long and rests nowhere;
    then it says thousandths of a mm. Alt + drag on the paper (C2) turns the same way, Shift included.
  - In Ludwig a size of letters says how high the capitals will be, one of the six heights of V103. It said the height of the
    whole line of type: 4.8 mm for letters of 3.5.
- **Why mm on the paper:** a nib is screen-sized, so the same size lands thinner when zoomed in; the readout says
  what a line drawn now measures on the sheet, the way a pen width is chosen.
- **Rejected:** a slider with free values and nothing to come back to; more stops, for each would still be a jolt, and twice as
  many take twice the travel; a field to type the size in (left out until it is missed: Fine finds every thousandth); a size in
  absolute mm (a marker and a pen would lose their own widths); labels for every stop (only the current one is read).

## The eraser has three ways and never takes ink outside what it marks; entries differ in kind, not value (B18, E4, H5, 2026-12-12)

- **Status:** accepted (owner, 2026-12-12). Built in `tool/eraser.rs` and `cut.rs`.
- **Decision:** the Pad's erase group holds three entries on the one `eraser` command, as `Erase::{Item, Circle,
  Window}`:
  - item takes each item the pointer touches, whole;
  - circle takes what a circle swept along the pointer covers. Its radius is a style value (`Style.radius`), set
    as a nib's size is (C3), on a 24 px circle;
  - window erases what a rectangle dragged on the paper holds (A12, R6): dragged left, the ink inside it, cut at
    its edge; dragged right, the items wholly inside it. It does not latch: a window is always dragged.
  - No way removes ink outside the area its gesture marked.
  - The circle and the leftward window cut strokes and lines at their edge. Each piece becomes a new item with the
    original's pen and place, and a piece shorter than 1.5 px is dropped. Fills and notes are never cut: they go
    only when the circle holds them whole. One gesture is one edit set, so one undo restores it.
  - `cut` finds a segment's inside span from its deepest point in the convex region (golden section), then
    bisects to the edges. Inside is strict, so a touch or a tangent cuts nothing.
- **Catalogue rule:** an entry with an id of its own is a variant of its command, differing from the plain entry
  in kind. A colour or a fill pattern is a value on the style, never an entry. So the colour, red and ochre
  pencils fold into the pencil (E4), and section liner, wash and screen tone into one fill key (H5). Old books
  and prefs read the removed ids as the pencil with its colour, or the fill (`pen::FORMER`, `prefs::renamed`).
  - Picking another variant of the command in hand puts that variant's tool in hand. Another entry of the same
    kind keeps the tool and any line in progress.
  - Run by its command id, a command with variants runs as the variant last picked.
- **Wash:** erase is rose, as Ludwig's change group, since both alter what exists (L14).
- **Rejected:** cutting at an item's bounds (a circle would take whole long strokes); erasing by a mask (it never
  leaves the file, and its pieces could not be selected); the eraser as a medium in the draw group (it draws
  nothing).

## A window takes by the way it was dragged (A12, 2026-12-12)

- **Status:** accepted (owner, 2026-12-12: windows are rectangular, Shift draws the freehand loop, dragged left
  takes what it touches, dragged right only what lies within). Built in `hit::Window`, `tool/select.rs` and
  `tool/eraser.rs`, and window hatch with H8 (`tool/sweeper.rs`).
- **Decision:** every window drawn with the pointer is a rectangle from the press to the pointer. Dragged to the
  right it takes what lies wholly inside; dragged to the left, whatever lies inside or crosses its edge. One
  type, `hit::Window`, holds the rule for every tool that takes by window: select, the window eraser, window
  hatch. The direction is read on the sheet's x, which is the screen's while the pad's view does not turn.
  - While dragged, a window that takes what it touches is drawn dashed, one that takes what is inside solid, so
    the rule shows before the release.
  - In select, a plain window replaces the selection; Shift draws a freehand loop that takes what it touches and
    adds it. A window smaller than the tap slop is a tap.
  - The window eraser keeps the eraser's own rule, that nothing outside the window is erased (R6): dragged right
    it takes the items wholly inside, as select would; dragged left it takes the ink inside and cuts what crosses
    the edge. A leftward window that took whole items erased long strokes entire, outside the window as well (the
    owner's fault report of 2026-12-12).
- **Why:** the convention most drafters know from desktop drawing programs, and one rule across tools: a window
  never means one thing in select and another in erase.
- **Rejected:** a freehand loop by default (the owner found it strange for a drafting tool); a leftward eraser
  window that takes whole items (it erases ink the window never covered).

## A pad draws only where the drawing shows (F9, 2026-12-12)

- **Status:** accepted (fault report, owner, 2026-12-12: nothing drew). Built in `pad/sheets.rs` (`work_on`,
  `top`, `barred_at`), `pad/command.rs` (load, undo) and `pad/prefs.rs` (`sheet`).
- **Fault:** a load made the bottom sheet the one worked on. With paper sheets above it, every stroke and every
  erase after a reload went onto a sheet nothing of which showed.
- **Decision:**
  - After a load, and after an undo or redo that takes the sheet away, the pad works on the topmost live sheet
    that shows (the topmost live one if none shows). One function holds the rule.
  - The stored record (prefs) keeps the sheet last worked on and takes it back if the book still has it live.
  - A press of a writing tool where a shown paper sheet above the one worked on would hide the drawing is
    refused with a notice naming both sheets ("Sheet 1 is under Sheet 2"). An endless paper hides every point, a
    sized one its page; trace sheets veil and never hide. All sheets are drawn in the one view, so the press
    point is the same point on each. The press decides for its whole contact and the tap series it opens.
- **Rejected:** moving to the covering sheet on its own (the sheet changes under the hand); dimming the sheets
  above while a lower one is worked on (the drawing as it will look is the one the pad shows).

## Interaction: grouped tools show the last used; taps are a recognizer (2026-12-12)

- **Decision (all of Ludwig, not only the pad):** a group of related tools shows the one used last; one press uses
  it, a hold or hover opens the group, and the group's shortcut picks its current tool. Positions never reorder by
  frequency; radial and group layouts are fixed or pinned by the user, so the motion becomes memory. Adaptive menus
  measured slower than static ones and users preferred ones they control.
- Multi-tap is a pure state machine fed with timed pointer events (`ludwig_sketchbook::taps`): a press counts on
  when it comes within the gap after the last press's release (500 ms by default; a setting from 250 to 1200 ms)
  and within 24 px (mouse) or 40 px (pen, touch). A press that moves past the slop is a drag, never a tap and never
  dropped. Actions on two taps fire at the press; a single-tap action that a double tap would contradict waits for
  the series to settle. The pen latch goes down on a double tap and lifts on the next press (default, the owner's
  choice: a tap or click stops it) or, as a setting, on a double tap; a release never lifts it. Recorded traces
  replay in tests.
- **A double tap that always works (A13, R7.1):** four rules, each from a fault that was found. (1) The gap runs
  from the release, not the press, so a slow hand that holds each click still pairs. (2) A press that pairs with
  the press that lifted the pen belongs to the stop, so a double click to stop never latches again or leaves a dot.
  (3) A timer tick settles a series 120 ms later than an input would, because the page's frame clock can run ahead
  of a press still queued. (4) The client sends the system's click count with each mouse press, and a count of two
  or more pairs a press within 2 s and the radius that the rules here missed. One residue remains: if the series
  had already settled, the first tap's dot stays under the stroke's start. **Rejected:** learning the user's
  rhythm (hidden state; the setting and the system count cover it). **Would reverse:** traces where a pair inside
  the gap still fails.
- **Rejected:** "most used first" reordering; per-tool timers in client code.
- **Would reverse:** measured trials on our own users showing an adaptive group beats a stable one.

## The pad hands you what you used last (2026-12-12)

- **Decision:** the pad keeps one settings record (`pad/prefs.rs`): the tool last picked in each group, the style,
  how a latched pen lifts, the calibration, the paper last given to each kind of sheet, and the last scale. The
  chrome carries it; the client stores it and passes it back at start; the pad keeps what is still valid and drops
  the rest. The pad never reads storage itself.
- **Why:** the owner asked that the interface stay in the background and hand over what was used last.
- **Rejected:** saving settings inside the book (they belong to the person and the device, not the drawing).

## The section hatch's material is a value on the hatch key, its choices a grid by group (V29, 2026-12-16)

- Ludwig 2D's hatch key carries a Material value first among its values, as the light hatch carries its pattern.
  It opens one row a group (walls; concrete; joints and finishes; metal, wood and glass; ground), at most four
  keys a row, the group's name after the row; a key's name takes that place while the key is hot. Up and down go
  a row, round from the ends; left and right go along it. Each key shows its material's section in a square.
- The material is a style field, kept with the preferences; the `style` command sets it, so the hand and the agent
  share it. A pick lays the style's material, concrete until one is chosen; a style saved without it reads as
  concrete.
- **Why:** the owner chose B on the N5a board: the rows are short, so the hand travels less, and they follow the
  catalogue's families.
- **Rejected:** one column of fifteen (A: long on a laptop); a list with every name written (C: wide and tall).
- **Would reverse:** a catalogue that outgrows five short rows.

## The small comments: what a person tried and expected (V155, SC1 to SC4, 2026-12-24)

- **A command asks for what it needs** (SC1): started with nothing picked it has things picked first, and it begins where the hand does.
- **The 3D view turns about what is seen**, and says one line until something is picked (SC2).
- **Picked things show their own values**, and nothing moves under the pointer (SC3).
- **Sketch and Art** (SC4): what went round a centre has its points on the arc and is not smoothed, so a fast turn of the compass is round; its
  reading stands outside the arc. A pull of the squeegee that starts beside a shape prints it. A line with less than some 4 px of width inside it
  is a pull, not a piece. Notes break between words, at 12 em on a sticky note and 30 em on the sheet; the breaks are kept in the
  text, as a page can't be asked again how wide its letters were. A light hatch goes where its outline is dragged, and the outline with it; what
  is picked, coloured or deleted is the picked one alone.
- **Rejected:** a group made of a fill and its outline (a colour would then change both); a square under a short note.
- **Would reverse:** a person who wants two instruments out, such as a set square on the rule.

## One of a few is one switch, in every window (V279, 2026-12-27)

- A row of keys of which exactly one is always chosen is one switch, as the modes are: a thin line round all, the inked thumb under
  the word chosen (`oneOf` in `popup.js`, `joined` in `dom.js`, `.switch` in `windows.css`). Signs without words have the rectangle
  of a command key, and its outline round the one chosen.
- Not for long lists (stocks, colours, names), for rows where several can be on, or for keys that do something.
- On dark paper every sign in a window turns light by one rule, no longer by a list of places.
  So do the command keys at rest (`keys.css`), which could hardly be seen there; one under the pointer or in hand has its light face
  and keeps its dark sign. `tools/pad-check/dark.mjs` measures each sign against the paper.
- **Why:** the owner's wish; one look says "one of these", so a row need not be read to know what a press does.
- **Would reverse:** a choice that grows past five words, which then becomes a drop-down.

## A sketch over the model stays with the place it was looked at from (V274, V278, ON5 b, 2026-12-27)

- Sketch, pressed in 3D, lays tracing paper over the view, or takes up the sketch from the very same place. What is under it does not
  move: the sheet's units are the view's own, a camera's (its half height is 1) or the plane's of a parallel view, in mm.
- The sheet's anchor is `View` with the name `eye` (`placed::eye_anchor`), so no drawing lies there and it is no figure: it is not placed
  on a page and does not show in 3D.
- The page paints the model under it (`under3d.js`), as it is now and in the look of the view last seen in 3D, again 150 ms after a
  change or a zoom, until the sketch is left. Then it keeps the picture it had, as its background (below).
- One only sketches there: leaving Sketch takes up the drawing from before. An empty one goes; a project keeps at least one drawing
  beside them.
- **Why:** the owner's choices: follow the model while one draws (2026-12-27), and keep what was drawn over (V402, 2026-12-31): the marks
  of a sketch lose their sense when the model under them moves on. Its background's eye, shut, shows the model of now.
- **Its background** (ON5 c, V284): a key in the list of sketches keeps what shows behind the sketch in hand, a drawing, the model or a
  shared screen, as one sees it through the paper. The model and a shared screen are kept without asking, when one turns from the sketch
  or the sharing ends, unless the sketch has a background already. It is one step with the last mark, so undo asks for no press more.
  The picture is packed for the eye: 76 KB of a window of 1,350 by 810 dots, where one right to the dot takes 1.77 MB. The picture lies on the sketch itself, under its marks, on a locked layer of its own
  (in the system "Behind"); taken again, it takes the place of the one before. The list shows it as a row under the sketch with its own eye
  and lock; hidden, locked, renamed or deleted, the sketch takes it along. It is never one of the drawings: there it stayed when its sketch was hidden, which
  the owner met in the first test. It shows while its sketch is in hand and not otherwise (`Scene::sync`): over a drawing, or over another
  sketch, it would hide what one works on. The marks of the sketch still show there.
- **Rejected:** drawing on the canvas of 3D, where no pen,
  layer or file reaches.
- **Would reverse:** sketches that should turn with the model, which are drawings on a plane in it.
