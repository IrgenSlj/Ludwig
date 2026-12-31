# Decisions: what a project holds

The modelling space, layers, the book with its pages and views, and the transaction that keeps linked parts together.
The index is [DECISIONS.md](../DECISIONS.md).

## One modelling space, and the sheets apart (V107, V108, 2026-12-22)

- **Status:** decided by the owner, 2026-12-22. Built (M1, M2). It changes what the window shows, not the book: figures on the
  plan already share one frame in model millimetres.
- **Decision.** Ludwig's 2D and 3D show one endless modelling space with its origin at 0,0,0. 2D looks at it from above.
  Pages are not in that space: they stand in a section of their own, **Sheets**, with the drawing sets made of them. A
  page shows the model through placed views, as now.
- **Look.** Simple and grounded: a small ink cross at the origin and, in 3D, a soft shade on the ground under the solids. The
  ground has no colour or edge of its own, so the space is endless. No grid, no coloured axes and no coordinate readout that is
  always there. Chosen by the owner from a picture of three (2026-12-22).
- **The cross at 0,0,0 (V417, 2026-12-31)** took the small ink cross's place: red, the two axes that are seen on a drawing and all
  three in 3D, each a line with its letter on the one side and dashes on the other. It keeps its size on the screen. On a drawing it
  lies on the paper under what is drawn, in 3D what stands before it hides it, and an axis seen from its end is left out. The page
  paints both (`zerocross.js`). No picture, print or file has it.
- **Built (M1, 2026-12-22):** a new book in Ludwig begins with a figure, Plan, with 0,0,0 in the middle of the window at
  1:50; the pad's begins on paper. A book begun in either stays as it is. The layers list Model and Sheets apart. A trace
  stands with what it is laid over.
- **Built (M2, 2026-12-22):** the engine's view gives where each part's foot falls at height 0 and where the cross lies; the
  page paints them. The cross is as large at every zoom. In 2D it lay over the drawing until V417 and is not in it, so no file or print
  has it. From below there is no shade, and what lies below the ground leaves none on it, in any look (V433). 3D stands on the plan's white.
- **The pad** always draws on sheets and traces, never in the empty space.
- **Why:** one models a building in one place and issues it on paper; today both kinds stand mixed in one list.
- **Would reverse:** a project whose drawings must not share one origin.

## 2D and 3D each have the whole window (V125 to V127, 2026-12-23)

- **Status:** decided by the owner, 2026-12-23. The whole window (W1) and the views to choose from (W2a, W2b) are built; how it splits is decided and built too (V133,
  2026-12-23), PLAN's W3a to W3d. It reverses "half the window each" (L5, fifth part).
- **Decision.** The switch of 2D and 3D changes the whole window (since V271 only where no view of the other is in sight: `views.md`); the project stays the same. 2D is worked from its set views:
  plans, sections, elevations. 3D has the space to itself and views of its own: from eye level, from above, a bird's eye.
  Each mode shows its own keys.
- **Splitting** is asked for, never the start: either mode can divide its window, and the person says what each part shows.
  A 2D view beside a 3D one is one such set-up, so what half the window each was good for, seeing an edit and its solid
  together, is kept.
- **Simple first.** Plain windows and views, then set-ups that fit a project and its phase.
- **Built (W1, 2026-12-23):** 3D lies over the drawing, which keeps its size, its tool, its selection and its place behind it. What is
  picked on the drawing (Extrude, Move edge, Section) has its key in 2D, and Extrude says that the part shows in 3D. No
  shortcut reaches the drawing unseen: the mode's table names what runs without one. The pad, which has no 3D, shows no Extrude.
- **Built (W2a, first part, 2026-12-23):** five places to look from, one tap each: top, front, side, bird's eye, and eye level. The
  first four are parallel. Eye level is in perspective: the eye looks level from 1,600 mm over the ground, about 46 degrees
  from top to bottom, and stands as far back as it takes to see all of the solids. One set of formulas serves both, so what
  is painted, picked and zoomed agrees in each (`engine::view`). A plane keeps one tone all over in perspective too: lit
  point by point, a wall showed bands.
- **Built (W2a, second part, 2026-12-23):** a view is kept in the book by a name no other has, versioned, undone and merged as a layer
  is (`ludwig_book::eye`). It holds the point in the middle, degrees round and above, the mm shown from top to bottom, and
  whether it is in perspective: the numbers a view is made of, so it comes back exactly, and nothing of the screen. Rejected:
  the camera a sheet can lie on (`Frame::Camera`: eye, forward, up), from which the angles would have to be worked out again
  and the point one turns about is missing; a sheet over a view will take its frame from the kept view. On a narrower window
  as much shows from top to bottom and less from side to side. The hand and a program keep, rename and remove one by the
  same row, `view`. A book without kept views has the same bytes as before.
- **Opening a book (FH3, 2026-12-24, decided without the owner):** a book whose file is opened shows its work: the framing its sheet
  keeps, or else all of the sheet in the middle. One that keeps a view of its solids called Home, in any case, opens in 3D on it. The
  page's own copy, brought back at its start, stays as it was left.
