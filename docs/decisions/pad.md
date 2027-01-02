# Decisions: Pad tools, instruments and interaction

How the Pad's tools, instruments and keys behave in the hand. The index is [DECISIONS.md](../DECISIONS.md).

## The command line forgives, and its window keeps still (V322, 2026-12-28)

- **Found:** the owner felt it slow. The window rolled to another height at each key, and `3m`, `1000/3` or a pasted `line 0,0 3000,0` was
  refused.
- **Decision:** what is typed is answered in the next picture, in one place: the window opens at once, only grows while a word is typed, and
  folds when the sheet is pressed.
- **Lengths** are read by one reader (`measure::worked_out`): a number, a unit, a sum. It moves the decimal point instead of multiplying, so
  `1.005m` is 1005 to the bit. A setting that is no length refuses a unit (`Step::Bare`).
- **Several words** are split only where a number stands among them: a pasted sentence starts nothing.
- **Kept different on purpose:** one key without Enter while the line is shut; a word starts another command inside one; `500,200` counts from
  the sheet's zero.
- **Rejected:** a shorter rolling, which still moves what is read; a window always at full height, which covers the drawing.
- **Would reverse:** what is typed shown at the pointer, which would leave the window for the log.

## In Sketch a mark never lands on a drawing (V267, V274, V278, ON5, 2026-12-27)

- **Status:** accepted by the owner.
- **Decision:**
  - One just draws. The first mark in Sketch lays a sketch over the drawing or page in hand, or takes up the topmost unlocked one there;
    the next marks go on with it (`pad/sketch.rs`). Back in 2D the drawing under it is in hand.
  - A new sketch leaves a margin of 5 % of the window's shorter side all round (V284) and hides half of what is under it.
  - The first mark and its sketch are one step. A sketch that nothing came onto goes when it is left, and is no step either.
  - A hatch on a sketch also finds closed shapes in what shows under it. A change to a mark that is there works where that lies.
- **Why:** the owner's direction: nothing to set up before a line, and no drawing changed by a pencil.
- **Not changed:** a file without a veil keeps its 45 %. In the pad, a program of its own later, a mark lies on the sheet in hand.
- **Would reverse it:** people who look for their pencil lines on the drawing itself.
- **Tests:** `crates/drafting/tests/drafting/sketching.rs`, `tools/pad-check/modes.mjs`.

## One window lists the sketches, the drawings and the layers (V268, V274, V276, ON3, 2026-12-27)

- **Status:** accepted by the owner.
- **Decision:**
  - One key and one window (`lists.js`) list the sheets, the layers and the grid; three signs at its foot choose.
  - A mode only decides which list shows first: Sketch the sketches, 2D the drawings, 3D the layers. What a person chose stays for that mode.
  - A sketch keeps all its settings in its row, and the share of a screen stands with them. A drawing's row is its name, eye, lock and Edit;
    its opacity and place in the stack are under Edit. Blocks and sheets are listed under the drawings.
  - **The words** (V268, V402): a person reads project, drawing, sketch, and sheet for the paper that drawings are issued on. "Page" is gone.
    The file and the agents' fields keep `sheet` and `figure`, as renaming them would break kept books and calls for no gain.
  - The grid is a row among the layers, for its lines lie on one. The row opens the grid's window beside this one.
  - A drawing that is pressed comes to the view, from 3D as well.
- **Why:** the owner's direction; with four keys at the foot the switch of the modes stays in one place, down to a screen 780 px high.
- **Rejected:** the signs over the list (they moved up and down with its length, under the pointer).
- **Would reverse it:** a person who needs the layers and the drawings in sight at once.
- **Tests:** `tools/pad-check/model.mjs`, `layers.mjs`, `grid.mjs`.

## G6, one answer to what lies inside: its receipt (V155, 2026-12-24)

- **Done:** `plane/src/nest.rs` says how one closed outline lies to another (lines, arcs, free curves): out, inside (touching or not) or the
  same. Hatch, cut paper, Extrude and Revolve ask it.
