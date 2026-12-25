# Decisions: Pad tools, instruments and interaction

How the Pad's tools, instruments and keys behave in the hand. The index is [DECISIONS.md](../DECISIONS.md).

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
- **A finger:** two fingers zoom in the middle of a tool and keep its picks; where a hint names a key of the keyboard, a small key
  stands there (Done, Cancel, Close, Next, Level, Upright), also in the open command line; Shift's stays down until it is pressed
  again or the tool names it no more, and words that begin with a key keep the rest (LC5). On a narrow screen the hint wraps. `tools/pad-check/touch.mjs` drives a phone
  and a tablet with fingers alone.
- **It says what the drawing does not show:** section, elevation, floor plan, break, equal parts, boundary and laser. Mirror needs no
  words, as its image is seen.
- **Files a new command touches:** 11, as after G4; the held steps are written again by one line. **Lines:** 1,741 out and 1,591 in,
  tests counted in. **Speed:** one step of all the tools 176.6 µs before, 177.3 after.

## An instrument moves from its body and turns about a centre mark (D15, D16, D17, 2026-12-16)

The owner: no move key, just press anywhere and drag; the rotate key had become small, with a plus; rotation and
size should turn about a centre the person places; two-finger turn on touch stays. So the move key goes and a press
on the body moves the instrument (the drawing strip inside its edges still draws, D14). The grip shows a ring arrow
10 mm across at the size knob's line weight (1.15 px), in place of the cross. A centre mark, a cross 8 mm across with
a small circle, starts on the pivot. Select drags it anywhere, on or off the instrument, in instrument mm, so it
follows every move, turn and size. The grip's turn, the knob's size and the turn chip all go about it; a double tap
on it puts it back on the pivot. A drawing tool gives way: an edge or the protractor's ray centre wins over the
mark, so a stroke can start on the zero. The mark is kept with the desk (`centre`, written only when moved) and on
the shelf, and a sized instrument scales it with its form.

- **Replaces:** the placeable move and rotate handles (a double tap on a cross, a drag, Esc to finish), with their
  `move_at` and `rotate_at` settings; older settings still read, the two fields ignored.
- **Would reverse it:** a person who wants to move an instrument while a drawing tool is in hand and the body is
  all drawing strip, as on a narrow rule.
- **Size:** the pad 171,471 B gzip, 876 B smaller.

## Round glasses and a cocktail glass: lenses drawn again, not copied (D10, D11, 2026-12-13)

Two pad instruments of character lie on the desk beside the drafting set, each one fixed size and true on the paper
(amended 2026-12-16, D18: was on the glass, so a view zoom seemed to scale them; the owner wants one size beside
an A4).
The round glasses have black rims 5 mm thick round 46 mm lenses, an arched bridge (their grip) and rounded end
pieces with steel rivets, the bridge and end pieces as thick as the rims (amended 2026-12-16, D19: were a thinner
bridge and square hinge blocks, which did not match the round rims). The cocktail glass is seen from above, 110 mm across the rim: a clear rim round the drink, and an olive on a
steel pick leaning out over the rim (the olive is its grip). Each rim's outer edge holds a stroke to its circle. A
lens is data in the instrument's form (`Lens`: centre, radius, power, thick edge, tint, liquid) and a part of its own on
the wire (`Geom::Lens`, kind 7); the glasses' lenses enlarge 2 times inside a thick glass edge 4 mm wide (D19: were
1.6 times, with no edge; the owner asked for a thicker, more distorting lens), the drink 1.1 times under a straw
tint. Through the thick edge what lies beneath shows 0.7 times, so the picture breaks at the edge's inner line as it
does in a strong lens, under a deeper tint with a lit lip. The painter
fills a lens by drawing again what lies beneath it (the desk, every layer and the instruments below) through the
view scaled by the power about the lens's centre, clipped to the lens, then lays the tint, a darker rim and a glint
lit from the screen's top left. A press on a lens takes the instrument, as on its body. A pencil or pen stroke stops
where it meets a lens, and one begun on a lens (the pen while a finger holds the instrument) is void; a stroke held
to the instrument's own rim still runs inside it (amended 2026-12-16, D10: the owner chose "lens blocks"; a stroke
used to pass under a lens). The drink is a liquid lens, sent in a look of its own (`Look::Liquid`, 6): its glint
and a warm light thrown across its far side drift on a slow figure of eight, once round in 14 s, while its rim's
shade tilts the other way. The page draws the view again 15 times a second only while a liquid lies on the desk, and
never under reduced motion (amended 2026-12-16, D11: the owner chose a moving light; the light was still).

