# Plan

The one list of open work. A finished step leaves this file: git has its commit, and [the decisions](docs/DECISIONS.md) say why it is as it is.

## Where it stands (2026-12-30)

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

**Order:** 36 steps, and 19 more under Later (sharpened 2026-12-30, V380). The owner's findings go first whenever they come (V366).
Rounds A to F are built and not yet tried by the owner. So what follows now changes nothing they would have to look at, until their sitting of 31 December.

| Round | Steps | Why here |
|---|---|---|
| G1 | 3.4, 2.11, 4.1 | Known faults, and the same picture made faster: none of it waits for the owner's eyes |
| | The sitting | What the owner finds goes first. While it is awaited, 6.2 of round J goes on |
| G2 | 4.2, 4.11, 4.7 | Light on what 4.1 has made cheap: a shadow draws every part once more |
| H1 | 2.2 to 2.6 | Aids for the hand, at the pointer and the keys |
| H2 | 2.7, 2.8, 2.9 with 3.7, 2.10, 4.10 | Windows: the settings hold the switches of H1; then the groups (V368); the clean window goes with them |
| I | The rest of 5.2, then 5.1, 5.3, 5.4, 5.5 | Saved records first in each |
| J | 6.2 with 6.5, 6.4, 6.11, 6.7, 6.9 | The hard part of the kernel, split by what each part needs (V373); 6.9 changes the saved file, so it is a round of its own |
| K | 3.1, 3.2, 3.3, 3.5, 3.6, then 6.8 | Agents, once the commands are settled |
| | 5.7 | It waits for the owner's own designs |

## 2. Hand aids and windows

Code: `plane/src/snap.rs`, `sketchbook` (tool, instrument, pad), `apps/pad`. Check: `sketchbook`, `drafting`, the whole page check. Contract: [SKETCHBOOK](docs/SKETCHBOOK.md), [COMMAND-LINE](docs/COMMAND-LINE.md).

| Step | Work | Done when |
|---|---|---|
| 2.2 | Values at the pointer: length, angle and what is typed, on at first, never on touch, with a switch in Assist (V368). `<45` holds the angle; a question says the value it keeps; the offers learn from use (V322) | One draws a wall without looking away from it |
| 2.3 | Choose by, one window and one key: take out, like this one, several values, bigger or smaller (V286) | Each by hand and in one call |
| 2.4 | A line goes on round an instrument's corner: after about 10 px along the next edge, 14 for a finger, and nearer to it; never through a lens (V280) | Round a set square: three sharp corners, one undo |
| 2.5 | No colour, for a hatch's ground. Line types of one's own: lengths of line, gap and dot, each as strong as one likes (V281, V282) | The same on the page and in a DXF; a line type made on a phone in ten taps |
| 2.6 | The keys at hand: Match in three places, more colours, keys only for what is selected; a press on a dimension's number changes it; the last old words, page and "Sheet N" (OC4, LC1, ON2) | A key that can do nothing is not in sight |
| 2.7 | A sketch holds what belongs to it: layers, files, pictures, links. Its background is renamed and deleted with it; its opacity and that of what is under it are linked or apart. A layer's eye for one drawing alone, or for 3D alone (V284, ON3, ON5, ON11) | A sketch is hidden, locked, copied and deleted with all that is in it |
| 2.8 | One sees what the agent does: its proposal in 3D too; what it reads lights up; its last steps are a list; it points at things; after a step everyone hears the same short record. With it the command Ask (N3.7g, N3.7h, OC17) | A person asks, sees and answers in one place; no module keeps a list of changes of its own |
| 2.9 | Settings: one table, read by one window, the search, the command line and agents (V259, DS12) | No kept value without a row; an agent never changes its own limits, keys or models |
| 2.10 | Groups above the layers, as tabs of their window: structure, facade, interior, services from the start, and one's own (V237, V250, V368). A layer is in one group; what a new part is suggests it. A tab hides, fades, locks or picks all in it | Hiding the facade leaves the rest; an old file looks the same |
| 2.11 | Faults found while trying: Stretch by hand takes all solids that are picked, as its call does, and says so in the words of 3D; an issue is named after its drawing; on a page in 2D a tool for solids finds a drawing by itself, as in 3D (V385) | Each by a test that fails first |
| 2.12 | Dark, by one switch in the settings: light, dark, or as the computer has it. Windows, 3D and the screen of every drawing turn dark together; what is printed or saved as a file stays as it is (V383). With 2.9 | One press turns all of it, both ways; a PDF is the same byte for byte |
| 2.13 | The first minutes, from the test of 30 December (V389 to V394): Area answers in the command line too; an agent's question says the size and the place of what it proposes; the program's printed address says that it needs the link, and opening a file that is not there names the command that makes one | Each by its own test |
| 2.14 | Ten views that every project has and nobody can erase, only hide: perspective, axonometric, four elevations, four sections (V395). They are made from the solids, not kept, and frame what is visible. The sections are two cuts through the middle, lengthwise and across, each seen from both sides; a cut that is moved or drawn on is kept from then on, where it is | In a new book all ten are in the list; a hidden layer changes their frame; Delete on one is refused with a reason; a cut with a dimension on it stays when the model grows |
| 2.15 | A drawing of the model shows its lines thin and all alike on the screen, whatever their thickness; a page and what is printed show the true one. One switch brings the thickness into the drawing too, kept with the settings (V396). Pen and pencil in Sketch, hatches and dashes stay as they are | At 25% and at 400% a line of 0.7 mm in a drawing is as wide as one of 0.13; on a page they differ as printed; the switch and a reload keep it |