- **Mended by it:** a ring is hatched when the faces in its hole share the hole's edge; a hole hatched already is cut out once.
- **A hole is called by the part that stands on the same path**, to the hand and to a program. Extrude still finds its holes itself.
- **Not moved, with reasons:** the face under a point is the arrangement's own question. A DXF file's outlines overshoot each other a
  little, so its reader goes by most corners. `crates/qualify/tests/qualify/inside.rs` lists who asks about points alone.

## G5, hand tools with one core: its receipt (V155, V163, 2026-12-24)

- **Done:** a tool that picks lists its steps (`drafting/src/steps.rs`): what it takes next, and what it does with it. One part
  finds, shows, takes numbers and lets go, so Tab, a typed number, Enter, Esc and undo act alike in every tool. Each group is held by a
  file of what it shows at every step (`tests/drafting/held/`). Six tools keep their own way, each with its reason in
  `crates/qualify/tests/qualify/hands.rs`: they are drawn in one stroke, or pick nothing.
- **One reach** (`sketchbook/src/taps.rs`): 6 px for what lies under the pointer, 10 for what a tool looks for, 20 for a finger.
- **The hint and the drawing (V440):** the hint beside a tool lies over the drawing, so a pointer that passes over it goes through: a click
  there is a place, and the hint shows faintly. Where the pointer rests for a third of a second, the key or field under it lights and takes
  the press, until the pointer leaves the hint. A finger presses its keys at once. `apps/pad/makesway.js`, checked by `makes-way.mjs`.
- **A finger:** two fingers zoom in the middle of a tool and keep its picks. Where a hint names a key of the keyboard, a small key stands
  there (Done, Cancel, Close, Next, Level, Upright), also in the open command line. Shift's stays down until it is pressed again or the tool
  names it no more, and words that begin with a key keep the rest (LC5). On a screen up to 640 px wide the hint is one row at the foot that a finger slides (V400). `tools/pad-check/touch.mjs`
  drives a phone and a tablet with fingers alone.
- **A phone's own ways** (V493, V494). Its browser enlarges a page whatever `viewport` says: by two fingers, and for a text field under
  16 px. So the page leaves two fingers to nobody but the drawing, and fields have 16 px on glass. Enlarged all the same, the whole page
  gives two fingers back to the browser until it is small again. A click may come a third of a second after the finger has left: a
  window builds its rows anew only after it (`holds` in `popup.js`). `tools/pad-check/phone.mjs` does each of them.
- **It says what the drawing does not show:** section, elevation, floor plan, break, equal parts, boundary and laser. Mirror needs no
  words, as its image is seen.

## Measure is a plain dimension in the pad (G4, 2026-12-12)

The pad's measure is a dimension, an item that stays: a drag lays a dimension line between its two points, its number above, read from below or
from the right. Where the sheet is to scale the number is the length (under a trace, at the page's scale); where not, it is left empty and opens
to be typed, an undo step of its own. A tap on a dimension opens its number again; Enter, a press elsewhere or another tool keeps it. The number
has the note size the size key gives, fixed to the paper. A dimension does not follow the points it measures; a later step may bind it.

- **Rejected:** keeping a measure that leaves nothing beside it (the owner asked for the plain dimension, and two tools that read a length
  would differ only in what stays); refusing the dimension where there is no scale (a dimension by hand is how a sketch without a scale is
  given its sizes).
- **Would reverse it:** the owner wanting a quick reading back, as its own key, beside the dimension.

## Size and opacity by Alt + drag on the paper (C2, 2026-12-12)

While the tool in hand reads a size, an Alt press on the paper (Option on a Mac) sets values instead of drawing (`pad/tune.rs`). Right is larger
(a quarter octave every 24 screen px); down is more opaque (the whole range in 400 px). A drag changes one value, chosen by its first 6 px: size
when at least twice as horizontal as vertical, opacity when more than three times as vertical, neither on a diagonal. With a selection it
restyles that, once. Esc puts the values back and keeps the rest of the contact from the tool. Shift with `[` `]` steps the opacity by tenths.
The right button with Alt does the same, as painters have it on Windows; an Alt press that does not move takes the colour under it (`pad/painter.rs`, V624, 2027-01-02).

A command that reads no size has its own numbers turned by the same hand (`pad/turn.rs`, V628): sideways the first, up and down the second, a length as far as the
pointer goes on round steps, Shift ten times finer. What is set goes the way of a typed number. The values of a stroke are rows of one table
(`crates/ops/src/values.rs`); `pad/reads.rs` alone says which the tool reads and sets them, and one test walks every tool with every value.

- **Range:** the size keeps C3's ladder, an eighth to sixteen times the medium's own width; opacity keeps C6's 10 to 100 %. The research's
  absolute 0.1 to 40 mm and 5 % floor predate both; widening to them changes the file format for little.
- **Rejected:** Shift + drag (Shift draws on the quick rule, D1); the size following the pointer's distance (a 2 px pencil passes its largest
  size within 20 px); Shift `[` `]` by quarters (the digits already step tens).
