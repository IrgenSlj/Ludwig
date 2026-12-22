# Decisions: both programs and the test site

What Ludwig and the Pad share (cores, the command table, display settings, keys, the mark, words,
symbols) and the public test site. The index is [DECISIONS.md](../DECISIONS.md).

## Open: implementation choices within the approved architecture

- [Project ownership](../ARCHITECTURE.md#project-architecture) is settled. Prototype the following details
  when a feature needs them. Workflow priorities remain with the owner (V64).
- **UI framework and layout model:** retained vs immediate-style. Judge on text/layout cost, native/WebGPU parity,
  accessibility, and the schema-driven property editor.
- **Scene and evaluation.** Decide which modifiers apply to a definition or to an occurrence. Verify
  that a placement change reuses the base body and refreshes affected views.
- **Job pool sizing and priority policy:** measured against the fixture and a large instanced scene; pick aging and
  per-kind caps from data.
- **Extensions.** Keep packs declarative. Revisit executable extensions only if a concrete need arises.
  Any extension must use the same validated commands.
- **AI routing and approval defaults:** which models run on-device vs remote, and the default approval policy per
  risk class.

## One modelling space, and the sheets apart (V107, V108, 2026-12-22)

- **Status:** decided by the owner, 2026-12-22. Built (M1, M2). It changes what the window shows, not the book: figures on the
  plan already share one frame in model millimetres.
- **Decision.** Ludwig's 2D and 3D show one endless modelling space with its origin at 0,0,0. 2D looks at it from above.
  Pages are not in that space: they stand in a section of their own, **Sheets**, with the drawing sets made of them. A
  page shows the model through placed views, as now.
- **Look.** Simple and grounded: a small ink cross at the origin and, in 3D, a soft shade on the ground under the solids. The
  ground has no colour or edge of its own, so the space is endless. No grid, no coloured axes and no coordinate readout that is
  always there. Chosen by the owner from a picture of three (2026-12-22).
- **Built (M1, 2026-12-22):** a new book in Ludwig begins with a figure, Plan, with 0,0,0 in the middle of the window at
  1:50; the pad's begins on paper. A book begun in either stays as it is. The layers list Model and Sheets apart. A trace
  stands with what it is laid over.
- **Built (M2, 2026-12-22):** the engine's view gives where each part's foot falls at height 0 and where the cross lies; the
  page paints them. The cross is as large at every zoom. In 2D it lies over the drawing and is not in it, so no file or print
  has it. From below there is no shade. 3D stands on the plan's white.
- **The pad** always draws on sheets and traces, never in the empty space.
- **Why:** one models a building in one place and issues it on paper; today both kinds stand mixed in one list.
- **Would reverse:** a project whose drawings must not share one origin.

## Layers hold kind, look and visibility (V112, V113, 2026-12-22)

- **Status:** decided by the owner, 2026-12-22. Built but for DXF (PLAN, R2c).
- **Decision.** Ludwig has layers, one table for the project. A layer has a name and three options inside it. **Kind**: what lies
  on it (wall, door, dimension), or none. **Look**: line weight, dash and colour. **Visibility**: shown or hidden, and locked or not.
  An item lies on one layer or on none.
- **Look.** An item on a layer is drawn with the layer's weight, dash and colour. Any of the three can be the item's own instead,
  and the panel shows that it is. A change to a layer is one step of undo and changes no item.
- **Own or the layer's.** A restyled item keeps as its own only what differs from its layer; set back to the same, it follows the
  layer again. There is no switch to remember.
- **Deleted and locked.** The items of a deleted layer keep its look and count as on none, so nothing on the drawing jumps. The
  book itself refuses a change to an item on a locked layer, by hand and by call.
- **Visibility.** A layer hidden in the model is hidden while one draws. Each placed view keeps which layers it leaves out, so
  furniture hidden on one page still shows on another. The model's own choice does not change a page.
  With one view selected, the list's eyes are for that view, and its heading says so.
- **Where they are.** Under the same key as the pad's sheets and traces. In Ludwig the Model section lists the layers, each with its
  options in the row's Edit; pages stay in Sheets. The pad keeps sheets and traces and has no layers.
- **Drawing.** The layer picked in the list takes what is drawn. A tool whose work has a kind, such as a dimension, takes the layer of
  that kind when there is one.
- **DXF.** A layer comes in as a layer with its name, weight, dash and colour, and goes out as one.
- **Why:** one familiar place puts a crowded model in order. The research had proposed four things apart
  (`lab/research/layers`); the owner prefers layers that hold them. Visibility by view and the kind are what it kept.
- **Would reverse:** drawings that need two looks for one layer, such as existing and new, more often than a second layer can bear.

## The project is a book, and a page shows a figure through a placed view (V93, 2026-12-22)

- **Status:** decided 2026-12-22; the owner asked for the best solution after more research. It changes how "One
  transaction for a linked project" is built, not what it promises.
- **Decision.** The drawing book is the one project document. A figure is a sheet on a work plane in model millimetres
  (`Anchor::View`). A **placed view** is an item on paper: the figure's sheet, N of 1:N and a rigid place. Parts are
  plain records in the book that name closed paths, a depth and places; the engine evaluates them.
- **Rules.** A view lies on paper without its own scale and shows only a sheet on a plane, so no view can show a view.
  A curve seen through it is named by view, item and span. A dimension is read through one view, which it names: its
  number is in model millimetres, its constructions are the figure's own, and it moves with the view. A view shows
  paths and hatches, with pen widths and hatch spacing as on paper. Text and ink stay on their own sheet. A deleted
  figure leaves an empty view and unresolved dimensions.
- **Built (L2, 2026-12-22):** a dimension names its view once, not once a point, so one between two scales cannot be
  written down. Dragged off its curve it lets go of the curve and still reads the view's scale. When the curve, the
  figure or the view is gone it keeps its last place and says it is unresolved.
- **Built (L4, first part, 2026-12-22):** a part is a record beside the sheets: its figure, a closed path as outline,
  others as holes, a depth, and one plane for each place it stands. It is versioned, undone and merged as an item is.
  The book checks a part when it is written and never works out its shape. A path opened or deleted later leaves the
  part as written, and the engine says why it has no shape. A book without parts keeps its bytes.
- **Built (L5, 2026-12-22):** a program over a saved book makes a figure as the key in the sheets does (`new_figure`), so
  it goes from an empty book to a solid on a page alone. It is a row without a tool (`Kind::Instant`) and has no key on
  the rail. Beside a person it is not offered, by the same rule that keeps an agent on their sheet.
- **Built (L5, last part, 2026-12-22):** the engine's own document, commands, session and file are gone, with the old 3D
  page they served. What it did that a book needs moved over: the exact section of the parts where they stand
  (`Solids::section`, by any plane) and the arched frame's checks on the independent kernel. The local server and the
  file lock are the crate `local`. STEP export returns with our own writer (K5); the adapters still have theirs.
- **Built (L5, fifth part, 2026-12-22):** 3D is a mode of Ludwig's page. The solids stand beside the sheet they are drawn
  on, half the window each, or under it in a tall window, so an edit and what it does are seen together. The sheet is
  never drawn in 3D. The readout says how a part was measured apart from whether its solid passed its checks. The page
  paints and passes the pointer on (`apps/pad/solid.js`). To be reversed if the owner wants the whole window for 3D.
- **Built (L5, fourth part, 2026-12-22):** the page's 3D is a module of its own, `solid.wasm` (`crates/solid-web`, our own
  kernel, 132 KB gzip), fetched when 3D is first opened. After each change it gets the parts and the few paths they name
  (`Book::of_parts`), never the ink, and gives back facts as JSON and meshes as bytes. It holds no book of its own.
