# Decisions

One entry per irreversible choice: what was decided, the evidence, what was
rejected, and what would reverse it. Reproducible detail and acceptance
criteria live here; machine-specific measurements stay in the ignored
`lab/research/` directory.

## Accepted: kernel provenance

- **Rule:** reference kernels may be read to understand algorithms, data
  models and failure modes. Each is summarised in our own words in the
  ignored `lab/kernel/`, citing the paper or book. Code is written from that
  note and the paper: never with a source file open, never by line-by-line
  translation, and with no code, comments or identifiers carried over.
- **Why:** code translated from a copyleft source is a derived work, and
  only ideas and algorithms are free to reuse. The rule also forces
  understanding over transcription.
- **Oracles:** other kernels run only as black-box test oracles that compare
  exact numbers on shared fixtures.

## Accepted direction: modeling kernel

- **Status:** our own Rust kernel, built in stages (`docs/KERNEL.md`,
  MASTERPLAN P1). OCCT, behind the owned bridge, is the test oracle and the
  stopgap backend. Each stage passes the fixture checklist below before the
  engine uses it.
- **Fixture:** `fixtures/modeling/frame-detail.md`.
- **Evidence required:** the plan's kernel checklist in PLAN.md section 1,
  run twice with identical numbers.
- **Recorded tradeoffs:** license and redistribution obligations, import
  fidelity, near-coincident cuts, open shells, section curves, peak memory,
  incremental meshing, build and packaging cost.

## Open: application shape

- **Status:** open. The application core is specified in `docs/spec/11`, `12`
  and `15` and in MASTERPLAN, but a few choices stay open until a prototype measures them.
- **UI framework and layout model:** retained vs immediate-style. Judge on
  text/layout cost, native/WebGPU parity, accessibility, and the schema-driven
  property editor.
- **Scene and evaluation ownership:** confirm that modifiers belong to the object
  or the data per kind, and that transform-only edits never rebuild geometry.
- **Job pool sizing and priority policy:** measured against the fixture and a
  large instanced scene; pick aging and per-kind caps from data.
- **Plugin/script target:** a portable sandboxed target and API versioning scheme
  for extensions; confirm the command dispatcher is the only core entry point.
- **AI routing and approval defaults:** which models run on-device vs remote, and
  the default approval policy per risk class.

## Proposed: Ludwig and the Pad share cores, not screens (2026-12-12)

- **Status:** proposed; W0 and W1 built (see "K0 is the base maths" and "The command table and its lifecycle are a
  crate" below). The owner asked for it ("even if it means that we have to go back and rewrite") and trusts the
  process. The parts that need a new dependency wait for the owner.
- **Decision:** every feature both programs use is a pure Rust core:
  - values, operations and checks;
  - no I/O;
  - the same bits on wasm.

  Each program hosts the core through a thin adapter: the pad through wasm and JS, Ludwig through the shell, the
  agent through the command schema. Shared:
  1. **One command table** (`ops`), with one `CommandSpec` row per command (id, name, group, icon, colour role,
     keys, parameters, lifecycle, surfaces). Surfaces bind ids and never redefine a command. The pad's catalogue
     becomes rows plus a pad binding. The overview is [COMMANDS.md](COMMANDS.md).
  2. **One lifecycle**, spec 12's operator contract, with three kinds: operator, tool and aid.
     - Esc cancels, and removes the aid its own command laid.
     - Enter keeps.
     - A new command keeps what was made and switches.
     - Enter at rest repeats the last command.
     - Only the current command's key shows pressed.
  3. **One base maths** (kernel K0: vectors, exact predicates, angles, intervals) under kernel, material
     and sketchbook. The duplicate vector types and angle modules are deleted. Done in W0 ("K0 is the base
     maths" below).
  4. **Underlay core:**
     - place, calibrate by two points, crop;
     - opacity and a look (none, mono, sepia, sketch);
     - non-destructive;
     - bytes stored by a content hash that the host computes;
     - the host decodes images;
     - a PDF reader loads only when a PDF is imported, never inside `pad.wasm`.
  5. **Page core:** paper formats, the scale ladder and `Frame`, which pad sheets and produce sheets both use.
  6. **Chrome state** (keys shown, current command, rest and wake, last used per group) as a pure module, so
     Ludwig's shell paints the pad's key behaviour without a second implementation.
- **Built like the kernel** (KERNEL.md): seam first; stages W0–W5, each tied to a process need; a fixture that both
  hosts pass; a lab note first; property tests; a registry check that runs in tests.
- **Evidence:** `lab/research/shared-modules`.
  - spec 12 already defines the operator contract, and the pad's tools, catalogue and command enum are informal
    versions of it;
  - the stuck keys come from deriving "pressed" from two sources;
  - there are four vector types and two angle modules;
  - wasm probe: shared values cost the pad nothing, and the exact orientation test 2.2 KB gzip of the 5.4 KB left.
- **Rejected:**
  - two command lists kept in step by hand (they drift: the pad already has its own names for spec 12 concepts);
  - sharing screens (a web view inside the desktop shell): the shell is native, and the cores are what must match;
  - a PDF reader inside `pad.wasm` (over budget);
  - destructive image editing.
- **Would reverse it:** the shared maths breaking the pad's wasm budget or bit tests, or the registry making a
  surface slower to change than a local list.

## Accepted

### Round glasses and a cocktail glass: lenses drawn again, not copied (D10, D11, 2026-12-13)

Two pad instruments of character lie on the desk beside the drafting set, each one fixed size and true on the glass.
The round glasses have black rims 5 mm thick round 46 mm lenses, an arched bridge (their grip) and hinges with steel
rivets; each rim's outer edge holds a stroke to its circle. The cocktail glass is seen from above, 110 mm across the
rim: a clear rim round the drink, and an olive with a pimento on a steel pick leaning out over the rim (the olive is
its grip); the rim's outer edge holds a stroke to its circle. A lens is data in the instrument's form (`Lens`: centre,
radius, power, tint) and a part of its own on the wire (`Geom::Lens`, kind 7); the glasses' lenses enlarge 1.6 times,
the drink 1.1 times under a straw tint. The painter fills a lens by drawing again what lies beneath it (the desk,
every layer and the instruments below) through the view scaled by the power about the lens's centre, clipped to the
lens, then lays the tint, a darker rim and a glint lit from the screen's top left, as the shadows are. A press on a
lens takes the instrument, as on its body.

- **Rejected:** copying the screen's pixels into the lens and scaling them (blurred at 1.6 times, and it would show
  the instruments above it too); a lens you draw through (the pen would land where the sheet is, not where the lens
  shows it); a moving liquid (a frame loop for a picture); the architects' names in the UI (open).
- **Would reverse it:** the redraw costing frames on a full sheet (the cull to the lens's box keeps it to what it
  shows); the owner wanting to draw through the lens.
- **Size:** 155,000 B gzip, up 2.3 KB.

### Measure is a plain dimension in the pad (G4, 2026-12-12)

The pad's measure became a dimension, an item that stays: a drag lays a dimension line between its two points, with
short extension lines and slashed ends, and its number above the line, read from below or from the right whichever
way it was drawn. The dimension is kept at once. Where the sheet is to scale its number is the length (at the scale of the page under
a trace), shown as it is dragged; where it is not, the number is left empty and opens to be typed, which is an undo
step of its own. A tap on a dimension opens its number again; Enter, a press elsewhere or another tool keeps it, on
one line. The pad's length readout went with the measure (the chrome's `reading`). Its marks are in the pen
(the ticks twice the line), its number in the pen's colour at the note size the size key gives, fixed to the paper.
A dimension does not follow the points it measures; a later step may bind it.

- **Rejected:** keeping a measure that leaves nothing beside it (the owner asked for the plain dimension, and two
  tools that read a length would differ only in what stays); refusing the dimension where there is no scale (a
  dimension by hand is how a sketch without a scale is given its sizes).
- **Would reverse it:** the owner wanting a quick reading back, as its own key, beside the dimension.
- **Size:** G4 took the pad to 164,170 B gzip, 330 B over the 160 KiB budget, after trims. The reader's own float
  parser ("JSON floats round-trip exactly", amended) took 11.5 KB gzip off: 152,699 B.

### The protractor and the template come in sizes, set by a knob (D8, 2026-12-12)

