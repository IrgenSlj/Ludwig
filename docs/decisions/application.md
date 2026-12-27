# Decisions: both programs and the test site

What Ludwig and the Pad share (cores, the command table, display settings, keys, the mark, words,
symbols) and the public test site. The index is [DECISIONS.md](../DECISIONS.md).

## Open: implementation choices within the approved architecture

- [Project ownership](../ARCHITECTURE.md#project-architecture) is settled. Prototype the following details
  when a feature needs them. The owner ranks exact 2D drawing and 3D from drawings first (V139).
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

## The open engine runs locally and headlessly (V55–V63, 2026-12-19)

- **Decision.** Own the product logic in Rust and retire dependencies by measured replacement. Keep Pad
  and exact drafting independent of 3D and network access. Studio coordinates local work. Hosted subscriptions
  use the same headless commands behind a separate service. Keep design intent editable before classification.
- **Evidence.** The current book issues vector pages without a viewport. Hand and MCP tools already share
  checked drawing operations. Duplicating project logic in a service would need a second qualification suite.
- **Review.** Compare an offline and hosted run against the same pinned revision. If a large job requires
  different scheduling or storage, change the host and repeat the parity and isolation tests.

## Sketch, 2D and 3D are modes of one program (V267–V276, 2026-12-27)

- **Status:** accepted by the owner in words; on trial on the branch `one-ludwig`, merged or dropped after their test. It
  takes the place of the decision below.
- **Decision:**
  - The pad is no program in front of Ludwig any more: Sketch is a mode, Art is in it, and all work on one project.
  - Three modes, Sketch, 2D and 3D. A mode is a way of working: which keys are there and which list shows first. It never
    decides what may be done to a drawing.
  - Every mode begins with Select, Move and Change, then its own groups, then More. The corners are the same everywhere:
    left zoom, layers, undo and redo, right the command line, AI and properties, counted from the edge up. A corner key with
    nothing to do is grey; a key of the rail that does nothing in a mode still does not show.
  - A shared command has one letter in all modes; only `D` differs (default colours in Sketch, dimension in 2D).
  - Each mode remembers the tool it was left with.
- **Why:** the owner's direction. Two programs meant two documents, two sets of keys and a copy of the drawing to trace on.
  The sketch pad's marks and Ludwig's lines are kept in the same book already, so one document needs no new format.
- **Rejected:** the pad in a frame (the decision below); a key order per mode (the same command moved); one tool in hand for
  all modes (2D's line came along into Sketch).
- **Would reverse it:** Sketch becoming slower to open or to draw in than the pad was.
- **Tests:** `crates/ops/tests/ops/modes.rs`; `tools/pad-check/modes.mjs`.

## Ludwig is one program; the pad is its sketch supermode (V39–V46, 2026-12-16)

- **Status:** replaced on 2026-12-27 by the decision above. Was accepted (owner, 2026-12-16: "Ludwig is one (includes 2D, 3D and the pad)"; "try to avoid double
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
  refactor, matches the host protocol the pad already speaks, and is the standalone pad as it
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

## A person makes modes; ours are presets (V134, 2026-12-23)

- **Status:** decided by the owner, 2026-12-23. Built (PLAN, M1): `OwnMode` in `crates/sketchbook/src/pad/mode.rs`, the panel in
  `apps/pad/modesets.js`.
- **Decision.** A mode of one's own is a name, the mode it started as and a list of rows, from any tool of 2D and the pad. It is
  kept with the person's settings, and the rail draws both kinds by one path. Its tools show in the groups they have in ours, in our
  order, so a tool is found in the same place in every mode; an order of one's own waits until it is missed. Ours cannot be changed, only copied.
- **What a list cannot say.** A row that both programs host needs a host: hand mark or exact ("A mode is a profile of the table's
  rows"). A mode of one's own starts as a copy of one of ours and takes that one's host. 3D tools stay out until one picks in 3D.
- **Agents** are untouched: a mode chooses what the hand sees, never what may be called.
- **Would reverse:** projects that need their modes shared; then they move into the book, as records like the kept views.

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
     - a PDF reader loads only when a PDF is imported, never inside the page's module.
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
  - a PDF reader inside the page's module (over budget);
  - destructive image editing.
- **Would reverse it:** the shared maths breaking the pad's wasm budget or bit tests, or the registry making a
  surface slower to change than a local list.

## Full screen keeps the keys; presenting hides them (V130, 2026-12-23)

- **Status:** accepted (owner, 2026-12-23: in full screen the command keys stay as in the normal mode, and a presentation mode hides
  them; "not sure how to trigger it, maybe triple click on the main logo icon?"). Changes the entry below.
- **Decision:** `full_screen` (F, or a hold on the mark key) takes the whole screen and changes nothing else: the keys show, and rest, as in
  the window. `present` (Shift F, or three quick taps on the mark key) shows the sheet alone on the whole screen. Escape brings the
  keys back first, then leaves full screen. While presenting, the mark stays in its place unseen, so three taps or a hold there bring
  the keys back without a keyboard, and one tap there opens nothing. Both also have a button in the file panel, so they can be found.
- **Three taps on the mark, not on the sheet:** a triple tap on the sheet would latch the pen on its way (rejected at B21). On the mark the
  first tap opens the file panel at once and the second closes it: a wait to tell one tap from three would slow every opening.
- **Would reverse it:** the file panel's flash on the way to the third tap being a nuisance; then a hold goes to presenting and full screen keeps F.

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
- **Twice as long (V129, 2026-12-23):** the owner found the keys gone sooner than what they had set. Cause: the settings set the file key's
  and the tools' times and left the plain keys at 5 s on every choice, "never" too. Each choice now sets all three, and each time is
  doubled: soon 10, 6 and 6 s; calm 20, 12 and 10 s; late 60, 30 and 30 s; never. A choice kept from before reads as the same choice now
  (`Rest::renewed`).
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
- **Changed since (2026-12-14):** keys are square with the corner of the mark's badge, and at rest only the icon shows, without ground or rim.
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
- **One source:** the washes and the key rules live in `apps/pad/keys.css`. When Ludwig's client gets its rail,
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
  X at the very bottom only when the pad is not standalone). Built in `apps/pad/file.js` and
  `settings.js`; the close key went with the pad in front (2026-12-27).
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

## Typed commands: a line of their own, in two states with the shortcuts (V150, T1, 2026-12-24)

- **Decision (owner):** a key at the bottom right opens a small window for typed commands. It stays until its key is pressed again. It is
  in 2D and 3D, and in Sketch and Art only by a setting, as those are drawn in by hand, on small screens. Open, letters go to the line
  and the one-key shortcuts rest; closed, one key acts at once. The space bar works as Enter. Closed at the first visit, then as it
  was left.
- **How:** the pad session looks the word up in the command table and answers (`pad/line.rs`), so the page holds no list and no rule, and a
  test drives it without a page. The page sends what was typed (`typed`) and shows what comes back (`Chrome::line`).
- **Decided without the owner:**
  - Nothing typed and Enter is the right click's own step, not Enter on the sheet: it leaves the command as well as finishing it, so
    the next one starts it again.
  - Backspace in the empty field does nothing. It is held to clear a word, and would go on to delete what is selected. Delete does.
  - A word that begins a longer name does not run it: `rect` is answered with Rectangle. Running it would change what a word means as
    commands are added.

## A tool says itself what it wants and what can be set of it (V150, T2, 2026-12-24)

- **Decision:** `Tool::talk` answers with the words for the next step and the settings: a switch, one of several ways, a number with its
  least value and unit, or something it can do now, such as closing the line. The strip beside the key, the command line, the letters that are
  enough, what is remembered and the tests all read this one answer.
- **Why:** the page kept these words in eight tables and a chain of some fifty cases by tool, so each new tool had to be told to it, and
  neither the line nor a test could read them. The page's part is 183 lines shorter.
- **How:** Tab, a number field and a typed word reach the tool the same way (`Act`), so no option is set twice. What is remembered is a
  person's setting (`Prefs::settings`), not the book's.
- **Decided without the owner:**
  - Numbers are remembered too, each with its own way: the array's grid and its ring keep theirs.
  - A wrong number changes nothing, and the answer says what would do: "Rows: a whole number from 1 up."
  - Esc first lets go of a number that is asked for, and leaves the tool in hand.
  - While the line is open the strip beside the key is empty, so nothing is said twice.
- **Cost:** the 2D module grew from 602,405 to 614,417 bytes gzip, its guard from 592 to 616 KiB; the page's own files shrank by 2.6 KB.
- **Tests:** `crates/drafting/tests/drafting/options.rs` goes through every tool: it says what it wants; each field of its call is an option
  or has its reason; Tab, word and number end in the same place; it starts as last set, after a reload too. `tools/pad-check/line.mjs`
  does it with real keys and presses.

## A typed place is a tap exactly there (V150, T3, 2026-12-24)

- **Decision:** a place typed in the command line reaches the tool in hand as a tap, so every tool takes it as it takes the hand's, and the
  two may alternate inside one command. No tool has a second way in for typing. Only a measure that is no place, such as a radius or a
  factor, is told to the tool as a number (`Act::Measure`).
- **How:** a tool notes what it saw by the pointer: where it draws from and the place it would take (`tool/aim.rs`). A length starts and
  goes as the line on the screen does. For a typed place the same note says that nothing near may draw it aside. What a number
  alone means at each step is the tool's word (`talk::Step`); the forms are read in `pad/places.rs`.
- **Exact:** within the snap's 15° directions, and at a typed whole degree, a length runs along the same guide a call names, so x or y
  stays to the bit where it is level or upright.
- **Decided without the owner:**
  - `500,200` counts from the sheet's zero, also inside a command; `@` counts from the last place.
  - Without `@` an angle counts from the last place too, as nobody measures an angle from the sheet's zero by hand.
  - `@` is the last place on that sheet, in the next command too. On another sheet there is none.
  - A place that changes nothing is told, "that is the place it is at"; a hand sees it.
- **Cost:** the 2D module grew from 614,417 to 620,241 bytes gzip, the pad's from 377,378 to 381,179; both within their guards.
- **Tests:** `crates/drafting/tests/drafting/typed_places.rs`: for every 2D tool in each of its ways a typed place leaves the same book,
  words and tool as a tap there; 28 typed drawings equal the call's; lengths, measures, turns between hand and line, and each
  refusal. `tools/pad-check/line.mjs` types them with real keys.

## A key belongs to its command and works where the command does (V150, T4, 2026-12-24)

- **Decision (owner):** with the command line closed one key starts a command at once, by mode and program; while it is open letters go to
  the line. `F` stays full screen in 2D too, so Fillet is `I`.
- **How:** the key is part of the command's row (`ops` `Key`). The modes already say where a row runs, so no list of keys by mode
  exists. Where two commands of one mode want a letter, the row names its modes (`only`). The session sends the keys that act now,
  and the words beside each name on the screen: the letter, or the short name while the line is open.
- **Decided without the owner:**
  - Shift with a letter is the command's relative (`L` line, `Shift L` polyline), so one letter is learnt for two commands.
  - A letter that is also a short name means the same command both ways; `V` and `F` differ, as those keys are the owner's.
  - `C` closes the line in hand and else starts a circle. A held letter counts once, or C would do both.
  - `E` starts Extrude in 2D, where there is no eraser. `D` is Dimension there; the default colours keep it in Sketch and Art.
  - In a mode of one's own with two commands of one letter the first has it, and only that one shows it.
- **Tests:** `crates/ops/tests/ops/registry.rs` refuses a key twice in a mode and writes the list in `docs/COMMANDS.md`;
  `crates/drafting/tests/drafting/shortcuts.rs` presses every key in every mode; `tools/pad-check/shortcuts.mjs` does it with real keys.
