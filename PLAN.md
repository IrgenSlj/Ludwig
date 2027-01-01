# Plan

The one list of open work. A finished step leaves this file: git has its commit, and [the decisions](docs/DECISIONS.md) say why it is as it is.

## Where it stands (2027-01-01)

Ludwig is one program on one page, with an agent beside the hand if one wants it.

- **Sketch:** pens, pencils, markers and instruments on paper, over a drawing or over the model.
- **2D:** exact lines, arcs, ellipses and smooth curves, snapped, cut, dimensioned, hatched, placed on pages; SVG, PDF and DXF out, DXF in.
- **3D:** solids drawn up, turned, swept, joined, cut, hollowed, rounded, scaled and stretched by our own kernel; plans, sections and elevations of them; STEP out.
- **One model:** elevations, sections, perspective and axonometric show the same model live; a command works in the view in hand, and what is picked is picked in all of them.
- **Its picture:** materials, light, shadows; kept views as cameras, scenes and walks.
- **Agents:** the same checked commands over MCP, in a saved file or in the open window, where a step waits for a yes.

55 steps of this plan are done. What each left behind stands in the documents, which were read against them on 2027-01-01 (V488).

Check Rust, advice and site publication separately at the pushed commit. A failed publish leaves an older site online. `crates/cli/tests/cli/odd_input.rs` feeds the program random calls and damaged files, 400,000 of them each night; what it finds comes before all else.

## Scope (V338 to V340, V346)

