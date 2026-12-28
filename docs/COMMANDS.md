# Commands shared by Ludwig and the Pad

Ludwig and Ludwig Pad share one command table. A command is declared once:

- id, name and group;
- icon and colour role;
- keys and alias;
- parameters and lifecycle;
- the surfaces that host it.

The table is the crate `ludwig-ops` (`crates/ops`): one static row per command, in three sections (shared, Ludwig only, pad only). Each program hosts a subset, and a surface binds ids and never redefines a command. A row declares a command, never a preset: a pencil colour or a hatch pattern is a value the host's entry carries, so a medium has one key and one command, whatever colour it draws. A domain handler describes typed parameters, checks and examples for its command ID. The host builds forms and agent schemas from the commands it can execute. The table is an explicit static list, so it is the same on native and wasm. See DECISIONS "Ludwig and the Pad share Rust cores".

## Lifecycle

| Kind | Starts | Enter | Esc | A new command | Example |
|---|---|---|---|---|---|
| operator | runs once; may ask for points | finishes; one undo step | cancels; the document stays byte-identical | finishes it, then starts | extrude, offset |
| tool | stays in hand across gestures | keeps what is in progress | drops what is in progress; with nothing in progress, puts the tool down | keeps what is in progress, then switches | pencil, select, line, match properties |
| aid | lays an instrument; it outlives the command | keeps it on the desk, back to the tool in hand | removes it if its own command is current | leaves it on the desk; another aid takes its place | scale rule, set square, protractor |
| instant | done at once | — | — | — | undo, zoom fit, delete, save |

An operator that works on what is selected, started with nothing selected, has it picked first: each click and each window adds,
and Enter, or a right click, goes on (SC1, V155). Delete, Group and the like still say that nothing is selected.
What is selected before any other command is what that works on too (V219, V226): Extrude, Revolve, Hatch, Area, Combine and the
commands on solids take all of it, Offset and Break one path, and a command that must be shown a side, an edge or a point says so.
Solids picked in 3D go the same way.
What is on a locked layer can be picked and looked at, but a command by hand works on the rest and says how many stay as they are; a
group with one of them stays whole. A call by a program that names a locked thing is refused, so that it knows. Extrude then takes its depth typed, or from a first place to a second.

**Properties** (`PR`, V235) opens and shuts a window over the AI window's place, at its key bottom right, which is there while
something is chosen, on the sheet or in 3D. It tells what the chosen things have in common, "Several" where they differ, and a change
goes to all of them that have it, as one undo step: layer, colour, line, thickness, fill, the size of a text, and all that `describe`
says of a solid. The book says the rows and the call behind each (`book/src/chosen.rs`); the page runs those calls. Match stands at its foot: press it and
click a thing, and all that is chosen takes that thing's layer, colour, line and thickness as one step; Esc or Cancel lets go of it. The command
`match` goes the other way round, from the one thing chosen to each thing clicked. A layer, a colour, a line and a material are typed by name into a
list that shortens, or pressed there; a colour may also be typed as `#A84A2C`. What follows from the rest, such as a length, has a lock.
Where things of several kinds are chosen, keys on top say how many there are of each ("All 10", "Lines 4"): one of them shows and changes that kind
alone, and only its things stay lit; all stay chosen (DS5).

**Choose by** (`QS`, V234, V286), a key at the bottom right under Properties', chooses by what things are: kind, layer, colour, line type, thickness and
fill on a sheet; role, material, level and layer in 3D. The window is a stair: each step keeps some of what the one before it left and
says how many, and under it stand the values that still divide the rest. What the pointer is on lights up first and is not chosen yet.
Any step may be taken away. Things on a locked layer are not counted; the window says how many. It starts from what is chosen, where that
is more than one thing, else from all there is. A command that asks what to work on is given what is chosen. Any other change of the
choice starts it anew. A program says the same in one call: `inspect` with `what` as `items` and `like`; `narrow` in the answer
tells what they differ in. The rules are in `book/src/sift.rs`.

A broken line has lengths of its own where the window's Lengths say so (V240): the line and the gap in mm on paper, tied (one takes the other
along) or not. The call's `dash` says them in line widths, `dashed 10 5` or `dotted 4`, so that they grow with the line's thickness; the same is
drawn in 2D, 3D and print, and the exchange file has a line type for it.

