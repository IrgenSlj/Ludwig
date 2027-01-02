# Plan

The one list of open work. A finished step leaves this file: git has its commit, and [the decisions](docs/DECISIONS.md) say why it is as it is.

## Where it stands (2027-01-02)

- **Sketch:** pens, pencils, markers and instruments on paper, over a drawing or over the model; chalk, pastel, charcoal, tape and stencils, spray, washes, watercolour, ink brushes, oil, acrylic and the palette knife.
- **2D:** exact lines, arcs, ellipses and smooth curves, snapped, cut, dimensioned, hatched, placed on pages; SVG, PDF and DXF out, DXF in.
- **3D:** solids drawn up, turned, swept, joined, cut, hollowed, rounded, scaled and stretched by our own kernel; plans, sections and elevations of them; STEP out.
- **One model:** elevations, sections, perspective and axonometric show the same model live; a command works in the view in hand, and what is picked is picked in all of them.
- **Its picture:** materials, light, shadows; kept views as cameras, scenes and walks.
- **Agents:** the same checked commands over MCP, in a saved file or in the open window, where a step waits for a yes.

Villa Vergon, the owner's own house, comes with it. What each finished step left behind stands in the documents, which were read against them on 2027-01-01 (V488).

**Speed comes first now** (V565 to V567; [the rules and limits](docs/decisions/speed.md)). On the villa 3D turns and a plan moves at the screen's 60 frames, its largest plan opens in 182 ms, and a line holds the window for 56. Its solids are all checked after 2 s, where it was 5; the goal is 1.5.

Check Rust, advice and site publication separately at the pushed commit. A failed publish leaves the older site. `crates/cli/tests/cli/odd_input.rs` feeds the program random calls and damaged files, 400,000 of them each night; what it finds comes before all else.

## Scope (V338 to V340, V346)