- **Built (L5, third part, 2026-12-22):** the view of the solids is reckoned in `engine::view`: turn, move, zoom, fit,
  the painter's matrices and the face under the pointer, named by its curve. It is parallel, as a drawn axonometric is,
  so a zoom means mm per px as on a sheet and a pick is one straight line. All in f64 about the middle of the view, so a
  model 40 km from the origin stands still. Picking by line needs no read-back from the painter; it would be reversed
  for an id drawn per face if a model of many parts made a pick slow.
- **Built (L5, second part, 2026-12-22):** a program with a saved book opens the sheet it names, as a person selects one,
  and stays on it. In an open window the sheet is the person's: another is refused (`other_sheet`), since an agent does
  not widen its own scope ([spec 15](../spec/15-ai-and-agent-integration.md)).
- **Built (L5, first part, 2026-12-22):** a proposal says what it reaches: the edges it moves, by name; the solids made
  from them, with how many places each stands in; and the other sheets that show them. An edge has moved when it left
  its own line or circle, so a wider opening names its two jambs and not the sill, which only got longer.
- **Built (L4, last part, 2026-12-22):** Extrude makes a part from a picked or named outline and a typed depth. The
  closed paths directly in the outline are its holes; a path in one of them is not, nor one across the outline. A call
  may name the holes and stand several occurrences. The proposal lists the part it would make, so nobody approves one
  unseen. A program beside the hand may extrude on its own sheet, as a new part leaves every sheet as it is.