With Select, a click on a line of a grid of the building, or on its name, chooses that line, and the next click there all of the grid; Shift adds a line. A chosen line
is dragged, on a plan and in 3D, or moved with M or Enter and a number, or with an arrow key by one round step, and what stands on it goes along unless
`Alone` says no (Tab). In 3D a drag from a name or a chosen line moves it.
Properties then tells the grid's look; its lines have a window of their own, behind the key over the one of Layers, in 2D and 3D: the numbers, the letters,
the floors and the look, one at a time, or numbers and letters side by side where it is wide. Lines that stand equally far apart share a row, `2–8  7 × 7 200`:
a press on its name spreads it, one distance typed there goes to all of them, and `7x7200` says how many as well (`grid` with `grid_line` `2-8` and
`after` `7x7200`). Each line has its name, how far it stands after the one before, a lock and a key that takes it out. A step that is changed pushes the
lines behind it along, up to the first that is locked: that one and all after it stay. At the foot: Shown (the layer, so all grids), Lock all (`held` alone)
and Add line (`row` with `after`). Under Look: Text, Corner, Turn, Name in order where a line stands out of it (`in_order`), Explode, and Delete, which asks once
more; the delete key leaves the grid and says so. What stood on it stays where it is.
By hand its steps go the way the pointer lies, and on that way until the pointer moves; `6000,6000,4500` or `3x6000` lays several in one go.

**The layer commands** go by pointing: what is picked tells the layer, or its name is typed. With something picked they work at once; else they
ask, each click adds, and Enter goes on. Layer alone (`LI`) hides the others, and the same again brings back what it changed, but for
what was changed since; `LF` has the others faded instead: thin, on paper too, and no hand takes them. Hide (`LH`), Lock (`LK`), Work on (`LW`) and Put on layer (`LP`) do
one thing each, and `LS` shows and unlocks all. Each is one step to undo. They have no key on the rail; the window of the layers has Only this and Show all.

- **At rest:** a tool runs until Esc with nothing in progress, a tap on its pressed key, or another command; put down, the program rests in select (`ludwig_ops::REST`), and a key that shows another tool of select's group is not pressed. At rest Enter and the space bar repeat the last command.
- **The right button (B25):** in every mode a quick click finishes what is in progress and puts the tool down; at rest it opens the keys that fit what is chosen, where it was pressed: the last command on top, then only commands that would change something (V246). What lies under it is chosen first; beside everything the choice stays. Two fingers tapped on glass open the same at rest. In Sketch, with nothing chosen, a click at rest starts the last command at once (V149). Held, it brings the value keys to the pointer; dragged with a mouse, it turns a view of 3D (with Shift it moves it) and scrolls a drawing, straight up and down or sideways, as the wheel does that is rolled meanwhile (V318).
- **A mouse's wheel (V287, V288, V318)** zooms to the pointer in every view; pressed, it moves the view, and twice, it shows all. With Shift the drawing goes up and down, with Alt sideways. **The left button** picks, draws and takes places, and moves no view. A trackpad slides the drawing, turns 3D and zooms with a pinch; the two are told apart by the scroll's own numbers (`apps/pad/scroll.js`).
- **The windows (V289):** Ctrl 1 Properties, 2 Choose by, 3 Layers, 8 the AI's, 9 the command line. On a Mac that is Control, as a browser has Cmd with a number.
- **A number typed with the command line shut** goes to the command that waits: the line opens for it and goes with it. At rest and in Sketch a digit is the opacity's.
- **The pointer says what a click does (OC19):** an arrow selects, blue over a thing that the click takes; an arrow with a command's sign picks
  what that command works on; a thin cross with the sign takes a place for it; a hand holds the view (`apps/pad/cursor.js`).
- **Trim and Extend** take one line at a click, or all that a drag crosses, each where it is crossed, in one step. Shift turns one into the other while it is down. Tab reckons with every edge as if it were drawn on past its ends (`drawn_on` in a call). A number makes Extend run an end on by so much, whatever is there (`longer_by`); 0 is back to what it meets.
- **Fillet and Chamfer** leave the corner sharp with Shift down at the second pick; the length stays for the next one. On a corner that is round already they change its arc; between two separate lines they change the arc or the cut that they made there, and leave one drawn by hand alone. A cut corner within one path is a side like any other.
- **Offset** goes a typed distance to the side that is picked or, after the word `through`, through the point that is picked (`through_point`).
- **Hatch, Boundary and Area** close a gap that is too small to see at the zoom of the screen, and say so; a call names the widest (`gap`).
- **Dimension** takes a whole circle or arc at a click on its line, its quarter or its middle; a second point makes it the distance between the two.
- **Scale** takes a factor, or two clicks: a point of the thing, then where that goes.
- **Undo while a command asks for its things** lets the last pick go, on the drawing and in 3D; with none picked it undoes what was done before.
- **Undo with something in progress** takes back its last point, and the command goes on from the point before; when none is left, undo
  takes back what was done before. A line's pieces are kept one by one, so each goes with its point.
