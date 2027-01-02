# Plan

The one list of open work. A finished step leaves this file: git has its commit, and [the decisions](docs/DECISIONS.md) say why it is as it is.

## Where it stands (2027-01-02)

What Ludwig does today is on the [front page](README.md) and, command by command, in [EACH-COMMAND](docs/EACH-COMMAND.md). Villa Vergon, the owner's own house, comes with it and is what all is measured on.

**Speed comes first** (V565 to V567; [the rules and limits](docs/decisions/speed.md)). On a computer that is reached: 3D turns at 60 frames and a line holds the window for 56 ms. **On the owner's phone it is not:** the villa stands after 9.0 s and one hold lasts 1.1 s (10.8).

`crates/cli/tests/cli/odd_input.rs` feeds the program random calls and damaged files, 400,000 of them each night; what it finds comes before all else.

## How the work runs

- **Only what is decided here is built** (V338 to V340). An idea still under discussion waits for the owner, and so does a choice about the feel of a tool: bring two worked pictures or sequences, and leave the familiar one usable. What to preserve: [Product](docs/PRODUCT.md#what-to-preserve-when-improving-the-tools-v338).
- **A step** is at most three commits, each with its test before it, and can be tried by hand. A larger one is split when it begins. What only the owner can judge goes to `lab/TESTS.md` and holds no step.
- **A round** is what goes to `main` together: finished steps of one or both sessions, the full check once, one push. So a full check serves several steps (30 of them took 165 minutes on 2027-01-02). A step that is half done never holds a push.
- **Two sessions**, each in trees of its own; neither touches a file of the other's open step.
- A comment is mended at once when that takes minutes or a test stands still; else it gets its row here. What the owner says twice goes next. A basic command that fails comes before any new one (V398).
- New fields in a file are optional: an older file is written back unchanged.
- A step's number is its name. It stays when the order changes and is not given twice. In brackets: its name in older notes, or the owner's comment (V).

## The order (sharpened 2027-01-02, V565 to V619)

The core first, then what one draws with every day, then the parts of a building, then how it looks. Hours are an estimate, some 160 in all.

**First session: what one draws with**

| | Steps, in this order | What one can do after it | Hours |
|---|---|---|---|
| 1 | 7.10, 7.6, 7.9, the rest of 2.62 | Chalk, pastel and charcoal told apart at a glance; a paper chosen from its close-up; a scene keeps what it hides | 4 |
| 2 | 2.73, 2.74, 2.75, 2.76 | The values of a stroke as one table, moved by one hand in Sketch, 2D and 3D and typed by name; hardness, flow, tip and line ends on it (V624 to V628) | 20 |
| 3 | 2.68, 8.7 b, 2.56, 8.7 c, 2.67, 2.63 | A part says what it is, by a type and a number; a door in a wall by one command, and a list of the doors; one floor found and shown alone | 9 |
| 4 | 3.23, 8.8, 2.57, 2.58, 2.59, 4.25 | A solid in one call; a house taken out of a file; a whole project moved; a stair with its walls and its opening; cabinets to measure; a floor in tiles | 14 |
| 5 | 5.10, the rest of 5.7 | People, trees and signs as stamps (V513); the villa with board marks, real trees, its slope and its phases (V611) | 8 |
| 6 | 4.22, 4.20, 4.15, 4.23, 4.24, 4.21, 4.18 | Materials that are deep, made from words or a photo, aged by the weather; the rendered look; your own pictures on them (V495, V498); the site at 1:1000 | 27 |
| 7 | 8.2, 8.4 | Two options of one house side by side, and what differs in numbers | 5 |
| 8 | 2.9 with 3.7, 2.12, the rest of 3.3 | The window of settings, dark; a value with a name that one gives by hand | 9 |
| 9 | the rest of 2.8, 4.10, 4.19 | What the agent does is seen, and shown to others; the drawing on one's own phone | 5 |
| 10 | 5.1, 5.2, 5.3, 5.4, 5.12, 5.5 | Pages: views with their own look, sets to plot, pictures to trace, marks, shade | 12 |
| 11 | 3.1, 3.5, 3.6, 3.13, 3.17 | Agents, once the commands are settled: small models, a diagnosis of a project | 10 |
| 12 | 6.14, 6.15, 6.16 | Draw on a face, round one picked edge, open a part of another program; when 6.7 and 6.9 are there | 5 |

**Second session: what it stands on**

| | Steps, in this order | Why | Hours |
|---|---|---|---|
| 1 | 10.6 | The limit for memory | 1 |
| 2 | 10.8, 10.4 | **The phone opens the villa** (V575 to V581): a main bid of the project, and now its weakest place | 7 |
| 3 | 7.4, 7.7 | The sketches that come with Ludwig, each another hand and another board (V513, V611); after line 1 of the first session | 8 |
| 4 | 2.47, with 10.7 | Quicker rounds: page checks without a browser, large modules apart, fewer circles | 4 |
| 5 | 6.18, 6.7, 6.9, 6.8, 6.17, 6.11 | The kernel: many springs without a wait, parts of other programs, names that last, and the comparison kernel goes (V373) | 13 |

The public page goes up once it builds; GitHub's page checks warn (V592). 10.7 also goes along with each file that is touched.

After each of the lines 3 to 6 of the first session the villa is brought up to date with what is new, by call; before that nothing is modelled on it (V552).

## To talk about with the owner

No step waits: the second column is built unless the owner says otherwise, so that it can be changed in one place.

| Question | Unless you say otherwise | For |
|---|---|---|
| How do the window of settings and the dark windows look? | Two pictures of each before they are built | 2.9, 2.12 |
| On the villa: the roof, a garage or not, the south edge of the plot, the bay beside the steel stair, a hearth, and the sizes that still come from a reference | It stays as it is | 5.7 |
| How does Rendered look? (Paper, White, Technical and Concept are chosen: V586) | Two pictures, when its step comes | 4.15 |
| In which hand are the stamps drawn? (All four kinds are wanted, each our own drawing: V590) | Two pictures of one person, one tree and one car: as an outline and in solid black | 5.10 |
| Which of the later steps come after these? | None is begun | Later |

## 10. The core: fast, small, lasting

What loads, is worked out and is painted when (V565 to V567). Code: `sketchbook/pad`, `book/edit/recut.rs`, `solid-web`, `apps/pad`. Check: the villa, by `tools/pad-check/speed.mjs`. Every later step keeps within its limits, and says what it costs.

| Step | Work | Done when |
|---|---|---|
| 10.8 | **The villa opens on a real phone** (V575 to V581; with it all that is left of 10.2, 10.3, 10.9 and 10.12). From the address to 3D, and the longest hold on the way, on 2027-01-02: the owner's iPhone 9.0 s and 1.1 s, their tablet 4.5 s and 0.6 s, this computer 2.6 s and 0.08 s. Our check calls itself a phone and says 3 s and 0.26 s: so it is none, and its limits prove nothing there. Speed readings tells the parts of the opening now, each with what was fetched and its longest hold: one photo of the iPhone says which is the longest. Then the check is made to agree with the devices; then the longest part is shortened, one at a time. The first move into Sketch, 0.6 s on the tablet, is one of them | The check agrees with the three devices to a fifth. On the iPhone 3D stands within 5 s, 3 s at the second visit, and no hold is over 200 ms; going into Sketch holds the tablet under 100 ms. On this computer every goal in `speed.mjs` is its limit |
| 10.4 | **Heavy work off the hand's thread:** the solids in a worker of their own, a trial, once 10.8 has shown how much of a phone's hold is theirs (on this computer a cut is a third of one). It stays only if the numbers win on all three devices, and if the page still works where there is none | The trial's numbers before and after; then a union that takes a second leaves every frame at 17 ms |
| 10.6 | **Memory** (finding 25). Measured in a release build, the villa with a window, 2027-01-02: 44 MB without an agent, 141 once one has read, 382 at most after many changes (481 before the lighter file), and it falls again. Left: what the rest is, then a limit | The number stands in the check of the limits, and an hour of work does not raise it |
| 10.7 | **The large modules by what they answer for.** Over 40 KB or 1,000 lines on 2027-01-02: `solid-web`'s `host.rs` and its tests, `engine`'s `solids.rs`, the page's `solid.js`, `in_space.rs` of `drafting`'s tests; next to it `pad/mod.rs`. Seven functions over 100 lines, and 128 circles between modules, 88 of them in `book` | None of these files or functions over its size; fewer circles than before the round, none of them new |

## 2. Hand aids and windows

Code: `plane/src/snap.rs`, `sketchbook` (tool, instrument, pad), `apps/pad`. Check: `sketchbook`, `drafting`, the whole page check. Contract: [SKETCHBOOK](docs/SKETCHBOOK.md), [COMMAND-LINE](docs/COMMAND-LINE.md).

| Step | Work | Done when |
|---|---|---|
| 2.9 | Settings, what is left: the window made from the table, with search, groups and what was changed (V259, V260, DS12). How it looks is the owner's | No kept value without a row; an agent never changes its own limits, keys or models |
| 2.56 | **A door in a wall** (V539): the wall picked, a point on it, width and height. It makes the opening, the leaf and, in plan, its swing, and they go along when the wall moves | By hand and by call, in a wall that stands in several places too; the plan shows the swing, the quantities the opening |
| 2.57 | **Move everything** (V524, notes 81 and 82): the whole project by a vector, or a point of it to 0,0,0, with cuts, drawings, sketches and kept views | The house of 4 x 4 moved by one call and one Undo; every distance in it is as before, and a sketch lies over the model where it lay |
| 2.58 | **A stair with what belongs to it** (V539): the opening in the floor over it, and walls along it, round a corner too. The stair itself turns already | The stair of the house of 4 x 4 by two calls; clear height told |
| 2.59 | **Cabinets and furniture to measure** (V539): cabinet, wardrobe, shelf, bed, table, as solids with sizes one changes later. The flat ones are 5.10 | The rooms of the house of 4 x 4 furnished by one call for each piece; a changed width keeps the thickness of the boards |
| 2.62 | **Hidden is hidden in all standing views** (V555, V556), and a drawing of one's own keeps what it hides to itself. Built: one core for hide, lock, isolate, invert and bring back, of things and of layers (`book/src/off.rs`), and each drawing's own list. Left: a placed view and a scene keep things too, not layers alone; in the window of layers turn about, and walk from one to the next | A wall hidden in a scene is back in the next one and hidden again on return, also after save and reopen; each one undo, by hand and by call |
| 2.63 | **The group Type in the window at the pointer** (V557). The window stands in groups: Show, Layer and Together, always in one order, then Choose by and Delete, and Properties at the bottom; a key that does nothing now is grey, and a group with nothing for what is chosen is left out. Type is the one still to come, with 8.7 and 2.56: which it is, another one, choose all of it | Over a wall of a type the window names it, gives it another and chooses all of it, on a drawing and in 3D |
| 2.67 | **By floor** (finding 22): a list, Choose by, and what a view shows take a level as they take a layer | The villa's upper floor alone in 3D and in a list by two clicks or one call, and no layer made for it |
| 2.68 | **Each place its own cut** (finding 21): a cut counts in the first place of a part that stands in several, and is repeated in all; one may belong to one place alone | One of four equal walls gets a hole, by hand and by call; the other three keep their volume |
| 2.72 | **Cut, copy, paste** (V621), with 8.8: what is chosen, as a small project on the clipboard of the system; it hangs at the pointer, Enter puts it in place; in the window at the pointer and by Ctrl C, X, V | A stair copied from one project into another, in 2D and in 3D, by hand and by call |
| 2.73 | **The painter's keys** (V624): the size drag with the right button too, Alt and a click take a colour, Shift and a click draw straight from the last end, two digits make one percent, Alt and digits steady the hand, comma and point go through the tools, Caps Lock gives a fine cross; one setting turns them off | Each in a test and on the page; the drafting keys in 2D and 3D are as they were |
| 2.74 | **The values of a stroke, one table** (V627, V628): a value is one row with its name, unit, range and first; keys, drag, typed word, window, file, call and tests read the row, and a tool lists the rows it reads. The same drag and the same words move the numbers of a command in 2D and 3D: a brush's size, a fillet's radius, a depth | No value has code of its own outside its row and the paint that reads it; one test walks every tool and value; old files look the same bit for bit |
| 2.75 | **Hardness and the tip** (V626, V627): how soft the edge is, each tool by its own matter: a spray can's distance, a stick's wear, how wet a paper is; roundness, angle, flow, spacing, scatter; what pressure, speed, tilt and chance do to them | Low and high of each give another picture; a drawn stroke takes a new value; a frame stays under 8 ms on the phone |
| 2.76 | **Lines as an illustrator has them** (V627): caps, corners and the limit of a point, the side of a closed line, where dashes start, ends with arrows, a width that changes along the line | Each on a line, in print, PDF and DXF where that format knows it |
| 2.12 | Dark, by one switch in the settings: light, dark, or as the computer has it. Windows, 3D and the screen of every drawing turn dark together; what is printed or saved as a file stays as it is (V383). With 2.9 | One press turns all of it, both ways; a PDF is the same byte for byte |
| 2.8 | One sees what the agent does: its proposal in 3D too; what it reads lights up; its last steps are a list; it points at things; after a step everyone hears the same short record. With it the command Ask (N3.7g, N3.7h, OC17) | A person asks, sees and answers in one place; no module keeps a list of changes of its own |
| 2.47 | One way to test the page, first step (V453). A table of every command by view and by way of asking; then about ten page checks become scripts in one format, most run on the session itself without a browser. A part that takes three times its last time counts as red. An old check goes when its new one was seen red on a fault put in on purpose. It ends there if the new ones catch less, or if more than two of the ten need code of their own | The time of the ten before and after, shown to the owner. Only after their word: the other page checks, running only what a change can affect, and their test cards played by the machine first |

## 3. Agents

Code: `agent`, `mcp`, `llm`, `cli/src/draft`. Check: those crates and `fixtures/mcp`, then the bench with a local model. No page is built. Contract: [AGENT](docs/AGENT.md).

| Step | Work | Done when |
|---|---|---|
| 3.3 | **Recipes, first part: by hand and by example** (V463, V475, V489). By call and by hand they are kept, listed and run, and by call a value is shown by example. Left: by hand, Ludwig offers the numbers in it, and those that shall change get a name and a range (V314), once the owner has chosen how from two pictures | A bay of the villa, picked and kept, gives the same bits by hand and by call; a small model runs what a strong one saved |
| 3.7 | An installed Ludwig fits its user: recipes, key sets and defaults as data, never code, by hand or by an agent's proposal (V295). With 2.9 | One file takes it to another computer |
| 3.1 | One table, two sizes. Small, for a local model: few tools, one thing a step, commands found by a word, sheet and revision remembered. Full, for a strong one: many rows a step, wide answers, pictures. The host chooses (V312) | Over five rounds of the bench's twelve jobs a local model does more than the 18 of 60 of 2026-12-27; a strong one needs fewer calls for the small house; tried with two programs at once |
| 3.5 | Our own loop minds small models: a thought without end is cut short, the request's words choose the commands, time by the computer, quick or thorough by a key. Solids told in words, how they stand to each other: branch `relations` (OC11c, OC11g) | Over five rounds of the bench 4B, 9B and 12B models are each right more often than on 2026-12-24 |
| 3.6 | Diagnosis: an agent goes through a project, or through Ludwig, in named steps and lists what is wrong and where, each shown by a measure (V295) | A fault put in on purpose is on the list, and nothing that is not one |
| 3.23 | **What slows an agent on a large file** (note 97): a call that draws takes no longer because the file is large (now 2.3 to 2.7 s in one of 37 MB); an outline and its solid in one call; Undo says what it took back and takes a count | On a copy of the 4 x 4 house a line and a solid each in under 0.3 s, measured before and after; an outline with its solid is one call and one undo |
| 3.13 | "Back to before this" and "Undo only this" by call, so an early step goes and the later ones stay; an agent proposes a rule for the project (N3.8d, e, g) | The talk is never cut; a rule needs the person's yes |
| 3.17 | Recipes that come with Ludwig, and recipes within recipes; the chapters of the house that comes with Ludwig then are the worked examples | Each that comes with Ludwig is run by a test |

## 4. The 3D picture

Code: `engine` (view, trip, sight), `solid-web`, `apps/pad` (solid, brush3d, picture3d, viewkey). Check: `engine`, the page's 3D parts, the time of a frame.

| Step | Work | Done when |
|---|---|---|
| 4.15 | Rendered, from White without edges (V586), for 3D, elevations and sections: materials with a texture on the face (V473: concrete, dark and rough), a sun with a soft edge, shade where things touch, glass, and edges that catch the light with no geometry for it (V498). Quick while it turns, finer at rest. Two pictures first | A turn and a rest differ by less than 1 of 255 in the mean; a frame within 8 ms |
| 4.20 | **Synthetic materials** (V495): a recipe of matter in `crates/material`, and no stack of pictures. For a point in space it gives colour, height, gloss and pores together; so a cut shows what is inside (stones in concrete, end grain in timber), nothing repeats, and it stays sharp near by. It knows where it is: board marks on the grid, rust that runs down. At most six named numbers each. Built: the recipe of concrete, its face and its inside, native and for the page (under 1 ms a frame); the owner chose the one with board marks (V610). Then timber and corten, two pictures each. Seen on solids with 4.15 | The same bits native and in the page; a box cut in two shows one stone on both faces; the three materials on the villa within 8 ms while it turns; no picture in the file |
| 4.21 | **Own pictures for a material** (V495), by channel: colour, see-through in black and white, bump, displacement, gloss, metal, and a picture that says which material lies where; each at its true size. They lie in the project once, and a synthetic material can take one as its colour | Each channel by hand and by call, on a wall of known size: what is measured in the picture is right to a pixel; an older file is written back unchanged; one without its picture opens, and says so |
| 4.22 | **The Materials window as an editor** (V498). Done: a picture of each, a ball, cube or slab, that follows a slider; Copy; one put wherever another is. Left: the picture on the solid that is picked; few settings in front (colour, gloss, metal, clear, the named sizes of its recipe in mm), the rest behind More; given to one face; a library of one's own | Each by hand and by call, as one step to undo; a face keeps its material when the solid is moved or cut; the picture and the solid show the same |
| 4.23 | **An agent makes a material from words or a photo** (V498): it sets the recipe's numbers by the row `material`, gets a picture of the result beside the photo, mends it up to three times and offers three to tap. It writes no program. After 4.20 and 4.22 | In the bench: ten materials by words and five by photo, each call valid, one Undo takes each back; the owner says which are right |
| 4.24 | **Age** (V498), one slider for a project or a material: rust that runs onto what is below it, dirt under sills, moss where it stays wet. It follows from the exact solids: what rain reaches, height, slope, what stands above. A look only: no measure, section or quantity knows it | On the villa: under the roof it stays clean, below the steel it runs; at 0 the picture is as before to the bit; a frame within 8 ms. Two pictures for the owner |
| 4.25 | **Laid to measure** (V461, V475, V498): tiles, boards and bricks with their size, joint and a start on the grid; the same lines in 3D, in plan and in section, and a count that tells the cut pieces | A floor of a known size: pieces, cut pieces and joints agree with the formula; by hand and by call |
| 4.18 | Urban (1:5000 to 1:500): buildings as black or grey shapes, plots, streets, height by tone. Topographic (1:5000 to 1:250): height lines with each fifth stronger, spot heights, slope, trees as signs (V452) | One site in both looks, on a page |
| 4.10 | The drawing shown to others in a clean window; a link that plays in a view (OC16 b, c) | The window follows the drawing; the link plays in a page that holds nothing else |
| 4.19 | The drawing on one's own phone, in the same network, by a code on the screen; off until it is switched on (V491; agreed, V611) | A phone without the code sees nothing, nor does one with the code of yesterday; it shows and never writes |

## 5. Drawings, pages and files

Code: `book` (page, pdf, dxf, format), `drafting`, `material`. Check: `book`, `drafting`, `tools/page-check.mjs`.

| Step | Work | Done when |
|---|---|---|
| 5.1 | A page is a flat assembly of views (V425, V426). They are placed live and to scale already; each gets a look of the one list, line weights and what else is set for it of its own; a standard sheet brings size, scale, title block and the look that suits the scale, and what is written beside it stays bound to the model. Match between drawings; a part coloured by any fact of it (ON4, VC3) | Five details on one overview, each still whole in its own drawing, all following one change |
| 5.2 | A window for plotting, with sets of drawings that have a name (O4, V182), and the settings of an image for each set | A set is chosen and kept in the project; the receipts of two issues are compared, and what changed is named by page and part. All pages go out as one checked file already |
| 5.3 | Pictures and PDF pages from files, under a sketch or a drawing, scaled by two points and their true distance (O1) | A site plan dropped in, scaled and traced |
| 5.4 | Marks: the scale bar on a page, north, revision cloud, arrows bound to what they point at (S7, V285) | Each follows its thing and leaves in SVG, PDF and DXF |
| 5.5 | Shade in elevations, a scene on a page, joints and courses in true size (V291) | An eave of 1 m throws 10 mm at 1:100; lines stay lines |
| 5.10 | **Stamps** (V513, V590): people, trees, plants, cars, bicycles, furniture and signs, drawn by us from scratch, nothing of others, as lines and faces, in true size, for every flat drawing and for Sketch. A stamp is a block, and does what blocks do. (a) The command Stamp: pick one from small pictures, click, and it stands on the level or line under it; a run of trees differs a little, the same each time. (b) Each has its views, from above, front and side, and a simple and a fine drawing, by the scale of the view. (c) It follows the look of the view: outline, white, solid black, or the pen in hand; signs such as north keep their size on paper. (d) What is picked becomes a stamp of one's own. About thirty to begin with | One street at 1:200 and one room at 1:50, by hand and by call, in each flat look: nobody floats, nobody has another size than they should; the page's first load is no slower |
| 5.12 | **The sun's shade as exact outlines**, a trial: on flat faces, cut by the booleans of regions we have, once for a model and a sun. Then it is sharp at every size, costs a frame nothing and goes into elevations (5.5) and PDF. Trees and curved faces keep the map | The villa's shade in under 200 ms in the page, and the same as the map's to 1 px; else it is dropped, with its numbers |
| 5.7 | The houses that come with Ludwig: the owner's own designs (V526). Villa Vergon is in (V549). Left: board marks on all its cast walls (V611); its recipes and the steps it was made with, to play; its phases as the owner works: first sketches made clean, massing and concept models with sketches of their own and less detail, then the design (V611); real trees (5.10) and its slope (Site); then, later, a concrete one (V175, V193, V373) | It is built before one's eyes from the list; each of those things is in it, by a test |

## 6. The engine

Code: `kernel`, `geometry`, `math`, `plane`. Check: native and wasm, and the comparison kernel; no page. Contract: [KERNEL](docs/KERNEL.md). A step writes its exact invariants first: order and reversal equal to the bit, Euler's count, volumes in closed form.

| Step | Work | Done when |
|---|---|---|
| 6.18 | One limit for all the views of a project together; the one in sight comes first already. Each may take some 5 s (`seen::MOST`) and a project has nine. Lines count against the limit, faces that rise do not | Sixteen springs in a row (`odd/sixteen-springs.json`, 7 s on 2027-01-01, 19 before): the view in hand in under 1 s, the others follow |
| 6.11 | The fitted edge where it is still missing: a ramp between two paths that widens on a turn, and a bar beside a ball's middle (B4, B5, OC15h c). Unequal pipes, a bar through a cone and a cone cut at any slant are built | A ramp widens round a corner; no gap wider than the bound it tells |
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
| 7.4 | How long a page of washes takes to open on the tablet; the washes themselves are in (A11, A12) | A number from the tablet, and a page of them opens as it was left |
| 7.6 | **The papers are the rougher of each pair** (V610): smooth, watercolour, brown and grey card, blueprint. Then a test that a sheet measures true in a print | The five chosen are the papers of Ludwig; a sheet measures true in a print |
| 7.7 | **A project of sketches that comes with Ludwig** (V513, V611), to show what Sketch can do; all by Ludwig's own tools, each sheet another hand and another board. Villa Vergon, a street, a still life, figures and trees; a composition in neon light, an aeroplane as a blueprint, a portrait in coffee, street art with stencils, one with spray, the parts of a toy car for a laser. Its drawings and its model hold abstract shapes only, to trace some of them. First three as pictures for the owner | Each opens as it was left and prints as it shows; what is traced can be switched off; the file stays under a size set before it is drawn |
| 7.9 | **A paper is chosen from its close-up** (V609): each as a card with the sheet at six times its size, a pen line, a stick and a wash on it, its name and a line on what it is good for; a tracing paper shows what lies under it | The five papers are told apart without their names; the window opens in under 100 ms on a phone |
| 7.10 | **Chalk, pastel and charcoal, each by its own stroke** (V610): streaks along the stroke, how it covers by pressure, its edge, its grain and its relief, and no more only a denser dust | The three are named right in black and white at true size; a frame stays under 8 ms on a phone |

## 8. The project and its file

Code: `book` (format, edit). Check: `book`, `cli`, every older file in `fixtures`. Contract: [ARCHITECTURE](docs/ARCHITECTURE.md).

| Step | Work | Done when |
|---|---|---|
| 8.2 | Options of one design, side by side in one project (V455, V490): models as a list, the one in hand live, a locked one frozen, an eye shows another faint beside it (ON8) | Freeze, look, go on from an old one and come back, each one undo |
| 8.4 | The commands Option and Compare on them (X14): what differs, in the picture and in numbers: areas, volumes, parts | Two options of one house compared by hand and by call, with the same numbers |
| 8.7 | **What a part is** (findings 17 to 19), in two more rounds, as the file changes; the new roles are in. (b) Types for stairs, doors, windows, railings and furniture, and a wall's type without its height. (c) Numbers by a rule: letters, by level or through all, in reading order; given ones stay | No part of the villa is without a role that fits; its doors are numbered by one call and listed with their sizes; an older file is written back unchanged |
| 8.8 | **A selection as a file** (finding 5): what is picked, or on chosen layers, saved as a project of its own with what belongs to it | The villa's stair alone in a new file: it opens, stands where it stood, and holds nothing else |

## The code, in every round

A round leaves five numbers no higher than it found them: files over 1,000 lines, functions over 100, the share of code in them, copied lines, uses against the order of the modules. Known:

- Keep shared test helpers in one place per crate.
- Split functions over 100 lines by responsibility when touching their code.
- Two random kernel tests (`slanting_bodies_add_up`, `turned_shapes_anywhere`) may rarely fail: `repeat.yml` finds the case, and it becomes a fixed test.
- Circles between modules grow each day (92, 111, 128 on 2027-01-02; `agora health` names them): none is added, and those in a file that is touched go. The rest is 10.7.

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
| 8.1 | Frozen models as packed parts, read when opened (ON7); lines that are worked out are left out already | The villa with five frozen models is smaller than it is alone today, and opens as fast; one damaged part never closes the project |
| 8.3 | Phases as headings over the models, and the command Check: an agent gives the types that are clear and reports what is unidentified, missing or extra (ON9) | A model without types gets them by one request |
| 8.5 | The last commands with nothing behind them: Setback, Envelope, Floors (X14). All are built, none is taken out (V336) | Each works by hand and by call, and the list `WAITING` in `drafting/tests/drafting/table.rs` holds only what the page itself runs |

**After this plan: making things** (agreed V354 to V360). A drawing becomes a thing in the hand, checked before it is made, in this order: solids as a file for a
printer, and one window, Make; a name for each piece that it keeps, and build-ups of walls and floors; a building as a model to print, by a recipe; reinforcement as
bars, diagrams as scenes; flat parts for a laser, screen print, stencils; the work on one piece as a record, then one machine's file.

## Not now

- **When a use asks:** cell patterns, the weight and strength of a material for a first check of a beam (V462, V475), packs of papers and stamps to share, a sheet of steel laid flat, triangles as a file for a printer, a freehand line turned into a smooth curve.
- **Beyond:** a download that works without a network from DXF to a dimensioned PDF, tried on clean machines; building files with issues (BCF), tried with a work preparer.
- **Not taken:** a history of features to roll back, a solver, a language of formulas, one `set` command for all, joints between bodies, a script tool.
- **A project is picked for what Ludwig can't do yet** (V197): the leaning tower for bars and spirals, a house of wood or brick for roofs and joints, a panel block for long lists of parts.
