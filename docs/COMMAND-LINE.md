# The command line

Commands typed by name, in the table of [COMMANDS](COMMANDS.md); why it is so stands in the [decisions](DECISIONS.md).

Typed commands are the table's own (V150, T1): there is no second list. A word is a row's short name, its id or its name, or the name of a
variant a key offers; case, spaces and signs don't count, so Title block is typed `titleblock`. A test refuses a name that means two
commands in one mode.

**Its other names** stand in its row too (`words`, V409): `distance` is Measure, `flip` Mirror, `pline` Polyline. One that a single command
has runs it, and the answer gives our name with its short one. One that several have is answered with each of them: `outline` may mean
Polyline or Boundary. A name goes before another command's other name, and so does a name that begins with the word: `title` is Title block.

**Names from other programs** (V560), for drawing and for modelling, work whole: one table (`crates/ops/src/table/known.rs`) gives each one command, and its way where it
is known for one: `arraypolar` is Array in a ring, `layiso` Layer alone, `booleandifference` Subtract. They come before everyday words. A name that means something
else here stands in the same file with the reason, and a test starts every one in 2D and in 3D.

- **Enter or the space bar** runs the word; after the first word of a longer name that is no command itself, `new` of New figure, the space goes on with it, and
  after one that is, `move`, the next word makes it the longer one, `edge` (V393). So it is with what can be set of the tool in hand: `opposite corners`
  and `centre and radius` are typed as they are shown (V440). With nothing typed they finish the command and leave it, and at rest
  they do the last one again, whatever kind it is: a line, or a zoom or a save that was typed.