- **Words from elsewhere:** the line also runs a command by the word that drawing hands know it by, such as `explode` or `pline` (`ludwig_ops::table::KNOWN_AS`), and answers with our name and its letters.
- **C closes a line in progress (B25):** the last point joins the first, and the tool stays in hand.
- **Values follow the command:** a value key shows only while a command that reads it runs. Select reads none; a selection brings the colour, and a pick recolours the selection as one undo step.
- **Keys:** only the current command's key shows pressed. An aid on the desk has a quiet mark of its own, not a pressed key.
- **Cannot start:** a command that cannot start gives its reason to the hand, the search and the agent alike (`ludwig_ops::Needs`). It never does nothing in silence.
- **A typed number wins (not built yet):** a value typed during a drag will replace the pointer's and give that exact result.
- **Removing an aid:** its key again, or a double tap on its body. One aid lies on the desk at a time. The key of one that is out but
  out of sight brings it into view.
- **Esc in turn:** with a line in progress and an aid current, the first Esc ends the line, the second puts the aid away, the third puts the tool down.
- **The machine:** `ludwig_ops::Lifecycle` holds the tool in hand, the current command and the aids out. A host feeds it what the user did and carries out the steps it returns (keep, drop, hand, lay, remove, run). The pad runs it now; Ludwig's client will run the same machine (W4).
- **By id:** the pad's command `{do:"run", id}` starts any command it hosts. Its chrome lists the keys of every hosted command as chord strings (`primary+shift+z`), and the client's keymap is a lookup in that list.

## Modes

A mode is a profile in `ludwig_ops::modes`: named groups of rows, in rail order. Each group is one key with its last
used command on top and the rest beside it (S2); a row a program has not built holds its place and stays hidden, and
a group with nothing built hides (V15). A row's modes are read from the profiles. Where both programs host a row, the
mode says whose gesture it takes, as a host does: 2D Ludwig's exact one, Sketch the hand mark for a hatch, a text and a
dimension, and the exact one for the shapes.

Every mode begins with Select, Move and Change, then has its own groups, and More comes last (V273).

| Mode | Its own groups |
|---|---|
| Sketch | Draw: pencil, free line and the media · Shapes: line, polyline, rectangle, polygon, circle, arc, ellipse, smooth curve · Instruments: scale rule, set squares, drafting head, protractor, shape template, compass, glasses · Notes: text, sticky note, paper tape, hatch by hand, plain dimension · Craft: what cuts, prints, types and glows |
| 2D (`design`) | Draw: line, polyline, rectangle, polygon, circle, arc, ellipse, spiral, smooth curve, construction line · Annotate: dimension, level mark, leader, text, section hatch, boundary · Area · Solids · Issue |
| 3D | Solids. A view of 3D is in hand, alone or beside drawings, so a row that works on the drawing alone has no key here and its shortcut does not run. The places to look from, the looks and the kept views (`view`, whose `dress` says a look and whether the drawn figures are seen) stand at the top right |

Each mode remembers the tool it was left with, and opens with it; the first time it takes the one used last of the group that
draws (`Profile.draws`), in Sketch the pencil. The corners are the same in every mode: left, from the edge up, zoom, layers,
undo and redo; right the command line, AI and properties. A key there that has nothing to do is grey, so no key ever moves.

On no group key: the mark and file (save, open, import, export, print), delete, underlays, the current pen, display
settings, ask.

## Shortcuts

With the command line closed one key starts a command at once; while it is open letters go to it, and only the chords, such as undo,
work on. A key belongs to its command's row in the table, and works wherever the command does. Where two commands share a letter the row
names the modes. A test refuses a key that starts two commands in one mode, and writes this list.

- The letter is the first of the name where that is free. Shift with it is the command's relative or the next of that letter: `C` copy,
  `Shift C` circle.
- A letter that is also a short name means the same command, typed or pressed. A word of two letters, such as `CI`, is for the open line;
  with the line closed its first letter has started a command already, so Shift stands in for it, and the key on the screen says so.
- `C` closes the line being drawn; with none it copies.
- `V`, `E`, `F`, `X`, `C` and `P` are the owner's and stay (V239): `E` erases, in Sketch with the eraser. It deletes what is selected,
  and with nothing selected it asks for it. The Delete key asks for nothing. `W` in Design is kept for walls.
