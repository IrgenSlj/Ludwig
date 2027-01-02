# Commands

One table for the hand, the command line and the agent: the crate `ludwig-ops`, one row for each command, with its id, name, short name, sign, keys, group, words it is found by, life and what it needs. A row is a command, never a preset: a colour or a hatch pattern
is a value. A key, a menu, a typed word and a tool call bind an id; none gives it another meaning.

- `ludwig draft capabilities` lists every row a program can call, `ludwig draft help ROW` tells what one takes. That list is always true; this page holds what it can't say.
- What a command does beyond its name is in [EACH-COMMAND](EACH-COMMAND.md).
- What can be typed is in [COMMAND-LINE](COMMAND-LINE.md), what an agent sees in [AGENT](AGENT.md).
- Rows that nothing runs yet are listed, each with its reason, in `crates/drafting/tests/drafting/table.rs`; the test fails when the list is not exact.

## Lifecycle

| Kind | Starts | Enter | Esc | A new command | Such as |
|---|---|---|---|---|---|
| operator | runs once; may ask for places | finishes; one step of undo | cancels; the document stays the same to the byte | finishes it, then starts | extrude, offset |
| tool | stays in hand | keeps what is in progress | drops it; with nothing in progress, puts the tool down | keeps it, then switches | pencil, select, line |
| aid | lays an instrument, which stays | leaves it, back to the tool in hand | takes it off if it is the command in hand | leaves it; another aid takes its place | scale rule, compass |
| instant | done at once | | | | undo, zoom fit, save |

`ludwig_ops::Lifecycle` is this as a machine: a host tells it what the person did and carries out what it answers.

- **At rest** the program is in Select. Enter and the space bar do the last command again.
- **Esc goes back one thing at a time:** the line in progress, then the aid, then the tool.
- **Undo while something is in progress** takes back its last point or the last thing picked; when none is left, what was done before.
- **What is chosen first is worked on.** Extrude, Hatch, Area, Combine and the commands on solids take all of it, Offset and Break one path. A command that must be shown a side, an edge or a point says so. With nothing chosen a command has it picked: each click and window
  adds, Enter or a right click goes on. Lines and solids are picked together: Move, Copy, Rotate, Mirror, Scale, Align, Array, Delete, a layer and
  the properties take both, in one step for undo. A call names `items` and `parts` side by side; about an axis in space only solids turn.
  A command that works on lines alone takes the outline of a solid for it, and says which solids it leaves out.
- **Locked layers** can be picked and looked at. A command by hand works on the rest and says how many stay; a group with a locked thing in it stays whole. A call that names a locked thing is refused.
- **A command that can't start says why,** the same to the hand, the search and the agent (`ludwig_ops::Needs`).
- **Only the command in hand is lit.** An aid that is out has a small mark on its key. A value key shows only while a command that reads it is in hand; with something chosen it changes that, as one step.

## The pointer

- **A mouse:** the left button picks, draws and takes places, and moves no view. The right button, held, turns a view of 3D and scrolls a drawing; with Shift it zooms both, up for closer, about where it went down (V518). The wheel zooms to the pointer, pressed it moves the view, twice it shows all;
  with Shift it scrolls up and down, with Alt sideways (V287, V288, V318).
- **The wheel clicked,** not dragged, opens the window of commands at the pointer, whatever is chosen or in hand, which both stay (V393): the usual commands of the mode as pictures, then groups and blocks, and the layer commands as words. Below them stand the last
  command and the latest ones (V394, V396).
- **Over what is chosen** it has keys that always stand in one order (V557, V621): on top hide, swap hidden, lock, swap locks, under them the others and all; then Layer and Together
  (group, block, join, what lies over what); then Same, which chooses all that is on the same layer, of the same type or of the same material; at the foot Choose by, Delete and Properties, beside Change.
  A group with nothing for what is chosen is left out; in one that stands a key that would change nothing is grey. With nothing chosen, the top is there while something is
  hidden or locked. Two fingers tapped bring all this on glass.