- **Built (L4, second part, 2026-12-22):** the engine follows the book and keeps no history of its own, so an edit, its
  undo, a merge and a reopened file are one case. It compares what a part is made from, not versions: a part is built
  again only when its paths or its depth change. A face is named by the figure's curve that swept it, the same name a
  dimension or a pick uses, so no second set of names is kept. A part that cannot be built says why; the rest stand.
- **Built (L3, last part, 2026-12-22):** a pick through a view is made in the figure, in model mm: the pointer is taken
  back through the view, so the 1:50 and the 1:10 view name the same curve and a target is as near on screen in both. A
  dimension begun in one view is finished in it, and its line lies on the page. Move edge changes the figure, so every
  view and dimension follows. A program working beside the hand may lay a dimension through a view, but not move the
  figure's edge from the page: it changes only the sheet it was given.
- **Built (L3, 2026-12-22):** Place view puts the middle of what a figure shows at a picked or typed point, at 1:N. A
  figure and a page have different units, so their points never meet: only the sheets that lie with the one worked on
  show, and each kind keeps its own place on the screen. A new figure lies on the plan and opens at 1:50. A trace made
  on a figure lies on it; paper made there is a page. Books of pages alone are as before.
- **Built (L1, 2026-12-22):** a view is touched on the lines it shows, never in the space between, so an eraser on a note
  over a view leaves the view. A figure hidden on screen still shows on paper. A hatch too fine to draw at N, and an
  empty view, show as a dashed outline; the issued page prints neither and names the view as incomplete.
- **Why.** The book has the writer, history, locked saving, references that follow, the 2D tools and the agent's ports.
  A second document needs each again. A scale kept as N is exact; a point on a projection has no way back to its source.
- **Cost.** A project is one file. Parts with separate owners will need links to a pinned revision of another file.
- **Would reverse:** such owners, or a figure that must exist without a sheet.

## One transaction for a linked project (V53, V65, 2026-12-19)

- **Accepted by the owner.** Keep independent books and the comparison preview working. When a planar feature first
  drives a solid and two placed views, let one session own their common revision, references and undo: the
  book's (V93). Leave the Pad book independent. [Design and acceptance case](../ARCHITECTURE.md#project-architecture).
- **Evidence.** V51 reproduced a dimension jumping to a different span, ambiguous names on aligned openings
  and a save acknowledging another writer's geometry. All three need identity checks at the point of change.
- **Alternatives.** Synchronizing separate commits would require recovery from partially applied edits.
  Moving every book and tool into a shared model immediately would couple the standalone Pad to 3D work.
- **Review.** Prove the shared opening edit, retry, undo, old-file migration and clean rebuild. Revisit
  the boundary if an independent project link needs its own revision or the shared model pulls 3D into Pad.

## The open engine runs locally and headlessly (V55–V63, 2026-12-19)

- **Decision.** Own the product logic in Rust and retire dependencies by measured replacement. Keep Pad
  and exact drafting independent of 3D and network access. Studio coordinates local work. Hosted subscriptions
  use the same headless commands behind a separate service. Keep design intent editable before classification.
- **Evidence.** The current book issues vector pages without a viewport. Hand and MCP tools already share
  checked drawing operations. Duplicating project logic in a service would need a second qualification suite.
- **Review.** Compare an offline and hosted run against the same pinned revision. If a large job requires
  different scheduling or storage, change the host and repeat the parity and isolation tests.

## Ludwig is one program; the pad is its sketch supermode (V39–V46, 2026-12-16)