- **The house has an address of its own (FH1, 2026-12-24, decided without the owner):** Ludwig has no start screen, and opening a book
  takes the place of the one that is there, with no way back. So the steel house stands in the file panel and opens in a tab
  of its own, at `?book=steel-house`, which can also be sent to someone. The browser keeps its copy, settings and window apart from
  the person's own. Looked at only, nothing is kept, so the next look is at the newest house; drawn on, it is kept until "The house
  as it came" is pressed. The file is what its chapters build (`crates/cli/tests/house`), and a test holds the two together.
- **Built (W2b, 2026-12-23):** in 2D the plans, sections and elevations stand in the menu of a view, a key for each kind and then their names;
  one view alone is not listed. What a figure is comes from its plane: a section cuts the parts, a level one is a plan, any other
  is an elevation. No key makes an elevation yet, so that row waits for one. **The view worked on always shows:** two plans
  share one plane, and the paper of the upper one hid the lower. Now the stack of a view ends below the next one that would hide
  it. A faded one still shows over it, those below show through a faded one as before, and a new trace goes on what shows. Pages keep
  the old rule, where a paper on top hides.
- **Perspective (V133, 2026-12-23).** The owner renamed Bird's eye to Perspective. It was drawn with parallel lines, so under that name it is
  now in true perspective, from the same side, and is what 3D opens on. The parallel one is kept beside it as Axonometric, as its
  lengths can be compared.
- **How it splits (V133, owner, 2026-12-23).** Five set-ups: one, two beside, two above, three with one large, four. Every part has a
  key at its top right with the name of its view. A tap opens the menu of that view (V251, 2026-12-25): the set-ups, the looks and the
  places as small pictures of the model, the drawings by kind. A hover opens nothing since then, as drawn: the menu lies over the
  drawing and would open on the way past. "Own …" opens the views manager: set-ups of one's own, with a shape, a view for each part and a name. A
  double tap on the name gives the part the whole window, and again brings the last set-up back. The line between two parts
  drags; a double tap puts it back.
- **Each edge its own way (V187, owner, 2026-12-24).** Of four parts an edge between two of them moves alone and its two neighbours follow. So
  one of the two lines may be in two pieces, and the other is whole then: two rows with an edge each, or two columns. Within 8 px of the other
  piece an edge catches into one line with it. Where the lines cross, a drag moves both. A double tap on a piece brings it in line. Rejected: both
  lines in pieces at once, which leaves a hole in the middle or a part that lies over another.
- **One part is worked in.** The pad stays the one writer with one tool. Every other 2D part follows: a sheet, a view and a
  scene of its own, fed from the same book. A press in another 2D part only chooses it, so no stray line is drawn. All 3D
  parts are painted by one graphics context from one upload. Rejected: a session for each part (two writers on one
  book), and free splitting by dragging corners (it does not show whether it will split or join).
- **Would reverse:** a person who misses a fifth part, or a choosing press that costs more than a stray line would.

## Layers hold kind, look and visibility (V112, V113, 2026-12-22)

- **Status:** decided by the owner, 2026-12-22. Built, DXF too.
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
- **DXF.** A layer comes in as a layer with its name, weight, dash, colour and lock, and goes out as one. A name that is there
  already is the same layer, in any case, and keeps the look it has here. A thing says in the file only what is its own. In a
  figure's file a hidden layer is off; in a page's file each window freezes the layers its view leaves out.
- **Weights a file does not give.** Many files leave them to a plot table outside, by colour. The import asks once, by colour,
  and draws at 0.25 mm what is not answered. What we write states every weight, so it needs no such table. The format has 255
  colours by number, two for some; another colour goes out as the nearest, and the export says so.
- **Not read:** what lies on a layer that is off or frozen in the file is counted and left out, our own hidden layers too.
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
  paints and passes the pointer on (`apps/pad/solid.js`). Reversed by the owner on 2026-12-23: each mode has the whole window.
- **Built (L5, fourth part, 2026-12-22):** the page's 3D is a module of its own, `solid.wasm` (`crates/solid-web`, our own
  kernel, 132 KB gzip), fetched when 3D is first opened. After each change it gets the parts and the few paths they name
  (`Book::of_parts`), never the ink, and gives back facts as JSON and meshes as bytes. It holds no book of its own.
- **Built (L5, third part, 2026-12-22):** the view of the solids is reckoned in `engine::view`: turn, move, zoom, fit,
  the painter's matrices and the face under the pointer, named by its curve. It is parallel, as a drawn axonometric is,
  so a zoom means mm per px as on a sheet and a pick is one straight line. All in f64 about the middle of the view, so a
  model 40 km from the origin stands still. Picking by line needs no read-back from the painter; it would be reversed
  for an id drawn per face if a model of many parts made a pick slow.