- A command that is listed here and not built yet, such as watercolour, keeps its letter.
- `Z H` goes home. Where a drawing keeps no home yet it asks for one (V238): a window drawn over the sheet, `A` all, `S` what is selected,
  Enter the view as it stands, and typed in the command line a number for a share of all (`80`) or a sheet (`A3`, `600x400` mm) at the finest standard scale that all
  fits it at. The choice is kept, one step for undo; Set home view changes it.
- The keys on the screen say their letter, and their short name while the line is open, small beside the name (V247). Underlined is the
  letter that starts the command alone when the line is closed. Settings, "Letters beside the keys", puts them off.
- A button or a slider just pressed keeps the focus and needs only Enter, the space bar and the arrows: letters still start commands.

<!-- keys: written by the test -->
| Mode | Keys |
|---|---|
| On every drawing | `-` Zoom out · `/` No stroke · `1` `2` `3` `4` `5` `6` `7` `8` `9` `0` Opacity · `=` `+` Zoom in · `[` Smaller · `]` Larger · `C` Close the line · `Shift D` Default colours (Sketch) · `E` `Delete` `Backspace` Delete (Design) · `F` Full screen · `Shift F` Present · `H` Horizontal lock · `L` Lock axis · `P` Previous selection · `R` Reference · `U` Undo · `V` Vertical lock · `X` Swap fill and stroke · `Z` Zoom · `{` Fainter · `}` Stronger · `Tab` Next under the pointer |
| Sketch | `A` Arc · `Shift A` Smooth curve · `B` Brush · `Shift B` Marker · `C` Copy · `Shift C` Circle · `D` Dimension · `E` Eraser · `H` Hatch · `I` Technical pen · `J` Join · `K` Trim · `Shift K` Extend · `L` Line · `Shift L` Free line · `M` Move · `Shift M` Match properties · `N` Pencil · `Shift N` Pen · `O` Offset · `Shift O` Compass · `P` Polyline · `Shift P` Pan · `Q` Rotate · `Shift Q` Align · `R` Rectangle · `Shift R` Scale rule · `S` 45° set square · `Shift S` Scale · `T` Text · `Shift T` Sticky note · `V` Select · `W` Watercolour · `Shift W` Typewriter · `Shift X` Construction line · `Y` Mirror · `Shift Y` Array |
| Design | `A` Arc · `Shift A` Smooth curve · `B` Place block · `Shift B` Make block · `C` Copy · `Shift C` Circle · `D` Dimension · `Shift D` Level mark · `Shift E` Extrude · `G` Break · `Shift G` Equal parts · `H` Hatch · `I` Fillet · `Shift I` Chamfer · `J` Join · `Shift J` Combine · `K` Trim · `Shift K` Extend · `L` Line · `M` Move · `Shift M` Match properties · `N` Boundary · `Shift N` Area · `O` Offset · `Shift O` Move edge · `P` Polyline · `Shift P` Pan · `Q` Rotate · `Shift Q` Align · `R` Rectangle · `Shift R` Revolve · `S` Stretch · `Shift S` Scale · `T` Text · `Shift T` Leader · `V` Select · `Shift X` Construction line · `Y` Mirror · `Shift Y` Array |
| 3D | `C` Copy · `E` Delete solid · `H` Shell · `I` Intersect · `M` Move · `N` Union · `O` Orbit · `Q` Rotate · `R` Rim · `S` Subtract · `V` Select · `W` Work plane |
<!-- keys: end -->

## The command line

Typed commands are the table's own (V150, T1): there is no second list. A word is a row's short name, its id or its name, or the name of a
variant a key offers; case, spaces and signs don't count, so Title block is typed `titleblock`. A test refuses a word that means two
commands in one mode.

- **Enter or the space bar** runs the word. With nothing typed they finish the command and leave it, and at rest
  they do the last one again, whatever kind it is: a line, or a zoom or a save that was typed.
- **In 3D** a word of the drawing's own, such as `line`, goes back to 2D and starts there (V263).
- **As a terminal** (V191): the up and down arrows bring back what was typed, on this visit and before, to be changed or sent again; then
  what was being typed. What was typed and answered, a thousand lines of it, is read back with the wheel, a finger or the page keys, and stays
  where it is read while the drawing goes on; the next line typed shows the end again. This computer's browser keeps the last 200 lines
  typed, in no file.
- **Esc** clears a word being typed; with none it is Esc on the sheet.
- **While a word is typed** up to six commands it may become are offered, each a key: names that begin so, then what everyday words mean, as
  `window` means Subtract. The words are data of each row (`words`), and an agent's search reads the same ones.