## 3. Agents

Code: `agent`, `mcp`, `llm`, `cli/src/draft`. Check: those crates and `fixtures/mcp`, then the bench with a local model. No page is built. Contract: [AGENT](docs/AGENT.md).

| Step | Work | Done when |
|---|---|---|
| 3.1 | One table, two sizes. Small, for a local model: few tools, one thing a step, commands found by a word, sheet and revision remembered. Full, for a strong one: many rows a step, wide answers, pictures. The host chooses (V312) | A local model does more of the bench's jobs than before; a strong one needs fewer calls; tried with two programs at once |
| 3.2 | What is new: the version is worked out from the table, and a program is told which commands came since it last looked (V312) | A new row changes the version by itself |
| 3.3 | Recipes: a named series of commands with values, tried dry, kept in the project, run by one call at a place. A few come with Ludwig; the steel house's chapters are the worked examples. A name from a stranger's file is data (V314, FH6) | A strong model saves one, a small one runs it; each that comes with Ludwig is run by a test |
| 3.4 | Faults found by use: one name for a solid in every answer; longer pages of `inspect`; a row of bars as one thing (OC11b); a block made in a saved file counts as deleting what it is made of, so a client without forms cannot make one; a wall made thinner by `move_edge` keeps the type of its old width and says nothing; Export and Save are found by everyday words (V382); a shell far thicker than its solid is refused at once: one odd solid took 14 s (seed 311, first share, call 4,050 of `odd_input`; it joins `FOUND`) | Each by a test that fails first |
| 3.5 | Our own loop minds small models: a thought without end is cut short, the request's words choose the commands, time by the computer, quick or thorough by a key. Solids told in words, how they stand to each other: branch `relations` (OC11c, OC11g) | On the bench 4B, 9B and 12B models are right more often than on 2026-12-24 |
| 3.6 | Diagnosis: an agent goes through a project, or through Ludwig, in named steps and lists what is wrong and where, each shown by a measure (V295) | A fault put in on purpose is on the list, and nothing that is not one |
| 3.7 | An installed Ludwig fits its user: recipes, key sets and defaults as data, never code, by hand or by an agent's proposal (V295). With 2.9 | One file takes it to another computer |

## 4. The 3D picture

Code: `engine` (view, trip, sight), `solid-web`, `apps/pad` (solid, brush3d, picture3d, viewkey). Check: `engine`, the page's 3D parts, the time of a frame.