- **That window is one's own** (V402): Change, at its foot, takes a picture out by a press and puts one of the latest commands in, 36 at most, for each mode apart; Usual ones brings back what was there. It is kept with the settings.
- **A snap for one place** (V402): while a tool looks for a place, the wheel clicked brings the kinds of snap in place of the commands. The one pressed holds for the next place alone: a press with nothing of that kind near takes none, None takes the place
  just where the pointer is, and Esc lets it go. What is on in Assist stays.
- **A trackpad** slides the drawing, turns 3D, and zooms with a pinch. **A finger** picks and, held, turns; two move and zoom. How far a drag turns is set in the settings, "Turning in 3D" (V623).
- **A quick right click** finishes what is in progress and puts the tool down. At rest it is the last command again, in every mode, on what is chosen and also over a thing (V418, V438). It opens the window only where there is no command to repeat.
- **Two fingers tapped,** as glass has no wheel, open that window: over what is chosen only what fits that, else as the wheel does. In Sketch, with nothing chosen, they start the last command.
- **A right click on a zoom key** goes that way in every view of the window, on the key of the foot to all that is drawn (V437). Previous goes back in each, Next forward again. A window to zoom to is drawn on one view.
- **What is picked is blue in every view that shows it,** a solid by its lines on a plan, a section or an elevation, with no box round it (V433, V437). A picture, and a solid that the drawing has no line of, has a dashed box.
- **The sign at the pointer says what a click does:** an arrow selects, blue over a thing it would take; an arrow with a command's sign picks for that command; a cross with the sign takes a place; a hand holds the view.

## Modes

A mode is a list of groups in `ludwig_ops::modes`; each group is one key with its last command on top and the rest beside it. Where hand and precision have a command of one name, the mode says which: Sketch the mark, 2D the exact one.

The rail follows Select, Draw, Transform, Edit, Tools, Annotate, More. A group with no tools stays hidden.
In Sketch, Shapes sits beside Draw so the last pen and the last exact shape are both one tap away (V347).
Tools holds the instruments in Sketch and the solid commands in 2D.
On a drawing, Select lists Group, Ungroup, Bring to front and Send to back only while they would change something of what is
selected (V189).

A command works in the view in hand (V428): what its step asks for, a place, a line or a side, is found in 3D by the line of sight as it
is on a drawing, and what it makes is the same. A line behind a solid is not taken, and the message says so, but in the look Lines nothing hides it. A line of another drawing
brings that one in hand, unless the command holds something of the one before.

A line stands in every view that a project has from the start, wherever it was drawn, and a click on it there takes the line itself (V436, V437):
Move, Delete, Properties, Match and Group work from any of them. What changes its form, as Trim and Fillet, works on the drawing where it
was made, and says which that is. A line behind a solid still shows on a flat view.

What is picked stays picked as another drawing comes in hand, and shows in every view of it (V437). So a selection holds lines of several
drawings at once: a click with Shift adds one of another drawing, and a window in 3D takes the lines of all of them. Move, Copy, Rotate,
Mirror, Align, Scale and Delete take them all, with the solids among them, as one step. What is done is done in the model, once for all
of them: what goes along one drawing may leave the plane of another, and lies that much higher on it, and a scale takes a line as far
from the point that stays as it takes a solid. A line that would no longer lie level with its drawing, as one on Front that is turned on
Top, is refused by the name of the drawing. A line on a page has no place in the model, and Move says so.

Every other command works on one drawing. With lines of several it says so, "They lie on 2 drawings: Join works on one", and does not
begin; where all of them lie on one, 3D brings that in hand. A group too is of one drawing, lines and solids: in 3D a click on one takes
all of it, and one more click on a solid that alone. `Z` brings all that is picked into sight, in 3D too.

Few commands leave 3D, and each says why: the sketch's
pens and papers, what belongs to a page, and Named value. Grid and Stair stand on a floor plan: from an upright view they take one by
themselves. The list is in the command table (`Needs.seen`). At rest Enter and a quick right click start the last command again, in 3D too.

A mode is keys and nothing else (V411): the switch moves no view, and a view that is touched leaves the keys. What is begun or selected
stays in hand between 2D and 3D, and a command that waits for a place takes it from any view. Only a sketch brings its own keys.

The corners are the same in all: left from the edge up zoom, layers, undo and redo; right the command line, AI, Assist, Scenes, Materials, Choose by and Properties. A key with nothing to do is grey, so none ever moves. Windows open at the right all stay open and share the height, each scrolling inside (V402). Each mode opens with the tool it was left with.