The protractor and the shape template carry a size knob, a square dish beside the round grip (on the template, at
the other end of the grip's row). A drag on it resizes the instrument about its pivot by the pointer's distance
from the pivot, settling on the nearest size: the protractor at the common 100, 150, 180, 200, 250 and 300 mm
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

### The eraser is drawn as a rubber block at its true width (D7, 2026-12-12)

The item and circle erasers show, at the pointer, a rubber block in a card sleeve leaning up and to the right
(`tool/look.rs`), drawn in the tool's draft in screen px so it reads the same at any zoom. Its round end is centred
on the pointer and is exactly as wide as what the eraser takes: the circle eraser's circle, or twice the item
eraser's reach. The item eraser's reach went from 4 to 6 px, so its block (12 px across) can be seen beside the
pointer. The window eraser shows only its window. A finger that lifts leaves no block behind; a mouse or pen keeps
it where it hovers.

- **Rejected:** a cursor image (the client's cursor knows neither the zoom nor the width); a block of a fixed size
  for the item eraser (it would claim a width it does not take).

### The instruments a size smaller, to fit a laptop screen at true size (D12, 2026-12-12)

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

### Size and opacity by Alt + drag on the paper (C2, 2026-12-12)

While the tool in hand reads a size, an Alt press on the paper (Option on a Mac) sets values instead of drawing
(`pad/tune.rs`). The press keeps its place and shows the line there at its size. Right is larger, one ladder stop
(a quarter octave) every 24 screen px; down is more opaque, the whole range in 400 px. A drag changes one value, the
one its first clear movement (6 px) points to: size when at least twice as horizontal as vertical, opacity when more
than three times as vertical, neither on a diagonal. The drag is one change of the pad's style; with a selection,
one restyle of it. Esc puts the values back and keeps the rest of the contact from the tool. Shift with `[` `]`
(the keys give `{` `}`) steps the opacity by tenths, as the digits set it.

- **Range:** the size keeps C3's ladder, an eighth to sixteen times the medium's own width (a marker 0.6–81 mm, a
  pencil 0.07–9.5 mm on the paper at full zoom); opacity keeps C6's 10–100 %. The research's absolute 0.1–40 mm and 5 %
  floor were written before C3 and C6 settled the stored values; widening them changes the file format for little.
- **Rejected:** Shift + drag (Shift draws on the quick rule, D1); the size following the pointer's distance
  (a 2 px pencil passes its largest size within 20 px); Shift `[` `]` by quarters (the digits already step tens).
- **Without a keyboard:** the size key's wheel already turns by drag; a drag off the key onto the paper waits.

### Circle hatch and window hatch take whole regions (H8, 2026-12-12)

The hatch command has two more ways beside the tap and the lasso, as the eraser has: circle hatch and window hatch
(`tool/sweeper.rs`, `Kind::Sweep`). When the contact begins, every distinct closed ring on the sheet becomes a region
with the outermost rings inside it as holes (`Region::all`), so nested regions tile and never overlap. The circle
takes a region when its centre lies in it or its path comes within the radius of one of its edges; the window takes
by A12, dragged right the regions wholly inside, dragged left those it touches. Each region taken is hatched whole,
with its holes; the gesture is one undo step. The circle reads the radius the circle eraser reads, so the wheel and
`[` `]` size it.

- **Rejected:** clipping the hatch to the circle or the window (its edge would follow the gesture, not a line of
  the drawing); finding the regions again on every move (the hatches the gesture lays would become regions).
- **Size:** H8 took the pad to 162,014 B gzip of the 163,840 B (160 KiB) budget. `Fields::or` and `Fields::req`
  were built 75 times (about 18 KB raw), mostly moves of large results; `json::Error` is now one pointer wide (it
  boxes its record), which shrinks every reader's result: 20 KB raw and 4.1 KB gzip less (157,904 B).

### Match properties is a tool that gives a style mark by mark (H6, 2026-12-12)

A tap on an item takes its pen (and a hatch's pattern); each later tap on another item gives it, as one undo step
(`Edit::Restyle`, and `Edit::Repattern` for a hatch's pattern). The size goes over only between two notes or two
marks, since a note's size is its lettering; `Body::keeps` drops the outline from anything but a hatch. A tap on
empty paper, on the item it took from, or Esc lets the style go. It is a tool, not an operator: it stays in hand
for as many taps as needed, so the lifecycle table lists it with the tools. It leaves the pen in hand alone.

- **Rejected:** taking the style into the pen in hand as well (an eyedropper); asked of the owner.
- **Size:** an `expect` on a result whose error holds text linked string escaping and its Unicode tables into the
  pad (about 5 KB gzip); the first sheet's commit now asserts instead, and `tools/pad-check.mjs` fails when the
  module links them.

### A hatch has an outline; pen changes are one type; the drawing values' keys follow common design editors (H10, A15, A9, 2026-12-12)

The pen carries `pen::Outline`, none or a colour (`"medium"`, `"#rrggbb"`), written only when set. Only a hatch keeps
it (`Body::keeps`); every other mark drops it on add and on restyle. A new hatch is outlined in its medium's colour.
The painter draws each ring of the boundary as a closed solid line at the pen's size, over the fill. Every change to
the pen is a `pen::Change` (colour, opacity, outline, swap, defaults) that applies to the style and, as one edit
(`Act::Restyle`), to the selection; marks it leaves unchanged get no new version. X swaps the fill and outline colours
(nothing to swap without an outline), D sets both to the medium's own, `/` takes the outline off, `[` `]` step the size
the tool reads, and a digit sets the opacity in tens (0 is full). They are rows of the command table, so the keys
list carries them, and `run` takes the chord that ran it. Tool letters stay out: H, L and T are the owner's hatch,
line and text aliases. A drag on a selection moves it, Alt copies, and Shift held keeps the move level, plumb or at
45°, as common editors do. Before, Shift copied.

- **Rejected:** two-digit percents (two quick digits), which add a timer to the keys for a value the opacity key
  already sets; and a second colour on every mark, which would put an outline on strokes that are already lines.
- **Would reverse:** a mark other than the hatch that needs an outline (a sticky note's edge).

### Opacity is a pen value; flow waits for the strip painter; the value keys come to the pointer (C6, C7, 2026-12-12)

A mark's opacity is `pen::Opacity`, a percent from 10 to 100, written only when not full; the painter takes the
medium's alpha at that share. Flow (passes that build up) cannot differ from opacity while a stroke is one filled
outline that covers each pixel once, so it comes with the S6 WebGL2 strip painter. A secondary press (two-finger
click, right button) or a two-finger tap on glass (≤ 350 ms, within the touch slop) is `Gesture::Values`: the tool's
value keys float beside that point (`chrome.values_at`) until a press on the sheet, Esc (first), another tool or full
screen sends them back. That press and its tap series draw nothing and never put the pen down. A secondary press drew
like a primary one before; no requested gesture used it. On a short window the value keys wrap as one block.


### A sheet has an opacity; the paper is edited by hand on the sheet; pop-ups are one template (F12, F13, L18, 2026-12-12)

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

### Full screen is a view command on F; Escape leaves it first (B21, 2026-12-12)

- **Status:** accepted (owner, 2026-12-12: "tap and hold the main logo button it should get to full screen mode
  (shortcut F) from which you can escape with ESC, F"). Built in `ops` (`shared::FULL_SCREEN`), the pad's `full`
  flag and `apps/pad/full.js`.
- **Decision:** `full_screen` is a shared instant on F; zoom fit gives up F and keeps Ctrl 0. The pad keeps the
  flag, sends it in the chrome and does not keep it between sessions. Escape with nothing in progress leaves full
  screen before it takes an instrument away or puts the tool down. The client hides every key and panel, asks the
  browser for its own full screen where it allows, and leaves when the browser leaves. A hold on the mark key goes
  full screen; the key stays in its place unseen, so the same hold there leaves it, the way back on a screen with
  no keyboard. The way back is told once a session.
- **Rejected:** a double or triple tap to leave (the owner's question): a double tap on the sheet is the pen's
  latch (A13), and a triple tap would latch the pen on its way; a visible key to leave (the owner asked for none).

### Display settings are one record in `ops`; the keys rest and wake by it (L19, B20, 2026-12-12)

- **Status:** accepted (owner, 2026-12-12: "a privisionary list of Desplay settings shared between the apps"; the
  rest times from R5, the groups' 6 s from the owner). Built in `ludwig_ops::display`, the pad's prefs and
  `display` command, and `apps/pad/rest.js`; the manager that edits the record comes later.
- **Decision:**
  - One record, `Display`, in `crates/ops`: both programs bind `ops` and it depends on nothing, and these settings
    say how the command keys show, so they sit beside the table. A program keeps it among its settings, hands it
    to its client in the chrome, and sets it whole by one command; a value out of its range is refused by the
    command and read as its default from storage.
  - The list and its defaults: the keys' look (`colour`, or `mono`; the mark keeps its red), their size (one
    factor for all and one each for the file key, the tools, the values and the foot, 0.75–1.5, default 1), when
    they rest (`idle_s` 10 s for the file key, `group_s` 6 s for a group, 0 never; `near`, one key width, how close
    the pointer comes to wake a group), motion (`system`, `reduced`, `full`) and contrast (`normal`, `high`).
    The look, sizes and contrast are listed and not yet drawn.
  - The keys rest in a set order: a group fades `group_s` after the pointer was last near it and comes back as it
    nears; the file key fades last, `idle_s` after the last input and only once the groups rest, and is the first
    back on any input. A press near a resting group wakes it and draws nothing; focus wakes the group it lands
    on. Nothing rests while a column, a panel or a note is open, or under reduced motion. The settings offer the
    times as four choices: soon, calm (the default), late, never.
- **Rejected:** the record in the sketchbook (Ludwig would depend on the pad's crate to read its own keys); a
  record per program (the keys are shared, so their settings are); fading every key at once (the file key is the
  way back, so it stays longest).

### A design stage is a preset of the project, chosen in its settings (L13, 2026-12-12)

- **Status:** accepted (owner, 2026-12-12). Built with Ludwig's project settings; nothing on screen waits for it.
- **Decision:** each design stage (brief, feasibility, concept, schematic, development, technical, tender, shop
  drawings, handover, use: `PROCESS.md`) is a **stage preset**, data that sets Ludwig up for what that stage
  demands:
  - the commands the keys and bars show, as ids from the `ops` table (a preset never defines a command; every
    command stays reachable from the command field);
  - the precision shown, snaps and units;
  - drawing styles: pen set, hatch catalogue, symbol rendition (`hand` or `plain`, L11), sheet templates;
  - the expectations of the stage: required properties per element class, the checks that run, what a package
    issues.
- The built-in presets are read only. A user copies one to change it, or makes a new one for a special stage
  (a competition, a planning appeal, a fit-out). Presets are files like the hatch catalogue, so an office can
  share its own.
- The stage is chosen in the project settings, or at a gate when a stage is issued, **never by a switch on the
  main screen**: a project stays in a stage for months, and a switch there costs space and invites a slip.
  Choosing it is a command like any other edit (recorded, undoable, open to the agent through the same table).
- A project whose parts are in different stages (a phased site) sets the preset per building or per option
  branch. Information level stays a property of each element (`PROCESS.md`); the preset says what is expected,
  it does not rewrite elements.
- Stage and mode are separate: the mode (Assist, Pro, Studio) is how a person works and belongs to the user; the
  stage preset is what the model must be and belongs to the project.
- **Why:** the owner's rule (2026-12-12), and it matches `PROCESS.md`: "a stage is a set of expectations, not a
  separate mode of the application".
- **Rejected:** a stage switch in the main bar (backlog L5 option C showed one; dropped); stages hard-coded in the
  program (offices name and split stages differently); a preset that hides commands from the command field (the
  agent and the keyboard user would meet a wall).
- **Would reverse it:** users who change stage several times a day in one project; then the stage would move
  nearer the work, likely per view.

### The mark: never black; red, blue or white by ground; a badge only beside the name (L12, 2026-12-12)

- **Status:** accepted (owner, 2026-12-12). The tab icons follow it now; the canvas brand boards follow next.
- **Decision:** the column mark is drawn in the red pencil `#C4401F` by default, in the blue pen `#2B4C8C`
  sometimes, and in white on dark grounds. It is never black.
  - Large and alone: the cross with no ground.
  - Large with the name: the badge (the filled rounded square) on the left, "Ludwig" to its right.
  - Small after the name, in place of a dot: the angles alone in red, or a red badge with the angles in white.
  - The tab icon is the small form: a red badge, the angles in white.
- **Measured contrast:** red on paper `#F4F0E8` 4.5:1; white on the red badge 5.1:1; blue on paper 7.4:1;
  red on ink `#1C1B19` only 3.4:1 and blue on ink 2.1:1, so on a dark ground the bare cross is white and a
  badge stays red.
- **Rejected:** the ink badge used until now (black); blue on dark grounds (2.1:1).
- **Enforced (L17):** `tools/icons/mark.py` refuses any other ink or badge (`allowed`), and the site build runs
  `mark.py --check`, so a black mark is never written or shipped.

### Words the user reads (F14, H9, 2026-12-12)

- **Status:** accepted (owner, 2026-12-12).
- **Decision:** a sheet that stands taller than wide is "stand", one lying wider is "landscape"; never "upright",
  "across" or "portrait" (stand is what other programs call portrait: owner, 2026-12-12). The command that lays a pattern in a closed region is "hatch", in both programs and in
  every id, name and notice; never "fill". Old books and settings that say fill are read as hatch.

### One key and one wash per group, in both programs (L14, 2026-12-12)

- **Status:** accepted (owner, 2026-12-12). Canvas board "Main window, draft 4: the Pad's keys"; Ludwig's
  client takes it when it gets its rail.
- **Decision:** Ludwig's main window uses Ludwig Pad's keys as they are: round, the chrome rim, the grained
  two-stop wash a little translucent over the drawing, the press shadow, the name as a pill beside the key, small
  cream keys for values and at the foot. The rail works as the Pad's does: one key per group shows the tool last
  used from it, and holding it opens the group beside the rail.
  - A group's wash says what it holds. A group that holds the same kind of work in both programs has the same
    id and wash: sketch sky, tools teal (Ludwig names it Check), hatch salmon, notes green. Draw (yellow, the
    drawing media) is the Pad's only.
  - Ludwig's own groups take washes the Pad does not use: solid lilac `#E9E3FB`→`#BBA9ED`, building olive
    `#EEF0D6`→`#C3C98A`, change rose `#FBE2EE`→`#E8A3C4`, at the Pad's alpha (`E6`). Values and the foot are
    cream. The Pad's erase group shares change's rose: both alter what exists.
  - The icon keeps the colour of its action (`ops::Tone`); the wash names the group.
- **One source:** the washes and the key rules live in `apps/pad/index.html`. When Ludwig's client gets its rail,
  both pages load one key stylesheet instead of each holding a copy.
- **Rejected:** draft 3's square toolbar buttons, ink-filled when on (two looks for one family of programs);
  building sharing solid's lilac (both `Tone::Make`, but a stage preset may show both keys at once).

### Ludwig on the test site runs on the test kernel (P1, 2026-12-12)

- **Status:** accepted (owner, 2026-12-12: Ludwig and the pad on the public test site, "even if it is not
  ready"). Built in `crates/preview-web`, `apps/web/engine.js`, `tools/web.sh`, `tools/web-check.mjs`.
- **Decision:** the test site's Ludwig runs its engine in the page. `ludwig-preview-web` compiles the engine, the
  Truck adapter and the preview's routes (`api::route`, unchanged) to one WebAssembly module; `engine.js` answers
  the client's requests from it with a `Response`, so `apps/web/index.html` reads both hosts the same way and
  changes only its transport. The site sets `data-engine` on the page; `ludwig serve` does not.
  - A host without a disk: saving hands the document's text back for the page to download; STEP export answers
    501 and its row is hidden.
  - The module imports the JS bindings of Truck's clock and random source (STEP headers, test helpers). No route
    reaches them; the page answers each with a stub that throws. A browser build cannot catch a panic, so the
    adapter now skips the consistency check Truck cannot run (intersection curves) before calling it, and a
    kernel failure that still stops the module restarts it from the last document that built: one edit lost.
  - Built for speed (`profile.web`: 1.75 MB, 527 KB gzip); opt-level z opened the sample three times slower.
    `tools/web-check.mjs` holds the budget: the sample opens within 2 s and an edit commits within 1 s.
- **Why:** a tablet reaches a static site, not a loopback server. The shipped kernel does not build for the
  browser, and the test kernel already passes every route but the plane section, which the client shows as a
  clip with a note.
- **Limits:** Truck never ships; this crate is excluded from `cargo deny`'s shipped graph like the adapter. The
  test site is no evidence for the shipped kernel's results.
- **Rejected:** a hosted server per visitor (accounts and hosting, out of scope now); the wasm-bindgen tool chain
  (a generator to install and pin for two imports no route calls).

### The file key heads the rail; a host gives the pad its close key (P5, P2, 2026-12-12)

- **Status:** accepted (owner, 2026-12-12: the mark top left as the "master file button", settings inside it, an
  X at the very bottom only when the pad is not standalone). Built in `apps/pad/file.js`, `settings.js` and
  `host.js`.
- **Decision:**
  - The rail's first key is the file key: the mark alone in red, form 2, the angles and the cladding (owner, R7:
    "for top logo use 2"), drawn at line 6 so it holds at key size, on a key a size up from a group key (`--m`,
    1.18 of it); no name, no ground (DECISIONS "The mark"). `tools/icons/mark.py` writes its template (L16).
    It opens one panel: save, open, export an image, copy, paste, and a Settings row. Settings opens its own panel
    (the pen latch, the screen size). The book key at the foot is gone, so the rail reads file, tools, values,
    history, sheets, zoom.
  - The pad is standalone unless the page that opens it names a host: `?host=<name>`. Only then is there a close
    key, fixed at the very bottom under the rail. In a frame it posts `{ludwig: 'pad', event: 'close'}` to the
    parent, which removes the frame; opened as a page it goes back, or closes the window.
  - Ludwig's way in is the row `pad` (alias PAD), Ludwig only.
- **Why:** an explicit opt-in, because the pad also runs framed where nothing can take it away (a preview, an
  embed); a guess from `window.parent` would show an X that does nothing.
- **Rejected:** detecting the host from the frame alone (above); the close key inside the rail's flow (it wraps
  away from the bottom on a short screen).

### A public test site, rebuilt from main (P1, 2026-12-12)

- **Status:** accepted (owner, 2026-12-12: "public test mode ... so I can test it in my tablet even if it is not
  ready"). Built in `.github/workflows/site.yml` and `tools/site.mjs`.
- **Decision:** every push to main builds both modules and a static site, published on the repository's GitHub
  Pages site under `/Ludwig/`: a landing page with one key per program, then each program in its own folder
  (`ludwig/`, `pad/`).
  - The site stamps each reference between its files with the commit (`?v=<build>`), so a device holding older
    files in its cache never runs a page of one build against a module of another. The page carries the build id.
  - The workflow builds and publishes only. The gates stay where they are, run before each push; a timed budget
    would flake on a shared runner.
  - Actions are pinned to commits, the tag noted beside each; the build job reads the repository only.
- **Why:** the pad is meant for a pen on a tablet, and a loopback server cannot reach one.
- **Rejected:** a branch of built files (history fills with generated module bytes); a separate site repository
  (two places to keep in step).

### A size is a number turned on a wheel (C3, 2026-12-12)

- **Status:** accepted (owner, 2026-12-12: "adjustable with a sliding rotating wheel instead of dedicated thickness
  buttons"). Built in `pen::Size`, `Kind::sized`, `pad::WheelView` and `apps/pad/wheel.js`.
- **Decision:** `Size` is a factor on what the tool draws at size 1, kept in thousandths so a pen stays `Eq`, from
  1/8 to 16. A wheel turns through 29 stops a quarter octave apart (2^(k/4), k = -12..=16); a command may set any
  value in range.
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
- **Why mm on the paper:** a nib is screen-sized, so the same size lands thinner when zoomed in; the readout says
  what a line drawn now measures on the sheet, the way a pen width is chosen.
- **Rejected:** a slider with free values (no stops to come back to); a size in absolute mm (a marker and a pen
  would lose their own widths); labels for every stop (only the current one is read).

### The eraser has three ways and never takes ink outside what it marks; entries differ in kind, not value (B18, E4, H5, 2026-12-12)

- **Status:** accepted (owner, 2026-12-12). Built in `tool/eraser.rs` and `cut.rs`.
- **Decision:** the Pad's erase group holds three entries on the one `eraser` command, as `Erase::{Item, Circle,
  Window}`:
  - item takes each item the pointer touches, whole;
  - circle takes what a circle swept along the pointer covers. Its radius is a style value (`Style.radius`), set
    as a nib's size is (C3), on a 24 px circle;
  - window erases what a rectangle dragged on the paper holds (A12, R6): dragged left, the ink inside it, cut at
    its edge; dragged right, the items wholly inside it. It does not latch: a window is always dragged.
  - No way removes ink outside the area its gesture marked.
  - The circle and the leftward window cut strokes and lines at their edge. Each piece becomes a new item with the original's pen and
    place, and a piece shorter than 1.5 px is dropped. Fills and notes are never cut: they go only when the
    circle holds them whole. One gesture is one edit set, so one undo restores it.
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

### A window takes by the way it was dragged (A12, 2026-12-12)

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
    the edge. The first build took whole items dragged left too, and a leftward window across long strokes then
    erased them entire, outside the window as well: the owner's fault report of 2026-12-12.
- **Why:** the convention most drafters know from desktop drawing programs, and one rule across tools: a window
  never means one thing in select and another in erase.
- **Rejected:** a freehand loop by default (the owner found it strange for a drafting tool); a leftward eraser
  window that takes whole items (it erases ink the window never covered).

### A pad draws only where the drawing shows (F9, 2026-12-12)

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

### A symbol is drawn once and rendered hand or plain (L11, 2026-12-12)

- **Status:** accepted (owner, 2026-12-12). Built with the pad's marks (S7) and Ludwig's sheets (`produce`); the
  icons go first (L10).
- **Decision:** a drawing symbol (level mark, section mark, grid bubble, north point, arrow ends, revision cloud)
  is one definition: its parts as geometry in paper mm (filled triangles, circles, leaders), its text slots with
  their anchors, its insertion point, and how it sizes (constant on paper at every drawing scale). Two renditions
  draw that one definition:
  - `hand`, the default and the house style: the icons' line, heavier strokes, filled arrowheads, larger dots,
    the pen's texture;
  - `plain`: the sheet's pen set only (uniform weights, no texture) and the standard shapes of the symbol set.
- The rendition belongs to the sheet or the print set, never to one symbol: a permit set switches every symbol at
  once, and the document does not change (a view setting, like an underlay's look).
- Symbol sets are data, a set per drawing standard, like the hatch catalogue. The first set's shapes are chosen
  with a lab note on the standard when S7 starts.
- **Why:** a set has to read as the office's drawing in a presentation and as the standard symbol in a permit
  set, from one model. Two drawn libraries drift apart.
- **Rejected:** a style per symbol (a permit set would mean touching every symbol); two symbol libraries (drift);
  hand symbols as images (they do not scale or export as vectors).
- **Test, when built:** both renditions of every symbol share insertion point, extent and text slots; the plain
  rendition's line weights come only from the pen set.

### The command table and its lifecycle are a crate (W1, 2026-12-12)

- **Decision:** `crates/ops` (`ludwig-ops`, no dependencies) holds the command table and the lifecycle from
  "Ludwig and the Pad share cores, not screens", items 1, 2 and the key half of 6.
  - A row is a named static `CommandSpec` built by `const` functions, so a host links only the rows it binds. The
    pad's wasm carries no Ludwig-only row; pairs name the other program's row by id, not by reference.
  - A row is a command, never a preset: a colour or a pattern is a value on the host's entry.
  - `Lifecycle` is a pure machine over operator, tool, aid and instant. The host feeds it Enter, Esc, a new
    command or an aid taken away, and carries out the returned steps. The pad keeps its single writer; the
    machine only decides.
  - The pad's catalogue entries bind rows (`Entry.cmd`). `{do:"run", id}` starts any hosted command. The chrome
    reports the current command and every hosted key as a chord string, so the client's keymap is a lookup.
  - The straight-lines toggle is gone (B17): Shift draws along the quick rule, and the scale rule is the
    instrument. Settings saved with the old ids (`hand`, `polyline`, `straight`) still read.
- **Why:** pressed keys came from two sources (the tool and the desk), so keys stuck (B13). The pad had its own
  names for spec 12's concepts. One table and one machine fix both and give Ludwig's shell the same behaviour.
- **Cost:** the pad's wasm grew 2.6 KB gzip, to 163,437 of the 163,840 bytes (160 KiB) allowed. To fit, the
  order key stopped formatting a char with `{:?}` and building its string through `from_utf8(..).expect`: both
  linked the standard library's escape and error formatting (about 0.8 KB gzip). The budget has 0.4 KB left, so
  W2's underlay core must pay for itself or bring the next size pass.
- **Amended 2026-12-12 (size pass 2):** the scene's and the cache's five maps were the standard ordered map,
  whose node code is compiled once per key and value type (about 55 KB raw). They are now `keyed::Keyed`, one
  sorted vector each: lookups binary-search, and a sheet's new items go in through one sort (`Keyed::extend`,
  `Cache::fill`), so opening a sheet stays n log n. The module went from 163.5 KB to 151.8 KB gzip (461 KB to
  419 KB raw); the stable sort is 2.3 KB of that and keeps "a later entry wins" defined. Measured natively, one
  sync of a fresh sheet of 10,000 strokes takes 8 ms (was 22 ms) and a resync 3.5 ms (was 5.7 ms); at 20,000,
  16 ms and 7.6 ms (was 24 ms and 7.5 ms).
- **Tests:** `crates/ops/tests` (every row valid, ids and aliases unique, pairs resolve, the lifecycle table as
  properties); `crates/sketchbook/tests/life.rs` (Esc, Enter, a new tool, double tap, run by id, the pad hosts
  what the table says it built, the chrome sends their keys).

### K0 is the base maths; sketch and material values are typed (2026-12-12)

- **Decision:** the kernel's stage K0 becomes the bottom crate `crates/math` (`ludwig-math`). Material and the
  sketchbook depend on it and never on the B-rep kernel; K1 onward starts `crates/kernel` on top of it. One set of
  values (`Point2`, `Vec2`, `Dir2`, `Point3`, `Vec3`), one angle module (`math::angle`), one polygon area and one
  even-odd test serve every crate. `geometry` and `engine` stay on their vector library until K2.
- **Type rules:**
  - a position is a `Point2`; an offset, extent or size is a `Vec2`; a computed unit direction is a `Dir2`;
  - a stored "unit" vector that is checked only to a tolerance (a template axis, a desk pose, a view turn) stays a
    `Vec2` in the record and becomes a `Dir2` where it is read, so files keep their bytes and nothing is
    normalised again on read;
  - no conversions from bare arrays: points are built with `Point2::new`.
- **Criteria:** one meaning per type (a point is not an offset); the same bits on native and wasm; files and
  pinned bits unchanged; the pad inside its budget; the crates the kernel stages will grow into already in place.
- **Evidence:** the sketchbook's wire bytes, outline bits and hatch bits, material's hatch bits and math's
  determinism pins are all unchanged, on native and wasm, without a re-pin. The pad grew 2.4 KB gzip to
  160.8 KB (3.0 KB under budget): math's `atan2` is the K0 one through the shared pure-Rust maths library, not
  the pad's old series, and lengths are scaled so huge or tiny vectors neither overflow nor underflow.
- **Rejected:** keeping the pad's own arctangent beside math's (two answers to one question); moving the
  sketchbook onto the B-rep kernel crate (it needs values, not topology); converting persisted vectors to
  directions on the wire (changes bytes for no gain).
- **Would reverse:** the pad's budget needing the 2.4 KB back; then the angle readouts (the only callers of
  `atan2` in the pad) move to a turn count with no arctangent, not to a second implementation.

### Sketchbook: raw samples, whole-item versions, undo as new edits (2026-12-12)

- **Decision:** a stroke stores the device's raw samples (position, pressure,
  tilt, time) and the sheet units per screen pixel it was drawn at. Widths and
  outlines are derived, so a medium can be retuned without rewriting books.
  Without real pressure (mouse, trackpad) the stroke says so and weight comes
  from speed.
- Each sheet head and item carries an id, a version, a random tie-break, a
  tombstone flag and an order key (base-62 fraction). A change writes the
  whole item with the version bumped. Merging keeps the higher version, then the
  lower tie-break, then the smaller JSON, so every copy converges in any order
  (property-tested).
- Undo and redo write the earlier state back as a new version: a peer sees
  them as ordinary edits, and remote changes never enter local history.
- Geometry uses only `+ − × ÷ √`; a test pins the outline bits on native and
  wasm.
- **Rejected:** storing rendered widths (locks the look in); per-field deltas
  (strokes are immutable, so whole-item writes are small and simpler to merge);
  shape recognition while drawing (ink stays ink; reading a sketch is an
  explicit agent action).
- **Would reverse:** live co-drawing on one sheet at a rate where whole-item
  writes cost too much bandwidth.

### Sketchbook: a few drawing aids, vector fills, its own light hatch (2026-12-12)

- **Decision:** besides freehand strokes the sketchbook has straight lines
  (tapped vertices, open or closed), fills (a boundary with holes and one of
  seven patterns: solid, diagonal, cross, horizontal, grid, dashed diagonal,
  dots) and a guide tag on a stroke (hand, ruler edge, compass centre and
  radius). Samples stay the record; the guide says what the hand followed.
- A fill is a vector boundary, never a raster flood: it is taken from a closed
  line, a full circle, a closed freehand loop, a room of the plan below, or a
  drawn loop. Hatch pitch is paper millimetres at the zoom it was laid, the
  size buttons give three densities, and lines are anchored to the sheet
  origin so neighbouring fills line up. Directions are fixed unit vectors, so
  no platform maths runs and a test pins the hatch bits on native and wasm.
- A hatch keeps its tone at any zoom. A line that would be finer than the
  0.6 px hairline is drawn at the hairline and fainter by the same ratio, so
  the ink per length stays its own (owner's screenshot, 2026-12-12: a hatch
  laid at 400% went dark grey at 43%, its lines held at the hairline while
  they closed up). Measured on a 45° hatch: grey 220 from 400% to 43%, where
  it had fallen to 135. Dot tones still darken slightly below 20% (226 to
  206); exact cover for dots comes with the WebGL2 sheets (S6.4).
- The sketchbook clips its own hatch (even-odd, holes, dashes, dots) and keeps
  no workspace dependency but the base maths, so it can be lifted into another project. Drawing
  hatches with material tables, scales, pens and pattern files belong to a
  separate materials crate; the sketch catalogue is not a material table.
- Trace sheets carry an opacity (0 to 0.9), an edge (cut, torn, taped) and an
  extent that grows as one draws past it. Screen surface tones are tested in
  the lab and kept apart from the brand palette.
- **Rejected:** shape tools (a closed line covers them), raster flood fill
  (the engine could not read or measure it), stamps and symbols (they belong
  to the model), an eyedropper (eight media are enough), a layers panel (trace
  sheets are the layers).
- **Would reverse:** fills needing a material's real hatch in a sketch; then
  the sketch would name a material and draw it through the materials crate.

### Sketch coordinates: a sheet stores its frame, the screen is derived (2026-12-12)

- **Decision:** a sheet never stores screen coordinates. Its anchor says what
  its units are. Over a 2D view (plan, section, elevation) the anchor carries
  the view plane as the engine framed it (origin and unit axes in model
  coordinates), and one sheet unit is one model mm on that plane. Over a
  perspective view it carries the camera (eye, forward, up, image half height
  at unit distance), and sheet units are image-plane units with no scale. A
  page is paper mm with an optional 1:N; a drawing sheet is paper mm at 1:1.
- On screen a sheet is mapped by a viewport (centre, screen point, px per
  unit, rotation as a unit vector), which is never stored. Over a view, the
  host's viewport is the pad's, so a trace stays on what it traces, on scale,
  at any zoom. The shown scale is real mm per screen mm, from px per mm
  (nominal 96 per inch until a screen is calibrated).
- A sheet may keep a home: centre, screen mm per sheet unit and rotation. It
  restores the composition on any screen and never decides geometry.
- Frame origins sit near the work, so sheet coordinates stay small enough for
  f32 display buffers. Measuring is refused where nothing is to scale.
- **Rejected:** screen x,y as pad coordinates (they change with pan, zoom,
  window and device, and lose the scale); storing the camera as the authority
  for a 2D sketch (the view plane is enough and survives a re-zoom).
- **Would reverse:** sketches that must follow a view the engine later moves;
  then the anchor would hold the view's persistent id and the stored frame
  would only detect drift.

### Sketchbook: interaction lives in the crate, the browser only paints (2026-12-12)

- **Decision:** Ludwig Pad (the sketchpad) is rewritten on the layers in
  `docs/SKETCHBOOK.md`. Recognizers, aids, tools and one session (`pad`, the
  single writer) join the existing values, model, derive and change layers in
  `crates/sketchbook`. A scene read model holds geometry in sheet units for the
  painter. `crates/sketchbook-web` exports the pad to wasm and holds the export
  attributes only: its `#[unsafe(no_mangle)]` items are the one `unsafe`
  outside `crates/geometry-occt`. There is no other unsafe code and no new
  dependency. `apps/pad/` paints and forwards input, and holds no rule.
- **Why:** prototype 4 duplicated tap timing, tools and undo in script, and its
  double tap drifted from the tested recognizer. A probe on 2026-12-12 built
  the crate for the browser at 205 KB with no imports and no dependency, at
  about 10 ns a call.
- **Rejected:**
  - Logic kept in both script and Rust: the two drift.
  - A web framework or a wasm binding generator: new dependencies, for a few
    dozen functions.
  - Painting to a pixel buffer in wasm: it copies every frame and is larger.
    Canvas paths with a cached `Path2D` per item are faster for vector ink
    (until S6: "Ludwig Pad paints the sheets with WebGL2").
- **Would reverse:** the input-to-ink budget missed because of the call
  boundary, or the module over 512 KB raw / 160 KB gzip without a way to
  split it.
- **Amended 2026-12-12 (S1):** the probe's 205 KB had no serde. The pad reads
  and writes `ludwig.sketch/1` and takes JSON commands, and serde is about
  200 KB of the 480 KB module (137 KB gzip, size-optimised). The budget is
  512 KB raw and 160 KB gzip, checked by `tools/pad-check.mjs`; input
  p99 measured 0.5 ms. A hand-written codec to win back the size would be a
  second format to keep in step.
- **Amended 2026-12-12 (S4), "Ludwig Pad's module budget":** paper, scale,
  measure and prefs took the module to 553 KB raw (175 KB gzip). A section
  diff against S3 puts the growth in `serde_json` (+20 KB: new command and
  chrome fields), `alloc` (+11 KB), the pad (+9 KB), `core` (+6 KB, float
  formatting for lengths), `serde` (+4 KB), and ground, scale and paper
  (+6 KB). Size optimisation "s" is larger than "z" (594 KB). The budget is
  640 KB raw and 200 KB gzip through S8, which ends with a size pass back under
  512 KB / 160 KB: a post-link optimiser, serde error text trimmed, and the
  chrome state cut to what the client reads. Input p99 stays under 1 ms
  (0.55 ms measured).
- **Amended 2026-12-12 (size pass):** back under 512 KB / 160 KB without a
  post-link optimiser, by "Ludwig Pad reads and writes its JSON itself" below.
  The budget in `tools/pad-check.mjs` is 512 KB raw and 160 KB gzip again.

### JSON floats round-trip exactly (2026-12-12)

- **Decision:** `serde_json` is built with `float_roundtrip` in the
  sketchbook and the engine.
- **Why:** the default parser can be one unit in the last place off. A saved
  book reloaded differently from the one in memory, so merge and replay
  diverged. A property test (`samples_round_trip_exactly`) fails without the
  feature and passes with it.
- **Cost:** slower float parsing (a 3 MB book of 1000 strokes loads in about
  40 ms in wasm) and about 20 KB of wasm.
- **Amended 2026-12-12:** the sketchbook no longer uses `serde_json` (next
  entry). Its reader parses numbers with the standard library's correctly
  rounded parser, and its writer prints the shortest form that reads back to
  the same bits. `samples_round_trip_exactly` still holds, and a test checks
  20 000 bit patterns both ways. The engine keeps `float_roundtrip`.
- **Amended 2026-12-13 (G4):** the reader parses numbers itself (`json::decimal`). The standard parser's table of
  powers of ten was 10.4 KB gzip of the pad's module; with its code, this reader in its place saves 11.5 KB. Up to
  19 digits with a power of ten within ±22: digits up to 2^53 are one exact operation, rounded once; more are
  estimated the same way and corrected against the midpoints next to the estimate in 128-bit integers. Any other number is estimated from its
  leading bits and corrected with exact whole numbers. Tests compare it bit for bit with the standard parser
  (20 000 floats in shortest and long forms, 20 000 random decimals, integers, the known hard cases) and check
  that a midpoint goes to the even neighbour. `tools/pad-check.mjs` refuses a module that links the standard
  parser. Cost: a common number takes 49 ns natively against 13 ns, and the check's 3 MB book loads in 85 ms in
  wasm against 56 ms.

### Ludwig Pad reads and writes its JSON itself (2026-12-12)

- **Decision:** `crates/sketchbook` drops `serde` and `serde_json` for its own
  module `json`: a strict reader into a value tree with errors that name the
  path (`a[1].b: expected a number, found a string`), a writer straight into a
  string, and `ToJson`/`FromJson` beside each type. Records refuse a field
  given twice and ignore unknown ones. Defaults are skipped on write and
  taken when absent. Unit enums get their names from one macro, which refuses
  a name given twice at compile time. Floats are written by `zmij` (MIT, no
  dependencies), the shortest-round-trip printer `serde_json` already used, so
  the bytes are the ones serde wrote: the golden book and chrome files did not
  change, and the golden test now runs on wasm too.
- **Why:** serde was 296 KB raw / 85 KB gzip of the 639 KB module (measured by
  building with JSON stubbed out: 343 KB / 119 KB). Per-type generated code
  was most of it. With the codec the module is 446 KB raw / 158 KB gzip.
  The S1 objection, a second format to keep in step, no longer applies:
  serde is gone, so the codec is the only description of `ludwig.sketch/1`,
  and the golden bytes pin it.
- **Also in the pass:** `f64::clamp` checks its bounds with a message that
  prints them, which linked the float printer (17 KB). A crate helper
  (`Within`) holds a number without it. Two maps keyed by a closed enum (the
  desk's shelf, the last entry per group) are positional tables. The scene
  finds what is gone by a sweep pass instead of building two sets per sync.
  The duplicate-id check sorts instead of hashing. Each removed tree type
  was 5 to 12 KB of wasm.
- **Amendment (R7.3, 2026-12-12):** the module reached 165.9 KB gzip with
  sheet opacity and edit paper. Six `sort_by` call sites each grew a copy of
  the standard sort; one crate sort (`sorted::sort_by`: positions merged
  through one non-generic function, then applied by swaps; sorted input is
  left after one pass) replaced them, with `{:?}` in messages and slicing
  that can panic. The module is 430 KB raw / 158.7 KB gzip. On 20 000
  random entries the crate sort takes 3.8 ms against the standard's 2.6 ms,
  and 0.19 ms when already sorted, the usual case for a book read back.
- **Rejected:** a post-link optimiser (a native tool in the build, and not
  needed); another derive-based JSON crate (still a dependency and still
  per-type generated code, for a format we pin byte for byte anyway).
- **Would reverse:** a second client that needs the full serde data model,
  or a format change that the hand-written readers make error-prone. Every
  record has a read-back test, so neither should go unnoticed.

### Strokes are shaped in time, not in samples (2026-12-12)

- **Decision:** the stroke's centreline smoothing, the simulated pressure and
  the brush's speed are first-order low-passes with time constants (ms), and
  a stroke without real pressure swells in over 67 ms and tapers out over
  83 ms. Each step moves `dt / (dt + τ)` of the way, the backward-Euler step:
  no transcendental function, and a steady stroke trails the pen by exactly
  τ at any rate.
- **Why:** each was a fixed share per sample, so its cutoff rose with the
  device's event rate (graphite: 29 Hz on a 60 Hz mouse, 115 Hz on a 240 Hz
  pen) and the taper's length was five samples. On a swept curve the 60 and
  240 Hz lines were 1.1 px apart (brush) and 6 px apart in width (marker);
  now 0.36 px and 0.44 px. The time constants are the former shares at
  60 Hz, so a 60 Hz mouse draws the same path (within 0.19 px). The end
  taper is one sample shorter there, since the raw tip and the last node
  share an instant.
- **Rejected:** speed-adaptive smoothing (the 1€ filter's β) before a bench
  with recorded traces shows that it helps: slow, deliberate lines should not
  cut their corners; `pointerrawupdate`: moves already arrive once a frame
  just before it is drawn, with every sample coalesced, so it adds events
  without bringing ink into an earlier frame.
- **Would reverse:** recorded traces showing jitter at slow speed that the
  fixed time constants keep.

### Ludwig Pad paints the sheets with WebGL2 (2026-12-12)

- **Decision:** S6 moves the sheets (desk, papers, marks, tape, the live
  stroke) from canvas paths to one WebGL2 canvas. A 2D canvas stacked above it
  in the page keeps the instruments, selection frames and the caret. The
  crate sends strokes as strips (centreline nodes with radius, pressure and
  speed) beside the outlines it keeps for hits and export. Each medium is a
  fragment shader. Grain comes from the paper's height field in sheet mm, so
  ink skips the same pits the paper shows and crossing hatches share them.
  A stroke covers a pixel once: its full-coverage core writes depth (later
  strokes nearer) and its anti-aliased rim is depth-tested without writing.
  Strokes multiply, so the picture does not depend on draw or merge order.
  Fills use stencil-then-cover (even-odd for rings); note text is drawn by
  the browser into a texture and laid in its sheet's order.
- **Why:** a lab probe panned 10 000 strokes on the reference laptop (120 Hz
  screen, under heavy unrelated load). With the whole book on screen, the
  `Path2D` painter took 25–42 ms a frame (8.6–17 ms on the main thread). The
  strip renderer with grain held 8.4 ms in every run (0.1 ms on the main
  thread). Paths also cannot vary grain with pressure along a stroke:
  pressure-banded patterns band, and per-pixel shading is the medium's look.
  The once-per-stroke passes removed the darkening where a translucent loop
  crosses itself and the seam where a strip folds, at no measurable cost.
- **Rejected:**
  - Grain as canvas patterns, one per pressure band: it bands and it splits
    strokes.
  - Flattening each stroke in its own target before multiplying: a pass per
    stroke.
  - Drawing GL layers into the 2D canvas: the copies cost more than they
    save (frame p50 up to 25 ms).
  - Raster tiles cached in canvas: they fix panning but not the look, and
    every zoom step re-rasters.
  - WebGPU first: this load does not need it. The shaders are kept portable.
- **Before it ships:** a compact layout (the probe used 36 B a vertex,
  66 MB for the book); vertex data written by the wasm per item version into
  a per-sheet arena; rebuild from a scene reset on context loss; the 60 fps
  pan check on the S8 devices.
- **Would reverse:** WebGL2 missing or unstable on a device the pad must
  support, or the pan check failing there.

### Media are a table; a colour is not a medium (2026-12-12)

- **Decision:** six media (pencil, pen, technical pen, brush, colour pencil,
  marker), each one record in `media`: the width curve and smoothing, the
  ink when the pen has no colour, the opacity. Tracing and painting read the
  record and never branch on the medium. Blue pen, ochre and red pencil were
  colours of a medium, so they became the pen (blue by default) and the
  colour pencil (clay red by default; ochre is a preset with a colour).
  `ludwig.sketch/1` keeps its name: a reader takes the former names
  (`graphite`, `fineliner`, `blue_pen`, `ochre`, `red_pencil`) as the medium
  and colour they drew, and a book is written back under the current names.
- **Why:** a medium is how a line answers the hand; a colour is a choice on
  any medium. Two media that differ only in ink double every table the
  renderer will need per medium (shader, grain depth). The outline bits are
  unchanged for every former medium, and a book from before reads as the
  same book (pinned in `tests/golden/book-before-media.json`).
- **Rejected:** a format version bump: the change is a rename that a reader
  absorbs, and an old reader fails loudly on a new name rather than drawing
  the wrong line.
- **Would reverse:** a medium whose look depends on its colour (a reason to
  key a record by both).

### Paper grain is one lattice texture; zooming out widens the threshold (2026-12-12)

- **Decision:** the paper's height is three octaves of eased value noise
  (scales 1, 2.3, 5.1; weights .5, .3, .2; the finer two turned by the 3-4-5
  and 5-12-13 triangles and shifted) over one 1024² lattice of hashed bytes,
  a cell of 0.6 paper mm, so the field repeats after 614 mm. `grain` makes
  the bytes, averages its own mip levels and gives the variance of the eased
  field at each level, all pinned on native and wasm. A renderer samples each
  octave with one explicit-level fetch: the coordinate is moved by the
  smoothstep of its fraction so bilinear filtering gives the eased weights,
  and the level comes from the unmoved footprint. A mark covers where the
  height is above its pressure threshold; when zoomed out, the threshold's
  soft edge widens by the variance the levels removed (`grain::removed`),
  so a light line keeps its tone. Each sheet has its own place on the
  lattice, from its id.
- **Why:** in the lab probe (`lab/research/sketch-media`, findings §6) the
  covered fraction held within 0.072–0.083 at a light pressure (0.402–0.413
  at half, 0.837–0.847 hard) from 1/8× to 16×, with no repeat above 0.013
  out to 320 mm. A full band at 8× drew in 0.56 ms against 0.73–0.82 ms for
  noise hashed in the shader (0.19 ms with no grain).
- **Rejected:** hashing in the shader (slower, a second copy of the hash to
  keep equal, and no known variance per level, so no tone rule); an eased
  512² tile (repeats at 38.4 mm, visible at 2×); fading to the expected
  coverage when cells go under a pixel (erases the grain from 3× out); mip
  levels made by the graphics API (it leaves the filter to the
  implementation, so the variance table would not hold).
- **Open:** a sheet over a model view or a table has no paper mm, so it has
  no grain until the owner decides what its paper size is (`grain::of`
  returns `None`). Relief per stock is tuned on the S6.5 bench, not guessed.
- **Would reverse:** a target GPU slow with explicit-level fetches, or the
  base octave's 614 mm period seen on a sheet from A1 up.
- **Until the WebGL2 sheets (S6.4), F10:** the Canvas 2D tooth (fibre and
  formation tiles in `apps/pad/ground.js`) lies on the paper: it moves,
  turns and scales with it, a cell 0.13 paper mm. It is drawn in two
  octaves, each growing to twice its size while the next finer one fades
  in, so the tiles are never magnified past 2× or shrunk below ½. The
  fibre is light and dark specks over a plain tone, so the cross-fade
  never changes how opaque a trace sheet lies. Measured on this Mac: 8.3 ms
  median frame while zooming.

### Interaction: grouped tools show the last used; taps are a recognizer (2026-12-12)

- **Decision (all of Ludwig, not only the pad):** a group of related tools
  shows the one used last; one press uses it, a hold or hover opens the group,
  and the group's shortcut picks its current tool. Positions never reorder by
  frequency; radial and group layouts are fixed or pinned by the user, so the
  motion becomes memory. Adaptive menus measured slower than static ones and
  users preferred ones they control.
- Multi-tap is a pure state machine fed with timed pointer events
  (`ludwig_sketchbook::taps`): a press counts on when it comes within the gap
  after the last press's release (500 ms by default; a setting from 250 to
  1200 ms) and within 24 px (mouse) or 40 px (pen, touch). A press that moves
  past the slop is a drag, never a tap and never dropped. Actions on two taps
  fire at the press; a single-tap action that a double tap would contradict
  waits for the series to settle. The pen latch goes down on a double tap and
  lifts on the next press (default, the owner's choice: a tap or click stops
  it) or, as a setting, on a double tap; a release never lifts it. Recorded
  traces replay in tests.
- **A double tap that always works (A13, R7.1):** four rules, each from a
  fault that was found. (1) The gap runs from the release, not the press, so
  a slow hand that holds each click still pairs. (2) A press that pairs with
  the press that lifted the pen belongs to the stop, so a double click to stop
  never latches again or leaves a dot. (3) A timer tick settles a series 120
  ms later than an input would, because the page's frame clock can run ahead
  of a press still queued. (4) The client sends the system's click count with
  each mouse press, and a count of two or more pairs a press within 2 s and the
  radius that the rules here missed. One residue remains: if the series had
  already settled, the first tap's dot stays under the stroke's start.
  **Rejected:** learning the user's rhythm (hidden state; the setting and the
  system count cover it). **Would reverse:** traces where a pair inside the
  gap still fails.
- **Rejected:** "most used first" reordering; per-tool timers in client code.
- **Would reverse:** measured trials on our own users showing an adaptive
  group beats a stable one.

### Pad layers are sheets of paper; the ground is derived (2026-12-12)

- **Decision:** every layer of a sketch is a sheet with a paper stock: matte,
  satin, gloss, blueprint, blackboard, tracing or yellow detail tracing.
  A stock is data (`paper.rs`): tone, tooth, sheen and dark. It is the only
  thing stored, beside a format (ISO A4–A0 or a roll width, upright or
  across, or endless), an edge (cut, torn, taped) and, on trace, a veil. The
  ground a painter fills (tone, tooth, sheen, shadow, outline, tape strips) is
  derived in `ground.rs` and sent in the scene's layers record; the client
  only rasterises it. Torn ends are seeded by the sheet id, so they do not
  change between visits. Tones come from screen tone set A (neutral-cool),
  with no brand colour on any surface.
- **Why:** the owner's direction that the tracing papers are the layers, with
  texture, colour and transparency as their attributes. A stored ground would
  be a second source of truth and would be wrong on another screen.
- **Rejected:** separate layer and paper concepts; paper bitmaps (size, and
  tooth that scales with zoom).
- **Would reverse:** a printed or exported sheet that must match the screen
  ground; then the ground moves to a shared renderer.

### Scale is a page property; the screen is calibrated, not guessed (2026-12-12)

- **Decision:** a page carries 1:N or "not to scale". Scale steps walk the
  standard stops (1:1 to 1:5000); zoom on a page that is not to scale walks
  fixed fractions of paper size. The shown scale is sheet mm per real screen
  mm, rounded to seven significant digits by `scale::tidy` (multiplication,
  no logarithm). The scale bar picks the longest 1, 2 or 5 × 10ⁿ length that
  fits. Screen px per mm defaults to 96 per inch and is calibrated against an
  ID-1 card (85.60 × 53.98 mm). Measure reads in real mm and is refused
  where nothing is to scale.
- **Why:** browsers report a nominal CSS mm, not the physical one, so the only
  honest scale on screen is one the user has measured.
- **Would reverse:** a platform API that reports the physical pixel pitch.

### The pad hands you what you used last (2026-12-12)

- **Decision:** the pad keeps one settings record (`pad/prefs.rs`): the tool
  last picked in each group, the style, how a latched pen lifts, the
  calibration, the paper last given to each kind of sheet, and the last
  scale. The chrome carries it; the client stores it and passes it back at
  start; the pad keeps what is still valid and drops the rest. The pad never
  reads storage itself.
- **Why:** the owner asked that the interface stay in the background and
  hand over what was used last, not start from defaults every time.
- **Rejected:** saving settings inside the book (they belong to the person and
  the device, not the drawing).

### Drafting instruments lie on the desk; pose on the paper, size on the glass (2026-12-12)

- **Decision:** the pad's instruments (rule, set squares, drafting head,
  protractor, shape template) are aids on a desk above the sheets, never
  items in the book. Their places are settings (`pad/prefs.rs`), so a pad
  hands back the desk as it was left. An instrument's place and angle are in
  sheet units; its body is sized in glass mm through the calibration, so a
  200 mm rule is 200 mm on the screen at any zoom, and its ticks read drawing
  lengths at the sheet's scale. The template is the exception: its holes are
  paper sizes, so it is paper-sized.
- The pen is captured only where a stroke starts: a press on paper within a
  band (12 px fine pointer, 20 px touch) of an edge holds the stroke to that
  edge until it lifts; the stroke records the guide it followed. A press on a
  body moves the instrument without turning it; its grip turns it with 15°
  detents (2° pull) and a level and plumb hold (8° pull); two fingers turn
  and move it. A window or hole is paper. The desk takes a press only when no
  contact is active, so it never steals the press that lifts a latched pen.
- The compass is a tool that draws with the current medium (needle, open,
  set, swing; a tap lifts), shown as a bow compass up to 140 mm radius on the
  glass and a beam compass beyond. Shift (or straight mode) draws in 15°
  steps with the level and plumb hold and shows a rule along the line.
- Every instrument is data: body rings, edges, scales, a grip. One capture
  routine, one view builder and one painter path serve them all; the painter
  gets each coat with a look (acrylic, metal, engraving, mark) and no rules.
  Angles are unit vectors from closed-form and literal tables; readings use
  an own arctangent of + − × ÷ and √, so every target reads the same.
- **Why:** the owner's direction that the instruments come back as real
  drafting instruments that hand over what was used last; a stroke must stay
  on the paper line it was drawn along through any pan and zoom.
- **Rejected:** instruments as book items (they would print and merge as
  marks); sizing instruments in paper (a rule shrinks to nothing zoomed out);
  capture during a stroke (a line jumps between edges); summoning aids from
  the screen border, or cycling aids by tapping a grip (both claimed in a 2011
  patent on multi-touch drawing aids).
- An instrument is picked from the Tools key like a tool, but it is laid on
  the desk (picked again, put away) and the tool in hand stays. Straight
  lines are the same kind of entry: on, every guided stroke runs on the
  quick rule without Shift; R toggles them. A fresh instrument is laid
  where it covers least of those out and of the view's edge, among nine
  spots in the middle half of the view, centre first; one put away comes
  back where it lay when that is in view.
- **Would reverse:** trials showing that a desk per sheet is needed.

### Materials crate, M1: section hatches as line families (2026-12-12)

- **Decision:** `crates/material` holds drawing materials, starting with
  section hatches. A pattern is a list of line families (angle, origin, shift
  along the line, pitch, dash list where 0 is a dot); no families means solid.
  It reads and writes the common hatch-pattern text format, adding two comment
  directives that older readers skip: `;%UNITS=MM|INCH` and
  `;%TYPE=DRAFTING|MODEL`. Drafting patterns are paper millimetres and scale
  with the drawing; model patterns are fixed in model millimetres.
- The clip is exact in f64 (even-odd, holes, half-open across each line so a
  line on an edge runs along it on the material side), anchored to a placement
  origin so neighbouring regions line up. Directions come from an exact table
  or a Taylor series, so results match on wasm; a test pins the bits.
- The catalogue is metric and follows DIN 1356-1 practice (masonry, stone,
  concrete plain/reinforced/precast/lightweight, plaster, sealant, metal,
  timber across the grain, wood panels, glass, ground, made ground, sand)
  with ISO 128 general rules: thin lines, 45° where possible, no two lines
  closer than 0.7 mm on paper (density clamps), hatch pen 0.35 mm at 1:50 and
  larger, 0.25 mm below. Pattern names and geometry are our own.
- Not line families, so deferred to M2: insulation (soft and rigid), timber
  along the grain, gravel (cells along a path or scattered), the damp-proof
  layer (a line style). National tables that differ (other EU or market
  conventions) come as remap profiles onto the same materials, not as new
  materials.
- **Rejected:** copying vendor pattern files or descriptions (only their text
  format is common ground); raster tiles (not exact, not measurable).
- **Would reverse:** a profile that needs geometry line families cannot express;
  then M2's cell patterns take it.

### Kernel numeric model (2026-12-11)

- **Decision:** the own kernel (K0 in `crates/math`) works in mm, `f64`, inside a
  model space of ±10 km around the local origin, with a resolution of
  1e-6 mm and a tolerance per entity (no global epsilon). Unbounded
  primitives are parallel when they do not meet inside model space, so no
  angular epsilon exists. Decisions on stored points use exact
  adaptive-precision predicates; decisions on constructed points compare a
  distance with the joined tolerance of the entities. Transcendentals come
  from one pure-Rust implementation, and angles in degrees are reduced
  exactly, so right angles are exact and every target gives the same bits.
  Details: `docs/KERNEL.md`, "Numeric model".
- **Evidence:** at 10 km one ulp is 1.9e-9 mm, so the resolution is more
  than 500 ulps above rounding. `crates/math/tests/determinism.rs` pins
  the bits of results through sin, cos, atan2 and acos; they are equal on
  aarch64-apple-darwin and wasm32-wasip1, debug and release. The fixture's
  outer area and arch intersections come out of K0 to 1e-6 mm² and exactly.
- **Rejected:** a global epsilon (fails at both small and large scales);
  platform math libraries (differ in the last place between systems);
  a shared vector library (no point/vector distinction, platform `hypot`).
- **Reverses if:** a project needs more than ±10 km in one model; that is a
  second model with its own map conversion, not a larger extent.

### Topology references are generative names (2026-12-09)

- **Decision:** selections, measurements and dimensions refer to a face by
  what generated it (`outer.<segment>`, `opening<id>.<side>`, `cap.start`,
  `cap.end`), an edge by its two faces, never by kernel enumeration order.
  The engine matches kernel faces to names by their exact carrier surface
  (`ludwig_engine::naming`), so the scheme is kernel-neutral.
- **Evidence:** generic naming for sweeps (Capoyleas, Chen, Hoffmann 1994/96);
  production systems treat entity IDs as transient. `crates/cli/tests/engine_occt.rs`
  `generative_names_survive_edits`: all 10 faces and 24 edges of the fixture
  get unique names, which follow the faces through a width edit, an opening
  edit and undo. Notes: `lab/research/picking-and-naming/`.
- **Rejected for now:** kernel history (OCCT `BRepTools_History`, and the
  open-source modellers that build on it), because it is OCCT-only behind the trait and not needed while
  every face has a closed-form carrier.
- **Reverses if:** fillets, chamfers or imported solids arrive; those parts
  need history-based names from the adapter. A name that stops resolving
  marks its measurement unresolved rather than rebinding it.

## Superseded

None yet.