| Step | Work | Done when |
|---|---|---|
| 4.1 | Batch repeated placements of a part by mesh and pass (V291). Today one frame of the steel house is 2,264 calls | All five looks within 1 of 255 of today. Steel house in fewer than 10 calls a pass. Measure frame time and check picking in split views |
| 4.2 | White with shadows that fall while the view moves: light belongs to a look (soft, drawing, sun) and a kept view keeps its own (V291, V314) | A post's shadow is as long as the formula says, by hand and by call; no frame is slower than before 4.1 |
| 4.11 | The picture grows finer while the view stands, then rests. Gloss and metal of a material show, so its window gets their two controls (V291) | The same view twice is the same to the bit; nothing runs once it rests; seconds read on the owner's tablet and phone |
| 4.7 | A section cut in the 3D picture, with the room in perspective behind it and hatches on the cut | The cut is the same as the drawing's |
| 4.10 | The drawing shown to others in a clean window; a link that plays in a view (OC16 b, c) | The window follows the drawing |

## 5. Drawings, pages and files

Code: `book` (page, pdf, dxf, format), `drafting`, `material`. Check: `book`, `drafting`, `tools/page-check.mjs`.

| Step | Work | Done when |
|---|---|---|
| 5.1 | Drawings in drawings, live and to scale, each with a look of its own; Match between drawings; a part coloured by any fact of it (ON4, VC3) | Five details on one overview, each still whole in its own drawing, all following one change |
| 5.2 | A window for plotting, with sets of drawings that have a name (O4, V182) | A set is chosen and kept in the project; the receipts of two issues are compared, and what changed is named by page and part. All pages go out as one checked file already |
| 5.3 | Pictures and PDF pages from files, under a sketch or a drawing, scaled by two points and their true distance (O1) | A site plan dropped in, scaled and traced |
| 5.4 | Marks: the scale bar on a page, north, revision cloud, arrows bound to what they point at (S7, V285) | Each follows its thing and leaves in SVG, PDF and DXF |
| 5.5 | Shade in elevations, a scene on a page, joints and courses in true size (V291) | An eave of 1 m throws 10 mm at 1:100; lines stay lines |
| 5.7 | The houses that come with Ludwig: the owner's own designs, first the steel house turned their way, a concrete one later (V175, V193, V373) | They open from the list, and a build can leave them out |

## 6. The engine

Code: `kernel`, `geometry`, `math`, `plane`. Check: native and wasm, and the comparison kernel; no page. Contract: [KERNEL](docs/KERNEL.md). A step writes its exact invariants first: order and reversal equal to the bit, Euler's count, volumes in closed form.

| Step | Work | Done when |
|---|---|---|
| 6.2 | A loft between unlike outlines; a roof with a slope for each side: what is drawn is the edge of the roof, and a side at 90° is a gable (OC15g c, OC15h b, V373) | A roof over an L and over a court, hipped and with gables, one face a side, without a gap; a twisted face is refused by name |
| 6.4 | A round face with any outline: a flat face cuts a ball or a cone where today's edges can say it; then one edge between flat faces rounded or cut, also where it ends at a slant (B4, OC15j) | A dome over a square room; a rounded edge that ends on a slanting face |
| 6.5 | Two equal round bodies that cross at an angle (B5) | Equal pipes and crossing vaults against their integrals |
| 6.11 | One new kind of edge, a fitted curve that tells how far off it is: unequal pipes, a cone cut along its side, a ramp between two paths that widens on a turn (B4, B5, OC15h c) | A tapered column in a wall; no gap wider than the bound it tells |
| 6.7 | Reading STEP: what we write, then what others write, if it passes our check (B3) | What was written comes back the same |
| 6.8 | A test of our own for each comparison; then the comparison kernel goes (C1, C2) | [KERNEL's gates](docs/KERNEL.md#retiring-the-comparison-backends) are met; a clean copy builds and runs without it |
| 6.9 | Names that last through a cut or a join; then a drawing on a face (X13) | A figure stays on its face when the solid changes; a name that stands for two stops the write and says so |

## The code, in every round

A round leaves five numbers no higher than it found them: files over 1,000 lines, functions over 100, the share of code in them, copied lines, uses against the order of the modules. Known:

- Keep shared test helpers in one place per crate.
  The long tests walk the steel house's chapters instead of shapes of their own (V223, FH7).
- Split functions over 100 lines by responsibility when touching their code.
- Two random kernel tests (`slanting_bodies_add_up`, `turned_shapes_anywhere`) may rarely fail: `repeat.yml` finds the case, and it becomes a fixed test.

## Later (V350)

19 steps that nobody builds until the owner says so. They keep their numbers and their "done when".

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