**Windows by key** (V289): Ctrl 1 Properties, 2 Choose by, 3 Layers, 4 Assist, 5 Materials, 6 Scenes, 8 AI, 9 the command line. On a Mac that is Control, as the browser keeps Cmd with a number.

## Shortcuts

One key starts a command while the command line is shut. While it is open letters go to it, and only the chords work on. The test writes the list and refuses a key that starts two commands in one mode.

- A letter is the first of the name where that is free; with Shift it is that command's relative, or the next one of the letter.
- A letter that is a short name too means the same, typed or pressed. Two letters, such as `CI`, are for the open line.
- `V`, `E`, `F`, `X`, `C` and `P` are the owner's and stay (V239). `C` closes the line being drawn; with none it copies. `E` erases: in Sketch with the eraser, else what is chosen, or it asks. Delete asks for nothing.
- `Z` waits for `A` all, `S` what is chosen, `H` home or a window drawn by hand; `Z` again or Enter is what is chosen, or all. Where a drawing has no home yet, `Z H` asks for one: a window, `A`, `S`, Enter for the view as it stands, or typed a share (`80`) or a sheet (`A3`, `600x400`) (V238).
- `X` swaps fill and line, `/` takes the line off, `[` and `]` go down and up in size, with Shift in opacity, and a digit sets the opacity in tens. Alt and a drag on the paper, with either button, sets the size to the right and the opacity down.
- The painter's keys (V624): two digits typed fast are one percent (`4` `5` is 45), with Alt they say how much the hand is steadied; `,` and `.` go through the tools that
  draw by hand, with Shift to the first and the last; Alt and a click take the colour under the pointer; Shift and a click draw straight from where the last stroke
  ended; Caps Lock gives a fine cross. `set painters keys off` puts the clicks and the two digits away.
- The values of a stroke are typed too (V627): `size 2`, `opacity 45`, `smoothing 30`; the name alone asks for the number and says how it stands. Where the command in
  hand has a number of its own, a fillet's radius or an offset's distance, Alt and a drag, on a drawing or in 3D, and `[` `]` turn that one (V628).
- A digit typed while a command waits is its number: the command line opens with it.
- A button just pressed keeps the focus, and needs only Enter, the space bar and the arrows: letters still start commands.

<!-- keys: written by the test -->
| Mode | Keys |
|---|---|
| On every drawing | `,` Drawing tool before (Sketch) · `-` Zoom out · `.` Next drawing tool (Sketch) · `/` No stroke · `Alt 1` `Alt 2` `Alt 3` `Alt 4` `Alt 5` `Alt 6` `Alt 7` `Alt 8` `Alt 9` `Alt 0` Smoothing · `<` First drawing tool (Sketch) · `=` `+` Zoom in · `>` Last drawing tool (Sketch) · `[` Smaller · `]` Larger · `C` Close the line · `Shift D` Default colours (Sketch) · `E` `Delete` `Backspace` Delete (Design, 3D) · `F` Full screen · `Shift F` Present · `H` Horizontal lock · `L` Lock axis · `P` Previous selection · `R` Reference · `U` Undo · `V` Vertical lock · `X` Swap fill and stroke · `Z` Zoom selection or extents · `{` Fainter · `}` Stronger · `F10` Angle steps · `F3` Snap · `F8` Ortho · `F9` Points · `Tab` Next under the pointer · `Shift Tab` Previous under the pointer |
| Sketch | `A` Arc · `Shift A` Smooth curve · `B` Brush · `Shift B` Marker · `C` Copy · `Shift C` Circle · `D` Dimension · `E` Eraser · `H` Hatch · `I` Technical pen · `J` Join · `K` Trim · `Shift K` Extend · `L` Line · `Shift L` Free line · `M` Move · `Shift M` Match properties · `N` Pencil · `Shift N` Pen · `O` Offset · `Shift O` Compass · `P` Polyline · `Shift P` Pan · `Q` Rotate · `Shift Q` Align · `R` Rectangle · `Shift R` Scale rule · `S` 45° set square · `Shift S` Scale · `T` Text · `Shift T` Sticky note · `V` Select · `Shift W` Typewriter · `Shift X` Construction line · `Y` Mirror · `Shift Y` Array |
| Design | `A` Arc · `Shift A` Smooth curve · `B` Place block · `Shift B` Make block · `C` Copy · `Shift C` Circle · `D` Dimension · `Shift D` Level mark · `Shift E` Extrude · `G` Break · `Shift G` Equal parts · `H` Hatch · `I` Fillet · `Shift I` Chamfer · `J` Join · `Shift J` Combine · `K` Trim · `Shift K` Extend · `L` Line · `M` Move · `Shift M` Match properties · `N` Boundary · `Shift N` Area · `O` Offset · `Shift O` Move edge · `P` Polyline · `Shift P` Pan · `Q` Rotate · `Shift Q` Align · `R` Rectangle · `Shift R` Revolve · `S` Stretch · `Shift S` Scale · `T` Text · `Shift T` Leader · `Shift U` Measure · `V` Select · `Shift X` Construction line · `Y` Mirror · `Shift Y` Array |
| 3D | `B` Place block · `Shift B` Make block · `C` Copy · `Shift E` Extrude · `H` Shell · `I` Intersect · `M` Move · `Shift M` Match properties · `N` Union · `O` Orbit · `Q` Rotate · `Shift Q` Align · `R` Rim · `Shift R` Revolve · `S` Subtract · `Shift S` Scale · `T` Types · `Shift U` Measure · `V` Select · `W` Work plane · `Shift W` Move drawing · `Y` Mirror · `Shift Y` Array |
<!-- keys: end -->