- **A wrong word** changes nothing and is answered with up to three names near it; a command of another mode, with that mode.
- **With a tool in hand** the window says what the tool wants next and what can be set of it, the letters that are enough underlined: `d`
  for Diameter, `r20` for a radius of 20, `1:50` for a scale. A press on it does the same, and Tab goes through the ways. A number's name
  alone asks for the number. A tool's own options come before the commands of the same letters.
- **Places and lengths** (T3), in the sheet's units, x to the right, y up, angles counter-clockwise from the right:

  | Typed | Means |
  |---|---|
  | `500,200` | that place; a space after the comma does no harm |
  | `@500,200` | that far from the last place; `@` alone is the last place itself |
  | `3000<45` | that far from the last place, at that angle |
  | `3000` | that far towards the pointer, or back where it is negative |

  A typed place is taken as it is, whatever lies near it. The hand and the line take turns inside one command. A number alone is first
  what the tool measures itself at that step (a circle's radius, the angle to rotate by, a factor to scale by), then a setting that the
  pointer gives, then a length, then the tool's first number. The empty line says which: "Radius, or a place".
- **A tool starts as it was last set** (owner), but for what belongs to one drawing: the figure or block to place, the line in progress, and
  a number that the pointer gives while nothing is typed.
- **While it is open** the keys that type a character rest, as letters go to the line from wherever the caret is. Keys with Ctrl or Cmd,
  Tab and Delete work on.
- **Where:** in every mode, by its key at the bottom right. Closed at first, then as it was left; Sketch, which is drawn in by hand, keeps this for itself.

What only the page can do, saving and 3D's own zoom, the pad asks it for (`LineView::ask`).

A tool says all this itself, in `Tool::talk` (`crates/sketchbook/src/tool/talk.rs`): each option with the fields of the command's call it
stands for. The strip beside the key shows the same words while the line is closed. A field that is no option needs its reason in
`crates/drafting/tests/drafting/options.rs`, which fails without one.

## Which program uses which

Treat this mapping as provisional while the 2D kernel sequence is active. Qualify an operation's model result,
selection references, refusal and undo in Ludwig 2D before deciding which rows both hosts can give the same
contract. File, history, navigation and selection are the first candidates for shared contracts. Pad's
pressure-sensitive ink, paper and physical instruments have their own interaction semantics. Exact
constructions and model-bound measurements establish Ludwig's precision contract. A paired command can
share a construction without sharing its result or the way it is started.

Whether a row works is no word in the table: it follows from what binds it. The rows that nothing runs yet, each with its
reason, are the list in `crates/drafting/tests/drafting/table.rs`, which fails when it is not exact (X8).

**Shared:** one behaviour, one icon, both programs.

| Command | Ludwig | Pad | Notes |
|---|---|---|---|
| select | ✓ | ✓ | the pad moves by dragging the selection: Alt copies, Shift held keeps the move level, plumb or diagonal (A9) |
| pan (hand) | ✓ | ✓ | |
| zoom fit / home | ✓ | ✓ | Ctrl 0 fits the selection in Pad or returns to home |
| zoom | ✓ | ✓ | Ludwig: Z waits for A all, S selection, H home (the view a drawing opens with) or a window drawn by hand, and says so; Z again, Enter or nothing typed is the selection or all, which the pad does at once. The tool in hand rests meanwhile and its line goes on (V190) |
| show selection or all | ✓ | ✓ | on the zoom key: what is selected in the window, or with nothing selected all that is on the sheet (R1) |
| full screen | ✓ | ✓ | F, or a hold on the mark key; the whole screen, with the keys as they are in the window; Escape or the same again leaves it (B21, V130) |
| present | ✓ | ✓ | Shift F, or three quick taps on the mark key; the sheet alone on the whole screen; Escape or the same again brings the keys back (V130) |
| zoom in, zoom out | ✓ | ✓ | one standard scale finer or coarser on pages |
| line | ✓ | ✓ | straight segments in the pen's hand in the pad, exact lines and polylines in Ludwig |
| hatch | ✓ | ✓ | never called fill (H9); the pad's own light hatch by hand, a pattern as a value on one key (H5), by tap, lasso, circle or window (H8); Ludwig's section hatch from the material catalogue |
| dimension | ✓ | ✓ | the pad's is plain: a drag lays it, its number the length where the sheet is to scale and typed where it is not; a tap opens the number (G4) |
| undo, redo | ✓ | ✓ | one gesture, one undo |
| delete | ✓ | ✓ | |
| save, open | ✓ | ✓ | the pad's page saves and opens the book file |
| import | ✓ | ✓ | images and PDF as underlays in both; model formats in Ludwig only |
| underlay: place, calibrate, crop, look | ✓ | ✓ | new (W2); looks: none, mono, sepia, sketch; non-destructive |
| export | ✓ | ✓ | |
| edit paper | ✓ | ✓ | a sheet's paper by hand (F13): a corner or an edge resizes it, a drag inside moves it, a page with its drawing; from the sheet's settings, not on the rail; Ludwig's sheets with plot (O4) |
| print | ✓ | ✓ | new (W3); pages at true scale |
| match properties | ✓ | ✓ | built in the pad (H6): a tap takes an item's style, each tap on another gives it as one undo step; a hatch gives a hatch its pattern; a tap on empty paper or on the source, or Esc, lets it go |
| text | ✓ | ✓ | a note in the hand's font in Sketch; a label in our lettering in 2D, by hand and by call (D1) |
| calibrate screen | ✓ | ✓ | true size on screen |
| ask (chat) | planned | planned | new (W4); the agent uses this table |
| display settings | ✓ | ✓ | one record, `ludwig_ops::display` (L19): the keys' look and size, when they rest and wake, motion, contrast; the pad's `display` command sets it whole |

**Paired:** the same intent, each program its own result: a hand mark in the pad, an exact entity in Ludwig. The pair is the bridge from a calibrated trace to a model proposal (W5).

| Ludwig | Pad |
|---|---|
| circle, arc | compass |
| rectangle | shape template |
| grid, level, section marks | marks (S7) |

**Ludwig only:**
- **view:** orbit, view, work plane.
- **2D construction:** polygon, trim, extend, fillet, chamfer, boundary, offset, move edge, mirror, array. Rectangle, Polygon, Trim and Extend are available in Ludwig 2D with [typed arguments and pointer picks](plane/m4-m8.md#m5-rectangle-and-polygon). Fillet and Chamfer use the [two picks and numeric corner lengths](plane/m4-m8.md#m7-fillet-and-chamfer). Offset takes a [path, a side and a distance](PLANE.md#m9-offset-and-m10-array-after-the-2d-acceptance), and Array [columns, rows and a spacing, or a centre, places and a turn](PLANE.md#m9-offset-and-m10-array-after-the-2d-acceptance). Move edge takes straight edges of one path and how far they go: above zero out of a closed path, or left of an open one as it runs. The edges beside them follow on their own lines. By hand, pick the edge, then where it goes; Tab moves the opposite edge as far the other way, about the centre. Spiral (OC15f) takes its centre, where it begins and where it ends, and goes round in whole turns on the way there; Tab turns the way round. In place of the last point its last radius can be typed, and in place of the turns how far apart they lie (`pitch`). It is made of arcs, 16 a turn unless said, and says how far they lie from the true spiral.
- **on the page:** place view: a figure, a sheet drawn in model mm, shown at 1:N with its middle where it is picked. Tab takes the next figure (L3). New figure, in the sheets, makes one; a program over a saved book calls it, and makes one of a DXF file with Import DXF, which has no key yet (D2f). Pages and figures have different units, so only the sheets that lie with the one worked on show. Dimension and Move edge take the figure's curves through a view.
- **break, join, equal parts:** a path cut at a point, or without what lies between two (Tab); selected lines whose ends meet made one; a
  corner at every even part. Dimensions stay on their piece (F2).
- **stretch, align:** a window's corners and ends go by one step and the lines to the others follow; two points of a selection onto two
  others, turned, and with Tab to size (F2).
- **combine:** closed paths as one, the first without the others, or what they share (Tab). Offset takes a region with its islands too:
  a pick inside it (F2).
- **cut paper, scissors:** a piece out of a drawer of twelve papers, cut to a line drawn round or to a closed shape that is there; then
  the uppermost paper under a line parted in two, or a window cut where the line comes round. Tab tears instead of cutting (A2).
- **neon, LEDs:** a tube or a strip of lamps along a line drawn by hand, or a line or a label that is there, lit; a second click puts it
  out. Ten colours; Tab in LEDs sets the lamps apart (A3).
- **typewriter:** a label with a cell to each letter, struck as its key goes down; on paper 12, 10 or 6 to the inch by the pen's size (A4).
- **screen print:** the squeegee pulled across a closed shape, a tap in one, or a line drawn round; inks over each other multiply. Tab prints
  in dots, whose tone runs out along the pull (A5).
- **laser:** a line or a label to cut, score or engrave, a closed shape to engrave, or a line drawn; Tab for the next job, a second tap takes
  the job off (A6). `ludwig draft laser` and Export for laser write the jobs as DXF, a layer each in the order they are burnt.
- **construction line:** without end, or from a point on with Tab or `one_way`; to snap to and measure from, never printed (F1).
- **level mark, leader:** the height of a point in its figure, in metres with its sign, by a mark that stands level with it, or over a point
  picked first (Tab); and an arrow to a thing with words about it (F4). Both follow their line as a dimension does, and are read through a view.
- **changing what is there by its maker (LC1):** by call, `dimension` or `text` with the `item` and its new `text`, and `hatch` with the `item` and its new `material`, its lines as far apart as if it were laid now. `inspect` tells the text and the material.
- **list of parts:** the parts of a role, or all, on a page with size, count and properties (K2g). By hand a pick puts it, and the sheet's settings put it on or off.
- **figures of the solids:** Section cuts the parts along a line of a figure (S1b), and Elevation shows them as seen from one (K4): the line's two ends, then the side to look at. Floor plan cuts them level (X12): a click cuts at the height shown, 1000 mm over the figure to start with, and a number typed is another height; a program says `level`.
- **solids:** extrude, revolve, bar, stair, loft, sweep, union, subtract, intersect, split, shell, rim. Extrude is built (L4): a closed path of a figure becomes a part, the closed paths in it its holes. Revolve is built (K3b): pick the outline, then the straight line it turns about, one drawn beside it or a side of its own; all the way round, or by the degrees typed, either way. A program says it with `axis` and `degrees`. With a rise (OC15e) it climbs along the line as it turns, up to 100 times round: a ramp, a rail, a spring. By hand Rise is a number beside Turned, and once there is one, Each turn is the third: the height of one turn in place of the degrees. A program gives `rise` in all, with `degrees` or `pitch`. One turn must clear the next, and the outline may not touch the line. Both change the solid they made (LC1): by call its `part` with another depth, `degrees`, `axis`, outline or holes, and by hand Extrude on an outline that has one solid asks its new depth; its places, joints, look and name stay. Bar is built (OC15a): a straight bar between two points in space, round, a tube or, with Tab, of an outline; pick where it starts and where it ends on the figure, with the height of each end typed. A program gives rows of points in `lines`, a whole lattice in one call, and bars of one length are one part in many places. A figure draws the whole of a bar that leans or lies, as it is seen square to it, from the solid itself: on screen, in a view on a page and in a file. Union, Subtract and Intersect are built (K2c): pick the part to change, then each other one, by its outline in 2D or by any face in 3D; a program names them by id, and `remove` lets go of one. Split is built (K2f): pick the part, then one straight line across it; the side that is picked keeps the name, and a program says it with `keep`. Shell and Rim are built (K5a, K5b): type the wall or the size, Tab for the way, then pick each part, in 2D or in 3D; zero takes it away. Shell leaves a wall, open at the front, the back, both or neither; Rim rounds or cuts off all edges round one end. A program says `thick` and `open`, or `face` with `round` or `cut`. Describe has no key: a part picked in 3D shows its name, what it is and its properties, each to be changed there; a program calls `describe`.
- **transform:** move, copy, rotate, scale, align. Copy holds its first point: each further pick makes one more copy until Enter, and `copies 5` makes the next pick a row, each as far on from the one before (by call `copies`). Rotate and Scale keep the original where `C` or the word `copy` asks for it (by call `copy`). Of a solid that stands in several places, the one picked in 3D goes alone, by call its `place`; a copy of it is one more place of the same solid, and Delete solid takes that one away (OC18). Move, copy and rotate take solids too (OC10a): by hand a solid picked in 3D, or the second way of the tool where a solid's outline is selected; by call `parts`, ids or a name for all called so. The motion is one in the plane of the open figure; a solid's own lines go along, unless another solid still stands on them or they are locked (V224); what a solid is cut or joined with goes along, and a copy gets a name of its own. An outline that is moved, copied or deleted takes its solid with it (OC11d). The pad moves by selection.
- **what a part is:** describe (its name, number, kind, material, layer, level and properties, of all its places or of one) and level (a named height;
  a part stands on the one under its foot until another is said). By hand they are the panel beside a picked part.
  A level that moves takes along what stands on it and is bound (LC3): walls and columns that reach up to it, or to the slab there, grow; those
  that reach from it to the next shrink; slabs, beams, windows and the roof over it keep their size. `storey` says how high a floor is, and
  all over it goes along; `alone` moves the level alone. The answer names what goes and what stays. By hand: the floors in the grid's window.
- **site and building:** site, setback, envelope, floors, and the grid (V228): 1 2 3 across and A B C up, laid by its steps
  (`steps_across`: `3x6000 4500`); a building may have several (V231), each with its name, corner, turn and look: `grid` says which one a call
  means, and a name that is not there yet lays one more; what goes along is one rule for all; a line changed, added, held or removed by its name. By hand (`GR`): click the
  corner, then point right or up and type each step, or click where a line goes; Times makes several at once. Clicks of every tool land on its lines and crossings.
  The keys beside it are its look (`weight`, `dash`, `colour`), and Names the height of its names (`name_height`): set before the first click, or a
  key changes the grid in hand. New grid lays one more; a click on a line takes its grid in hand. What it does not say is its layer's.
  A click on a line takes it: point and type how far it goes, or click its place, or Delete. What is centred on a line goes along (`alone` leaves it), where it has a role in the building, as a wall or
  a column; `binds` takes all or none along, and `loose` of describe lets one solid or one of its places loose (V236).
  Explode (`TA`, `take_apart` with `grid`) ends it: each figure that showed it keeps its lines, circles and names as plain ones in one group, and
  nothing goes along with them; by hand a pick on its line tells so and a second pick does it, or the key in the foot of its window, which asks first.
  Restore (`RS`, `restore`) makes a grid again of some of those lines, or a copy of a block of its lines, as they lie now: a line that was moved is
  read at its new place, a deleted one is left out, a new name is kept, and the answer names what no longer fits. `grid` brings back a deleted one.
  Array stands a solid on every crossing of the grid it is nearest to (`crossings`), by hand its fifth way: one click.
  With `rise` (Rise beside the key) each place of a solid stands so much higher than the one before, in one row, one column or round a
  point, and round it more than once if need be: the treads of a stair, straight or spiral, are one part in many places.
  Stair (`STA`, OC15c) lays them by itself, from the figure's level to the next one or between two `levels`: pick the middle of its foot, then which way it
  goes; or, Round, the middle and where its first step reaches. The height is shared by as many steps as come nearest to 175 mm (Rise), each as deep as walks
  well with it, and the last step is the floor it leads to. What walks badly is told. When a level moves, the steps are told anew.
  With `turn` (90 or 180, below zero to the right) it goes in two flights. Between them lies a landing, as long as the stair is wide, in the place of the
  middle step or of `turn_step`; or so many `winders`, steps that turn round the inner corner, even in the middle, where one walks. Each is a part of its own,
  and `gap` lies between two flights side by side. By hand, Landing and Winders: a third pick says where it goes on, to a side or back, and as many winders
  as walk well go round. When a level moves, the corner keeps its steps, and the upper flight gains or loses some.
  Sweep (`SW`, OC15d) carries a closed path along another one of lines and arcs: a handrail, a gutter, a frame. Pick the outline, then the path. It stands upright on
  that by the middle of its foot, as much over it as Rise says; its right lies right of the path, and outside round a closed one, and Tab turns it over. It follows both drawings.
- **analysis:** area, measure (a reading that keeps nothing; the pad lays a dimension, G4), section, check, compare.
- **project:** option.

**Pad only:**
- free line (freehand);
- media: pencil, pen, technical pen, brush, marker, watercolour, with one key per medium and the colour as a value;
- eraser, in three ways as one command's variants: whole items, a circle swept along the pointer, a window (dragged right it takes the items wholly inside; left, the ink inside, cut at its edge: no way erases outside what it marks);
- instruments: scale rule, set squares, drafting head, protractor, shape template; the protractor and the template resize by their knob, in common sizes, freely with Alt (D8); round glasses whose lenses enlarge the sketch below and a cocktail glass, each of one size, their rims holding a stroke to a circle (D10, D11);
- notes: sticky note, paper tape;
- the pen latch (lift) and how slow its double tap may be (tap_gap);
- paper (stock, format, edge);
- sheets (new, select, rename, show and lock, reorder, delete);
- style (size, opacity, colour, dash, a hatch's outline);
- the drawing values' keys, as common design editors have them (A15): X swaps a hatch's fill and outline colours, D sets both to the medium's own, / takes the outline off, [ and ] step the size the tool reads, Shift with them the opacity by tenths, a digit sets the opacity in tens (0 is full), and Alt + drag on the paper sets size (right) or opacity (down) (C2). Tool letters are left out: H, L and T are already the hatch, line and text aliases;
- cycle (Tab through overlapping items).

**Removed:** straight lines (B17). Use the scale rule, or polyline.

## Coordinates

Both programs use the same x and y. A pad sheet over a Ludwig view stores the view plane: origin, u and v in model mm. A sheet point (x, y) is the model point origin + x·u + y·v. On a plan, sheet x and y are model x and y measured from the origin, and z is the plane's height. The pad has no z axis because a sheet is a plane, and the frame supplies the third coordinate.

Blank pages use paper mm at 1:N. Sheets over a perspective have no scale.