Proceed with decided plan items only. Ideas still under discussion wait for the owner. Preserve the command and interaction contracts
in [Product](docs/PRODUCT.md#what-to-preserve-when-improving-the-tools-v338). A choice about the feel of a tool
belongs to the owner. Bring a worked comparison, leaving familiar sequences usable.

## How the work runs

**A group is work that shares code and checks**, not a subject. It runs in rounds of one to three hours (V459):

1. What its steps share comes first, as one commit. Then one small commit each, its test before it, and `tools/check.sh code` once before it.
2. A step is at most three commits. A larger one is split into rows when its round begins, so that each part can be tried by hand.
   What only the owner can judge goes to `lab/TESTS.md` and holds no step.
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

## The order (sharpened 2027-01-02, V565 to V569)

The core first, then what one draws with every day, then the parts of a building, then how it looks. Hours are an estimate: half an hour for a
small step, two to three for a large one.

**First lane**

| | Steps, in this order | What one can do after it | Hours |
|---|---|---|---|
| 1 | 10.8, 10.9, 10.2, 10.3, 10.5, 10.4, 10.6, 10.7 | The villa opens at once, on a phone too, and nothing one does in it waits; a file under 1 MB | 24 |
| 2 | the rest of 2.62, 2.63, 2.64, 2.60 | What is hidden is hidden in all standing views; the window at the pointer has hide, lock, layer, group, block, type and properties in groups; names known from a drafting program or a modeller work; sketches, drawings, layers and scenes lie in folders | 13 |
| 3 | 5.11, 7.8, 2.65, 2.66 | Small faults found on the villa are gone: a page that gives no PDF, a sketch without what it lies on, a floor plan by call, a name without end | 4 |
| 4 | 8.7, 2.56, 2.67, 2.68 | A part says what it is, by a type and a number; a door in a wall by one command, and a list of the doors; what is on one floor is found and shown alone | 9 |
| 5 | 3.23, 8.8, 2.57, 2.58, 2.59, 4.25 | A solid in one call; a house taken out of a file; a whole project moved; a stair with its walls and its opening; cabinets to measure; a floor in tiles | 14 |
| 6 | 5.10, the rest of 5.7 | People, trees and signs as stamps (V513); the villa with real trees, its slope, its recipes and the steps it was made with | 6 |
| 7 | 4.13, 4.14, 4.22, 4.20, 4.15, 4.23, 4.24, 4.21, 4.18 | Each look chosen from two pictures (V452); then materials that are deep, made from words or a photo, aged by the weather; your own pictures on them (V495, V498); the site at 1:1000 | 27 |
| 8 | 8.2, 8.4 | Two options of one house side by side, and what differs in numbers | 5 |
| 9 | 2.9 with 3.7, 2.12, the rest of 3.3 | The window of settings, dark; a value with a name that one gives by hand | 9 |
| 10 | the rest of 2.8, 4.10, 4.19 | What the agent does is seen, and shown to others | 5 |
| 11 | 5.1, 5.2, 5.3, 5.4, 5.5 | Pages: views with their own look, sets to plot, pictures to trace, marks, shade | 12 |
| 12 | 3.1, 3.5, 3.6, 3.13, 3.17 | Agents, once the commands are settled: small models, a diagnosis of a project | 10 |
| 13 | 6.14, 6.15, 6.16 | Draw on a face, round one picked edge, open a part of another program; when the second lane has them ready | 5 |

After each of the lines 2 to 7 the villa is brought up to date with what is new, by call; before that nothing is modelled on it (V552).

**Second lane**

| | Steps, in this order | Why | Hours |
|---|---|---|---|
| 1 | 7.6, 7.4 | **All that is left of Sketch** (V496): papers that measure true in a print; how long a page of washes takes to open on the tablet | 5 |
| 2 | 7.7 | A project of sketches that comes with Ludwig and shows what Sketch can do (V513); once 7.6 and 7.4 are done | 6 |
| 3 | 2.47, with 10.7 | It makes every later round quicker. While it is open, the first lane puts new checks in files of their own | 4 |
| 4 | 6.18, 6.17 | Many springs or ramps drawn without a wait; beams that cross | 5 |
| 5 | 6.11, 6.7, 6.9, 6.8 | The hard part of the kernel (V373); 6.11 is half built | 12 |

## To talk about with the owner

What the plan leaves open. No step waits: what stands in the second column is built unless the owner says otherwise, and it is made so that it can be changed in one place.

| Question | Unless you say otherwise | For |
|---|---|---|
| How do the window of settings and the dark windows look? | Two pictures of each before they are built | 2.9, 2.12 |
| How do Paper, White, Technical, Concept and Rendered look? | Two pictures of each, when its step comes | 4.13 to 4.15 |
| On the villa: concrete smooth or with board marks and where, the roof, a garage or not, the south edge of the plot, the bay beside the steel stair, a hearth, and the sizes that still come from a reference | It stays as it is | 5.7 |
| May this computer show a drawing to your phone, over your own network? | Off until you switch it on | 4.10 |
| How do the papers, and each new medium, look? | Two pictures of each, and a card to try it by hand | 7.6 |
| Which stamps come first, and in which hand are they drawn? | Two pictures of one person, one tree and one car: as an outline and in solid black | 5.10 |
| What do the sketches that come with Ludwig show? | The 4 x 4 house, a street, a tree, a still life and a figure; three sheets to choose from first | 7.7 |
| Which of the later steps come after these? | None is begun | Later |

## 10. The core: fast, small, lasting

What loads, is worked out and is painted when (V565 to V567). Code: `sketchbook/pad`, `book/edit/recut.rs`, `solid-web`, `apps/pad`. Check: the villa, by `tools/pad-check/speed.mjs`. Every later step keeps within its limits, and says what it costs.

| Step | Work | Done when |
|---|---|---|
| 10.2 | **What is in sight first** (finding 1, with 6.18): 3D and the open views at once, in slices under 50 ms; the other drawings when asked for (10.8). What is for a passed revision is dropped | The villa stands in 3D in under 1.5 s; a page or an export waits for what it needs and never holds an old cut |
| 10.8 | **A phone first** (V575 to V581). A drawing is cut when a window, page, export or call asks. The sun's map is as fine as the view (64 MB now). A still picture is refined by the fewest paintings one cannot tell from 64 (101 million triangles after a turn now) | Phone's screen, half this speed: stands in 3 s, no hold over 100 ms, all memory under 250 MB, 15 million triangles after a turn, none at rest, in the check; then the owner's phone |
| 10.9 | **First what the first look needs:** files, analysis and paint when used, all scripts asked for at once, a second visit from the browser's store, without a net too | The villa stands after 2,500 KiB packed (3,722 now), in the check |
| 10.3 | **Only what changed travels.** A changed solid still sends the whole model as text, which is read anew. It becomes the changed records with their sign, and all of it where the two disagree | A wall of the villa moved with four views open holds the window under 50 ms, in the check of the limits; after a thousand random changes the solids are the same bits as from the whole book |
| 10.4 | **Heavy work off the hand's thread:** the solids in a worker of their own, a trial first. It stays only if the numbers win on this computer, on the tablet and on the phone, and if the page still works where there is none | The trial's numbers before and after; then a union that takes a second leaves every frame at 17 ms |
| 10.5 | **Light saving** (findings 2, 3 and 8): lines worked out from the model are not saved, keys of order stay short, the text in the zip is packed (changes O11), and a change is saved as a change, the whole file at rest. Its round stands alone | The villa saved from a window is under 1 MB and not 10; a program killed while it saves loses nothing that was said to be saved; an older file is written back unchanged |
| 10.6 | **Memory** (finding 25): the program with the villa open held 450 MB in a build for testing. Measured in a release build with a window, at the start and after an hour of work, then a limit | The number stands in the check of the limits, and an hour of work does not raise it |
| 10.7 | **The large modules by what they answer for:** the session's `pad/mod.rs`, the 3D `host.rs` and its tests, `in_space.rs`; fewer circles between modules | No file over 1,000 lines in what this group touched, and the five numbers lower than before it |

## 2. Hand aids and windows

Code: `plane/src/snap.rs`, `sketchbook` (tool, instrument, pad), `apps/pad`. Check: `sketchbook`, `drafting`, the whole page check. Contract: [SKETCHBOOK](docs/SKETCHBOOK.md), [COMMAND-LINE](docs/COMMAND-LINE.md).

| Step | Work | Done when |
|---|---|---|
| 2.9 | Settings, what is left: the window made from the table, with search, groups and what was changed (V259, V260, DS12). How it looks is the owner's | No kept value without a row; an agent never changes its own limits, keys or models |
| 2.56 | **A door in a wall** (V539): the wall picked, a point on it, width and height. It makes the opening, the leaf and, in plan, its swing, and they go along when the wall moves | By hand and by call, in a wall that stands in several places too; the plan shows the swing, the quantities the opening |
| 2.57 | **Move everything** (V524, notes 81 and 82): the whole project by a vector, or a point of it to 0,0,0, with cuts, drawings, sketches and kept views | The house of 4 x 4 moved by one call and one Undo; every distance in it is as before, and a sketch lies over the model where it lay |
| 2.58 | **A stair with what belongs to it** (V539): the opening in the floor over it, and walls along it, round a corner too. The stair itself turns already | The stair of the house of 4 x 4 by two calls; clear height told |
| 2.59 | **Cabinets and furniture to measure** (V539): cabinet, wardrobe, shelf, bed, table, as solids with sizes one changes later. The flat ones are 5.10 | The rooms of the house of 4 x 4 furnished by one call for each piece; a changed width keeps the thickness of the boards |
| 2.60 | **Folders in the lists** (V545): of sketches, drawings, layers and scenes, one way for all. New folder takes what is picked; a row is dragged into one or out of it; it is renamed in place, folded, and its eye and lock act on all in it. Remove takes the folder alone, and what was in it stays; deleting that too is a choice of its own, and asks. Of layers the systems are it already (Structure, Facade), so no second kind beside them: the tabs and the folders are one list. Saved as a name on each drawing, as a system is on a layer. By call the same: a field of the commands that set up a drawing or a layer | Ten sketches in two folders, one renamed, hidden at once and removed, each step one undo; an older file is written back unchanged; an agent does the same by call |
| 2.62 | **Hidden is hidden in all standing views** (V555, V556): a layer or a thing that is hidden is hidden in 3D and in every plan and elevation that each project has. A drawing of one's own (a section, a detail, a page, a placed view) keeps what it hides to itself: it begins as the model looks when it is made, and hiding in one does not reach the other. A scene keeps what it left out. The title says which of the two holds. Turns round what the decision "the eye hides in the drawing in hand" chose, for the reason it names itself. **One core for hide, lock, isolate, invert and bring back**, of things and of layers: the mark lies on the thing and says whether a hand set it or isolating, and how deep, so undo, save and isolating twice lose nothing. New for things: hide, lock, others hidden, others locked, invert either, show or unlock some or all; for layers: unlock by picking, invert, walk from one to the next. In four parts: the core with the layer commands on it (built: `book/src/off.rs`), things, where it holds, the window. Before 2.60, whose folders use it | A layer hidden in 3D is gone in the eight standing views and still there in a section made before; hidden in that section, 3D still shows it; the same for one wall, by hand and by call, each one undo. Isolate twice and go back one at a time; what was hidden before stays hidden; the same after undo, and after save and reopen; a locked thing is snapped to and not changed, and isolating hides it too |
| 2.63 | **The window at the pointer, in groups** (V557): the wheel clicked, or two fingers tapped, over what is chosen shows the commands in groups that always stand in one order: Show (hide, lock, others hidden or locked, show or unlock all), Layer (put on, work on, hide, lock, alone, show all), Together (group, ungroup, block, unblock, open the block), Type (which it is, another one, choose all of it), then Choose by and Delete, and Properties at the bottom. A group that has nothing for what is chosen is left out; inside a group a key that does nothing now is grey, so none moves. The usual and the latest commands stay above and below with nothing chosen, and there Show has what brings things back. The groups are one list beside the modes, read by the page and by the tests; the keys are those of 2.62 and no second code | Over a wall, a line, a block and three things together, on a drawing and in 3D, each key shown does what its command does; a hidden thing is brought back from the window with nothing chosen; on the phone the whole window is on the screen and each key is wide enough for a finger |
| 2.64 | **Both worlds' names work** (V560): a person who knows a drafting program or a modeller types the name they know, whole, and the right command starts in the right way: each name leads to one command and one of its options, so there is one code behind two names. A new letter never takes one that is standard in drafting; where a letter of ours means something else than there, the list says so, and it goes back to the standard unless the owner chose ours. Part of 2.62 for its own names | One table of the usual names of both, each with what must start; a test runs every row in 2D and in 3D, and a new command that takes a standard letter fails it |
| 2.65 | **A floor plan by call** of a plan that holds only the outlines of solids (finding 26): refused now with "cut over a plan, open the one the parts are drawn on" | The villa's floor plan is made anew by one call, and its refusal, where there is a reason, names the way on |
| 2.66 | **A longest name.** One of thousands of letters fills the list of sheets, and an agent is refused it from then on | A name past the limit is refused with the limit said, by hand and by call; an older file with one still opens |
| 2.67 | **By floor** (finding 22): a list, Choose by, and what a view shows take a level as they take a layer | The villa's upper floor alone in 3D and in a list by two clicks or one call, and no layer made for it |
| 2.68 | **Each place its own cut** (finding 21): a cut counts in the first place of a part that stands in several, and is repeated in all; one may belong to one place alone | One of four equal walls gets a hole, by hand and by call; the other three keep their volume |
| 2.12 | Dark, by one switch in the settings: light, dark, or as the computer has it. Windows, 3D and the screen of every drawing turn dark together; what is printed or saved as a file stays as it is (V383). With 2.9 | One press turns all of it, both ways; a PDF is the same byte for byte |
| 2.8 | One sees what the agent does: its proposal in 3D too; what it reads lights up; its last steps are a list; it points at things; after a step everyone hears the same short record. With it the command Ask (N3.7g, N3.7h, OC17) | A person asks, sees and answers in one place; no module keeps a list of changes of its own |
| 2.47 | One way to test the page, first step (V453). A table of every command by view and by way of asking; then about ten page checks become scripts in one format. Most run without a browser, on the session itself; two or three also in the page, for what only a page shows. The note is `one-test-system` in the research folder. A part that takes three times its last time counts as red. An old check goes when its new one was seen red on a fault put in on purpose. It ends there if the new ones catch less, or if more than two of the ten need code of their own | The time of the ten before and after, shown to the owner. Only after their word: the other page checks, running only what a change can affect, and their test cards played by the machine first |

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
| 4.13 | Paper and White: the light from above, the shade in corners, clear glass and the outline are built. Left: the owner's choice from the two pictures of each, which are Paper in solid colours or with a quiet texture, by a switch, and White with thin edges or without | The chosen pictures stand as tests (`from-above.mjs`); a frame stays within 8 ms here |
| 4.14 | Technical (1:50 to 1:1) and Concept (1:250 to 1:50): both are looks a page prints in, with their hatches, widths and colours. Left: the owner's choice from the two pictures of each (hatches black or coloured; cut parts black or dark grey), simple dimensions in Concept, and hatch lines as close at each scale | One section in both looks, on a page and as PDF: the widths are right in the file; the print itself is judged by eye, in `lab/TESTS.md` |
| 4.15 | Rendered, for 3D, elevations and sections: materials with a texture on the face (V473: concrete, dark and rough), a sun with a soft edge, shade where things touch, glass, and edges that catch the light with no geometry for it (V498). Quick while it turns, finer at rest. Two pictures first | A turn and a rest differ by less than 1 of 255 in the mean; a frame within 8 ms |
| 4.20 | **Synthetic materials** (V495): a recipe of matter in `crates/material`, and no stack of pictures. For a point in space it gives colour, height, gloss and pores together; so a cut shows what is inside (stones in concrete, end grain in timber), nothing repeats, and it stays sharp near by. It knows where it is: board marks on the grid, rust that runs down. At most six named numbers each. First a note on how others do it and a trial of concrete on the 4 x 4 house, for what a frame costs; then concrete, timber and corten, two pictures each. The older note is `materials-synthesis` in the research folder. Built: the recipe of concrete, its face and its inside, native and for the page (under 1 ms a frame on the house). It is seen on solids with 4.15, and its numbers go into the file after 4.16 | The same bits native and in the page; a box cut in two shows one stone on both faces; the three materials on the house that comes with Ludwig within the 8 ms while it turns; no picture in the file |
| 4.21 | **Own pictures for a material** (V495), by channel: colour, see-through in black and white, bump, displacement, gloss, metal, and a picture that says which material lies where; each at its true size. They lie in the project once, and a synthetic material can take one as its colour | Each channel by hand and by call, on a wall of known size: what is measured in the picture is right to a pixel; an older file is written back unchanged; one without its picture opens, and says so |
| 4.22 | **The Materials window as an editor** (V498). Done: a picture of each, a ball, cube or slab, that follows a slider; Copy; one put wherever another is. Left: the picture on the solid that is picked, More, one face, a library of one's own. Each material has a small picture, live, in a shape one chooses, or on the solid that is picked. Few settings in front (colour, gloss, metal, clear, and the named sizes of its recipe in mm), the rest behind More. Given to one face too; copied; one put wherever another is; kept in a library of one's own. The note is `material-editor` in the research folder | Each by hand and by call, as one step to undo; a face keeps its material when the solid is moved or cut; the picture and the solid show the same |
| 4.23 | **An agent makes a material from words or a photo** (V498): it sets the recipe's numbers by the row `material`, gets a picture of the result beside the photo, mends it up to three times and offers three to tap. It writes no program. After 4.20 and 4.22 | In the bench: ten materials by words and five by photo, each call valid, one Undo takes each back; the owner says which are right |
| 4.24 | **Age** (V498), one slider for a project or a material: rust that runs onto what is below it, dirt under sills, moss where it stays wet. It follows from the exact solids: what rain reaches, height, slope, what stands above. A look only: no measure, section or quantity knows it | On the house that comes with Ludwig: under the roof it stays clean, below the steel it runs; at 0 the picture is as before to the bit; a frame within 8 ms. Two pictures for the owner |
| 4.25 | **Laid to measure** (V461, V475, V498): tiles, boards and bricks with their size, joint and a start on the grid; the same lines in 3D, in plan and in section, and a count that tells the cut pieces | A floor of a known size: pieces, cut pieces and joints agree with the formula; by hand and by call |
| 4.18 | Urban (1:5000 to 1:500): buildings as black or grey shapes, plots, streets, height by tone. Topographic (1:5000 to 1:250): height lines with each fifth stronger, spot heights, slope, trees as signs (V452) | One site in both looks, on a page |
| 4.10 | The drawing shown to others in a clean window; a link that plays in a view (OC16 b, c) | The window follows the drawing; the link plays in a page that holds nothing else |
| 4.19 | The drawing on one's own phone, in the same network, by a code on the screen; off until it is switched on (V491) | A phone without the code sees nothing, nor does one with the code of yesterday; it shows and never writes |

## 5. Drawings, pages and files

Code: `book` (page, pdf, dxf, format), `drafting`, `material`. Check: `book`, `drafting`, `tools/page-check.mjs`.

| Step | Work | Done when |
|---|---|---|
| 5.1 | A page is a flat assembly of views (V425, V426). They are placed live and to scale already; each gets a look of the one list, line weights and what else is set for it of its own; a standard sheet brings size, scale, title block and the look that suits the scale, and what is written beside it stays bound to the model. Match between drawings; a part coloured by any fact of it (ON4, VC3) | Five details on one overview, each still whole in its own drawing, all following one change |
| 5.2 | A window for plotting, with sets of drawings that have a name (O4, V182) | A set is chosen and kept in the project; the receipts of two issues are compared, and what changed is named by page and part. All pages go out as one checked file already |
| 5.3 | Pictures and PDF pages from files, under a sketch or a drawing, scaled by two points and their true distance (O1) | A site plan dropped in, scaled and traced |
| 5.4 | Marks: the scale bar on a page, north, revision cloud, arrows bound to what they point at (S7, V285) | Each follows its thing and leaves in SVG, PDF and DXF |
| 5.5 | Shade in elevations, a scene on a page, joints and courses in true size (V291) | An eave of 1 m throws 10 mm at 1:100; lines stay lines |
| 5.10 | **Stamps** (V513): people, trees, plants, cars, furniture and signs, drawn by us as lines and faces, in true size, for every flat drawing and for Sketch. A stamp is a block (one drawing, placed many times), so what blocks do it does: turn, mirror, scale, DXF. (a) The command Stamp: pick one from small pictures, click to place, and it stands on the level or line under it; a run of trees differs a little in size and turn, and comes out the same each time. (b) Each has the views it needs, from above, from the front and from the side, and a simple and a fine drawing, chosen by the scale of the view. (c) It follows the look of the view: outline, white, solid black, or the pen in hand. Signs such as north keep their size on paper. (d) One's own: what is picked becomes a stamp, kept in the project. About thirty to begin with | One street at 1:200 and one room at 1:50, by hand and by call, in each flat look: nobody floats, nobody has another size than they should; the page's first load is no slower |
| 5.11 | **A page always becomes a PDF** (findings 6 and 7): one line shorter than the paper can show stops a page at 1:200; and one page of two came out black in a converter, which is looked into first | The villa's page at 1:200 on A3 leaves, and says how many lines were too short to print; both pages open alike in three readers |
| 5.7 | The houses that come with Ludwig: the owner's own designs (V526). Villa Vergon is in (V549). Left: its recipes and the steps it was made with, to play; real trees (5.10) and its slope (Site); then, later, a concrete one (V175, V193, V373) | It is built before one's eyes from the list; each of those things is in it, by a test |

## 6. The engine

Code: `kernel`, `geometry`, `math`, `plane`. Check: native and wasm, and the comparison kernel; no page. Contract: [KERNEL](docs/KERNEL.md). A step writes its exact invariants first: order and reversal equal to the bit, Euler's count, volumes in closed form.

| Step | Work | Done when |
|---|---|---|
| 6.18 | One limit for all the views of a project together, once 10.2 has the one in sight first. Each may take some 5 s (`seen::MOST`) and a project has nine. Lines count against the limit, faces that rise do not | Sixteen springs in a row (`odd/sixteen-springs.json`, 7 s on 2027-01-01, 19 before): the view in hand in under 1 s, the others follow |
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
| 7.4 | How long a page of washes takes to open on the tablet; the washes themselves are in (A11, A12) | A number from the tablet, and a page of them opens as it was left |
| 7.6 | The look of each paper, chosen from two pictures; then a test that a sheet measures true in a print. The papers, their grain and a sketch on any of them are in (S6) | The owner has chosen; a sheet measures true in a print |
| 7.7 | **A project of sketches that comes with Ludwig** (V513), to show what Sketch can do. Its drawings and its model are there only to be traced: under each sheet lies a view of them. Some ten sheets, each another hand: pencil, ink, marker, chalk and charcoal, ink wash and coffee, watercolour, spray with stencils, oil and knife, a collage, and a free illustration with no building in it. All strokes are Ludwig's own tools, no picture from outside. First three sheets as pictures for the owner, then the rest | The owner has chosen the sheets; each opens as it was left and prints as it shows; the tracing view can be switched off; the file stays under a size set before it is drawn |
| 7.8 | **A sketch and what it lies on** (findings 4 and 23): in 2D Sketches 1 and 2 lie on empty paper though they are tied to the floor plan; and the picture kept behind a sketch keeps what stood there then, until one asks for it anew | Both sketches show the plan under them in 2D; a picture that is older than the model says so, and is made anew by one press |

## 8. The project and its file

Code: `book` (format, edit). Check: `book`, `cli`, every older file in `fixtures`. Contract: [ARCHITECTURE](docs/ARCHITECTURE.md).

| Step | Work | Done when |
|---|---|---|
| 8.2 | Options of one design, side by side in one project (V455, V490): models as a list, the one in hand live, a locked one frozen, an eye shows another faint beside it (ON8) | Freeze, look, go on from an old one and come back, each one undo |
| 8.4 | The commands Option and Compare on them (X14): what differs, in the picture and in numbers: areas, volumes, parts | Two options of one house compared by hand and by call, with the same numbers |
| 8.7 | **What a part is** (findings 17 to 19): roles for plates and bolts, sun shading, plants, sanitary things and machines; types for stairs, doors, windows, railings and furniture, and a wall's type without its height; numbers for doors and windows by a rule, and a list of them on a page. A change of the file: its round stands alone | No part of the villa is without a role that fits; its doors are numbered by one call and listed with their sizes; an older file is written back unchanged |
| 8.8 | **A selection as a file** (finding 5): what is picked, or on chosen layers, saved as a project of its own with what belongs to it | The villa's stair alone in a new file: it opens, stands where it stood, and holds nothing else |

## The code, in every round

A round leaves five numbers no higher than it found them: files over 1,000 lines, functions over 100, the share of code in them, copied lines, uses against the order of the modules. Known:

- Keep shared test helpers in one place per crate.
- Split functions over 100 lines by responsibility when touching their code.
- Two random kernel tests (`slanting_bodies_add_up`, `turned_shapes_anywhere`) may rarely fail: `repeat.yml` finds the case, and it becomes a fixed test.
- Circles between modules (111 on 2027-01-01, 92 the day before; `agora health` names them, 71 are in `book`): none added, and those in a file that is touched go. The second lane takes the rest between its steps, in files that no open round has.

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
| 8.1 | Frozen models as packed parts, read when opened (ON7); lines that are worked out are 10.5's | The villa with five frozen models is smaller than it is alone today, and opens as fast; one damaged part never closes the project |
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