## Windows that tell and change

**Properties** (`PR`, V235) tells what the chosen things have in common, "Several" where they differ, and a change goes to all that have it, as one step. Keys on top narrow it to one kind ("Lines 4"). What follows from the rest, such as a length, has a lock. A layer, colour, line or material is typed by name into a list that
shortens, or pressed. The rows and the call behind each come from the book (`chosen.rs`). **Match** at its foot takes the look of a thing one clicks; the command `match` gives the look of the chosen thing to each one clicked,
and what is drawn next has it too. In 3D it is a solid that gives its material, colour and layer, and each solid clicked takes them; a call names them in `parts` (V402).

**Match stands in two more places** (V188). The key under the values of a tool waits for a click on a thing, then the tool draws with all of its look, on its layer; the one in the
window of a colour takes that colour alone. A line in progress goes on, and is laid with the look that is set when it ends. With something selected, the key gives the look to that.

**Select all** (`ALL`, Ctrl or Cmd `A`) chooses all that a click could: the lines of the drawing, or in 3D the solids. A command that asks what it works on takes them (V398).

**Choose by** (`QS`, V234, V286) chooses by what things are: kind, layer, colour, line, thickness, fill and length on a sheet; role, material, level, layer, length and height in 3D. Each step keeps some of what the one before it left and says how many; the pointer on a value lights them first; any step can be taken away. It starts from what is chosen when that is
more than one thing, else from all. Things on locked layers are not counted, and it says how many. A tap on a step opens its own list, where more values join it, or are taken out
of the choice; a size has a least and a most. With one thing chosen, one key chooses all that is like it, and any of its steps can go. A program says it in one call: `inspect` with `what` as `items` or `parts` and `like` (`sift.rs`).

**Materials** (`MAT`, V291) lists what the project is made of, each with its colour and how many solids are of it. A tap gives it to what is picked; with nothing picked it shows where it is. **+ Library** has 25 to take from. Opened, a row has the name, the colour, how clear and how glossy it is and whether it is a metal, and all that is of it follows. Its picture, a ball, a cube or a slab in a light, follows a slider while it moves. **Copy** makes a new one that begins as it; **Replace by** puts another wherever it is, in one step. By call
`describe` gives one by its name; `material` makes or changes one, begins it as another (`like`) and puts it wherever another is (`replaces`).