- **Without a keyboard:** the size key's wheel already turns by drag; a drag off the key onto the paper waits.

## Circle hatch and window hatch take whole regions (H8, 2026-12-12)

The hatch command has circle hatch and window hatch beside the tap and the lasso, as the eraser has (`tool/sweeper.rs`, `Kind::Sweep`). Every
distinct closed ring becomes a region with the outermost rings inside it as holes (`Region::all`), so nested regions tile and never overlap.
The circle takes a region when its centre lies in it or its path comes within the radius of an edge; the window takes by "A window takes by
the way it was dragged". Each region is hatched whole; the gesture is one undo step. The circle shares the circle eraser's radius.

- **Rejected:** clipping the hatch to the circle or the window (its edge would follow the gesture, not a line of the drawing); finding the
  regions again on every move (the hatches the gesture lays would become regions).

## Match properties is a tool that gives a style mark by mark (H6, 2026-12-12)

A tap on an item takes its pen (and a hatch's pattern); each later tap on another item gives it, one undo step each. The size goes over only
between two notes or two marks, since a note's size is its lettering. A tap on empty paper, on the source, or Esc lets the style go. It is a
tool, not an operator: it stays in hand. What it takes is also set for the pen in hand, with its layer, so what is drawn next looks the same
(V188). In Ludwig the item also goes on the source's layer; the pad has no layers (V119); in Ludwig a sketch has its own (2.7).

- **Two keys take a look for the hand alone** (V188): one under a tool's values, one in the window of a colour. They are no tools: they wait
  for one click (`pad/dropper.rs`), so the tool in hand and a line in progress go on. Pen values are shared by all tools, so the look is set
  for all of them.
- **A line has the look that is set when it is laid**, as every other mark. A colour or dash chosen half way counts.
- **Size:** an `expect` on a result whose error holds text links string escaping and its Unicode tables into the pad (about 5 KB gzip), so the
  first sheet's commit asserts instead; `tools/pad-check.mjs` fails when the module links them.

## A hatch has an outline; pen changes are one type; the drawing values' keys follow common design editors (H10, A15, A9, 2026-12-12)

A pen's outline (`pen::Outline`) is none or a colour. Only a hatch keeps it (`Body::keeps`), and a new one is outlined in its medium's colour.
Every pen change is a `pen::Change`. With something picked it changes that alone, as one edit, and the keys show the first picked thing's look;
else it applies to the style (V155). Marks left unchanged get no new version. The outline is a closed solid line at the pen's size, over the
fill. X swaps fill and outline colours, D sets both to the medium's own, `/` takes the outline off, `[` `]` step the size, a digit sets the
opacity in tens (0 is full). They are rows of the command table. Tool letters stay out: H, L and T are the owner's hatch, line and text aliases.
A drag on a selection moves it, Alt copies, and Shift keeps the move level, plumb or at 45°.

- **Rejected:** two-digit percents (two quick digits), which add a timer to the keys for a value the opacity key already sets; and a second
  colour on every mark, which would put an outline on strokes that are already lines.
- **Would reverse:** a mark other than the hatch that needs an outline (a sticky note's edge).

## A right click finishes or repeats in every mode; the keys rest only in the flow (B25, B26, V149, 2026-12-24)

- **Status:** accepted (the owner passed on an architect's words).
- **Decision:** a secondary press let go before `HOLD_MS` is `Gesture::Aside`: it finishes and leaves the command, or starts the last one again
  with its colour and width (a colour given to a selection in between stays with the selection). Held, or a two-finger tap on glass, it is
  `Gesture::Values` and brings the value keys. Both in every mode (V149).
- **Keys:** they rest once four presses or keys came close together, not by the clock alone, so a person who looks for a tool still finds it.
- **Dragged with a mouse (V287):** past the slop of a tap it neither finishes nor opens anything. **One job for each button (V318, V319):** the
  left one picks, draws and takes places, and moves no view (a drag that turned the 3D view spoilt every second window that was to pick). The
  right one held turns 3D and scrolls a drawing, straight, the way the last 24 px of the hand went (`Straight`); the wheel pressed moves either
  freely, and twice it shows all. **With Shift the right one zooms (V518)**, up for closer, about where it went down and as fast as the zoom
  key; before, it moved the 3D view, as the pressed wheel does, and scrolled a drawing as without Shift. Rejected: Ctrl for it (the owner's choice). Fingers and pens stay as they were. A trackpad turns 3D with two fingers and comes closer with a pinch.
- **A menu after all, at the wheel (V393, V394):** the owner asked for commands at the pointer. A click of the wheel opens the window of the
  keys that fit, with twelve usual commands of the mode over them and the latest ones below. On glass one tap of two fingers brings it (a double
  tap would make the single one wait). It is low and wide, and has groups, blocks and layers whether or not something is chosen (V396).
  Rejected: a round menu (more to learn, and the signs need names at first).
- **One's own, and snaps (V402):** the owner wants favourites in it, and the snaps while a command runs. Change turns the window itself into its
  editor, so there is no second place to learn; each mode has its own set, as the commands differ. A snap taken there holds for one place and
  beats what is on in Assist: a press with none of that kind near is refused, for a place beside the wanted one is worse than none.
- **The right click repeats again (V418):** once the wheel opened the window of what is chosen (V246, V393), a right click beside everything did
  the same. With nothing chosen it takes the last command at once.
- **With something chosen too (V438):** a right click is the last command and the wheel is the window, whatever is chosen. So one hand has one
  meaning, and `Move`, then `Move` on the next thing, is one click. Two fingers keep the window, as glass has no other way to it.
- **What hides and locks is on top (V621):** the owner wants Hide, Swap hidden, Lock and Swap locks there, over the last command; under each pair stand
  Hide others, Show all, Lock others and Unlock all, so the eight need no name and two rows. At the foot three keys choose all that is as what
  is chosen: on its layer, of its type, of its material (`sift::alike`). They widen the choice, where Choose by narrows it. Beside Change stand Choose by, Delete and
  Properties as signs. Swap hidden is grey while nothing is hidden, as it would hide all there is; typed it does that.
- **How far a drag turns 3D (V623, 2027-01-02):** the owner could spin the model several times with one move. All hands turned it by a quarter of a degree a px:
  a mouse goes 2,560 px across a wide screen, and a Mac makes of a flick on the trackpad some 3,000 px. Now a mouse turns an eighth of a degree a px, a
  finger a fifth, and a slide goes the less the faster it is (`turned` in `scroll.js`). A drag stays as far as the hand, so there and back is where it
  began. The setting Turning in 3D goes from a quarter to three times of that. Rejected: a drag that is quicker when the hand is, as the same way back would end elsewhere.
- **Rejected:** a menu at the right click (never a menu of commands, C7); the value keys coming up by themselves when the tool starts again.
- **Would reverse:** people at the owner's tests who miss the value keys on a quick click.

## Opacity is a pen value; flow waits for the strip painter; the value keys come to the pointer (C6, C7, 2026-12-12)

A mark's opacity is `pen::Opacity`, a percent from 10 to 100, written only when not full. Flow (passes that build up) cannot differ from opacity
while a stroke is one filled outline that covers each pixel once, so it waits for the S6 WebGL2 strip painter. A held secondary press or a
two-finger tap (≤ 350 ms, within the touch slop) floats the tool's value keys beside that point until a press on the sheet, Esc (first), another
tool or full screen. That press and its tap series draw nothing and never put the pen down. On a short window the value keys wrap as one block.

## A sheet has an opacity; the paper is edited by hand on the sheet; pop-ups are one template (F12, F13, L18, 2026-12-12)

- **Status:** accepted (owner, R7: "an opacity slider in the layers window", "a button EDIT that opens up the sheet artboard settings window",
  "the paper edges and corners become adjustable and the whole paper movable by click and drag", "a pop up windows design template"). Built in
  the sketchbook (`SheetHead.opacity`, `tool/framer.rs`, `scene::Framing`), `ops` (`shared::EDIT_PAPER`) and `apps/pad/popup.js`,
  `sheetlist.js`, `sheet.js`.
- **Decision:**
  - A sheet has its own opacity (0.1 to 1, stored only when not 1). It is not the veil: the veil washes the sheets below, opacity fades the sheet
    itself. A sheet covers what lies under it only when it is paper at full opacity.
  - Of a sketch the opacity fades the marks too, as one, so that crossing lines grow no darker (V274). What lies below it has a value of its own
    (`SheetHead.below`, 0 to 1, stored only when not 1), washed in the paper's tone where the sketch lies. Both change in one step.
  - A layer row is name, opacity slider, eye, lock, up, down and Edit. Edit opens the sheet's other settings in a pop-up, so more rows show.
  - Edit paper is a tool (`edit_paper`, a shared row, planned in Ludwig): a corner or an edge resizes, a press inside moves the paper; one drag
    is one undo step. While in hand the paper takes a press before the instruments on the desk, since a rule often lies over a corner. A page
    moves with its ink; a model sheet moves its paper only, since its drawing is placed in model mm. Esc, or its key again, puts it down. It is
    not on the rail: it is reached from the sheet's pop-up. The drag shows by the
    layer's shift (`scene::Framing`), so nothing is rebuilt until it ends.
  - Every pop-up is rows of controls bound to commands, with a title, a close key and one spacing scale, drawn by one renderer (`popup.js`);
    Escape closes the top one first.
- **Rejected:** an opacity on the ground only (the marks would stay dark on a faded paper); the paper's frame dragged by the client (a rule in
  JavaScript); sheet settings left in the row (the owner asked for room).

## A size is a number turned on a wheel (C3, 2026-12-12)

- **Status:** accepted (owner: "adjustable with a sliding rotating wheel instead of dedicated thickness buttons"). Built in `pen::Size`,
  `Kind::sized`, `pad::WheelView` and `apps/pad/wheel.js`.
- **Decision:** `Size` is a factor on what the tool draws at size 1, kept in thousandths so a pen stays `Eq`, from 1/8 to 16. A wheel turns
  through all of them, past 29 stops a quarter octave apart (2^(k/4), k = -12..=16); a command may set any value in range.
  - Files write the factor (`"size":0.55`) and still read `fine`, `medium` and `bold` as 0.55, 1 and 1.9.
  - Hatch density and letter height follow the size on straight lines through their old values (`Size::through`), so nothing drawn before
    changes. Density is held between 0.25 and 4, letters at 6 px or more.
  - The page sends the place the drum stands at, in stops and parts of one (`turn`, `Size::at`).
  - The wheel says what the current size draws on the screen (px) and on the paper (mm, at the current zoom).
  - The Pad shows the line itself beside the rail, no roller (owner: "remove the wheel graphically and keep the rest"). Holding the key and
    sliding turns it, as do a drag along it, the scroll wheel or the arrow keys. The key shows the millimetres.
  - It is smooth (owner: "feels very stiff with few increments, shall we make more increments and smoothen it giving also option for fine
    picking"). Within a tenth of a stop the drum rests on a size worth finding again: in the pad the stops, in Ludwig the layer's weight and the
    eight line weights of drawing practice, which the stops never hit. The Fine key, or Shift, makes the drum ten times as long, rests nowhere
    and says thousandths of a mm, also under "Size and opacity by Alt + drag on the paper".
  - In Ludwig a size of letters says how high the capitals will be, one of the six heights of V103.
- **Why mm on the paper:** a nib is screen-sized, so the same size lands thinner when zoomed in; the readout says what a line drawn now measures
  on the sheet, the way a pen width is chosen.
- **Rejected:** a slider with free values and nothing to come back to; more stops, for each would still be a jolt, and twice as many take twice
  the travel; a field to type the size in (left out until it is missed: Fine finds every thousandth); a size in absolute mm (a marker and a pen
  would lose their own widths); labels for every stop (only the current one is read).

## The eraser has three ways and never takes ink outside what it marks; entries differ in kind, not value (B18, E4, H5, 2026-12-12)

- **Status:** accepted (owner). Built in `tool/eraser.rs` and `cut.rs`.
- **Decision:** the Pad's erase group holds three entries on the one `eraser` command, as `Erase::{Item, Circle, Window}`:
  - item takes each item the pointer touches, whole;
  - circle takes what a circle swept along the pointer covers; its radius is a style value, set as a nib's size is (C3);
  - window erases by a dragged rectangle, as "A window takes by the way it was dragged" says.
  - No way removes ink outside the area its gesture marked.
  - Circle and leftward window cut strokes and lines at their edge. Each piece is a new item with the original's pen and place; a piece shorter
    than 1.5 px is dropped. Fills and notes are never cut: they go only when held whole. One gesture is one undo.
  - In `cut`, inside is strict, so a touch or a tangent cuts nothing.
- **Catalogue rule:** an entry with an id of its own is a variant of its command, differing from the plain entry in kind. A colour or a fill
  pattern is a value on the style, never an entry. So the colour, red and ochre pencils fold into the pencil (E4), and section liner, wash and
  screen tone into one fill key (H5). Old books and prefs read the removed ids as the pencil with its colour, or the fill (`pen::FORMER`,
  `prefs::renamed`).
  - Picking another variant of the command in hand puts that variant's tool in hand. Another entry of the same kind keeps the tool and any line
    in progress.
  - Run by its command id, a command with variants runs as the variant last picked.
- **Wash:** erase is rose, as Ludwig's change group, since both alter what exists (L14).
- **Rejected:** cutting at an item's bounds (a circle would take whole long strokes); erasing by a mask (it never leaves the file, and its pieces
  could not be selected); the eraser as a medium in the draw group (it draws nothing).

## A window takes by the way it was dragged (A12, 2026-12-12)

- **Status:** accepted (owner: windows are rectangular, Shift draws the freehand loop, dragged left takes what it touches, dragged right only
  what lies within). Built in `hit::Window`, `tool/select.rs`, `tool/eraser.rs` and `tool/sweeper.rs`.
- **Decision:** every window drawn with the pointer is a rectangle from the press to the pointer. Dragged right it takes what lies wholly inside;
  dragged left, whatever lies inside or crosses its edge. One type, `hit::Window`, holds the rule for every tool that takes by window (select,
  the window eraser, window hatch). The direction is read on the sheet's x, which is the screen's while the pad's view does not turn.
  - While dragged, a window that takes what it touches is drawn dashed, one that takes what is inside solid.
  - In select, a plain window replaces the selection; Shift draws a freehand loop that takes what it touches and adds it. A window smaller than
    the tap slop is a tap.
  - The window eraser erases nothing outside the window (R6): dragged right it takes the items wholly inside; dragged left it takes the ink
    inside and cuts what crosses the edge. Taking whole items there erased long strokes outside the window (the owner's fault report).
- **Why:** the convention most drafters know from desktop drawing programs, and one rule across tools: a window never means one thing in select
  and another in erase.
- **Rejected:** a freehand loop by default (the owner found it strange for a drafting tool); a leftward eraser window that takes whole items (it
  erases ink the window never covered).

## A pad draws only where the drawing shows (F9, 2026-12-12)

- **Status:** accepted (fault report, owner: nothing drew). Built in `pad/sheets.rs` (`work_on`, `top`, `barred_at`), `pad/command.rs` (load,
  undo) and `pad/prefs.rs` (`sheet`).
- **Fault:** a load made the bottom sheet the one worked on, so with paper sheets above it every stroke and erase went onto a hidden sheet.
- **Decision:**
  - After a load, and after an undo or redo that takes the sheet away, the pad works on the topmost live sheet that shows (the topmost live one
    if none shows). One function holds the rule.
  - The stored record (prefs) keeps the sheet last worked on and takes it back if the book still has it live.
  - A press of a writing tool where a shown paper sheet above the one worked on would hide the drawing is refused with a notice naming both
    sheets ("Sheet 1 is under Sheet 2"). An endless paper hides every point, a sized one its page; trace sheets veil and never hide. The press
    decides for its whole contact and the tap series it opens.
- **Rejected:** moving to the covering sheet on its own (the sheet changes under the hand); dimming the sheets above while a lower one is worked
  on (the pad shows the drawing as it will look).

## Interaction: grouped tools show the last used; taps are a recognizer (2026-12-12)

- **Decision (all of Ludwig, not only the pad):** a group of related tools shows the one used last; one press uses it, a hold or hover opens the
  group, and the group's shortcut picks its current tool. Positions never reorder by frequency; radial and group layouts are fixed or pinned by
  the user, so the motion becomes memory. Adaptive menus measured slower than static ones, and users preferred ones they control.
- Multi-tap is a pure state machine fed with timed pointer events (`ludwig_sketchbook::taps`): a press counts on when it comes within the gap
  after the last press's release (500 ms by default; a setting from 250 to 1200 ms) and within 24 px (mouse) or 40 px (pen, touch). A press that
  moves past the slop is a drag, never a tap and never dropped. Actions on two taps fire at the press; a single-tap action that a double tap
  would contradict waits for the series to settle. The pen latch goes down on a double tap and lifts on the next press (default, the owner's
  choice) or, as a setting, on a double tap; a release never lifts it. Recorded traces replay in tests.
- **A double tap that always works (A13, R7.1):** four rules, each from a fault that was found. (1) The gap runs from the release, not the press,
  so a slow hand that holds each click still pairs. (2) A press that pairs with the press that lifted the pen belongs to the stop, so a double
  click to stop never latches again or leaves a dot. (3) A timer tick settles a series 120 ms later than an input would, because the page's
  frame clock can run ahead of a press still queued. (4) The client sends the system's click count with each mouse press, and a count of two or
  more pairs a press within 2 s and the radius that the rules here missed. One residue: if the series had already settled, the first tap's dot
  stays under the stroke's start. **Rejected:** learning the user's rhythm (hidden state; the setting and the system count cover it).
  **Would reverse:** traces where a pair inside the gap still fails.
- **Rejected:** "most used first" reordering; per-tool timers in client code.
- **Would reverse:** measured trials on our own users showing an adaptive group beats a stable one.

## The pad hands you what you used last (2026-12-12)

- **Decision:** the pad keeps one settings record (`pad/prefs.rs`): the tool last picked in each group, the style, how a latched pen lifts, the
  calibration, the paper last given to each kind of sheet, and the last scale. The chrome carries it; the client stores it and passes it back at
  start; the pad keeps what is still valid and drops the rest. The pad never reads storage itself.
- **Why:** the owner asked that the interface stay in the background and hand over what was used last.
- **Rejected:** saving settings inside the book (they belong to the person and the device, not the drawing).

## The section hatch's material is a value on the hatch key, its choices a grid by group (V29, 2026-12-16)

- Ludwig 2D's hatch key carries a Material value first among its values, as the light hatch carries its pattern. It opens one row a group
  (walls; concrete; joints and finishes; metal, wood and glass; ground), at most four keys a row, the group's name after the row; a key's name
  takes that place while the key is hot. Up and down go a row, round from the ends; left and right go along it. Each key shows its material's
  section in a square.
- The material is a style field, kept with the preferences; the `style` command sets it, so the hand and the agent share it. A pick lays the
  style's material, concrete until one is chosen; a style saved without it reads as concrete.
- **Why:** the owner chose B on the N5a board: the rows are short, so the hand travels less, and they follow the catalogue's families.
- **Rejected:** one column of fifteen (A: long on a laptop); a list with every name written (C: wide and tall).
- **Would reverse:** a catalogue that outgrows five short rows.

## The small comments: what a person tried and expected (V155, SC1 to SC4, 2026-12-24)

- **A command asks for what it needs** (SC1): started with nothing picked it has things picked first, and it begins where the hand does.
- **The 3D view turns about what is seen**, and says one line until something is picked (SC2).
- **Picked things show their own values**, and nothing moves under the pointer (SC3).
- **Sketch and Art** (SC4): what went round a centre keeps its points on the arc, unsmoothed; its reading stands outside the arc. A squeegee
  pull that starts beside a shape prints it. A line with less than some 4 px of width inside is a pull, not a piece. Notes break between words,
  at 12 em on a sticky note and 30 em on the sheet; the breaks are kept in the text, as a page can't be asked again how wide its letters were.
  A light hatch goes where its outline is dragged, and the outline with it; what is picked, coloured or deleted is the picked one alone.
- **Rejected:** a group made of a fill and its outline (a colour would then change both); a square under a short note.
- **Would reverse:** a person who wants two instruments out, such as a set square on the rule.

## One of a few is one switch, in every window (V279, 2026-12-27)

- A row of keys of which exactly one is always chosen is one switch, as the modes are: a thin line round all, the inked thumb under the word
  chosen (`oneOf` in `popup.js`, `joined` in `dom.js`, `.switch` in `windows.css`). Signs without words have the rectangle of a command key,
  and its outline round the one chosen.
- Not for long lists (stocks, colours, names), for rows where several can be on, or for keys that do something.
- On dark paper every sign in a window turns light by one rule, as do the command keys at rest (`keys.css`); one under the pointer or in hand
  has its light face and keeps its dark sign. `tools/pad-check/dark.mjs` measures each sign against the paper.
- **Why:** the owner's wish; one look says "one of these", so a row need not be read to know what a press does.
- **Would reverse:** a choice that grows past five words, which then becomes a drop-down.

## Windows come in three widths (V620, V622, 2027-01-02)

- **Decision (owner):** a window is one, two or three thirds of 730 px wide: 236, 483 or 730, with 11 px between. Three narrow ones, or a narrow one and a
  wide one, so fill the same width. One third: Properties, Choose by, Assist, Scale bar, Grid, Settings. Two: Layers and sheets, the command line, the AI chat,
  Scenes, the settings of a sheet, line types. Three: the file window, the view menu, Materials, Export, Pens and papers. On a phone each is as wide as the phone's column.
- Heights are free: a window is as high as what it holds, up to the room there is. Each says its thirds to `PanelFrame`; `tokens.css` has the three numbers for the rest.
- **Tiles (`tiles.js`):** open windows of a corner stand over each other at the keys. One without room there becomes a tile beside them, where it can stand
  lowest. Only then do they share the height, and last of all the one unused longest folds to its head.
- A window drawn larger by hand keeps that; a double click on an edge gives back that one size.
- **Why:** before, a window's width hung on how many were open, so it jumped when another came.
- **Rejected:** widths of their own for each window (nothing lines up); thirds of the screen (on a wide screen a list of five words is 600 px wide).
- **Would reverse:** screens so narrow that two thirds and the drawing do not fit beside each other, but are no phone.

## A sketch over the model stays with the place it was looked at from (V274, V278, ON5 b, 2026-12-27)

- Sketch, pressed in 3D, lays tracing paper over the view, or takes up the sketch from the very same place. What is under it does not move:
  the sheet's units are the view's own, a camera's (its half height is 1) or the plane's of a parallel view, in mm.
- The sheet's anchor is `View` with the name `eye` (`placed::eye_anchor`), so no drawing lies there and it is no figure: it is not placed on a
  page and does not show in 3D.
- The page paints the model under it (`under3d.js`), as it is now and in the look of the view last seen in 3D, again 150 ms after a change or
  a zoom, until the sketch is left. Then it keeps the picture it had, as its background (below).
- One only sketches there: leaving Sketch takes up the drawing from before. An empty one goes; a project keeps at least one drawing beside them.
- **Why:** the owner's choices: follow the model while one draws, and keep what was drawn over (V402), as marks lose their sense when the model
  moves on. Its background's eye, shut, shows the model of now.
- **Its background** (ON5 c, V284): a key in the list of sketches keeps what shows behind the sketch (drawing, model or shared screen). Model
  and shared screen are kept without asking when one turns from the sketch or the sharing ends, unless it has a background. It is one undo step
  with the last mark. The picture is packed for the eye (76 KB, not 1.77 MB), on a locked layer of the sketch under its marks (system
  "Behind"); taken again, it replaces the old one. It follows the sketch when that is hidden, locked, renamed or deleted, and shows only while
  the sketch is in hand (`Scene::sync`), else it would hide what one works on. It is never one of the drawings.
- **Rejected:** drawing on the canvas of 3D, where no pen, layer or file reaches.
- **Would reverse:** sketches that should turn with the model, which are drawings on a plane in it.
