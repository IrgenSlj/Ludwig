# Decisions: what a project holds

The modelling space, layers, the book with its pages and views, and the transaction that keeps linked parts together.
The index is [DECISIONS.md](../DECISIONS.md).

## One modelling space, and the sheets apart (V107, V108, 2026-12-22)

- **Status:** decided by the owner, 2026-12-22. Built. It changes what the window shows, not the book: figures on the
  plan already share one frame in model millimetres.
- **Decision.** Ludwig's 2D and 3D show one endless modelling space with its origin at 0,0,0. 2D looks at it from above.
  Pages are not in that space: they stand in a section of their own, **Sheets**, with the drawing sets made of them. A
  page shows the model through placed views.
- **Look.** Simple and grounded: a cross at the origin and, in 3D, a soft shade on the ground under the solids. The
  ground has no colour or edge of its own, so the space is endless. No grid, no coloured axes and no coordinate readout that is
  always there (owner's choice from three).
- **The cross at 0,0,0 (V417, 2026-12-31):** red, the two axes seen on a drawing and all three in 3D, each a line with its letter
  on one side and dashes on the other. It keeps its size on the screen at every zoom. On a drawing it lies on the paper under
  what is drawn, in 3D what stands before it hides it, and an axis seen from its end is left out. The page paints it
  (`zerocross.js`). No picture, print or file has it.
- A new book in Ludwig begins with a figure, Plan, with 0,0,0 in the middle of the window at 1:50; the pad's begins on
  paper. A book begun in either stays as it is. The layers list Model and Sheets apart. A trace stands with what it is laid over.
- The shade: the engine's view gives where each part's foot falls at height 0. From below there is none, and what lies below
  the ground leaves none on it, in any look (V433). 3D stands on the plan's white.
- **The pad** always draws on sheets and traces, never in the empty space.
- **Why:** one models a building in one place and issues it on paper; before, both kinds stood mixed in one list.
- **Would reverse:** a project whose drawings must not share one origin.

## 2D and 3D each have the whole window (V125 to V127, 2026-12-23)

- **Status:** decided by the owner, 2026-12-23, and built, the split too (V133). It reverses "half the window each".
- **Decision.** The switch of 2D and 3D changes the whole window (since V271 only where no view of the other is in sight:
  `views.md`); the project stays the same. 2D is worked from its set views: plans, sections, elevations. 3D has the space to
  itself and views of its own. Each mode shows its own keys.
- **Splitting** is asked for, never the start: either mode can divide its window, and the person says what each part shows.
  A 2D view beside a 3D one is one such set-up, so seeing an edit and its solid together is kept.
- **Simple first.** Plain windows and views, then set-ups that fit a project and its phase.
- **3D over the drawing:** the drawing keeps its size, tool, selection and place behind it. What is picked on the drawing
  (Extrude, Move edge, Section) has its key in 2D, and Extrude says that the part shows in 3D. No shortcut reaches the drawing
  unseen: the mode's table names what runs without one. The pad, which has no 3D, shows no Extrude.
- **Places to look from,** one tap each: top, front, side, bird's eye (now Perspective, below) and eye level. The first four
  were parallel. Eye level is in perspective: the eye looks level from 1,600 mm over the ground, about 46 degrees from top to
  bottom, and stands as far back as it takes to see all of the solids. One set of formulas serves both, so what is painted,
  picked and zoomed agrees (`engine::view`). A plane keeps one tone all over in perspective too: lit point by point, a wall showed bands.
- **Kept views:** a view is kept in the book by a name no other has, versioned, undone and merged as a layer is
  (`ludwig_book::eye`). It holds the point in the middle, degrees round and above, the mm shown from top to bottom, and whether
  it is in perspective, so it comes back exactly, and nothing of the screen. A narrower window shows as much from top to bottom
  and less from side to side. The hand and a program keep, rename and remove one by the same row, `view`. A book without kept
  views has the same bytes as before. Rejected: the camera a sheet can lie on (`Frame::Camera`: eye, forward, up), from which the
  angles would have to be worked out again and the point one turns about is missing. A sheet over a view will take its frame
  from the kept view.
- **Opening a book (2026-12-24, decided without the owner):** an opened file shows its work: the framing its sheet
  keeps, or else all of the sheet in the middle. One that keeps a view of its solids called Home, in any case, opens in 3D on it.
  The page's own copy, brought back at its start, stays as it was left.
- **A project that comes with the page has an address of its own (2026-12-24, decided without the owner):** Ludwig has no start screen, and opening a book
  takes the place of the one that is there, with no way back. So such a project stands in the file panel and opens in a tab
  of its own, at `?book=` and its name, which can also be sent to someone. The browser keeps its copy, settings and window apart from
  the person's own. Looked at only, nothing is kept, so the next look is at the newest one: the lines
  of its drawings, which the page works out as it opens, count as nothing drawn (2027-01-02). Drawn on, it is kept until "As it came" is pressed.
- **Villa Vergon is the one that comes with it (V549, owner, 2027-01-02).** The owner's own house is what Ludwig shows itself with, at
  `?book=villa-vergon`: the whole project, with the sketches it came from. Its file is a clean copy. The lines of its plans,
  section and elevation are left out, as a page works them out from the solids on opening anyway: 2.99 MB, 0.58 MB as git and the
  site pack it; 10.0 and 0.92 MB with the lines of eight drawings. It is stored as it is, not packed: git then keeps only what a later version changes.
  It is letter for letter what Ludwig writes of that book (`crates/book/tests/book/villa.rs`).
  It grows with the app (V553), so it uses what Ludwig has to say what things are: layers in systems, three levels, a role and a material
  on every part, and types with the sizes that were measured on it. Plates, bolts and sun shading have no role yet, as there is none for them.
  Cost: working out the four drawings. Would reverse it: a page that trusts saved lines, so that they save time.
- **2D views:** plans, sections and elevations stand in the menu of a view, a key for each kind and then their names; one view
  alone is not listed. A figure's kind comes from its plane: a section cuts the parts, a level one is a plan, any other is an
  elevation. No key makes an elevation yet, so that row waits for one. **The view worked on always shows:** two plans share one
  plane, and the upper one's paper hid the lower, so the stack of a view ends below the next one that would hide it. A faded one
  still shows over it, those below show through a faded one, and a new trace goes on what shows. On pages a paper on top hides.
- **Perspective (V133, 2026-12-23).** The owner renamed Bird's eye to Perspective, so it is in true perspective, from the same
  side, and is what 3D opens on. The parallel one is kept beside it as Axonometric, as its lengths can be compared.
- **How it splits (V133, owner, 2026-12-23).** Five set-ups: one, two beside, two above, three with one large, four. Every part has a
  key at its top right with the name of its view. A tap opens the menu of that view (V251): the set-ups, the looks and the places as
  small pictures of the model, the drawings by kind. A hover opens nothing: the menu lies over the drawing and would open on the way
  past. "Own …" opens the views manager: set-ups of one's own, with a shape, a view for each part and a name. A double tap on the
  name gives the part the whole window, and again brings the last set-up back. The line between two parts drags; a double tap puts it back.
- **3D at the right (V615, V616, V617, owner, 2027-01-02).** Of two beside each other, three and four, 3D stands at the right, and at
  the top right of three and four, so the hand finds it unseen. A program that names its own order keeps it. A view's name dragged
  onto another view changes the two over; Escape leaves them. The views reach the window's left edge and the keys lie on them, as on
  one view alone. Rejected: 80 px of bare paper kept for the keys, which looked like a picture cut off.
- **Each edge its own way (V187, owner, 2026-12-24).** Of four parts an edge between two of them moves alone and its two neighbours
  follow. So one of the two lines may be in two pieces, and the other is whole then. Within 8 px of the other piece an edge catches
  into one line with it. Where the lines cross, a drag moves both. A double tap on a piece brings it in line. Rejected: both lines
  in pieces at once, which leaves a hole in the middle or a part that lies over another.
- **One part is worked in.** The pad stays the one writer with one tool. Every other 2D part follows: a sheet, a view and a
  scene of its own, fed from the same book. A press in another 2D part only chooses it, so no stray line is drawn. All 3D
  parts are painted by one graphics context from one upload. Rejected: a session for each part (two writers on one
  book), and free splitting by dragging corners (it does not show whether it will split or join).
- **Would reverse:** a person who misses a fifth part, or a choosing press that costs more than a stray line would.

## Layers hold kind, look and visibility (V112, V113, 2026-12-22)

- **Status:** decided by the owner, 2026-12-22. Built, DXF too.
- **Decision.** Ludwig has layers, one table for the project. A layer has a name and three options. **Kind**: what lies on it
  (wall, door, dimension), or none. **Look**: line weight, dash and colour. **Visibility**: shown or hidden, and locked or not.
  An item lies on one layer or on none.
- **Look.** An item on a layer is drawn with the layer's weight, dash and colour. Any of the three can be the item's own instead,
  and the panel shows that it is. A change to a layer is one step of undo and changes no item.
- **Own or the layer's.** A restyled item keeps as its own only what differs from its layer; set back to the same, it follows the
  layer again. There is no switch to remember.
- **Deleted and locked.** The items of a deleted layer keep its look and count as on none, so nothing on the drawing jumps. The
  book itself refuses a change to an item on a locked layer, by hand and by call.
- **Visibility.** A layer hidden in the model is hidden while one draws. Each placed view keeps which layers it leaves out, so
  furniture hidden on one page still shows on another. The model's own choice does not change a page. With one view selected, the
  list's eyes are for that view, and its heading says so.
- **Where they are.** Under the same key as the pad's sheets and traces. In Ludwig the Model section lists the layers, each with its
  options in the row's Edit; pages stay in Sheets. The pad keeps sheets and traces and has no layers. A sketch has its own (2.7):
  a program names them as it names those of a drawing, and the list of layers tells which sketch each is of.
- **Drawing.** The layer picked in the list takes what is drawn. A tool whose work has a kind, such as a dimension, takes the layer of
  that kind when there is one.
- **DXF.** A layer comes in and goes out as a layer with its name, weight, dash, colour and lock. A name that is there already is the
  same layer, in any case, and keeps the look it has here. A thing says in the file only what is its own. In a figure's file a hidden
  layer is off; in a page's file each window freezes the layers its view leaves out.
- **Weights a file does not give.** Many files leave them to a plot table outside, by colour. The import asks once, by colour,
  and draws at 0.25 mm what is not answered. What we write states every weight. The format has 255 colours by number, two for some;
  another colour goes out as the nearest, and the export says so.
- **Not read:** what lies on a layer that is off or frozen in the file is counted and left out, our own hidden layers too.
- **Why:** one familiar place puts a crowded model in order. The research had proposed four things apart
  (`lab/research/layers`); the owner prefers layers that hold them. Visibility by view and the kind are what it kept.
- **Would reverse:** drawings that need two looks for one layer, such as existing and new, more often than a second layer can bear.

## The eye of a layer hides where one works, and the window's title names it (V274, V555, 2027-01-02)

- **Status:** built. The plan asked for it; the three steps and Shift are ours. Where it holds is the owner's word (V555): hidden is hidden in all
  standing views, in 2D and 3D, and a drawing of one's own keeps what it hides to itself.
- **Decision.** In 3D and in a view of the model the eye hides a layer in the model, so in all its views. In a drawing of one's own, in a scene
  and in the placed view that is selected it hides there alone. The title says where. Fading, the lock and the look stay those of the project. Shift with the eye, or **Hide in the
  model** in the layer's settings, hides it in the model from there too. An eye that opens a layer makes sure it is seen where one works.
- **Where it is kept.** A drawing of one's own follows the model until that hides or shows something; then it takes what it hid into a list of its own
  (`without`, `solids`) and is `apart`, in the same step, so an older file is read and written unchanged. A view of
  3D has the list its camera had before, and a kept view keeps it. A placed view keeps its own and does not follow the drawing's, so a
  sheet that was issued stays as it is. A block goes by the drawing it is put in. 3D does not follow the list of a drawing.
- **Solids.** What lies on a layer that a drawing hides is not cut or seen there, and what it covered shows.
- **The commands** alone, hide and lock by pointing, work where the eye does; a call without `view` works in the model.
- **Limit.** A block in a DXF is one for all drawings, so it has the layers that a drawing hides in it.
- **Would reverse it:** people who hide a layer and wonder that it still shows elsewhere, though the title says where.
- **Tests:** `crates/drafting/tests/drafting/layers.rs`, `crates/engine/tests/engine/elevations.rs`, `tools/pad-check/layers.mjs`.

## Systems over the layers are tabs, four of them from the start (V237, V256, V368, 2027-01-02)

- **Status:** the owner decided that there are groups over the layers, as tabs, four from the start and one's own. How they work is ours.
- **Decision.** The group of a layer is the `system` it had already: one level, and no new field, so an old file is as it was. Structure,
  Facade, Interior and Services are there while nothing is in them, and no file says so. A project that writes one in another case keeps
  its own spelling. All lists every layer, folded by system as before; a tab lists its own alone, and its row fades, hides, locks or
  chooses all of them. The eye works where the title says. A layer made on a tab, or dropped on it, is in that system.
- **What a part is suggests it.** A layer that is made by name for a part goes in the system of what the part is: wall, slab, roof, column,
  beam and stair in Structure, a window in Facade, door, railing, covering and furniture in Interior. A layer that is there is left as it is.
- **By call.** `layer` with a `system` and no `layer` shows, hides, fades or locks all of it, with a `view` in one drawing.
- **Rejected:** a second grouping beside the systems (two words for one thing); layers moved by themselves when a part is given a role (what
  a person has sorted would move).
- **Would reverse it:** layers that belong to two groups at once.
- **Tests:** `crates/drafting/tests/drafting/layers.rs`, `tools/pad-check/layers.mjs`.

## The project is a book, and a page shows a figure through a placed view (V93, 2026-12-22)

- **Status:** decided 2026-12-22. It changes how "One transaction for a linked project" is built, not what it promises.
- **Decision.** The drawing book is the one project document. A figure is a sheet on a work plane in model millimetres
  (`Anchor::View`). A **placed view** is an item on paper: the figure's sheet, N of 1:N and a rigid place. Parts are
  plain records in the book that name closed paths, a depth and places; the engine evaluates them.
- **Rules.** A view lies on paper without its own scale and shows only a sheet on a plane, so no view can show a view.
  A curve seen through it is named by view, item and span. A dimension is read through one view, which it names once: its
  number is in model millimetres, its constructions are the figure's own, and it moves with the view. Dragged off its curve it
  lets go of the curve and still reads the view's scale. When the curve, figure or view is gone it keeps its last place and says
  it is unresolved. A view shows paths and hatches, with pen widths and hatch spacing as on paper. Text and ink stay on their own
  sheet. A deleted figure leaves an empty view and unresolved dimensions.
- **Through a view:** a pick is made in the figure, in model mm, so the 1:50 and the 1:10 view name the same curve and a target
  is as near on screen in both. A dimension begun in one view is finished in it, and its line lies on the page. Move edge
  changes the figure, so every view and dimension follows. A view is touched on the lines it shows, never in the space between,
  so an eraser on a note over a view leaves the view. A figure hidden on screen still shows on paper. A hatch too fine to draw at
  N, and an empty view, show as a dashed outline; the issued page prints neither and names the view as incomplete.
- **Place view** puts the middle of what a figure shows at a picked or typed point, at 1:N. A figure and a page have different
  units, so their points never meet: only the sheets that lie with the one worked on show, and each kind keeps its own place on
  the screen. A new figure lies on the plan and opens at 1:50. A trace made on a figure lies on it; paper made there is a page.
  Books of pages alone are as before.
- **Parts:** a part is a record beside the sheets: its figure, a closed path as outline, others as holes, a depth, and one plane
  for each place it stands. It is versioned, undone and merged as an item is. The book checks a part when it is written and never
  works out its shape. A path opened or deleted later leaves the part as written, and the engine says why it has no shape. A
  book without parts keeps its bytes.
- **Extrude** makes a part from a picked or named outline and a typed depth. The closed paths directly in the outline are its
  holes; a path in one of them is not, nor one across the outline. A call may name the holes and stand several occurrences. The
  proposal lists the part it would make, so nobody approves one unseen.
- **The engine** follows the book and keeps no history of its own, so an edit, its undo, a merge and a reopened file are one
  case. It compares what a part is made from, not versions: a part is built again only when its paths or its depth change. A face
  is named by the figure's curve that swept it, the name a dimension or a pick uses, so no second set of names is kept. A part
  that cannot be built says why; the rest stand. The engine's own document, commands, session and file are gone; the exact
  section of the parts (`Solids::section`, by any plane) and the arched frame's checks on the independent kernel moved over,
  and the local server and file lock are the crate `local`. STEP export returns with our own writer (K5); the adapters still
  have theirs.
- **Programs:** a program over a saved book makes a figure as the key in the sheets does (`new_figure`), a row without a tool
  (`Kind::Instant`) with no key on the rail; beside a person it is not offered. It opens the sheet it names and stays on it (in
  an open window too since V157: agent decisions, "An agent opens any sheet, and changes elsewhere wait for a yes"). Beside the
  hand it may extrude on its own sheet, as a new part leaves every sheet as it is, and may lay a dimension through a view, but
  not move the figure's edge from the page: it changes only the sheet it was given.
- **Proposals** say what they reach: the edges moved, by name; the solids made from them, with how many places each stands in;
  and the other sheets that show them. An edge has moved when it left its own line or circle, so a wider opening names its two
  jambs and not the sill.
- **3D page:** `solid.wasm` (`crates/solid-web`, our own kernel), fetched when 3D is first opened. After each change it gets
  what changed of the parts and the paths they name (`Book::travels`), never the ink, and gives back facts as JSON and meshes as bytes. The
  message names every record of the whole by its version, so the module knows whether it has the rest; if not, it is sent all. A change
  that is only tried is never what the next is told against: two tries may have the same stamps (10.3). It holds no
  book of its own. The page paints and passes the pointer on (`apps/pad/solid.js`). The readout says how a part was measured
  apart from whether its solid passed its checks. The sheet is never drawn in 3D. For the window, see "2D and 3D each have the
  whole window".
- **View of the solids** (`engine::view`): turn, move, zoom, fit, the painter's matrices and the face under the pointer, named by
  its curve. It was parallel, as a drawn axonometric is, so a zoom means mm per px and a pick is one straight line (for
  perspective see "2D and 3D each have the whole window"). All in f64 about the middle of the view, so a model 40 km from the
  origin stands still. Picking by line needs no read-back from the painter; an id drawn per face would replace it if a model of
  many parts made a pick slow.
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
  Moving every book and tool into a shared model at once would couple the standalone Pad to 3D work.
- **Review.** Prove the shared opening edit, retry, undo, old-file migration and clean rebuild. Revisit
  the boundary if an independent project link needs its own revision or the shared model pulls 3D into Pad.

## A book is read whole or not at all (O11, 2026-12-24)

- **Decision.** A field that no record reads refuses the file, and the refusal gives its place (`sheets[0].items[2].glass`). Passed
  over, the next save would lose it without a word.
- **How.** A parsed field remembers whether a record asked for it (`json::Key`). So the records stay the one list of what a book
  holds. Names a person gives (properties, a family's values) are read by name and all count.
- What a host keeps of its own saves stands beside the book (`format::SAVED_COMMITS`). It is known, and set aside.
- Calls and settings still pass over a field they don't know: nothing is saved from them that a person drew.
- **Evidence:** `crates/book/tests/book/unread.rs`.
- **Rejected:** keeping the field in its record. Every edit would carry it on unseen, and an item changed beside a field that no longer
  fits it says something false. Whole parts of the file that a program can't read are another matter: the `.mies` file keeps those.
- **Would reverse:** two versions of Ludwig in use side by side on one file, where the older must still save.

## Ludwig's own file is `.mies` (O11, V147, 2026-12-24)

- **Decision.** Every book Ludwig saves ends in `.mies`, a name the owner chose. A
  `.json` book opens as before, and one opened by `ludwig draft open` keeps its name.
- **A book that is opened asks first**, dropped, picked or pasted, as it takes the place of the open one and undo does not bring that
  back: Open, Save this one, Cancel. Over an empty drawing it opens at once, except a dropped one. To an agent the window is then
  another session: `wrong_session`, not a change. A drawing (DXF) goes in beside what is there, so it asks only for its unit.
- **Beside a program (OC1, 2026-12-24)** the window belongs to one file, so another book never takes its place: a picked, dropped or pasted
  one, and the house, open in a window of their own, at `?book=file-…`, kept by the browser there and never written to the program's file.
  The new window asks the first for the bytes. Evidence: `tools/pad-check/program.mjs`.
- **A double click** opens it where the test site is installed as a program (`tools/site.mjs` writes the manifest), in the window that is
  open, with the same question. A page of `ludwig draft open` belongs to one file and can't be installed.
- The chooser shows every file, because phones grey out an ending they don't know.
- `ludwig draft new NAME` makes `NAME.mies`.
- **Evidence:** `tools/pad-check/import.mjs`, `a_new_drawing_is_a_mies_file` (cli). A double click itself was not tried.
- **Would reverse:** nothing foreseen.

## The inside of a `.mies` file is a zip of stored parts (O11, 2026-12-24)

- **Decision.** One file with a list of its named parts, each with its size and SHA-256 (spec 07, section 5). Nothing is compressed unless
  that is asked for (the next decision), so any computer can look inside and the same drawing gives the same bytes.
- **One code** reads and writes it, `ludwig_book::file`: the page through the session's module to read and the files module to write, the command line directly. It reads the two
  older forms too: the text alone, and the text with pictures as base64.
- **Strict by writing again.** The reader takes the parts out, writes the file once more and compares. What our writer would not have
  written is refused, so damage and tricks need no list of cases.
- **What a program does not know, it keeps:** the command line through every command, the page beside its pictures, also after a reload.
- **The command line** writes a `.mies` file so, and a book of another name as text, for tools that compare text. A text whose drawing gets
  a picture becomes this kind too, whatever its name. Its list of last saves is the part `host/saves.json`.
- **Cost:** with a 5 MiB picture, 63 ms to save and 65 to open. So the page gives a program that keeps the file the text alone
  where nothing stands beside it. The files module's limit is 316 KiB.
- **Rejected:** a database file (a large dependency, other bytes each time); compression (pictures are compressed already).
- **Evidence:** `book/tests/book/file.rs` (damaged files among them), `a_command_keeps_what_stands_beside_the_book` (cli),
  `tools/pad-check/mies.mjs`.
- **Would reverse:** files so large that reading one whole is too slow.

## A file can be packed, when asked for (10.5, V586, 2027-01-02)

- **Decision.** Daily use stays unpacked. A packed file is the same zip with each part packed where that makes it smaller (the zip's own method 8), so any
  computer opens it too. `mimetype` and `manifest.json` stay as they are, and the list says version 2, which an older Ludwig cannot read. A file that
  came packed is saved packed: the program goes by the file it opened, whatever the page sends.
- **How to ask:** `ludwig draft pack BOOK NEW`, and `unpack` for the way back. By hand it comes with Save as.
- **Our own code,** `book/src/file/flate.rs`. More controls over the packing wait for a model that needs them.
- **A strange file** says how large its parts are, all sizes are added up first, and over 256 MiB it is refused before memory is taken. What is
  unpacked may not grow past its stated size. The frame is still strict by writing again; packed bytes are held to the checksum and the SHA-256 of
  what they unpack to.
- **Cost:** the owner's house goes from 2,992,279 bytes to 595,516.
- **Rejected:** every file packed (each save takes longer, and a tool that compares files sees nothing in it).
- **Evidence:** `book/tests/book/file.rs`, the tests in `file/zip.rs` and `file/flate.rs` (each bit of a packed file turned), `a_packed_copy_stays_packed_until_it_is_unpacked` (cli).
- **Would reverse:** nothing foreseen.

## A file leaves out the lines that a cut makes again (10.5, 2027-01-02)

- **Decision.** `Book::to_saved` is the book as a file keeps it: a line or a hatch of a view that is still as the engine made it is left out. The view is cut when it
  comes in sight, as one that was never opened. The page's own save, Save, Save as, Share and the program's file use it. `to_json` stays the whole, for agents,
  for exports and for a clean copy, as what reads those may have no engine.
- **What stays:** a line that someone gave a look, a layer, a group or a mark, and one that anything in the file names, as a dimension does. That is looked up in
  the text itself, so no kind of thing that names a line can be forgotten.
- **Order.** A new line of a cut goes over the highest one there, a new hatch under the lowest. So where a person drew on a view, one line and one hatch stay to hold the
  place, and what was drawn lies over or under the cut as it did. Among themselves the lines of a cut come back in the order in which a cut makes them: one that
  someone brought to the front of the others, and left as it was else, loses that.
- **The command line cuts first:** `svg`, `pdf`, `dxf`, `laser`, `issue`, `items`, `item` and `serve` have the views cut that the sheet shows. Before, a view that no window
  had opened was printed as an empty frame, without a word.
- **Rejected:** keeping them (a file three times as long once an agent had read the book, and each save with it); leaving out also what was touched, by a list of looks
  (a second record of the same thing).
- **Only what changed is written anew.** `Book::saved_again` takes the text of a sheet from the save before, where its head and the items it writes have the same
  versions and nonces; so a save after a drawn line writes one sheet. Every debug build holds the text against one written whole. What a person saves as a file
  is always written whole. The villa holds the page 9 ms at half speed (limit 16), where writing it whole takes 36. So no change is saved as a change, which would need a
  second form of the file and a way to bring the two together after a stop.
- **Evidence:** `crates/cli/tests/cli/saved.rs`, `a_view_that_was_never_open_is_cut_before_it_is_written`.

## The strokes of a book are written in steps (10.5, 2027-01-02)

- **Decision.** A new book writes what the pen gave as one list for each thing (x, y, pressure, lean, time): its decimals, the first number, and then
  the whole steps from each to the next. A thing that is the same all along is one number. Every number comes back to the bit; one that no such step
  holds stands as it is.
- **The book says so** in one field, `"strokes": "steps"`. A book without it has a list of numbers for each sample, and is saved so again, to the byte.
  It gets steps in a copy: a clean one or a packed one. A Ludwig from before this cannot open a book with steps, and says so.
- **Cost:** of the owner's house the strokes were over half: 2,992,279 bytes before, 1,462,613 now, and 208,230 packed. Its 576 strokes came back to
  the bit, by a reader written apart from this one.
- **Rejected:** samples thinned or rounded, as what the pen gave is the record; bytes in a text, which no tool could read.
- **Evidence:** `strokes_are_written_in_steps_where_the_book_says_so` (golden), `any_stroke_comes_back_to_the_bit` (`format/samples.rs`).

## A clean copy is made on demand, by the ids alone (8.6, V539, 2027-01-02)

- **Decision.** The project keeps what is deleted, as Restore needs it. A copy to hand on leaves it out (`book::format::clean`), by Save as,
  Clean copy, or `ludwig draft clean`. It is a copy: the open project, its name and its place stay.
- **What something names stays,** though it is deleted: a layer whose look its lines keep, a thing that a run of a recipe counts. The ids are looked
  for in the text of all that stays, so a new kind of thing needs no rule of its own. A word that happens to be an id keeps one thing too many, never
  one too few.
- **With it go** pictures that nothing shows then, the talks with the agent, and what a program that keeps the file wrote for itself.
- **Rejected:** cleaning at every save (Restore would find nothing, and nobody was asked); a rule for each kind of thing (the next kind would be forgotten).
- **Limit.** Lines that views make from the solids are in it: what has no engine reads them (8.1). A hidden shape that no cut uses is the person's to delete.
- **Would reverse:** undo that lives in the file (3.8), which needs its own answer to what a clean copy keeps.
