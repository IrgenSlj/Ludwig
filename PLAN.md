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

**Order** (sharpened 2026-12-30, V380, V399). The owner's findings go first whenever they come (V366), and a basic command that fails by hand or by
typing comes before any new one (V398). What waits for their hand or eye is one page, `lab/TESTS.md`; no step waits for it.

| Round | Steps | Why here |
|---|---|---|
| T | 2.22, 2.31, 2.23, 2.26, 2.24; beside them 2.29, 2.28, 2.27 | What stopped the owner's hand on 31 December (V408 to V428). First what the others stand on: a line found in 3D. The next sitting comes at its end, and its cards are in `lab/TESTS.md` |
| T2 | 2.30, 2.25 | How the views look and what they are (V413, V425, V426): large, and they stop no hand |
| H2 | 2.7, 2.19, 2.20, 2.8, 2.9 with 3.7, 2.10, 4.10 | Windows: the settings hold the switches of H1; then the groups (V368); the clean window goes with them |
| I | The rest of 5.2, then 5.1, 5.3, 5.4, 5.5 | Saved records first in each |
| J | 6.11, 6.7, 6.9 | The hard part of the kernel, split by what each part needs (V373); 6.9 changes the saved file, so it is a round of its own |
| K | 3.1, 3.3, 3.5, 3.6, then 6.8 | Agents, once the commands are settled |
| | 5.7 | It waits for the owner's own designs |

## 2. Hand aids and windows

Code: `plane/src/snap.rs`, `sketchbook` (tool, instrument, pad), `apps/pad`. Check: `sketchbook`, `drafting`, the whole page check. Contract: [SKETCHBOOK](docs/SKETCHBOOK.md), [COMMAND-LINE](docs/COMMAND-LINE.md).

| Step | Work | Done when |
|---|---|---|
| 2.22 | One way to pick (V410). A press or a window in any view finds lines and solids alike: the nearest to the eye first, a line before the face it lies on, Tab for the next. In 3D the line of sight meets the drawing's plane as it does for a tool's places (`pad/sight.rs`), so every command that picks has it: the step "a curve" of 2.31 reads it too | A line, a hatch, a grid line and a solid are each picked in 3D by click, window, touch and command; a line behind a wall is not |
| 2.31 | A command works in the view in hand (V411, V428). On 31 December 16 of the 92 commands of 2D and 3D took their first place in 3D, 16 asked for solids there and 60 left for the plan, Stair among them: a tool has to say of itself that it can (`aims`, false when nothing is said). Turned round: what a step takes, a place, a curve or a side (`Takes`), is found by the line of sight for every tool, and `opens_drawing` goes. What stays flat is a short list in the command table, each with its reason: the sketch's pens and papers, and what belongs to a page. A command that needs a plan while an upright view is in hand takes the plan by itself and says so | One test over every command, begun from a plan, a section and 3D, by key, by word and by call: it makes the same thing, or it stands in that list; Stair by two clicks in 3D, and from a front section |
| 2.23 | One selection (V408, V410). The session holds lines and solids in one set, and the page keeps none of its own (`solids.picked` goes). A command takes from it what it works on and says what it left | A line and a post go with one Move from either view, and one undo brings both back; Delete, Copy, Rotate, Layer and Properties the same |
| 2.30 | Shadows that hold (V426), in five steps; the note is `shadows` in the research folder. (a) The light's box is fitted to the model and stays while the view turns. (b) An offset along the face and a weighted filter: no stripes, no stairs, and a post's shadow meets its foot. (c) Light from the whole sky, read by parts and ground in the live picture too; the blurred footprint goes. (d) The still picture refines the same terms, so nothing jumps. (e) Strength and tint are the owner's, from three pictures | (a) a turned and shifted view keeps the size of a texel and moves by whole ones; (b) a sun at 5 degrees leaves a lit wall clean; (c) a wall's foot is within 3 of 255 of the still picture, a frame at most 8 ms here, read on the phone too; (d) turning, then resting, changes the mean by less than 1 of 255 |
| 2.25 | All views show one model, by the core and not by each view (V413, V425, V271). A default view is a camera on the same solids and lines, with a look of its own, in every mode and at all times: 3D in perspective or axonometric; plan, section and elevation flat, without perspective, never turned out of their plane. None has a scale: no 1:N is shown or stepped through there, only a page has one: a page is a flat assembly of such views, each with its own scale, look, line weights and what else is set for it, bound to the model, with notes, dimensions and a title block beside them (V426). What is made or changed in one view is in all at once. A sketch alone is a flat sheet of its own, laid over the view it is drawn on | One table in `book` of what each kind of view is (its projection, its look, no scale), read by the session, the engine and the page, and a rule in `docs/ARCHITECTURE.md`, "What is true". A test over the table: a line and a box, made in each view, are seen in all the others, in every mode; a look changes only its view; no default view answers with a scale, a page does |
| 2.24 | One list of names for each command, in its row (V409): `KNOWN_AS` goes in there. A word that means one command alone runs it; one that means several offers them. Names from habit are looked up for every command, not for one | Every word of every row is typed by a test, in each mode: it runs its command or offers it, and is never answered with "No command" |
| 2.27 | One red cross at 0,0,0 in every view (V417): two axes on a plan, a section or an elevation, and the third, upright, in 3D. Each axis is dashed on its one side and has its letter, small and red, at the end of the other. It stays the same size on the screen, never hides what is drawn, and is in no print or file | The cross stands on the model's zero in a plan, an elevation, a section and 3D, with the letters of the two or three axes seen there; the PDF, SVG, DXF and a picture of the same book have none of it |
| 2.28 | Extrude shows its solid while the pointer says how high (V419), in 3D and on the plan's side by side view, as Box does; in 3D the pointer goes up and down for it, along the solid's own upright, and Box, Cylinder and Cone the same. One way for every command that asks for a height | With the outline held, the pointer moved up in 3D by a measured way gives that height in the model, at two angles of view; the edges of what would be made are in what the tool shows, and equal those of the solid made |
| 2.29 | Bar as a hand expects it (V426). Between two places without a height it lies level, on one place it stands, and it leans only where two heights are given; today two typed places run from 0 up to 3000. The first place is taken however it is typed, `0` and `0,0` too. The section is asked for first, Round, Tube, Rectangle or an outline that is drawn, with the last one as the default | Typed, clicked and by call, in 2D and in 3D: two places give a level bar, one place twice a post of 3000, two heights a strut; each section in one more word; the same test for the first place runs over every command |
| 2.26 | A solid made by a command of its own (Box, Cylinder, Cone, Ball, Ring, Bar) owns its outline (V415): deleting the solid takes the outline along, in one undo. An outline that was drawn by hand, or that something else stands on, stays. What a Subtract, Union or Intersect used up goes along with its result: deleting that brings nothing back (V424) | `box`, then Delete: nothing is left on the plan; a rectangle drawn and extruded, then Delete solid: the rectangle is still there; one box taken from another, then Delete on the result: both are gone, and one undo brings the result back; the same by a call, and in a book saved before |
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