- **Area** answers in the line's list too, also for a place that was pressed.
- **Assist** opens the window. `ortho`, `polar` and `osnap` switch each aid, `line_weights` (`WT`) the thickness of lines in a drawing. Add `on` or `off` to
  set one explicitly. `polar 30` enables 30° steps. See [Assist](SKETCHBOOK.md#assist).
- **`set`** names any setting: `set double tap 800`, `set double tap` for how it stands and what it takes, `set double tap reset`; `set` alone lists what
  is no longer as at first.
- **A word for a command of another mode**, `line` with the keys of 3D or `scissors` with those of 2D, brings that mode's keys and starts it;
  the view stays (V263, V409, V411). Orbit, which goes round the solids, says on a drawing that it needs a 3D view.
- **As a terminal** (V191): the up and down arrows bring back what was typed, on this visit and before, to be changed or sent again; then
  what was being typed. What was typed and answered, a thousand lines of it, is read back with the wheel, a finger or the page keys, and stays
  where it is read while the drawing goes on; the next line typed shows the end again. This computer's browser keeps the last 200 lines
  typed, in no file.
- **Esc** clears a word being typed; with none it is Esc on the sheet.
- **While a word is typed** up to six commands it may become are offered, each a key: names that begin so, the ones typed last first, then what everyday words mean, as
  `window` means Subtract. The words are data of each row (`words`), and an agent's search reads the same ones. Tab and the down arrow go to
  the next one offered, Shift Tab and the up arrow to the one before, and Enter takes the one marked (V322).
- **A wrong word** changes nothing and is answered with up to three names near it.
- **With a tool in hand** the window says what the tool wants next and what can be set of it, the letters that are enough underlined: `d`
  for Diameter, `r20` for a radius of 20, `1:50` for a scale. A press on it does the same, and Tab goes through the ways. A number's name
  alone asks for the number. A tool's own options come before the commands of the same letters.
- **Places and lengths** (T3), in the sheet's units, x to the right, y up, angles counter-clockwise from the right:

  | Typed | Means |
  |---|---|
  | `500,200` | that place; a space after the comma does no harm |
  | `0` | the place 0,0, where the first place is asked for and nothing there can be nought (V426) |
  | `500,200,900`, `@0,0,900` | the same with how high over the figure, or over the last place; one typed without lies on the figure (V398), and the first place of a line on a flat view on what is seen there (V438). A line is level: only its first place takes a height |
  | `@500,200` | that far from the last place, and from 0,0 before there is one; `@` alone is the last place itself |
  | `3000<45` | that far from the last place, at that angle |
  | `<45` | the next place lies at that angle: a click or a number says how far (V368). Esc lets it go |
  | `3000` | that far towards the pointer, to the right where nothing points, or back where it is negative |
  | `h3000`, `v2700` | with Move, Copy or Bar: that far level or upright, whatever it was held to before (V398) |
  | `3m`, `27.5cm`, `6000/7`, `2*(1m-90)` | a length with its unit, or a sum, wherever a length is typed |

  A typed place is taken as it is, whatever lies near it. The hand and the line take turns inside one command. A number alone is first
  what the tool measures itself at that step (a circle's radius, the angle to rotate by, a factor to scale by), then a setting that the
  pointer gives, then a length, then the tool's first number. The empty line says which, with the value it keeps: "Radius 25, or a coordinate".
  An angle, a count and a factor may be a sum too, and have no unit. After a length Tab puts the `<` for its angle.
  A number alone after the first corner of a box or a rectangle is its first side, along x, and the next one the other: `box 0,0 3000 2000 900`.
  The first side stands while the second one follows the pointer, so a click takes both (V398).
  **Sizes alone make it** (V398): typed before any place they have the thing stand at 0,0, wherever the pointer is: `box 3000 2000 900`,
  `circle 500`, `rec 4m 3m`, `polygon 6 500`, each also one by one with Enter. A size typed by its name (`r500`) leaves the place to click.
  Once a place is taken a tool's words are of the next step. A command that takes no number there says so with what it wants, and one that
  finds nothing at a typed place says that; `typed_sizes.rs` types into every command to hold it.
  A command that asks what it works on takes what a typed place is on, else the innermost closed path round it; in 3D the solid that
  stands there, and with a height the one that reaches it, so `0,2000,1000` is the wall and not the slab under it. `all` gives it everything.
  Of several words the first that is not understood, or is refused, stops the rest: nothing is made without it. `pad-check/typed.mjs` builds a pavilion this way.
  A count typed
  after a count is the next one: the columns of an array, then its rows (V385).
- **Zoom** (V423): `z`, then `a` all, `e` extents, `s` selection, `w` window, `h` home, `p` the view before, `n` the one after again (V595), or as one word, `ze`; Enter alone is
  the selection, or with nothing selected the extents. All is a page with its paper, the extents only what is drawn. In 3D the extents are all that shows there: the solids and the lines, and not the grid. With the line closed the
  key Z does at once what `z` and Enter do. In 3D each moves the view of the solids.
- **More that takes a place or words** (V385): Zoom its two corners, Delete what stands there, Text its words once it was placed. Enter says
  why nothing was done.
- **Several at once** (V322): `line 0,0 3000,0 3m,2m`, pasted or brought back, is typed one word after the other, up to the first that is not
  understood or is refused, such as a place too far off or a count of 3000. It stays in the line with those after it, to be mended, and what was done
  before it stands. What is only said, such as `ortho on`, stops nothing. Of several lines pasted an empty one is Enter alone, and two columns of a table are
  places. Words without any number are one name, never several commands.
- **A tool starts as it was last set** (owner), but for what belongs to one drawing: the figure or block to place, the line in progress, and
  a number that the pointer gives while nothing is typed.
- **While it is open** the keys that type a character rest, as letters go to the line from wherever the caret is. Keys with Ctrl or Cmd,
  Tab and Delete work on.
- **Its window keeps still** (V322): a letter opens it at once and it only grows while a word is typed. After Enter it stays open for what the
  command says, until the sheet is pressed.
- **Where:** in every mode, by its key at the bottom right. Closed at first, then as it was left; Sketch, which is drawn in by hand, keeps this for itself.

What only the page can do, saving and 3D's own zoom, the pad asks it for (`LineView::ask`).

A tool says all this itself, in `Tool::talk` (`crates/sketchbook/src/tool/talk.rs`): each option with the fields of the command's call it
stands for. The strip beside the key shows the same words while the line is closed. A field that is no option needs its reason in
`crates/drafting/tests/drafting/options.rs`, which fails without one.