**Scenes** (`V`, V368) are the views of 3D that are kept, each a camera with its look, its light (soft, as a drawing has it, or the sun), how strong and how warm its shadows are, and the layers it leaves out, in the order of the show. A tap goes there; a drag, or Alt with an arrow key, sorts. **+ View** makes a new one. In a light the picture grows finer while the view stands still, and the window of a view says how long that took.
Moving the view changes no scene: Save, beside the one it came from, does, as one step. **Show** presents, and the arrow keys, Page Up and Down and the space bar go from one to the next. By call `view` keeps, changes, sorts (`nth`) and removes them.
**Folders** (V545) hold sketches, drawings and scenes, each in its own list. The folder in the title of the window puts what is in hand in a new one; with Ctrl, Cmd or Shift more rows are picked first. A row dragged onto a folder goes in, onto another row it makes a folder of both, and anywhere else it comes out. The eye, the lock and Remove of a folder work on all in it, as one step. A folder is there while something lies in it. By call `sheet` and `view` take `folder`.

**+ Walk** (4.5) makes a scene that goes along: on the line that is picked, at the height of an eye, or without one through the kept views in their order. A tap on it goes there and then along, at one speed, soft at both ends; a touch stops it. Its row says how long it
takes and what it goes through ("Goes through Door panes at 12.8 m"). Opened, it has its pace, the height of the eye and which end it starts from, or the views it goes through. The line changed, the walk follows. By call `view` takes `walk`.

**Layer commands** go by pointing or by name: alone (`LI`, again to bring back), others faded (`LF`), hide (`LH`), lock (`LK`), work on (`LW`), put on layer (`LP`), show and unlock all (`LS`). Each is one step, and works in every drawing.

**Hide and lock for things** (V555) go the same way, whatever their layer: hide (`HI`), lock (`KI`), all others hidden (`HO`) or locked (`KO`), the same again to
bring back, invert what is hidden (`HS`) or locked (`KS`), show or unlock some by pick (`HP`, `KP`) or all (`HA`, `KA`). In 3D and on a plan or elevation of the model
they hold in all of those; on a drawing of one's own, there alone. Each is one step and is saved with the file. By call it is one command, `hidden`.

**A drawing of one's own keeps what it hides to itself** (V555): a section, a detail, a page. It begins as the model looks. What is hidden or shown in the
model after that does not reach it, and what is hidden in it, a layer or a solid, still shows in the model and in every other drawing. A solid hidden there
has no line there and hides none. Faint and locked layers are so everywhere. The message says "in this drawing" where it holds for that one alone.

**The eye in the window of layers** goes from shown to faded to hidden. It hides where one works, and its title says where: in 3D and in a view of the model, in the model and all its views; in a drawing of one's own, a scene or a placed view that is selected, there alone. There, with Shift, it hides in the model, as Hide in the model in the layer's settings does. A call hides in the model, and with that drawing's id as the `view` of `layer` as the eye does there.

**The tabs over the layers** are their systems: Structure, Facade, Interior and Services from the start, and one's own. A tab lists its layers alone, and its first row fades, hides, locks or chooses all of them. Add makes a layer there, and a layer dragged onto a tab goes in it. A layer made by name for a part goes in the system of what the part is. By call, `layer` with `system` alone is for all of it.

**A line's dashes** have lengths of their own in mm on paper, tied to each other or not (V240). A call says them in line widths, `dashed 10 5`.

**A line type of one's own** (V282): the + of the Line key opens a strip of up to eight pieces. A tap makes one a line, a dot or a gap, a drag along it sets its length, a slider how strong it is. The project keeps it under a name (`line_type`, V403), and the key and a layer's settings offer all that it has; other pieces under a name that is there change that one. A line stays as it was drawn. A call says the pieces in line widths, a gap below zero, a dot 0, and a strength in percent: `made 10 -3 0 -3 6@40 -3`. A drawing file has each strength as a line of its own, the faint ones in a paler colour.

**No colour** (V281) is the first choice of a hatch's colour key: its outline alone stays, and what lies under it shows and is picked. A hatch always has a fill or an outline. A call says `"colour":"none"`.

## Coordinates

x to the right, y up, angles from x counter-clockwise, lengths in mm; in 3D z is up. A drawing is in model mm (agents call it a figure), a sheet in paper mm. A sketch over a drawing keeps the drawing's frame: its point (x, y) is origin + x·u + y·v in the model. A sketch over a perspective has no scale.
