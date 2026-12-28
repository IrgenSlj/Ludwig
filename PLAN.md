# Plan

The one list of open work. A finished step leaves this file: git has its commit, and [the decisions](docs/DECISIONS.md) say why it is as it is.

## Where it stands (2026-12-28)

Ludwig is one program on one page, with an agent beside the hand if one wants it.

- **Sketch:** pens, pencils, markers and instruments on paper, over a drawing or over the model.
- **2D:** exact lines, arcs, ellipses and smooth curves, snapped, cut, dimensioned, hatched, placed on pages; SVG, PDF and DXF out, DXF in.
- **3D:** solids drawn up, turned, swept, joined, cut, hollowed and rounded by our own kernel; plans, sections and elevations of them; STEP out.
- **Agents:** the same checked commands over MCP, in a saved file or in the open window, where a step waits for a yes.

Check Rust, advice and site publication separately at the pushed commit. A failed publish leaves an older site online. `crates/cli/tests/cli/odd_input.rs` feeds the program random calls and damaged files, 400,000 of them each night; what it finds comes before all else.

## Stabilize before expanding (V337, V338)

**Freeze.** Work through the agreed scope below. Add no new features until it works correctly and the owner
clears the direction. Start with reliability and speed. Keep the existing command and interaction contracts
in [Product](docs/PRODUCT.md#what-to-preserve-when-improving-the-tools-v338). A choice about the feel of a tool
belongs to the owner. Bring a worked comparison, leaving familiar sequences usable.

| Step | Work | Done when |
|---|---|---|
| S1 | Sketch background test | A delayed frame passes and a missing button fails by name |
| S2 | Repeated tests | A failed iteration survives a later pass with its seed and output. Either suspect geometry test can run alone |
| S3 | Time browser cases | Each case reports elapsed time. Start long work early and keep timed checks isolated |
| S4 | Prepare model inputs once by sheet and item | Same bytes for live and deleted paths, repeated uses and views. Measure 400 and 4,000 walls |
| S5 | Index cutters and join order | Same source order, cycles, nested cuts and refusals. Time the same edits |
| S6 | Resolve layer flags once using indexed outlines | Overrides, deleted layers and fallback agree. Compare native, Wasm, module size and unchanged follow |
| S7 | Measure the remaining transfer, report, view and mesh work | Separate first feedback from all views ready on the house, many walls and repeated placements. Check results against a fresh build |
| S8 | Use timings to split independent browser work if it pays. Trial kernel test optimization | Compare equivalent Linux runs, wall time, runner minutes, cold and edited builds. Keep all checks before publishing the tested files |

## How the work runs

**A group is work that shares code and checks**, not a subject. It runs in rounds of 4 to 8 steps, about half a day:

1. What its steps share comes first, as one commit.
2. Then one small commit a step, its test before it, run on its own crate or part of the page.
3. At the end one full check, one push, one round of CI and one look by the owner.

- Groups 1, 2, 4 and 5 want the owner's eyes; 3, 6 and 8 want none, so they run when nobody is there.
- A comment is mended at once when that takes minutes or a test stands still. Else it gets its row here, in the group whose code it touches.
- A step that waits for the owner never holds the next one. New fields in a file are optional: an older file is written back unchanged.
- A step's number is its name. It stays when the order changes and is not given twice. In brackets: its name in older notes, or the owner's comment (V).

**Order:** S first. Then 1.1 and 2.1, 1.2 and 1.3 with the reference test of 6.9. Prove the wall change
below with 1.6 to 1.8 and the first part of 5.2. Finish the other work in 1 and 2, then 4 and 3, then the rest
of 5, 6 and 8. Bring kernel prerequisites forward as needed. Keep 7 last.

**First issue test (5.2).** Widen one door from 900 to 1,000 mm in a 4,000 × 200 × 2,700 mm wall. At
2,100 mm opening height the net wall volume falls from 1.782 to 1.740 m³. By hand and by call the plan,
section, jamb dimension and schedule agree. Count the door once. Each grouped row leads back to the parts
and places measured, with method, units and revision. Test undo, reopen and reissue. The earlier package
stays unchanged. Delay the engine and refuse a view. No formal issue silently accepts a stale cut, omitted
solid or unresolved dimension. A partial export needs an explicit choice before writing.

## 1. Commands in 3D

Code: `ops` (table, modes), `drafting`, `sketchbook/src/pad` (gather, fitting, sight), `engine/src/sight.rs`. Check: those crates and the page's 3D parts; the OCCT tests when `engine` changes.
Contract: [COMMANDS](docs/COMMANDS.md).

| Step | Work | Done when |
|---|---|---|
| 1.1 | One order of the keys in every mode: Select, Draw, Transform, Edit, Tools, Annotate, More. 3D shows what it can do already and hides: Extrude, Revolve, Sweep, Stair, Split, Group, blocks (V320, N3.7f, ON6). A command that is not built yet has no key until its step builds it | Every command has one home in a mode, and a test counts them; each is found by its everyday word |
| 1.2 | Axis, plane and frame by picks, edge, face or x, y, z. Work plane (V336) | Hand and call agree to the bit. Older files round trip unchanged |
| 1.2a | Keep a solid's handedness through save. Work examples for reflection and size before deciding the record (V336) | Mirror an off-centre opening. Verify positive volume, normals, winding, naming, issue, reopen and undo |
| 1.3 | Align, Array, Rotate about any axis and Mirror on solids (V320) | A motion and inverse agree within a stated bound. Undo restores exact inputs |
| 1.3a | Scale uniformly, then along selected axes on figures and supported solids. Stretch (T11) | Decide which copies change. Preserve unaffected sizes and holes. A circle becomes an ellipse. Check 6.6 for elliptical bores. Refuse unsupported results before writing |
| 1.4 | Simple shapes in two or three picks: Box, Cylinder, Cone, Sphere, Ring, Helix. Each is a usual part, so its sizes can be changed later (V320). One shared piece of code makes them all, from an outline that is extruded or revolved (V336) | Each has the volume its formula says, by hand and by call. The helix waits for 6.3 |
| 1.5 | Commands for what the kernel has: Loft, from outline to outline; taper, to a point; a panel from corners in space; a sweep that climbs, along a spiral too (OC15g b, OC15h, OC15i) | A ramp of three turns, cut by a plan; a glazed roof of flat panes; corners off one plane are told, with how far |
| 1.6 | One key for types: wall, slab, beam, column, roof, finish, each made at once with its kept size, layer and material. No command ever asks for a type (V320) | A wall by two points and nothing else typed; a list still counts what has no type |
| 1.7 | What stands can be changed: height, depth, place, slope. A figure is raised to a level or stood upright; an empty plan or section to draw on (OC10) | By hand and by call |
| 1.8 | Measure: a length, an angle, an area, a volume, in 2D and 3D, by hand and by call (V336) | The same number by hand, by call and from the formula |

## 2. Hand aids and windows

Code: `plane/src/snap.rs`, `sketchbook` (tool, instrument, pad), `apps/pad`. Check: `sketchbook`, `drafting`, the whole page check. Contract: [SKETCHBOOK](docs/SKETCHBOOK.md), [COMMAND-LINE](docs/COMMAND-LINE.md).

| Step | Work | Done when |
|---|---|---|
| 2.1 | Assist: ortho (F8), angle steps (F10) and snap (F3) in one window (Ctrl 4), for 2D, 3D and the instruments. On the branch `helper` the 2D part is built, 3D and the window are begun (V297) | An instrument turns to any angle by hand's breadth; a program's call is untouched by the three |
| 2.2 | Values at the pointer: length, angle and what is typed, as a switch in Assist. `<45` holds the angle; a question says the value it keeps; the offers learn from use (V322). Ask first | One draws a wall without looking away from it |
| 2.3 | Choose by, one window and one key: take out, like this one, several values, bigger or smaller (V286) | Each by hand and in one call |
| 2.4 | A line goes on round an instrument's corner: after about 10 px along the next edge, 14 for a finger, and nearer to it; never through a lens (V280) | Round a set square: three sharp corners, one undo |
| 2.5 | No colour, for a hatch's ground. Line types of one's own: lengths of line, gap and dot, each as strong as one likes (V281, V282) | The same on the page and in a DXF; a line type made on a phone in ten taps |
| 2.6 | The keys at hand: Match in three places, more colours, keys only for what is selected; a press on a dimension's number changes it; the last old words, page and "Sheet N" (OC4, LC1, ON2) | A key that can do nothing is not in sight |
| 2.7 | A sketch holds what belongs to it: layers, files, pictures, links. Its background is renamed and deleted with it; its opacity and that of what is under it are linked or apart. A layer's eye for one drawing alone, or for 3D alone (V284, ON3, ON5, ON11) | A sketch is hidden, locked, copied and deleted with all that is in it |
| 2.8 | One sees what the agent does: its proposal in 3D too; what it reads lights up; its last steps are a list; it points at things; after a step everyone hears the same short record. With it the command Ask (N3.7g, N3.7h, OC17) | A person asks, sees and answers in one place; no module keeps a list of changes of its own |
| 2.9 | Settings: one table, read by one window, the search, the command line and agents (V259, DS12). When the owner says so | No kept value without a row; an agent never changes its own limits, keys or models |
| 2.10 | Systems above the layers: structure, facade, services, one's own (V237, V250, G11, DS7). After a talk | Hiding the facade leaves the rest; an old file looks the same |

## 3. Agents

Code: `agent`, `mcp`, `llm`, `cli/src/draft`. Check: those crates and `fixtures/mcp`, then the bench with a local model. No page is built. Contract: [AGENT](docs/AGENT.md).

| Step | Work | Done when |
|---|---|---|
| 3.1 | One table, two sizes. Small, for a local model: few tools, one thing a step, commands found by a word, sheet and revision remembered. Full, for a strong one: many rows a step, wide answers, pictures. The host chooses (V312) | A local model does more of the bench's jobs than before; a strong one needs fewer calls; tried with two programs at once |
| 3.2 | What is new: the version is worked out from the table, and a program is told which commands came since it last looked (V312) | A new row changes the version by itself |
| 3.3 | Recipes: a named series of commands with values, tried dry, kept in the project, run by one call at a place. A few come with Ludwig; the steel house's chapters are the worked examples. A name from a stranger's file is data (V314, FH6) | A strong model saves one, a small one runs it; each that comes with Ludwig is run by a test |
| 3.4 | Faults found by use: one name for a solid in every answer; longer pages of `inspect`; the pen on a figure that is not open; a row of bars as one thing (OC11b) | Each by a test that fails first |
| 3.5 | Our own loop minds small models: a thought without end is cut short, the request's words choose the commands, time by the computer, quick or thorough by a key. Solids told in words, how they stand to each other: branch `relations` (OC11c, OC11g) | On the bench 4B, 9B and 12B models are right more often than on 2026-12-24 |
| 3.6 | Diagnosis: an agent goes through a project, or through Ludwig, in named steps and lists what is wrong and where, each shown by a measure (V295) | A fault put in on purpose is on the list, and nothing that is not one |
| 3.7 | An installed Ludwig fits its user: recipes, key sets and defaults as data, never code, by hand or by an agent's proposal (V295). With 2.9 | One file takes it to another computer |
| 3.8 | The record, in the project's file: undo survives closing, and then Never ask runs deletions too; each step with one line; one ranked search (N3.8a, b, c, f) | A file closed and opened takes its last steps back; nine of ten questions about a hundred requests answered right, each under 1,500 tokens |
| 3.9 | The talk: what is typed reaches an outside agent with its next answer; "Back to before this" and "Undo only this" by call; an agent proposes a rule for the project (N3.8d, e, g) | The talk is never cut; a rule needs the person's yes |
| 3.10 | Ways in: the window helps to set up a local model; then, by the owner's word, other programs over MCP, a server elsewhere with one's own key, the public page to the model on one's own computer (N3.8h, i) | From a file to the first answer without a terminal; the window names who gets the drawing |
| 3.11 | A family guessed from two or three drawn sizes (R5b) | One block with values, checked as any family |

## 4. The 3D picture

Code: `engine` (view, trip, sight), `solid-web`, `apps/pad` (solid, brush3d, picture3d, viewkey). Check: `engine`, the page's 3D parts, the time of a frame.

| Step | Work | Done when |
|---|---|---|
| 4.1 | Batch repeated placements of a part by mesh and pass (V291) | All five looks within 1 of 255 of today. Steel house in fewer than 10 calls. Measure frame time and check picking in split views |
| 4.2 | White with shadows: light belongs to a look (soft, drawing, sun), and the picture grows finer while the view stands (V291, V314) | A post's shadow is as long as the formula says; nothing runs once it rests; seconds read on the owner's tablet and phone |
| 4.3 | A kept view is a camera: lens, format, upright lines that stay upright, its light, the layers it leaves out (CAM2) | A 24 mm view shows what the formula says, and picking holds |
| 4.4 | Scenes: the kept views as one list to go to, set, sort and show. Moved, a view is kept by Save alone (CAM3) | A show of five by the arrow keys; a save is one undo, a move is none |
| 4.5 | Walks: along a drawn line, then through cameras; at one speed, soft at both ends; it says where it meets a wall (CAM4) | A walk through the steel house by hand and in one call; the line changed, the walk follows |
| 4.6 | Materials: one record by name (kind, colour, gloss, metal, clear), a window, a library of about 25 (V291) | Given to a picked part in two taps; the lists of quantities go by name |
| 4.7 | A section cut in the 3D picture, with the room in perspective behind it and hatches on the cut | The cut is the same as the drawing's |
| 4.8 | A walk as a film; the sun by place, day and hour; what is near or far grows soft (CAM5 b, CAM6) | The film has the length and size asked for; the sun is within 0.2° of the tables |
| 4.9 | A picture made with AI: a scene gives its picture, depth, lines and parts to the person's own agent and takes one back, marked as such, onto a sketch | The four fit each other to a pixel |
| 4.10 | The drawing shown to others in a clean window; a link that plays in a view (OC16 b, c) | The window follows the drawing |

## 5. Drawings, pages and files

Code: `book` (page, pdf, dxf, format), `drafting`, `material`. Check: `book`, `drafting`, `tools/page-check.mjs`.

| Step | Work | Done when |
|---|---|---|
| 5.1 | Drawings in drawings, live and to scale, each with a look of its own; Match between drawings; a part coloured by any fact of it (ON4, VC3) | Five details on one overview, each still whole in its own drawing, all following one change |
| 5.2 | A window for plotting, with sets of drawings (O4, V182) | Plans, sections and elevations issued as a set; a revision checked across it; the same job gives the same files twice |
| 5.3 | Pictures and PDF pages from files, under a sketch or a drawing, scaled by two points and their true distance (O1) | A site plan dropped in, scaled and traced |
| 5.4 | Marks: the scale bar on a page, north, revision cloud, arrows bound to what they point at (S7, V285) | Each follows its thing and leaves in SVG, PDF and DXF |
| 5.5 | Shade in elevations, a scene on a page, joints and courses in true size (V291) | An eave of 1 m throws 10 mm at 1:100; lines stay lines |
| 5.6 | Any language, by a font of one's own that fills in what our lettering lacks (V102, D1d) | Its outlines are kept in the file; a font that forbids it is refused by name |
| 5.7 | The houses that come with Ludwig, in detail (V175, V193, V196) | They open from the list, and a build can leave them out |
| 5.8 | Building files (IFC): first which ones a studio is sent most | Link two revisions. Keep units, origin, external ids and local annotations. Identify changed and removed parts |

## 6. The engine

Code: `kernel`, `geometry`, `math`, `plane`. Check: native and wasm, and the comparison kernel; no page. Contract: [KERNEL](docs/KERNEL.md). A step writes its exact invariants first: order and reversal equal to the bit, Euler's count, volumes in closed form.

| Step | Work | Done when |
|---|---|---|
| 6.2 | A loft between unlike outlines; a roof with a slope for each side; a ramp between two paths (OC15g c, OC15h b, c) | A roof over an L and over a court, one face a side, without a gap; a twisted face is refused by name |
| 6.3 | A solid along a path in space: round or square, along lines, arcs and a helix (V320) | A spring and a bent handrail hold their volume; what crosses itself is refused by name |
| 6.4 | A flat face cuts a cone, a ball or a ring anywhere; then any one edge rounded or cut (B4, OC15j) | A dome over a square room; a tapered column in a wall |
| 6.5 | Two round bodies that cross at an angle (B5) | Pipes and crossing vaults against their integrals; no gap wider than the bound it tells |
| 6.6 | An outline with an ellipse or a smooth curve (B6) | A curved wall drawn by hand stands, is cut and seen from a side |
| 6.7 | Reading STEP: what we write, then what others write, if it passes our check (B3) | What was written comes back the same |
| 6.8 | A test of our own for each comparison; then the comparison kernel goes (C1, C2) | [KERNEL's gates](docs/KERNEL.md#retiring-the-comparison-backends) are met; a clean copy builds and runs without it |
| 6.9 | Names that last through a cut or a join; then a drawing on a face (X13) | A figure stays on its face when the solid changes; a name that stands for two stops the write and says so |
| 6.10 | Free surfaces, only when a building needs them: a twisted panel, a smooth loft, ground over points (K6) | Each says how far it is from what it was given |

## 7. Art, last

Code: `paint`, `sketchbook` (media), `apps/pad/paint.js`. Exact tools stay in `drafting`. Where a tool has a real thing to hold, it shows on the desk.

| Step | Work |
|---|---|
| 7.1 | Chalk, pastel, charcoal: as strokes in the book, on the page, on a print. The surface and the sticks are the crate `paint` (A8) |
| 7.2 | Spray can and stencils: distance, tilt, speed, drips (A9) |
| 7.3 | Brushes with a tuft of bristles; first a check that no patent covers it (A10) |
| 7.4 | Ink wash and coffee, then watercolour with its palette: water in paper, pigments that mix (A11, A12) |
| 7.5 | Oil, acrylic, palette knife: thickness with light on it (A13) |
| 7.6 | Papers at true size with their edges, paper tape, grain that takes the medium (S6) |

## 8. The project and its file

Code: `book` (format, edit). Check: `book`, `cli`, every older file in `fixtures`. Contract: [ARCHITECTURE](docs/ARCHITECTURE.md).

| Step | Work | Done when |
|---|---|---|
| 8.1 | A smaller file: lines worked out from the live model are made again and not saved; a frozen model is a packed part, read when opened. Research first (ON7) | The steel house with five frozen models is smaller than it is alone today, and opens as fast; one damaged part never closes the project |
| 8.2 | Models as a list: the one in hand is live, a locked one frozen, an eye shows another faint beside it (ON8) | Freeze, look, go on from an old one and come back, each one undo |
| 8.3 | Phases as headings over the models, and the command Check: an agent gives the types that are clear and reports what is unidentified, missing or extra (ON9) | A model without types gets them by one request |
| 8.4 | The last commands with nothing behind them: Site, Setback, Envelope, Floors, then Option and Compare, on the models of 8.2 (X14). All are built, none is taken out (V336) | Each works by hand and by call, and the list `WAITING` in `drafting/tests/drafting/table.rs` holds only what the page itself runs |

## The code, in every round

A round leaves five numbers no higher than it found them: files over 1,000 lines, functions over 100, the share of code in them, copied lines, uses against the order of the modules. Known:

- One kit of test helpers a crate: 61 test files define their own `p(x, y)`. The long tests walk the steel house's chapters instead of shapes of their own (V223, FH7).
- 13 functions over 100 lines. The newest and longest to split: `joints` (`kernel/src/along.rs`, 132 lines), before 6.2 builds on it.
- The circles in `drafting` between operator, solids and call. Text cut by byte position, 18 places: each that can meet outside text takes `get`.
- Two random kernel tests (`slanting_bodies_add_up`, `turned_shapes_anywhere`) may rarely fail: `repeat.yml` finds the case, and it becomes a fixed test.

## Not now

- **When a use asks:** cell patterns and textures for materials, packs of papers and stamps to share, a sheet of steel laid flat, triangles as a file for a printer, a freehand line turned into a smooth curve.
- **Beyond:** a download that works without a network from DXF to a dimensioned PDF, tried on clean machines; building files with issues (BCF), tried with a work preparer.
- **Not taken:** a history of features to roll back, a solver, a language of formulas, one `set` command for all, joints between bodies, a script tool.
- **A project is picked for what Ludwig can't do yet** (V197): the leaning tower for bars and spirals, a house of wood or brick for roofs and joints, a panel block for long lists of parts.