- **Status:** accepted (owner, 2026-12-16: "Ludwig is one (includes 2D, 3D and the pad)"; "try to avoid double
  code at all costs"). Building as N6b and N6c.
- **Decision:**
  - Ludwig is one program: 2D, 3D and the pad. The pad is Ludwig's sketch supermode and Ludwig is its own; each has
    what the other lacks, and they share the 2D section (the pad's Design mode is Ludwig 2D's tools, one module).
  - One codebase, no code twice, until the 2D and 3D kernels and views are done. The document and the pad
    are two crates of it ("The document is a crate of its own").
  - One public site. It opens in Ludwig 2D, with the pad's launch key at the bottom left. The pad opens in front of
    Ludwig on its own blank infinite sheet, in Sketch. On the web it is the same page in a same-origin frame
    (`?program=pad&host=Ludwig`), so each keeps its own module, book and settings. The one in front runs; the one
    behind sleeps (no frames, no timers).
  - The pad can trace Ludwig: Share Ludwig, in the pad's layers beside Share screen, shows Ludwig's drawing.
    Stopping either share keeps the last frame as an image on a layer, placed where it showed, to trace on. Later
    the pad picks Ludwig's sheets and views to trace (V45).
  - A standalone pad, when it ships alone, is exported from this repository by a build step, never forked, so every
    pad release comes from the maintained source.
  - A key that does nothing in a mode does not show; nothing is greyed out. A key shared by modes looks the same in
    each, because icons are keyed by command and entry, never by mode.
- **Why:** the owner's direction. One page in a frame keeps one code, isolates the two documents without a
  refactor, matches the host protocol the pad already speaks (`apps/pad/host.js`), and is the standalone pad as it
  is. Sharpen pass: `lab/research/plan-review-2026-12-16/sharpen-one-ludwig.md`.
- **Rejected:** two instances in one document (every id, listener and storage key scoped: a large refactor that
  shows nothing); navigating between pages (not in front, no share); one session holding both documents (breaks the
  standalone export and the single writer); a media stream for Share Ludwig (Ludwig sleeps while covered, so a
  frame taken when the pad comes to the front shows the same).
- **Would reverse it:** a device that cannot hold both modules at once, or the frame failing pen or focus on a
  tablet (then: the pad replaces Ludwig in the page, the drawing kept).
- **Tests:** N6c's Rust tests place the kept image; pad-check runs both programs; the site is checked by hand.

## A mode is a profile of the table's rows, and says whose gesture a shared row takes (N6, V11–V17, 2026-12-16)

- **Status:** accepted (owner, 2026-12-16: "The plan is good", on board "Modes", draft 1; the keys' look is option
  B, one switch, V34).
- **Decision:** a mode is data in `ludwig_ops::modes`: named groups of rows in rail order, one key per group, ids
  unique across modes so a program keeps one last used command for each. A program lists its modes (the pad:
  Sketch, Design; Ludwig: Design, 3D asleep). An asleep mode does not show, and the switch shows only with two
  modes or more. Ludwig opens the pad from its launch key ("Ludwig is one program"). The split itself is in
  COMMANDS "Modes".
  - A row hosted by both programs is one command whose host decides hand mark or exact (`ops::table`). On a page
    that runs both, the mode is that host: Sketch takes the pad's entries, Design takes Ludwig's where it has one
    for the row and the pad's elsewhere. So the hatch is by hand in Sketch and a section hatch in Design.
  - The rail and the keys follow the mode; a pick by id runs in any mode, as the agent's calls do.
  - The pad's page loads the drafting module on the first switch to Design and carries the book over; the mode is
    a preference, so the next visit opens where the last ended.
  - Washes follow "One key and one wash per group": select and Design's Draw sky, Sketch's Draw yellow,
    instruments, dimension and area teal, erase, modify and transform rose, hatch salmon, notes and annotate
    green, paper and issue cream, solids lilac.
- **Why:** V12 splits the pad's hand from Ludwig's exact 2D; V14 gives Ludwig 2D a modeller's viewport. Data in
  `ops` lets the agent, the pad and Ludwig's client read one split.
- **Rejected:** a section hatch row of its own (the table already says a shared row's host decides; a second row
  would rename the agent's call); groups that list entry ids (`ops` knows rows, not a host's entries).
- **Tests:** `crates/ops/tests/ops/modes.rs`; the sketchbook's mode tests; `tools/pad-check` switches modes.

## The page may time showing keys; only a press on a resting key wakes it on touch (T2, B20, 2026-12-16)

- **Status:** accepted (owner, 2026-12-16, BACKLOG questions 11 and 12); built 2026-12-16 (R8): the page sends
  where a press lands among the resting keys, the session decides (`Pad::wakes`).
- **Decision:**
  - "No rule in JavaScript" allows one kind of timer in a page: one that only shows and hides keys (the hold,
    peek and leave of `apps/pad/keys.js`, the rest order of `rest.js`), its times from the display settings.
    What decides input stays in Rust: the press that wakes keys and draws nothing moves into the pad session.
  - On touch a resting group wakes only on a press on a key's own place; a press near it draws, since the hand
    rests near the rail. The mouse keeps the wake on a near press.
- **Rejected:** every timer in Rust (the page would send the time each frame for no exact result).
- **Would reverse:** a timer whose outcome changes the document.

## Ludwig and the Pad share Rust cores (2026-12-12, confirmed 2026-12-19)

- **Status.** The base maths, command table, shared 2D and kept frame are in use. The Pad retains
  its book, media and gestures. The following capabilities grow as the host needs them.
- **Decision:** every feature both programs use is a pure Rust core: values, operations and checks; no I/O; the
  same bits on wasm. Each program hosts the core through a thin adapter: the pad through wasm and JS, Ludwig
  through the shell, the agent through the command schema. Shared:
  1. **One command table** (`ops`), with one `CommandSpec` row per command (id, name, group, icon, colour role,
     keys, parameters, lifecycle, surfaces). Surfaces bind ids and never redefine a command. The pad's catalogue
     becomes rows plus a pad binding. The overview is [COMMANDS.md](../COMMANDS.md).
  2. **One lifecycle**, spec 12's operator contract, with three kinds: operator, tool and aid.
     - Esc cancels, and removes the aid its own command laid.
     - Enter keeps.
     - A new command keeps what was made and switches.
     - Enter at rest repeats the last command.
     - Only the current command's key shows pressed.
  3. **One base maths** (kernel K0: vectors, exact predicates, angles, intervals) under kernel, material and
     sketchbook. The duplicate vector types and angle modules are deleted (W0, "K0 is the base maths" in
     [kernel.md](kernel.md)).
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

## Full screen is a view command on F; Escape leaves it first (B21, 2026-12-12)

- **Status:** accepted (owner, 2026-12-12: "tap and hold the main logo button it should get to full screen mode
  (shortcut F) from which you can escape with ESC, F"). Built in `ops` (`shared::FULL_SCREEN`), the pad's `full`
  flag and `apps/pad/full.js`.
- **Decision:** `full_screen` is a shared instant on F; zoom fit gives up F and keeps Ctrl 0. The pad keeps the
  flag, sends it in the chrome and does not keep it between sessions. Escape with nothing in progress leaves full
  screen before it takes an instrument away or puts the tool down. The client hides every key and panel, asks the
  browser for its own full screen where it allows, and leaves when the browser leaves. A hold on the mark key goes
  full screen; the key stays in its place unseen, so the same hold there leaves it (the way back without a
  keyboard, told once a session).
- **Rejected:** a double or triple tap to leave (the owner's question): a double tap on the sheet is the pen's
  latch (A13), and a triple tap would latch the pen on its way; a visible key to leave (the owner asked for none).

## Display settings are one record in `ops`; the keys rest and wake by it (L19, B20, 2026-12-12)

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
    back on any input. A press near a resting group wakes it and draws nothing (on touch only a press on a key,
    2026-12-16); focus wakes the group it lands on. Nothing rests while a column, a panel or a note is open, or
    under reduced motion. The settings offer the times as four choices: soon, calm (the default), late, never.
- **Rejected:** the record in the sketchbook (Ludwig would depend on the pad's crate to read its own keys); a
  record per program (the keys are shared, so their settings are); fading every key at once (the file key is the
  way back, so it stays longest).

## A design stage is a preset of the project, chosen in its settings (L13, 2026-12-12)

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
- Drawing modes choose tools. A person chooses how much assistance to show. Studio coordinates work.
  The stage preset belongs to the project.
- **Why:** the owner's rule (2026-12-12), and it matches `PROCESS.md`: "a stage is a set of expectations, not a
  separate mode of the application".
- **Rejected:** a stage switch in the main bar (backlog L5 option C showed one; dropped); stages hard-coded in the
  program (offices name and split stages differently); a preset that hides commands from the command field (the
  agent and the keyboard user would meet a wall).
- **Would reverse it:** users who change stage several times a day in one project; then the stage would move
  nearer the work, likely per view.

## The mark: never black; red, blue or white by ground; a badge only beside the name (L12, 2026-12-12)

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

## Words the user reads (F14, H9, 2026-12-12)

- **Status:** accepted (owner, 2026-12-12).
- **Decision:** a sheet that stands taller than wide is "stand", one lying wider is "landscape"; never "upright",
  "across" or "portrait" (stand is what other programs call portrait: owner, 2026-12-12). The command that lays a
  pattern in a closed region is "hatch", in both programs and in every id, name and notice; never "fill". Old
  books and settings that say fill are read as hatch.

## One key and one wash per group, in both programs (L14, 2026-12-12)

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

## Ludwig on the test site runs on the test kernel (P1, 2026-12-12)

- **Status:** done with, 2026-12-22: 3D is a mode of Ludwig's page on our own kernel, and this page, its bridge and
  its check are gone (PLAN L5). Accepted by the owner 2026-12-12 (Ludwig and the pad on the public test site, "even if
  it is not ready"). Was built in `crates/preview-web`, `apps/web/engine.js`, `tools/web.sh`, `tools/web-check.mjs`.
- **Decision:** the test site's Ludwig runs its engine in the page. `ludwig-preview-web` compiles the engine, the
  Truck adapter and the preview's routes (`api::route`, unchanged) to one WebAssembly module; `engine.js` answers
  the client's requests from it with a `Response`, so `apps/web/index.html` reads both hosts the same way and
  changes only its transport. The site sets `data-engine` on the page; `ludwig serve` does not.
  - A host without a disk: saving hands the document's text back for the page to download; STEP export answers
    501 and its row is hidden.
  - The module imports the JS bindings of Truck's clock and random source; no route reaches them, and the page
    answers each with a stub that throws. A browser build cannot catch a panic, so the adapter skips the
    consistency check Truck cannot run (intersection curves), and a kernel failure that still stops the module
    restarts it from the last document that built: one edit lost.
  - Built for speed (`profile.web`: 1.75 MB, 527 KB gzip); opt-level z opened the sample three times slower.
    `tools/web-check.mjs` holds the budget: the sample opens within 2 s and an edit commits within 1 s.
- **Why:** a tablet reaches a static site, not a loopback server. The shipped kernel does not build for the
  browser, and the test kernel already passes every route but the plane section, which the client shows as a
  clip with a note.
- **Limits:** Truck never ships (it left the repository on 2026-12-22); this crate is excluded from `cargo deny`'s shipped graph like the adapter. The
  test site is no evidence for the shipped kernel's results.
- **Rejected:** a hosted server per visitor (accounts and hosting, out of scope now); the wasm-bindgen tool chain
  (a generator to install and pin for two imports no route calls).

## The file key heads the rail; a host gives the pad its close key (P5, P2, 2026-12-12)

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

## A public test site, rebuilt from main (P1, 2026-12-12)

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

## A symbol is drawn once and rendered hand or plain (L11, 2026-12-12)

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

## The command table and its lifecycle are a crate (W1, 2026-12-12)

- **Decision:** `crates/ops` (`ludwig-ops`, no dependencies) holds the command table and the lifecycle from
  "Ludwig and the Pad share Rust cores", items 1, 2 and the key half of 6.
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
- **Cost:** the pad's wasm grew 2.6 KB gzip, to 163,437 of the 163,840 bytes (160 KiB) allowed; W2's underlay core
  had to pay for itself. The size pass below brought it to 151.8 KB.
- **Amended 2026-12-12 (size pass 2):** the scene's and the cache's five maps are `keyed::Keyed`, one sorted vector
  each, in place of the standard ordered map (about 55 KB raw of node code per key and value type). Lookups
  binary-search, and a sheet's new items go in through one sort (`Keyed::extend`, `Cache::fill`), so opening a
  sheet stays n log n; the stable sort costs 2.3 KB and keeps "a later entry wins" defined. The module went from
  163.5 KB to 151.8 KB gzip (461 KB to 419 KB raw). Measured natively, one sync of a fresh sheet of 10,000 strokes
  takes 8 ms (was 22 ms) and a resync 3.5 ms; at 20,000, 16 ms and 7.6 ms.
- **Tests:** `crates/ops/tests` (every row valid, ids and aliases unique, pairs resolve, the lifecycle table as
  properties); `crates/sketchbook/tests/sketchbook/life.rs` (Esc, Enter, a new tool, double tap, run by id, the pad hosts
  what the table says it built, the chrome sends their keys).
