# Plan

The one list of open work. A finished step leaves this file: git has its commit, and [the decisions](docs/DECISIONS.md) say why it is as it is.

## Where it stands (2026-12-31)

Ludwig is one program on one page, with an agent beside the hand if one wants it.

- **Sketch:** pens, pencils, markers and instruments on paper, over a drawing or over the model.
- **2D:** exact lines, arcs, ellipses and smooth curves, snapped, cut, dimensioned, hatched, placed on pages; SVG, PDF and DXF out, DXF in.
- **3D:** solids drawn up, turned, swept, joined, cut, hollowed, rounded, scaled and stretched by our own kernel; plans, sections and elevations of them; STEP out.
- **Agents:** the same checked commands over MCP, in a saved file or in the open window, where a step waits for a yes.

Check Rust, advice and site publication separately at the pushed commit. A failed publish leaves an older site online. `crates/cli/tests/cli/odd_input.rs` feeds the program random calls and damaged files, 400,000 of them each night; what it finds comes before all else.

## Scope (V338 to V340, V346)

Proceed with decided plan items only. Ideas still under discussion wait for the owner. Preserve the command and interaction contracts
in [Product](docs/PRODUCT.md#what-to-preserve-when-improving-the-tools-v338). A choice about the feel of a tool
belongs to the owner. Bring a worked comparison, leaving familiar sequences usable.

## How the work runs

**A group is work that shares code and checks**, not a subject. It runs in rounds of 4 to 8 steps, about half a day:

1. What its steps share comes first, as one commit.
2. Then one small commit a step, its test before it, run on its own crate or part of the page.
3. At the end `tools/check.sh`, one push, one round of CI and one look by the owner.
4. Then `lab/NEXT.md` says where it stands, and the next round starts in a new session.

- Groups 2, 4 and 5 want the owner's eyes; 3 and 6 want none, so they run when nobody is there.
- A comment is mended at once when that takes minutes or a test stands still. Else it gets its row here, in the group whose code it touches.
- A step that waits for the owner never holds the next one. New fields in a file are optional: an older file is written back unchanged.
- A step's number is its name. It stays when the order changes and is not given twice. In brackets: its name in older notes, or the owner's comment (V).

**Order** (sharpened 2026-12-31, V443). The owner's findings go first whenever they come (V366), and a basic command that fails by hand or by
typing comes before any new one (V398). What waits for their hand or eye is one page, `lab/TESTS.md`; no step waits for it. A round without
the owner's eyes runs whenever nobody is there. In a sitting each round ends in a build for the owner's tab and one card, so a wrong turn
shows after one round and not after three.

| Round | Steps | Why here | Eyes |
|---|---|---|---|
| S | 2.32, 2.38, 2.40; 2.39 and 2.44 by a second session | Small faults of basic commands that the owner meets in this sitting (V398) | yes |
| T2a | 2.43, 2.37 | A line has a depth: the one change of the saved file that the views need, so a round of its own | yes |
| T2b | 2.25, 2.36, 2.35, in this order | One model in all views (V413, V425, V434 to V436). The nine come last, because a new project then opens on Top, where most tests begin | yes |
| T2c | 2.42, 2.41, 2.33 | The points of what is picked (V442); then the rest of one model: what a solid hides, hatches and texts in 3D | yes |
| F | 6.13, 5.9, 6.12 | Faults: an answer that is wrong, late or refused | no |
| T3 | 2.30 | The shadows (V426). They stop no hand. They share no code with T2, so a second session builds them beside it, after 2.39 | yes |
| L | 7.1, then 7.4 | Art tools, the first of the later steps (V446): chalk, pastel and charcoal, then ink wash and watercolour | yes |
| H2 | 2.20, 2.10, 2.9 with 3.7, 2.12 | What shows, and the settings: a layer in one drawing, groups of layers, the window of settings, dark | yes |
| H3 | 2.7, 2.19, 2.8, 4.10 | The sketch and what belongs to it; then what the agent does is seen, and shown to others | yes |
| I | 5.1, the rest of 5.2, then 5.3, 5.4, 5.5 | Pages, on the views of T2 and the shade of T3; saved records first in each | yes |
| J | 6.11, 6.7, then 6.9 | The hard part of the kernel (V373); 6.11 is half built. 6.9 changes the saved file, so it is a round of its own | no |
| K | 3.1, 3.3, 3.5, 3.6, then 6.8 | Agents, once the commands are settled | no |
| | 5.7 | It waits for the owner's own designs | |

## To talk about with the owner

What the plan leaves open. No step waits: what stands in the second column is built unless the owner says otherwise, and it is made so that it can be changed in one place.

| Question | Unless you say otherwise | For |
|---|---|---|
| How strong are the shadows, and how warm? | You choose from three pictures | 2.30 |
| How do the window of settings and the dark windows look? | Two pictures of each before they are built | 2.9, 2.12 |
| Which houses come with Ludwig? | The steel house as it is, until your designs are here | 5.7 |
| Which of the later steps come after the art tools? | None is begun | Later |

## 2. Hand aids and windows

Code: `plane/src/snap.rs`, `sketchbook` (tool, instrument, pad), `apps/pad`. Check: `sketchbook`, `drafting`, the whole page check. Contract: [SKETCHBOOK](docs/SKETCHBOOK.md), [COMMAND-LINE](docs/COMMAND-LINE.md).

| Step | Work | Done when |
|---|---|---|
| 2.30 | Shadows that hold (V426), in five steps; the note is `shadows` in the research folder. (a) The light's box is fitted to the model and stays while the view turns. (b) An offset along the face and a weighted filter: no stripes, no stairs, and a post's shadow meets its foot. (c) Light from the whole sky, read by parts and ground in the live picture too; the blurred footprint goes, which the owner sees as bad. (d) The still picture refines the same terms, so nothing jumps. (e) Strength and tint are the owner's, from three pictures | (a) a turned and shifted view keeps the size of a texel and moves by whole ones; (b) a sun at 5 degrees leaves a lit wall clean; (c) a wall's foot is within 3 of 255 of the still picture, a frame at most 8 ms here, read on the phone too; (d) turning, then resting, changes the mean by less than 1 of 255 |
| 2.32 | Zoom extents in 3D brings all that shows into sight, the lines too (V423, V437): today it counts the solids alone. Code: `Move::Fit` in `solid-web/src/host.rs`, `View::fit` in `engine/src/view.rs`, and the pieces of `book::figures` that 3D paints | By key, typed, by call and by a right click on the zoom key: a line far from the only solid is in sight; a hidden layer counts for nothing; lines alone, with no solid, fill the view |
| 2.38 | The hint beside the tool takes no click that is meant for the drawing (V440): today a place under it changes the way of the tool or goes into its number field, and nothing says so. Code: `apps/pad/over.css`, `chrome.js` | Dimension, Circle, Arc, Polygon and Copy with a place under the hint, in 2D and 3D: the place is taken; the way still changes by its key and by a click on it at rest |
| 2.39 | What the run over all commands found (V440): the way of a tool typed in several words starts another command at the first space; a second click soon after the first is lost on a drawing while a command waits for a place; Leader asks for a number in place of words and takes two Undos; Stair from a section goes to the first plan, not the last; a refusal that begins with "invalid edit:" | A test over the whole table: each way of each tool, typed as it is shown, and two quick clicks for each tool that takes places. The same run again finds none of these |
| 2.44 | Three commands the way a hand expects (V440, V444): Copy with several copies is one Undo, and while it runs U takes back the last copy alone; Split takes a drawn line or two clicked places; Move edge takes a typed distance and Enter, outward, and inward with a minus sign, and still a click for the side | Each by hand, typed and by call, in 2D and 3D: three copies and one Undo leave the first; two places cut a box as a line through them does; 100 and Enter gives what a click outside gives |
| 2.40 | A solid wholly under the ground leaves no shade on it (V433), and one that goes through it only that of its part above. Code: the feet in `apps/pad/brush3d.js`. The shade itself goes with 2.30 | A box from -2000 to -500 leaves the ground as it is, in each light; one from -500 to 500 leaves the shade of one from 0 to 500 |
| 2.43 | **A line has a depth** (V436, V443): mm from the plane through 0,0,0 of the view it is drawn on, as one optional field, left out for 0. So Top holds every level line, whatever its height, and Trim, Fillet, Offset, Join and Dimension go on working there as things are seen. 3D, its snaps, DXF, and a solid that is drawn up from it take the depth. A default view with a line on it is not pinned to its place any more. Moved across its view, a line changes its depth; turned out of its plane, it goes to the view that looks that way, else to a drawing of its own on that plane, as Work plane makes one. The weighing is `lines-in-every-view` in the research folder | An older file reads and writes the same bytes, and a line on a pinned front stays where it lay; a line at 3000 on Top shows at 3000 in 3D, is caught there, and a rectangle at 3000 is extruded from 3000; Move by 0,0,500 in 3D, typed and by call changes nothing but the depth; two lines at 0 and 3000 that cross as seen from above are trimmed, filleted and joined as seen (V444), and each keeps its depth |
| 2.25 | **One table of views, one selection.** (a) A table in `book` says what each view is (V425, V271): its name, the way it looks, plan, section or elevation, whether it is flat, turns, has a scale. A default view has a look of its own and no scale; a page has one, and each view on it (V426). The session, the engine and the page read it. (b) A selection holds lines of several drawings at once (`tool/things.rs`): commands on whole things take them all; a flat command, such as Trim, across two planes that look different ways refuses in one plain sentence | (a) No other place in the code names a side; `docs/ARCHITECTURE.md`, "What is true", has the rule. (b) A line on Top, one on Front and a box, picked in 3D by clicks and by one window: Move, Copy, Rotate, Mirror, Scale and Delete take all three in one step, and one Undo brings all back |
| 2.35 | Nine default views, always there: Top, Front, Back, Left, Right, Section front, Section right, Perspective and Axonometric (V434). None is renamed, moved, deleted or turned; only its look is one's own. Top joins them: solids by their own lines, seen from above, and not the outline that made them, as in 3D. A new project opens on Top and has no drawing called Plan. Sections back and left go: a window that shows one gets the other side of the same cut | The nine are in the menu of a view in a new project and in an old one; a rename, a move and a deletion by hand, typed and by call are refused with one sentence; an old file keeps its own drawings |
| 2.36 | One model in all nine, live (V413, V436). A line that was drawn on a view that looks another way stands there as a line that follows, as those of solids do now: made by the book without the engine, never saved, and what is picked of it is the line itself. Exact: the nine planes are parallel or square to each other, so a curve stays itself or becomes a straight line | A line, an arc and a box, made in each of the nine, are in all the others and are picked, moved and deleted there; a saved file has each line once; four views in sight follow a dragged part of the steel house in 100 ms |
| 2.37 | How deep a line lies that is drawn on a flat view: as deep as what its first point snaps to, else on the plane through 0,0,0; on Top depth is height (the owner's choice, V438). After 2.43 | From the front, a line begun on the corner of a box lies on that box, one begun beside it on the plane through 0,0,0, by hand, typed and by call; the line at the pointer says the depth when it is not 0 |
| 2.42 | **Points on what is picked** (V442). (a) On a flat view it shows its points: ends, corners, the middle of each straight piece, the centre of a circle or an arc, the points a smooth curve was drawn by, and of a solid the corners of its outline there. They are small squares of one size on the screen, in the blue of picking, and never print. A sketch and 3D show none, unless switched on: in the Properties of the view (on, off), of what is picked (as the view, always, never), or by one key for all. They show where one thing alone is picked (V446), a solid being one, and not where two would touch. (b) A point that shows can be dragged: the same edit as Stretch; the middle of a line moves the line. The note is `points-on-picked` in the research folder | (a) A line, a path, a circle, an arc, a smooth curve and a box, picked on Top: the points are where the list says; none in a sketch, in 3D and in a PDF; each switch by hand, typed and by call; two picked things show none; the time of a frame is measured before and after. (b) An end that is dragged gives what Stretch gives, in one Undo |
| 2.41 | A line that lies behind a solid is hidden on a flat view, as in 3D, and dashed where hidden lines are on | A line before, in and behind a box, seen from the front: whole, in part, not at all |
| 2.33 | 3D shows hatches and texts where they lie, and picks them like a line (V410, V413); picked, they have the one blue of all views, from one place in the code (V433) | A hatch and a text made on Top show in 3D, are picked, moved and deleted there, and lie behind a solid that hides them; two lines close together are told apart; the time of a frame is measured before and after |
| 2.7 | A sketch holds what belongs to it: layers, files, pictures, links; a sketch is copied with them (V284, ON11) | A sketch is hidden, locked, copied and deleted with all that is in it |
| 2.19 | The opacity of a sketch and of what is under it, linked or apart, in Edit: the drawing under a sketch shows in full unless one says otherwise (V274, ON5) | One slider moves both when linked, one alone when not; undo brings both back |
| 2.20 | A layer's eye for one drawing alone, or for 3D alone; the title of the window says which (V274, ON3) | A layer hidden in one drawing shows in the others |
| 2.8 | One sees what the agent does: its proposal in 3D too; what it reads lights up; its last steps are a list; it points at things; after a step everyone hears the same short record. With it the command Ask (N3.7g, N3.7h, OC17) | A person asks, sees and answers in one place; no module keeps a list of changes of its own |
| 2.9 | Settings, what is left: the window made from the table, with search, groups and what was changed (V259, V260, DS12). How it looks is the owner's | No kept value without a row; an agent never changes its own limits, keys or models |
| 2.10 | Groups above the layers, as tabs of their window: structure, facade, interior, services from the start, and one's own (V237, V250, V368). A layer is in one group; what a new part is suggests it. A tab hides, fades, locks or picks all in it | Hiding the facade leaves the rest; an old file looks the same |
| 2.12 | Dark, by one switch in the settings: light, dark, or as the computer has it. Windows, 3D and the screen of every drawing turn dark together; what is printed or saved as a file stays as it is (V383). With 2.9 | One press turns all of it, both ways; a PDF is the same byte for byte |

## 3. Agents

Code: `agent`, `mcp`, `llm`, `cli/src/draft`. Check: those crates and `fixtures/mcp`, then the bench with a local model. No page is built. Contract: [AGENT](docs/AGENT.md).

| Step | Work | Done when |
|---|---|---|
| 3.1 | One table, two sizes. Small, for a local model: few tools, one thing a step, commands found by a word, sheet and revision remembered. Full, for a strong one: many rows a step, wide answers, pictures. The host chooses (V312) | A local model does more of the bench's jobs than before; a strong one needs fewer calls; tried with two programs at once |
| 3.3 | Recipes: a named series of commands with values, tried dry, kept in the project, run by one call at a place. A few come with Ludwig; the steel house's chapters are the worked examples. A name from a stranger's file is data (V314, FH6) | A strong model saves one, a small one runs it; each that comes with Ludwig is run by a test |
| 3.5 | Our own loop minds small models: a thought without end is cut short, the request's words choose the commands, time by the computer, quick or thorough by a key. Solids told in words, how they stand to each other: branch `relations` (OC11c, OC11g) | On the bench 4B, 9B and 12B models are right more often than on 2026-12-24 |
| 3.6 | Diagnosis: an agent goes through a project, or through Ludwig, in named steps and lists what is wrong and where, each shown by a measure (V295) | A fault put in on purpose is on the list, and nothing that is not one |
| 3.7 | An installed Ludwig fits its user: recipes, key sets and defaults as data, never code, by hand or by an agent's proposal (V295). With 2.9 | One file takes it to another computer |

## 4. The 3D picture

Code: `engine` (view, trip, sight), `solid-web`, `apps/pad` (solid, brush3d, picture3d, viewkey). Check: `engine`, the page's 3D parts, the time of a frame.

| Step | Work | Done when |
|---|---|---|
| 4.10 | The drawing shown to others in a clean window; a link that plays in a view (OC16 b, c) | The window follows the drawing |

## 5. Drawings, pages and files

Code: `book` (page, pdf, dxf, format), `drafting`, `material`. Check: `book`, `drafting`, `tools/page-check.mjs`.

| Step | Work | Done when |
|---|---|---|
| 5.1 | A page is a flat assembly of views (V425, V426). They are placed live and to scale already; each gets a look, line weights and what else is set for it of its own, and what is written beside it stays bound to the model. Match between drawings; a part coloured by any fact of it (ON4, VC3) | Five details on one overview, each still whole in its own drawing, all following one change |
| 5.2 | A window for plotting, with sets of drawings that have a name (O4, V182) | A set is chosen and kept in the project; the receipts of two issues are compared, and what changed is named by page and part. All pages go out as one checked file already |
| 5.3 | Pictures and PDF pages from files, under a sketch or a drawing, scaled by two points and their true distance (O1) | A site plan dropped in, scaled and traced |
| 5.4 | Marks: the scale bar on a page, north, revision cloud, arrows bound to what they point at (S7, V285) | Each follows its thing and leaves in SVG, PDF and DXF |
| 5.5 | Shade in elevations, a scene on a page, joints and courses in true size (V291) | An eave of 1 m throws 10 mm at 1:100; lines stay lines |
| 5.7 | The houses that come with Ludwig: the owner's own designs, first the steel house turned their way, a concrete one later (V175, V193, V373) | They open from the list, and a build can leave them out |
| 5.9 | An outline extruded round a stair gets a hole where its first step stands, and none for the others (seen in the rehearsal of round T) | A solid that stands in many places makes a hole at each or at none, and the line says which |

## 6. The engine

Code: `kernel`, `geometry`, `math`, `plane`. Check: native and wasm, and the comparison kernel; no page. Contract: [KERNEL](docs/KERNEL.md). A step writes its exact invariants first: order and reversal equal to the bit, Euler's count, volumes in closed form.

| Step | Work | Done when |
|---|---|---|
| 6.13 | No call hangs. Two nights were red on GitHub, before round T: a `shell` of a part 5,900 mm thick with nothing open (`ODD_SEED` 311, share 1), and a `scale` by 2,100 (292, share 1), neither answered in 15 s. On 7aa1b1b3 both seeds pass here; a newer table may draw other calls from 311, so that part is tried by itself | Both calls stand as tests of their own with the time they take, and the next night on GitHub is green |
| 6.12 | The offset of a region never refuses for a hair: where the distance lies within about 1e-6 mm of one at which the outline changes its shape, or is itself below the resolution, it says `OffCircle` or `Degenerate` (`shapes::a_region_reaches_as_far_as_it_is_asked`, once on wasm in the check of round T; none in 2.4 million random cases after it) | A test that seeks those distances by halving, and looks at them and close beside them, has a region or a plain `Collapsed` at each |
| 6.11 | One new kind of edge, a fitted curve that tells how far off it is: unequal pipes, a cone cut along its side or steeper, a ramp between two paths that widens on a turn (B4, B5, OC15h c) | A tapered column in a wall; no gap wider than the bound it tells |
| 6.7 | Reading STEP: fitted curves and surfaces, after 6.11. Then a command for it: what an opened part is in a book (what we write, and what others write of flat, cylinder, cone, ball and ring faces, is read already) | A part with a fitted edge comes back with the volume its file tells |
| 6.8 | A test of our own for each comparison; then the comparison kernel goes (C1, C2) | [KERNEL's gates](docs/KERNEL.md#retiring-the-comparison-backends) are met; a clean copy builds and runs without it |
| 6.9 | Names that last through a cut or a join; then a drawing on a face (X13), and one picked edge to round or cut: the kernel does any between flat faces now (OC15j) | A figure stays on its face when the solid changes; a name that stands for two stops the write and says so |

## The code, in every round

A round leaves five numbers no higher than it found them: files over 1,000 lines, functions over 100, the share of code in them, copied lines, uses against the order of the modules. Known:

- Keep shared test helpers in one place per crate.
  The long tests walk the steel house's chapters instead of shapes of their own (V223, FH7).
- Split functions over 100 lines by responsibility when touching their code.
- Two random kernel tests (`slanting_bodies_add_up`, `turned_shapes_anywhere`) may rarely fail: `repeat.yml` finds the case, and it becomes a fixed test.
- Circles between modules: none added, and those in a file that is touched go.

## Later (V350)

Steps that nobody builds until the owner says so; 7.1 and 7.4 have that word (round L, V446). They keep their numbers and their "done when".

| Step | Work | Done when |
|---|---|---|
| 3.8 | The record, in the project's file: undo survives closing, and then Never ask runs deletions too; each step with one line; one ranked search (N3.8a, b, c, f) | A file closed and opened takes its last steps back; nine of ten questions about a hundred requests answered right, each under 1,500 tokens |
| 3.9 | The talk: what is typed reaches an outside agent with its next answer; "Back to before this" and "Undo only this" by call; an agent proposes a rule for the project (N3.8d, e, g) | The talk is never cut; a rule needs the person's yes |
| 3.10 | Ways in: the window helps to set up a local model; then, by the owner's word, other programs over MCP, a server elsewhere with one's own key, the public page to the model on one's own computer (N3.8h, i) | From a file to the first answer without a terminal; the window names who gets the drawing |
| 3.11 | A family guessed from two or three drawn sizes (R5b) | One block with values, checked as any family |
| 4.8 | A walk as a film; the sun by place, day and hour; what is near or far grows soft (CAM5 b, CAM6) | The film has the length and size asked for; the sun is within 0.2° of the tables |
| 4.9 | A picture made with AI: a scene gives its picture, depth, lines and parts to the person's own agent and takes one back, marked as such, onto a sketch | The four fit each other to a pixel |
| 5.6 | Any language, by a font of one's own that fills in what our lettering lacks (V102, D1d) | Its outlines are kept in the file; a font that forbids it is refused by name |
| 5.8 | Building files (IFC): first which ones a studio is sent most | Link two revisions. Keep units, origin, external ids and local annotations. Identify changed and removed parts |
| 6.10 | Free surfaces, only when a building needs them: a twisted panel, a smooth loft, ground over points (K6) | Each says how far it is from what it was given |

### 7. Art

Code: `paint`, `sketchbook` (media), `apps/pad/paint.js`. Exact tools stay in `drafting`. Where a tool has a real thing to hold, it shows on the desk.

| Step | Work |
|---|---|
| 7.1 | Chalk, pastel, charcoal: as strokes in the book, on the page, on a print. The surface and the sticks are the crate `paint` (A8) |
| 7.2 | Spray can and stencils: distance, tilt, speed, drips (A9) |
| 7.3 | Brushes with a tuft of bristles; first a check that no patent covers it (A10) |
| 7.4 | Ink wash and coffee, then watercolour with its palette: water in paper, pigments that mix (A11, A12) |
| 7.5 | Oil, acrylic, palette knife: thickness with light on it (A13) |
| 7.6 | Papers at true size with their edges, paper tape, grain that takes the medium (S6) |

### 8. The project and its file

Code: `book` (format, edit). Check: `book`, `cli`, every older file in `fixtures`. Contract: [ARCHITECTURE](docs/ARCHITECTURE.md).

| Step | Work | Done when |
|---|---|---|
| 8.1 | A smaller file: lines worked out from the live model are made again and not saved; a frozen model is a packed part, read when opened. Research first (ON7) | The steel house with five frozen models is smaller than it is alone today, and opens as fast; one damaged part never closes the project |
| 8.2 | Models as a list: the one in hand is live, a locked one frozen, an eye shows another faint beside it (ON8) | Freeze, look, go on from an old one and come back, each one undo |
| 8.3 | Phases as headings over the models, and the command Check: an agent gives the types that are clear and reports what is unidentified, missing or extra (ON9) | A model without types gets them by one request |
| 8.4 | The last commands with nothing behind them: Site, Setback, Envelope, Floors, then Option and Compare, on the models of 8.2 (X14). All are built, none is taken out (V336) | Each works by hand and by call, and the list `WAITING` in `drafting/tests/drafting/table.rs` holds only what the page itself runs |

## Not now

- **When a use asks:** cell patterns and textures for materials, packs of papers and stamps to share, a sheet of steel laid flat, triangles as a file for a printer, a freehand line turned into a smooth curve.
- **Beyond:** a download that works without a network from DXF to a dimensioned PDF, tried on clean machines; building files with issues (BCF), tried with a work preparer.
- **Not taken:** a history of features to roll back, a solver, a language of formulas, one `set` command for all, joints between bodies, a script tool.
- **A project is picked for what Ludwig can't do yet** (V197): the leaning tower for bars and spirals, a house of wood or brick for roofs and joints, a panel block for long lists of parts.