- **Built (L5, second part, 2026-12-22):** a program with a saved book opens the sheet it names, as a person selects one,
  and stays on it. In an open window it may do so too since V157 (agent decisions, "An agent opens any sheet, and
  changes elsewhere wait for a yes").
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
  book's (V93). Leave the Pad book independent. [Design and acceptance case](../ARCHITECTURE.md).
- **Evidence.** V51 reproduced a dimension jumping to a different span, ambiguous names on aligned openings
  and a save acknowledging another writer's geometry. All three need identity checks at the point of change.
- **Alternatives.** Synchronizing separate commits would require recovery from partially applied edits.
  Moving every book and tool into a shared model immediately would couple the standalone Pad to 3D work.
- **Review.** Prove the shared opening edit, retry, undo, old-file migration and clean rebuild. Revisit
  the boundary if an independent project link needs its own revision or the shared model pulls 3D into Pad.

## A book is read whole or not at all (O11, 2026-12-24)

- **Decision.** A field that no record reads refuses the file, and the refusal gives its place (`sheets[0].items[2].glass`). It was
  passed over before: the book opened, and the next save lost it without a word.
- **How.** A parsed field remembers whether a record asked for it (`json::Key`). So the records stay the one list of what a book
  holds, and a new field needs nothing more. Names a person gives (properties, a family's values) are read by name and all count.
- What a host keeps of its own saves stands beside the book (`format::SAVED_COMMITS`). It is known, and set aside.
- Calls and settings still pass over a field they don't know: nothing is saved from them that a person drew.
- **Evidence:** `crates/book/tests/book/unread.rs` puts a field into every object of the small book and 400 of the house. All 14 books
  in this repository's history open.
- **Rejected:** keeping the field in its record. Every edit would carry it on unseen, and an item changed beside a field that no longer
  fits it says something false. Whole parts of the file that a program can't read are another matter: the `.mies` file keeps those.
- **Would reverse:** two versions of Ludwig in use side by side on one file, where the older must still save.

## Ludwig's own file is `.mies` (O11, V147, 2026-12-24)

- **Decision.** Every book Ludwig saves ends in `.mies`, a name the owner chose. A
  `.json` book opens as before, and one opened by `ludwig draft open` keeps its name.
- **A book that is opened asks first**, dropped, picked or pasted, as it takes the place of the open one and undo does not bring that
  back: Open, Save this one, Cancel. Over an empty drawing it opens at once, except a dropped one. Until 2026-12-24 a picked one did not
  ask, and the owner's window lost its drawing to the house. To an agent the window is then another session: `wrong_session`, not a change. A drawing
  (DXF) goes in beside what is there, so it asks only for its unit.
- **Beside a program (OC1, 2026-12-24)** the window belongs to one file, so another book never takes its place: a picked, dropped or pasted
  one, and the house, open in a window of their own, at `?book=file-…`, kept by the browser there and never written to the program's file.
  The new window asks the first for the bytes. Evidence: `tools/pad-check/program.mjs`.
- **A double click** opens it where the test site is installed as a program (`tools/site.mjs` writes the manifest), in the window that is
  open, with the same question. A page of `ludwig draft open` belongs to one file and can't be installed.
- The chooser shows every file, because phones grey out an ending they don't know.
- `ludwig draft new NAME` makes `NAME.mies`.
- **Evidence:** `tools/pad-check/import.mjs`, `a_new_drawing_is_a_mies_file` (cli). Chrome reads the manifest and its file handler with no
  complaint; a double click itself was not tried.
- **Would reverse:** nothing foreseen.

## The inside of a `.mies` file is a zip of stored parts (O11, 2026-12-24)

- **Decision.** One file with a list of its named parts, each with its size and SHA-256 (spec 07, section 5). Nothing is compressed, so
  any computer can look inside and the same drawing gives the same bytes.
- **One code** reads and writes it, `ludwig_book::file`: the page through the files module, the command line directly. It reads the two forms
  before it as well: the text alone, and the text with pictures as base64.
- **Strict by writing again.** The reader takes the parts out, writes the file once more and compares. What our writer would not have written
  is refused, so damage and tricks need no list of cases.
- **What a program does not know, it keeps:** the command line through every command, the page beside its pictures, also after a reload.
- **The command line** writes a `.mies` file so, and a book of another name as text, for tools that compare text. A text whose drawing gets
  a picture becomes this kind too, whatever its name. Its list of last saves is the part `host/saves.json`.
- **Cost** (house, 1.4 MB): 14 ms to save and 14 to open in the module; with a 5 MiB picture 63 and 65, and the file is 6.6 MB where base64
  made 8.6. Before, a save took about 10 ms with the picture. So the page gives a program that keeps the file the text alone where
  nothing stands beside it. The files module grew to 320,771 B gzip; its limit is 316 KiB.
- **Rejected:** a database file (a large dependency, other bytes each time); compression (pictures are compressed already).
- **Evidence:** `book/tests/book/file.rs` (damaged files among them), `a_command_keeps_what_stands_beside_the_book` (cli),
  `tools/pad-check/mies.mjs`.
- **Would reverse:** files so large that reading one whole is too slow.