- **Rejected:** copying the screen's pixels into the lens and scaling them (blurred at 1.6 times, and it would show
  the instruments above it too); a lens you draw through (the pen would land where the sheet is, not where the lens
  shows it); a liquid that moves its picture (ripples redraw what lies beneath every frame); a light timed in Rust
  (the light only shows, so the page keeps its clock); the architects' names in the UI (open).
- **Would reverse it:** the redraw costing frames on a full sheet (the cull to the lens's box keeps it to what it
  shows; a thick edge draws it twice); the owner wanting to draw through the lens, or a
  stroke stopped at a lens feeling like a lost stroke; the drink's 15 redraws a second costing frames or battery on a
  full sheet (then draw only the lens's box).
- **Size:** 155,000 B gzip, up 2.3 KB.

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

## The protractor and the template come in sizes, set by a knob (D8, 2026-12-12)

The protractor and the shape template carry a size knob, a square dish beside the round grip (on the template, at
the other end of the grip's row). A drag on it resizes the instrument about its centre mark (amended 2026-12-16,
D17; was its pivot) by the pointer's distance from the mark, settling on the nearest size: the protractor at the common 100, 150, 180, 200, 250 and 300 mm
across, the template at 0.75, 1, 1.5 and 2 times its plate. With Alt it goes freely between the smallest and the
largest, the protractor by whole mm, the template by twentieths. A double tap on the knob brings the standard size
back (150 mm, the plate as made), as one on the grip brings it level. The size is read beside the knob while it is
dragged, and kept with the desk in the settings (`size`, written only when not 1) and on the shelf.

A resized instrument is remade from its form, not magnified: the protractor's dial and the template's holes grow,
while the engraving keeps its height and the margins their width, as on a larger real one, and the template's
figures read the holes' true size. The others keep one size (D12).

- **Rejected:** scaling the body as a picture (the lettering would grow with it, and the template's figures would
  lie); a size setting in a panel (the instrument is where the hand is).
- **Would reverse it:** the owner wanting other plates (a template of other shapes) rather than one plate in sizes.

## The eraser is drawn as a rubber block at its true width (D7, 2026-12-12)

The item and circle erasers show, at the pointer, a rubber block in a card sleeve leaning up and to the right
(`tool/look.rs`), drawn in the tool's draft in screen px so it reads the same at any zoom. Its round end is centred
on the pointer and is exactly as wide as what the eraser takes: the circle eraser's circle, or twice the item
eraser's reach. The item eraser's reach is 6 px (was 4), so its block (12 px across) can be seen beside the
pointer. The window eraser shows only its window. A finger that lifts leaves no block behind; a mouse or pen keeps
it where it hovers.

- **Rejected:** a cursor image (the client's cursor knows neither the zoom nor the width); a block of a fixed size
  for the item eraser (it would claim a width it does not take).

## The instruments a size smaller, to fit a laptop screen at true size (D12, 2026-12-12)

The rule, the set squares and the drafting head are sized on the glass, so a laid instrument is as large on the
screen as the real one. At the first sizes (rule 300 mm, 45° square 250 mm, 30/60° square 300 mm, head 300 and
200 mm) the rule and the 30/60° square were wider than a 13-inch laptop's drawing area (about 280 × 160 mm) and
the 45° square (177 mm legs) taller, so none lay whole in view. Each now takes the next common stock size down:
rule 200 mm, 45° square 200 mm on the hypotenuse (141 mm legs), 30/60° square 250 mm on the long leg (144 mm short
leg), all three inside that area; head 200 and 150 mm, which with its disc is still about 250 × 200 mm. The
protractor (150 mm) and the template (200 × 110 mm of paper) keep theirs as their standard size (D8).

- **Kept:** true size through the calibration, and the stock's naming: a 45° square by its hypotenuse, a 30/60°
  square by its long leg.
- **Rejected:** scaling the bodies with the screen (the rule would stop being a measure of the glass); a size
  setting per instrument (no request; one more value to keep).
- **Would reverse it:** the owner finding them too small on a large screen; then a size choice per instrument.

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
for as many taps as needed, so the lifecycle table lists it with the tools. It leaves the pen in hand alone.
In Ludwig the item also goes on the layer the style came from; in the pad it does not, as the pad has no layers (V119,
2026-12-22).

- **Rejected:** taking the style into the pen in hand as well (an eyedropper); asked of the owner.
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
  `scene::Framing`), `ops` (`shared::EDIT_PAPER`) and `apps/pad/popup.js`, `layers.js`, `sheet.js`.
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

## Drafting instruments lie on the desk; pose on the paper, size on the glass (2026-12-12)

- **Decision:** the pad's instruments (rule, set squares, drafting head, protractor, shape template) are aids on a
  desk above the sheets, never items in the book. Their places are settings (`pad/prefs.rs`), so a pad hands back
  the desk as it was left. An instrument's place and angle are in sheet units; its body is sized in glass mm
  through the calibration, so a 200 mm rule is 200 mm on the screen at any zoom, and its ticks read drawing lengths
  at the sheet's scale. The template is the exception: its holes are paper sizes, so it is paper-sized. So are the
  round glasses and the cocktail glass (D18), which lie beside an A4 at their real size.
- The pen is captured only where a stroke starts: a press on paper within a band (12 px fine pointer, 20 px touch)
  of an edge holds the stroke to that edge until it lifts; the stroke records the guide it followed. A press on a
  body moves the instrument without turning it; its grip turns it with 15° detents (2° pull) and a level and plumb
  hold (8° pull); two fingers turn and move it. A window or hole is paper. The desk takes a press only when no
  contact is active, so it never steals the press that lifts a latched pen.
- The compass is a tool that draws with the current medium (needle, open, set, swing; a tap lifts), shown as a bow
  compass up to 140 mm radius on the glass and a beam compass beyond. Shift (or straight mode) draws in 15° steps
  with the level and plumb hold and shows a rule along the line.
- Every instrument is data: body rings, edges, scales, a grip. One capture routine, one view builder and one
  painter path serve them all; the painter gets each coat with a look (acrylic, metal, engraving, mark) and no
  rules. Angles are unit vectors from closed-form and literal tables; readings use an own arctangent of + − × ÷ and
  √, so every target reads the same.
- **Why:** the owner's direction that the instruments come back as real drafting instruments that hand over what
  was used last; a stroke must stay on the paper line it was drawn along through any pan and zoom.
- **Rejected:** instruments as book items (they would print and merge as marks); sizing instruments in paper (a
  rule shrinks to nothing zoomed out); capture during a stroke (a line jumps between edges); summoning aids from
  the screen border, or cycling aids by tapping a grip (both claimed in a 2011 patent on multi-touch drawing aids).
- An instrument is picked from the Tools key like a tool, but it is laid on the desk (picked again, put away) and
  the tool in hand stays. Straight lines are the same kind of entry: on, every guided stroke runs on the quick rule
  without Shift; R toggles them. One lies out at a time, and the next takes its place (V155: before, they piled
  up). A fresh one is laid in the middle of the view; one put away comes back where it lay when that is in view, moved as
  little as shows it whole.
- **Would reverse:** trials showing that a desk per sheet is needed.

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