Proceed with decided plan items only. Ideas still under discussion wait for the owner. Preserve the command and interaction contracts
in [Product](docs/PRODUCT.md#what-to-preserve-when-improving-the-tools-v338). A choice about the feel of a tool
belongs to the owner. Bring a worked comparison, leaving familiar sequences usable.

## How the work runs

**A group is work that shares code and checks**, not a subject. It runs in rounds of one to three hours (V459):

1. What its steps share comes first, as one commit. Then one small commit each, its test before it, and `tools/check.sh code` once before it.
2. A step is at most three commits. A larger one is split into rows when its round begins, so that each part can be tried by hand
   (now 2.8, 4.14, 4.15, 4.16, 4.20, 4.21, 7.1 and 7.4). What only the owner can judge goes to `lab/TESTS.md` and holds no step.
3. After at most six commits: `tools/check.sh`, one push, a build for the owner's tab and one card. A step that is half done never holds the push.
   A change of documents alone goes along with the next round.
4. Then `lab/NEXT.md` says where it stands.

- **Two lanes** (V487). The first changes what the hand meets: `drafting`, `sketchbook`, `book`, `apps/pad`. The second works beside it, in a tree and a
  session of its own: the tools of Sketch (V496), shading, checks, the kernel. Neither touches a file of the other's open round; what each
  builds is a round of its own; a step that changes the saved file is alone in its round, in one lane only.
- A comment is mended at once when that takes minutes or a test stands still. Else it gets its row here, in the group whose code it touches. What the owner
  says twice goes next. A basic command that fails by hand or by typing comes before any new one (V398).
- A step that waits for the owner never holds the next one. What waits for their hand or eye is one page, `lab/TESTS.md`.
- New fields in a file are optional: an older file is written back unchanged.
- A step's number is its name. It stays when the order changes and is not given twice. In brackets: its name in older notes, or the owner's comment (V).

## The order (sharpened 2027-01-01, V487 to V496)

Hours are an estimate, from what steps have cost since 26 December: about half an hour for a small one, two to three for a large one.

Each line is one to five rounds.

**First lane**

| | Steps, in this order | What one can do after it | Hours |
|---|---|---|---|
| 1 | 2.46, 3.14, 3.12, 3.18, 3.19 | The agent leaves your views alone and needs fewer calls | 4 |
| 2 | 3.15, 5.9, 2.25 | Change the size, number and place of what stands, without a new start; turn and mirror lines and solids of all views at once | 5 |
| 3 | 2.48, 2.36, 2.35, 2.52, 2.53, 2.50 | One model in nine fixed views, live. The nine come after the lines, because a new project then opens on Top, where most tests begin | 8 |
| 4 | 3.3, 3.20, 3.16 | One number, such as the width of a column, and all that hangs on it follows | 9 |
| 5 | 2.49, 2.51, 2.42, 2.41, 2.33 | See what one works on: names of the grid that stand clear, points on what is picked, hidden lines, hatches and texts in 3D | 6 |
| 6 | 4.12, 4.13, 4.17, 4.14, 4.15, 4.20, 4.21 | One list of looks for every view, each chosen from two pictures (V452); then materials that are deep, and your own pictures on them (V495) | 17 |
| 7 | 4.16, 4.18 | A plot, a slope, water; then the site at 1:1000 | 5 |
| 8 | 8.2, 8.4 | Two options of one house side by side, and what differs in numbers | 5 |
| 9 | 2.20, 2.10, 2.9 with 3.7, 2.12 | A layer hidden in one drawing, groups of layers, the window of settings, dark | 8 |
| 10 | 2.8, 4.10, 4.19 | What the agent does is seen, and shown to others | 5 |
| 11 | 5.1, 5.2, 5.3, 5.4, 5.5 | Pages: views with their own look, sets to plot, pictures to trace, marks, shade | 12 |
| 12 | 3.1, 3.5, 3.6, 3.13, 3.17 | Agents, once the commands are settled: small models, a diagnosis of a project | 10 |
| 13 | 6.14, 6.15, 6.16 | Draw on a face, round one picked edge, open a part of another program; when the second lane has them ready | 5 |

5.7, the owner's house in Ludwig, comes in between, on the day they say that the design is finished (V478).

**Second lane**

| | Steps, in this order | Why | Hours |
|---|---|---|---|
| 1 | 2.30, 6.13 | The shade is built, its check is left; then the call that hangs | 2 |
| 2 | 2.7, 2.19, 7.6, 7.1, 7.4, 7.2, 7.5, 7.3 | **All that is left of Sketch** (V496): a sketch that holds what belongs to it, its opacity; papers and tape first, as every medium lies on them; then chalk, pastel and charcoal, ink and watercolour, spray, oil, tufted brushes | 28 |
| 3 | 2.54 | The sliders of the shadows: a round alone, between two of the sketch, after 3.14, as both change the views | 2 |
| 4 | 2.47 | It makes every later round quicker. While it is open, the first lane puts new checks in files of their own | 4 |
| 5 | 6.12, 6.17 | A hull that is refused; beams that cross | 3 |
| 6 | 6.11, 6.7, 6.9, 6.8 | The hard part of the kernel (V373); 6.11 is half built | 12 |

## To talk about with the owner

What the plan leaves open. No step waits: what stands in the second column is built unless the owner says otherwise, and it is made so that it can be changed in one place.

| Question | Unless you say otherwise | For |
|---|---|---|
| How do the window of settings and the dark windows look? | Two pictures of each before they are built | 2.9, 2.12 |
| How do Paper, White, Technical, Concept and Rendered look? | Two pictures of each, when its step comes | 4.13 to 4.15 |
| When is your house of 4 x 4 finished, to come with Ludwig? | The old steel house stays until you say so | 5.7 |
| May this computer show a drawing to your phone, over your own network? | Off until you switch it on | 4.10 |
| How do the papers, and each new medium, look? | Two pictures of each, and a card to try it by hand | 7.1 to 7.6 |
| Which of the later steps come after these? | None is begun | Later |

## 2. Hand aids and windows

Code: `plane/src/snap.rs`, `sketchbook` (tool, instrument, pad), `apps/pad`. Check: `sketchbook`, `drafting`, the whole page check. Contract: [SKETCHBOOK](docs/SKETCHBOOK.md), [COMMAND-LINE](docs/COMMAND-LINE.md).

| Step | Work | Done when |
|---|---|---|
| 2.25 | **One selection** over several drawings, what is left (picking, Delete, Move and Copy are done), in two commits. (a) Rotate, Mirror, Align and Scale take lines of several drawings at once, as long as each stays in a plane of its own. (b) A flat command, such as Trim, with lines of two drawings refuses in one plain sentence; Group in 3D takes what is picked; Zoom to selection in 3D brings all of it into sight | A line on Top, one on Front and a box, picked in 3D by clicks and by one window: each command takes all three in one step, and one Undo brings all back; a line that would leave its plane is refused by name until 2.53 |
| 2.48 | **One table of views** in `book` says what each view is (V425, V271): its name, the way it looks, plan, section or elevation, whether it is flat, turns, has a scale, and its look. A default view has a look of its own and no scale; a page has one, and each view on it (V426). The session, the engine and the page read it | A search in `tools/check.sh` finds no other place in the code that names a side; `docs/ARCHITECTURE.md`, "What is true", has the rule |
| 2.36 | One model in all nine, live (V413, V436). A line that was drawn on a view that looks another way stands there as a line that follows, as those of solids do now: made by the book without the engine, never saved, and what is picked of it is the line itself. Exact: the nine planes are parallel or square to each other, so a curve stays itself or becomes a straight line. | A line, an arc and a box, made in each of the nine, are in all the others and are picked, moved and deleted there; a saved file has each line once; four views in sight follow a dragged part of the steel house that comes with Ludwig in 100 ms |
| 2.35 | Nine default views, always there: Top, Front, Back, Left, Right, Section front, Section right, Perspective and Axonometric (V434). None is renamed, moved, deleted or turned; only its look is one's own | The nine are in the menu of a view in a new project and in an old one; a rename, a move and a deletion by hand, typed and by call are refused with one sentence; an old file keeps its own drawings |
| 2.52 | Top joins them: solids by their own lines, seen from above, and not the outline that made them, as in 3D. A new project opens on Top and has no drawing called Plan. Sections back and left go: a window that shows one gets the other side of the same cut | A box raised by 900 shows on Top as it stands, its outline apart; an old file with a section back in sight opens with the same picture |
| 2.53 | Of 2.25, after the nine: a line that is turned or mirrored out of its plane goes on the view that looks that way, else on a drawing of its own on that plane, as Work plane makes one (V443) | A line on Top, turned upright by hand and by call, lies on Front or on one new drawing; one Undo brings it back |
| 2.50 | What looked odd beside them: a solid that is moved up leaves the height of its outline; Hatch and Boundary clicked in 3D inside lines at a height; the outlines of stairs, bars and panels lie on the figure | One test for each of the three, red before |
| 2.49 | The grid's names stand clear of what is built, by themselves, on a flat view and in 3D (V477). How far is said in metres, for each of the four sides if one wants. The picture of a kept view shows the grid as the window does | A roof and a terrace past the last line: no name under or on them, seen from each side; an older grid keeps its own length |
| 2.51 | On a phone (V491, V493): the question of a dropped file lies over the File window, not under it; the words at the foot leave the zoom key free; a note typed in small letters does not make the browser enlarge the page | All three stand in the page check `phone` |
| 2.42 | **Points on what is picked** (V442). (a) On a flat view it shows its points: ends, corners, the middle of each straight piece, the centre of a circle or an arc, the points a smooth curve was drawn by, and of a solid the corners of its outline there. They are small squares of one size on the screen, in the blue of picking, and never print. A sketch and 3D show none, unless switched on: in the Properties of the view (on, off), of what is picked (as the view, always, never), or by one key for all. They show where one thing alone is picked (V446), a solid being one, and not where two would touch. (b) A point that shows can be dragged: the same edit as Stretch; the middle of a line moves the line. The note is `points-on-picked` in the research folder | (a) A line, a path, a circle, an arc, a smooth curve and a box, picked on Top: the points are where the list says; none in a sketch, in 3D and in a PDF; each switch by hand, typed and by call; two picked things show none; a frame stays within 8 ms here. (b) An end that is dragged gives what Stretch gives, in one Undo |
| 2.41 | A line that lies behind a solid is hidden on a flat view, as in 3D, and dashed where hidden lines are on | A line before, in and behind a box, seen from the front: whole, in part, not at all |
| 2.33 | 3D shows hatches and texts where they lie, and picks them like a line (V410, V413); picked, they have the one blue of all views, from one place in the code (V433) | A hatch and a text made on Top show in 3D, are picked, moved and deleted there, and lie behind a solid that hides them; two lines close together are told apart; a frame stays within 8 ms here |
| 2.20 | A layer's eye for one drawing alone, or for 3D alone; the title of the window says which (V274, ON3) | A layer hidden in one drawing shows in the others |
| 2.10 | Groups above the layers, as tabs of their window: structure, facade, interior, services from the start, and one's own (V237, V250, V368). A layer is in one group; what a new part is suggests it. A tab hides, fades, locks or picks all in it | Hiding the facade leaves the rest; an old file looks the same |
| 2.9 | Settings, what is left: the window made from the table, with search, groups and what was changed (V259, V260, DS12). How it looks is the owner's | No kept value without a row; an agent never changes its own limits, keys or models |
| 2.12 | Dark, by one switch in the settings: light, dark, or as the computer has it. Windows, 3D and the screen of every drawing turn dark together; what is printed or saved as a file stays as it is (V383). With 2.9 | One press turns all of it, both ways; a PDF is the same byte for byte |
| 2.7 | A sketch holds what belongs to it: layers, files, pictures, links; a sketch is copied with them (V284, ON11) | A sketch is hidden, locked, copied and deleted with all that is in it |
| 2.19 | The opacity of a sketch and of what is under it, linked or apart, in Edit: the drawing under a sketch shows in full unless one says otherwise (V274, ON5) | One slider moves both when linked, one alone when not; undo brings both back |
| 2.8 | One sees what the agent does: its proposal in 3D too; what it reads lights up; its last steps are a list; it points at things; after a step everyone hears the same short record. With it the command Ask (N3.7g, N3.7h, OC17) | A person asks, sees and answers in one place; no module keeps a list of changes of its own |
| 2.30 | Shadows that hold (V426), what is left: the still picture refines the same terms as the moving one, so nothing jumps, and a solid dragged far out keeps its shade on the ground. The note is `shadows` in the research folder | Turning, then resting, changes the mean by less than 1 of 255; a frame stays within 8 ms here. The time on a tablet and a phone is read by the owner, in `lab/TESTS.md` |
| 2.54 | Two sliders beside the light of a view, strength, and warm or cool (V492), kept with the view. They start light and neutral, as now: the owner's choice (V490). It changes the saved file | The view follows a slider while it is held; by hand, typed and by call; an older file looks as before |
| 2.47 | One way to test the page, first step (V453). A table of every command by view and by way of asking; then about ten page checks become scripts in one format. Most run without a browser, on the session itself; two or three also in the page, for what only a page shows. The note is `one-test-system` in the research folder. A part that takes three times its last time counts as red. An old check goes when its new one was seen red on a fault put in on purpose. It ends there if the new ones catch less, or if more than two of the ten need code of their own | The time of the ten before and after, shown to the owner. Only after their word: the other page checks, running only what a change can affect, and their test cards played by the machine first |
| 2.46 | Of several typed words, one that is refused stops the rest, as one that is not understood does: today `0,0,900 3000,0,300 3000,3000` draws on to the last place. The answer to a word says whether it was taken, not only what the line shows | `typed_sizes.rs`: each kind of refusal in the middle of several words leaves what follows undone, and the line keeps it to be mended |

## 3. Agents

Code: `agent`, `mcp`, `llm`, `cli/src/draft`. Check: those crates and `fixtures/mcp`, then the bench with a local model. No page is built. Contract: [AGENT](docs/AGENT.md).

| Step | Work | Done when |
|---|---|---|
| 3.14 | What an agent draws leaves the person's views as they are: no window split, no change of mode, and a view it asks for waits for no hand. In the AI window a step is one short line, its ids and sizes folded (V463) | Twenty steps by call, a drawing and a kept view among them: no view in sight changes, and each step is one line that a press opens |
| 3.12 | **What one Undo brings back is not asked** (V489). On "Never ask" an agent deletes without a question what one Undo brings back, an empty layer among it. What Undo does not bring back is asked, and a call that will wait says so, in the window too | On "Never ask": solids, lines and an empty layer go without a question and are back after one Undo; a layer with things on it is asked, and the call's answer said so before |
| 3.18 | **One call less** (V463). `extrude` and `revolve` take a layer, made when it is not there; `work_plane` answers with the drawing it made, which is then in hand; `delete_solid` takes a list of places; `fillet` finds its two sides from two near points; a closed path takes an arc by a middle point | The calls of the night of 1 January that failed or came twice are one transcript, red before: each lands with one call |
| 3.19 | **The words an agent reads** (V463). `inspect` takes `solids`, as its text says; a note is said once; `fillet` lists the new ids of the sides; undoing a Subtract is called `apart`. An answer names the view in sight that hides the change, such as a colour in White, and what stood against a thing that was taken away. After a silence of the page it says whether the step landed | One transcript for each, red before; what is read before the first drawing stays under 20,000 bytes |
| 3.15 | **What stands is changed in place** (V463), in three commits. (a) All places of a solid, and its whole outline, by `part` in one call. (b) A call may say a place in the directions of its own drawing, as the outline is said; one that does not is read as before. (c) The two edges of a ring, outline and hole, move as one. By hand the same, in Properties | In a small house on a grid, written by calls and kept among the fixtures (3.16 and 4.16 use it too): its columns twice as wide with no part deleted, in fewer than ten calls, and once by hand |
| 3.3 | **Recipes, first part: kept and run** (V463, V475, V489). The last steps are saved as a recipe: Ludwig offers the numbers in them, and those that shall change get a name and a range. It lies in the project; one from a stranger's file is data. One call or one key runs it at a place, as one proposal and one Undo (V314, FH6) | A bay of the steel house, saved from its steps, gives the same bits by hand and by call; a small model runs what a strong one saved; an older file is written back unchanged |
| 3.20 | What follows already: in the small house of 3.15 a line of the grid moves, and it is written down which of its parts go along by themselves (`binds`) and which do not (V463). Only then 3.16 is measured out | A test holds what follows; the list of the rest stands in 3.16 |
| 3.16 | **Recipes, second part: a value is changed**, and what the recipe made changes in place (V489): a wider column moves its beams, bands and tiles. Only what differs is made again. What was changed by hand stays, and is listed: keep mine, or take the new one. The riskiest step of this plan: its hours are said anew after 3.20 | Columns from 300 to 400 mm in the small house: all that hangs on them follows, ids and what was drawn on them stay, two parts changed by hand are kept, one Undo brings all back; 2,000 places within two seconds |
| 3.7 | An installed Ludwig fits its user: recipes, key sets and defaults as data, never code, by hand or by an agent's proposal (V295). With 2.9 | One file takes it to another computer |
| 3.1 | One table, two sizes. Small, for a local model: few tools, one thing a step, commands found by a word, sheet and revision remembered. Full, for a strong one: many rows a step, wide answers, pictures. The host chooses (V312) | Over five rounds of the bench's twelve jobs a local model does more than the 18 of 60 of 2026-12-27; a strong one needs fewer calls for the small house; tried with two programs at once |
| 3.5 | Our own loop minds small models: a thought without end is cut short, the request's words choose the commands, time by the computer, quick or thorough by a key. Solids told in words, how they stand to each other: branch `relations` (OC11c, OC11g) | Over five rounds of the bench 4B, 9B and 12B models are each right more often than on 2026-12-24 |
| 3.6 | Diagnosis: an agent goes through a project, or through Ludwig, in named steps and lists what is wrong and where, each shown by a measure (V295) | A fault put in on purpose is on the list, and nothing that is not one |
| 3.13 | "Back to before this" and "Undo only this" by call, so an early step goes and the later ones stay; an agent proposes a rule for the project (N3.8d, e, g) | The talk is never cut; a rule needs the person's yes |
| 3.17 | Recipes that come with Ludwig, and recipes within recipes; the chapters of the house that comes with Ludwig then are the worked examples | Each that comes with Ludwig is run by a test |

## 4. The 3D picture

Code: `engine` (view, trip, sight), `solid-web`, `apps/pad` (solid, brush3d, picture3d, viewkey). Check: `engine`, the page's 3D parts, the time of a frame.

| Step | Work | Done when |
|---|---|---|
| 4.12 | **One list of looks for every view**, flat or not (V448, V452): Paper, White, See-through, Lines, By element. A look says four things: faces, see-through, lines, light. What needs a scale (widths of lines, hatches, what is left out) shows only on a view that has one. The review is `view-looks` in the research folder. After 2.48 and 2.30. By element with materials uses their own colours, not a code | Each look on Top, on an elevation, on a section and in 3D, by hand, typed and by call; a kept view and an older file look as before |
| 4.13 | Paper and White mended. Paper: light from above, so tops are lightest; solid colours or a quiet texture, by a switch; the outline a little thicker than the edges within. White: one plaster white with clear glass, its form by soft shade and thin edges. The owner chooses from two pictures each | The chosen pictures stand as tests; a frame stays within 8 ms here |
| 4.17 | Where a clear face lies exactly on a solid one, the solid one shows, and nothing flickers (V476: water on concrete) | The pond's walls with water against them, turned: no patches, in each look |
| 4.14 | Technical (1:50 to 1:1): exact hatches, a full range of widths, black, and colour only where it means something. Concept (1:250 to 1:50): what is cut is solid, few thin lines, simple dimensions. Both on the print look that is decided. Two pictures each, and a print judged by eye | One section in both looks, on a page and as PDF: the widths are right in the file; the print itself is judged by eye, in `lab/TESTS.md` |
| 4.15 | Rendered, for 3D, elevations and sections: materials with a texture on the face (V473: concrete, dark and rough), a sun with a soft edge, shade where things touch, glass. Quick while it turns, finer at rest. Two pictures first | A turn and a rest differ by less than 1 of 255 in the mean; a frame within the 8 ms of 2.30 |
| 4.20 | **Synthetic materials** (V495): a recipe of matter in `crates/material`, and no stack of pictures. For a point in space it gives colour, height, gloss and pores together; so a cut shows what is inside (stones in concrete, end grain in timber), nothing repeats, and it stays sharp near by. It knows where it is: board marks on the grid, rust that runs down. First a note on how others do it, then concrete, timber and corten, two pictures each. The older note is `materials-synthesis` in the research folder | The same bits native and in the page; a box cut in two shows one stone on both faces; the three materials on the house that comes with Ludwig within the 8 ms while it turns; no picture in the file |
| 4.21 | **Own pictures for a material** (V495), by channel: colour, see-through in black and white, bump, displacement, gloss, metal, and a picture that says which material lies where; each at its true size. They lie in the project once, and a synthetic material can take one as its colour | Each channel by hand and by call, on a wall of known size: what is measured in the picture is right to a pixel; an older file is written back unchanged; one without its picture opens, and says so |
| 4.16 | **A first site** (V476, V489): a plot, ground that slopes between the heights one gives, and a level of water, as things of their own and not blocks of glass. The command Site makes them | The pond and the slope of the 4 x 4 house made with them, by hand and by call; a section shows both, a solid cuts into the ground, and areas and volumes agree with the formula |
| 4.18 | Urban (1:5000 to 1:500): buildings as black or grey shapes, plots, streets, height by tone. Topographic (1:5000 to 1:250): height lines with each fifth stronger, spot heights, slope, trees as signs (V452) | One site in both looks, on a page |
| 4.10 | The drawing shown to others in a clean window; a link that plays in a view (OC16 b, c) | The window follows the drawing; the link plays in a page that holds nothing else |
| 4.19 | The drawing on one's own phone, in the same network, by a code on the screen; off until it is switched on (V491) | A phone without the code sees nothing, nor does one with the code of yesterday; it shows and never writes |

## 5. Drawings, pages and files

Code: `book` (page, pdf, dxf, format), `drafting`, `material`. Check: `book`, `drafting`, `tools/page-check.mjs`.

| Step | Work | Done when |
|---|---|---|
| 5.1 | A page is a flat assembly of views (V425, V426). They are placed live and to scale already; each gets a look of the one list (4.12), line weights and what else is set for it of its own; a standard sheet brings size, scale, title block and the look that suits the scale, and what is written beside it stays bound to the model. Match between drawings; a part coloured by any fact of it (ON4, VC3) | Five details on one overview, each still whole in its own drawing, all following one change |
| 5.2 | A window for plotting, with sets of drawings that have a name (O4, V182) | A set is chosen and kept in the project; the receipts of two issues are compared, and what changed is named by page and part. All pages go out as one checked file already |
| 5.3 | Pictures and PDF pages from files, under a sketch or a drawing, scaled by two points and their true distance (O1) | A site plan dropped in, scaled and traced |
| 5.4 | Marks: the scale bar on a page, north, revision cloud, arrows bound to what they point at (S7, V285) | Each follows its thing and leaves in SVG, PDF and DXF |
| 5.5 | Shade in elevations, a scene on a page, joints and courses in true size (V291) | An eave of 1 m throws 10 mm at 1:100; lines stay lines |
| 5.7 | The houses that come with Ludwig: the owner's own designs. First their house of 4 x 4 (V478): a new file with it alone, its steps, its pictures, its tests and page checks in the old one's place, and nothing of the old one left in the repository. It moves tests of both lanes, so both stand still for it. A concrete one later (V175, V193, V373) | It opens from the list, and a build can leave it out; no old name, size list or picture is found by a search |
| 5.9 | An outline extruded round a stair gets a hole where its first step stands, and none for the others (seen in the rehearsal of round T) | A solid that stands in many places makes a hole at each or at none, and the line says which |

## 6. The engine

Code: `kernel`, `geometry`, `math`, `plane`. Check: native and wasm, and the comparison kernel; no page. Contract: [KERNEL](docs/KERNEL.md). A step writes its exact invariants first: order and reversal equal to the bit, Euler's count, volumes in closed form.

| Step | Work | Done when |
|---|---|---|
| 6.13 | No call hangs. Two nights were red on GitHub, before round T: a `shell` of a part 5,900 mm thick with nothing open (`ODD_SEED` 311, share 1), and a `scale` by 2,100 (292, share 1), neither answered in 15 s. On 7aa1b1b3 both seeds pass here; a newer table may draw other calls from 311, so that part is tried by itself | The cause is known and has a test that was red; or, where it is not found, every call of a solid has a limit of time that answers by name, and both calls stand as tests of it |
| 6.12 | The offset of a region never refuses for a hair: where the distance lies within about 1e-6 mm of one at which the outline changes its shape, or is itself below the resolution, it says `OffCircle` or `Degenerate` (`shapes::a_region_reaches_as_far_as_it_is_asked`, once on wasm in the check of round T; none in 2.4 million random cases after it) | A test that seeks those distances by halving, and looks at them and close beside them, has a region or a plain `Collapsed` at each |
| 6.11 | One new kind of edge, a fitted curve that tells how far off it is: unequal pipes, a cone cut along its side or steeper, a ramp between two paths that widens on a turn (B4, B5, OC15h c) | A tapered column in a wall; no gap wider than the bound it tells |
| 6.7 | Reading STEP: fitted curves and surfaces, after 6.11 (flat, cylinder, cone, ball and ring faces are read already, ours and others') | A part with a fitted edge comes back with the volume its file tells |
| 6.16 | The command for it: what an opened part is in a book, and where it stands | A part of another program is opened, placed, cut and undone, by hand and by call |
| 6.9 | Names of faces and edges that last through a cut or a join, in the kernel | A name that stands for two stops the write and says so; cut, join and round keep the names of what stays |
| 6.14 | Those names in the saved file: a round of its own | An older file is written back unchanged; a figure stays on its face when the solid changes |
| 6.15 | What the hand gets from them: a drawing on a face (X13), and one picked edge to round or cut: the kernel does any between flat faces now (OC15j) | By hand and by call, on a face that a cut has changed since |
| 6.8 | A test of our own for each comparison; then the comparison kernel goes (C1, C2) | [KERNEL's gates](docs/KERNEL.md#retiring-the-comparison-backends) are met; a clean copy builds and runs without it |
| 6.17 | Beams that cross, joined as one grid (V462): one body from bars of one height, its volume without the crossings counted twice | The beams of the small house, joined: the volume by the formula, a section without lines at the crossings |

## 7. Art

Code: `paint`, `sketchbook` (media), `apps/pad/paint.js`. Exact tools stay in `drafting`. Where a tool has a real thing to hold, it shows on the desk.

| Step | Work | Done when |
|---|---|---|
| 7.1 | Chalk, pastel, charcoal: as strokes in the book, on the page, on a print. The surface and the sticks are the crate `paint` (A8) | A stroke of each, by hand and from the file, is the same bits twice, natively and in wasm; on the page and in a print at true size; without pressure the speed stands in for it; the eraser lifts and leaves a stain, one undo takes the whole stroke; a stroke keeps the frame within 8 ms |
| 7.2 | Spray can and stencils: distance, tilt, speed, drips (A9) | A spray with distance, tilt and speed is the same bits twice, and time standing still counts; a stencil leaves a clean edge; on the page and in a print |
| 7.3 | Brushes with a tuft of bristles; first a check that no patent covers it (A10) | The note names what was left out for a patent (the claims on picking up paint are read one by one first); a stroke of a tuft is the same bits twice, and runs out of paint |
| 7.4 | Ink wash and coffee, then watercolour with its palette: water in paper, pigments that mix (A11, A12) | First measured: how long a page of washes takes to open on the tablet. A wash runs together, dries with a dark rim (more paint at the edge than in the middle), no paint is lost, and it dries to the same picture twice; a page of them opens as it was left |
| 7.5 | Oil, acrylic, palette knife: thickness with light on it (A13) | The light on it turns with the sun of the page; the same bits twice; the same patent note as 7.3 |
| 7.6 | Papers at true size with their edges, paper tape, grain that takes the medium (S6) | A sheet measures true in a print; each dry medium shows the grain of its paper; tape lifts and leaves a clean edge |

## 8. The project and its file

Code: `book` (format, edit). Check: `book`, `cli`, every older file in `fixtures`. Contract: [ARCHITECTURE](docs/ARCHITECTURE.md).

| Step | Work | Done when |
|---|---|---|
| 8.2 | Options of one design, side by side in one project (V455, V490): models as a list, the one in hand live, a locked one frozen, an eye shows another faint beside it (ON8) | Freeze, look, go on from an old one and come back, each one undo |
| 8.4 | The commands Option and Compare on them (X14): what differs, in the picture and in numbers: areas, volumes, parts | Two options of one house compared by hand and by call, with the same numbers |

## The code, in every round

A round leaves five numbers no higher than it found them: files over 1,000 lines, functions over 100, the share of code in them, copied lines, uses against the order of the modules. Known:

- Keep shared test helpers in one place per crate.
  The long tests walk the steel house's chapters instead of shapes of their own (V223, FH7).
- Split functions over 100 lines by responsibility when touching their code.
- Two random kernel tests (`slanting_bodies_add_up`, `turned_shapes_anywhere`) may rarely fail: `repeat.yml` finds the case, and it becomes a fixed test.
- Circles between modules (86 on 2026-12-31): none added, and those in a file that is touched go. The second lane takes the rest between its steps, in files that no open round has.

## Later (V350)

Steps that nobody builds until the owner says so. They keep their numbers and their "done when".

| Step | Work | Done when |
|---|---|---|
| 3.8 | The record, in the project's file: undo survives closing; each step with one line; one ranked search (N3.8a, b, c, f) | A file closed and opened takes its last steps back; nine of ten questions about a hundred requests answered right, each under 1,500 tokens |
| 3.10 | Ways in: the window helps to set up a local model; then, by the owner's word, other programs over MCP, a server elsewhere with one's own key, the public page to the model on one's own computer (N3.8h, i) | From a file to the first answer without a terminal; the window names who gets the drawing |
| 3.11 | A family guessed from two or three drawn sizes (R5b) | One block with values, checked as any family |
| 4.8 | A walk as a film; the sun by place, day and hour; what is near or far grows soft (CAM5 b, CAM6) | The film has the length and size asked for; the sun is within 0.2° of the tables |
| 4.9 | A picture made with AI: a scene gives its picture, depth, lines and parts to the person's own agent and takes one back, marked as such, onto a sketch | The four fit each other to a pixel |
| 5.6 | Any language, by a font of one's own that fills in what our lettering lacks (V102, D1d) | Its outlines are kept in the file; a font that forbids it is refused by name |
| 5.8 | Building files (IFC): first which ones a studio is sent most | Link two revisions. Keep units, origin, external ids and local annotations. Identify changed and removed parts |
| 6.10 | Free surfaces, only when a building needs them: a twisted panel, a smooth loft, ground over points (K6) | Each says how far it is from what it was given |
| 8.1 | A smaller file: lines worked out from the live model are made again and not saved; a frozen model is a packed part, read when opened. Research first (ON7) | The steel house with five frozen models is smaller than it is alone today, and opens as fast; one damaged part never closes the project |
| 8.3 | Phases as headings over the models, and the command Check: an agent gives the types that are clear and reports what is unidentified, missing or extra (ON9) | A model without types gets them by one request |
| 8.5 | The last commands with nothing behind them: Setback, Envelope, Floors (X14). All are built, none is taken out (V336) | Each works by hand and by call, and the list `WAITING` in `drafting/tests/drafting/table.rs` holds only what the page itself runs |

**After this plan: making things** (agreed V354 to V360). A drawing becomes a thing in the hand, checked before it is made. Recipes (3.3, 3.16) have come forward from there.

| | What one holds at its end |
|---|---|
| 1 | Chosen solids as a file for a printer, at a scale, told before what is too big, too thin or loose; one window, Make, for print, cut, screen print and the workshop's machines |
| 2 | Each piece has a name by grid, level and number, and keeps it; build-ups of walls and floors, reinforced concrete first |
| 3 | A building becomes a model to print, by a recipe |
| 4 | Reinforcement as bars; diagrams as scenes |
| 5 | Flat parts on sheets for a laser, with slots and labels; screen print, stencils, stickers |
| 6 | The work on one piece as a record without a machine in it; then one machine's file, and the tool seen moving |

## Not now

- **When a use asks:** cell patterns, the weight and strength of a material for a first check of a beam (V462, V475), packs of papers and stamps to share, a sheet of steel laid flat, triangles as a file for a printer, a freehand line turned into a smooth curve.
- **Beyond:** a download that works without a network from DXF to a dimensioned PDF, tried on clean machines; building files with issues (BCF), tried with a work preparer.
- **Not taken:** a history of features to roll back, a solver, a language of formulas, one `set` command for all, joints between bodies, a script tool.
- **A project is picked for what Ludwig can't do yet** (V197): the leaning tower for bars and spirals, a house of wood or brick for roofs and joints, a panel block for long lists of parts.
