# Development plan

Modes, module map, flows and build order: [docs/MASTERPLAN.md](docs/MASTERPLAN.md). The engineering spec, which the milestones below consume: [docs/spec/README.md](docs/spec/README.md). Every owner request for the pad, the design and the base, with its stage and state: [docs/BACKLOG.md](docs/BACKLOG.md).

**Status (2026-12-16).** Ludwig 2D and Pad share commands, data and tests. Line through Chamfer (15 commands)
work by hand and through typed proposals, on native and WASI to the bit. `ludwig draft mcp BOOK` serves them over
stdio MCP, saves each commit and asks the person first with `--approve ask` (N2). The direct loop and the owner's
agent host are drafted and answered (N3): HTTPS through the system's client; the owner's host links
`ludwig-agent`. `plane::graph` gives faces and holes from lines, arcs and circles (N4). N5 runs: the face under a
pick (11.1) and exact area, perimeter and centroid (11.2) and the hatch clip on arcs (11.3) are built; of 11.4,
the commands, Boundary runs natively and in the page, where the region search is a third module, `analysis.wasm`
(11.4a); Area reads a face, and the agent's `measure` reads it exactly. The docs are compacted (V22).
The owner's pad answers (R8), the size map (C1) and WASI in CI (C2) are built; the pad's hatch now uses the
material crate's one clip, arcs included. The section hatch is built (11.4): drafting binds the shared hatch row to a
catalogue material, arcs kept, the page's module equal to native to the bit and the arched frame over MCP. The owner
dropped the size pass (V28): size is not a goal, performance is, so the size ceilings are now guards against unusual
growth. M11 is qualified (11.5): a hover paints a face's hatch once, and a hatch lays at most 100,000 marks. The
hatch key chooses the section's material (N5a, the owner's list B). Next N6's look board, then its modes. The test
site shows Boundary, Area and the material key on `pad/?tools=drafting`.
Preview 0 runs the 3D comparison host.

## Now and next

This queue is the one order of work. [PLANE](docs/PLANE.md) (the 2D kernel's steps), [AGENT-MODEL](docs/AGENT-MODEL.md)
(the agent's contracts) and [BACKLOG](docs/BACKLOG.md) (requests and their state) each keep a **Now** line that
points here. An item is done when its exit holds, its gates are green, and its sub-plan has a review line; an item
that reaches a client also says what to try on the test site, checked on the published build. The
review of 2026-12-15 that set this order is in `lab/research/plan-review-2026-12-15/`.

Each step: its exit only; types and the test first; `cargo check` and `cargo test -p` on one crate, the full
gates once at the end; review the diff, commit and push on green; a three-line receipt (step, exit, commit). A
geometry step writes its exact invariants first: input order and reversal equal to the bit, Euler's count,
closed-form areas.

| # | Work | Exit | Plan |
|---|---|---|---|
| N1 | One order: this queue, fixed anchors, the agent plan trimmed, M3–M7 reviews caught up, the owner's answers recorded | One owner of order; no dead anchor | done 2026-12-15 |
| N2 | MCP adapter for the 2D tools. N2.1 the tool table in `ludwig-agent`; N2.2 the protocol core in `ludwig-mcp`, no I/O; N2.3 `ludwig draft mcp BOOK` with saves and an approval policy; N2.4 approval asked of the person through the client; N2.5 the stateless version, which the owner's agent host speaks; N2.6 closed argument schemas per row, so strict hosts can bind `propose` | A JSON-RPC transcript replays to the byte; a spawned server draws the Line fixture into a book that reopens; stale, superseded, failed-check, changed-file and read-only refusals each tested | done 2026-12-15, [Agent](docs/AGENT-MODEL.md#hosts) |
| N3 | Agent hosts, drafted: one port and tool table under MCP, a direct model loop and the owner's agent host | The owner reviews the draft | done 2026-12-16: answered (BACKLOG 13–15); the build is not yet queued, [Agent](docs/AGENT-MODEL.md#hosts) |
| N4 | M8 arrangement of lines and arcs | The four fixture cases; every input order and reversal equal to the bit; Euler's count; WASI; three-commit stop rule | done 2026-12-15, [PLANE M8](docs/PLANE.md#m8-the-arrangement-experiment) |
| V22 | Docs cleanup (owner, 2026-12-16: now): tracked docs shorter, duplicates merged, nothing dead | Fewer bytes, measured; no rule, decision or request lost; every link resolves | done 2026-12-16: 576,579 to 556,105 B; headings, IDs and links checked |
| R8 | The owner's pad answers (2026-12-16): instruments drag from anywhere, a full-size rotate grip, rotation and size about a centre the person places; the glasses and the cocktail glass at one size beside an A4, the glasses redrawn, a lens that stops a stroke, the drink's light moving; V selects, E erases; on touch a press near resting keys draws | Each on the site; the pad under its ceiling | done 2026-12-16; [BACKLOG](docs/BACKLOG.md) R8 |
| V26 | The pad's ceiling raised to fit the planned pad features (agora), from a size map (C1) | The map says what the module holds; the raise cites it, recorded in "Ludwig Pad's module budget" as temporary; a size pass after the last pad feature lowers it | done 2026-12-16: 170 to 177 KiB for N6 and two review rounds; P1 after N6 |
| C1 | Critique fix (V27): `tools/wasm-size.mjs`, own code, reads a module's name section and gives its bytes by function and by crate; `tools/pad-check.mjs` (675 lines) split by module | A table for each of the three modules; each check script under 600 lines | done 2026-12-16: the code bytes equal the shipped module's; the check in `tools/pad-check/`, 124 checks as before |
| C2 | Critique fix (V27): the WASI tests gate CI, so bit-identity on wasm is checked on every push, not only locally | CI's Rust job runs `cargo test --target wasm32-wasip1` on the five crates | done 2026-12-16: 544 tests, about 50 s |
| N5 | M11 boundary, area and measure; the hatch clip on arcs | The arched frame's face and hole found by a pick, areas equal to the closed form. On the site: pick a face in Ludwig 2D, read its area, hatch it | done 2026-12-16 (11.5 qualified); [PLANE M11](docs/PLANE.md#m11-boundary-area-measure-hatch) |
| N5a | The section hatch's material chosen by hand: a value on Ludwig 2D's hatch key, as the light hatch's pattern is, each material's look drawn as the light patterns are (a pick lays concrete until then) | On the site: choose a material, hatch a face in it; the drafting module under its ceiling. One board for the owner's look first | done 2026-12-16: list B, a grid by group (V29); a pick after the key equals the call to the bit |
| P1 | The size pass, before N6 (moved 2026-12-16: the one clip and the section hatch use room V26 set aside for N6), for the pad and drafting modules: the map first (`node tools/wasm-size.mjs pad`); fewer instantiations of `Vec` and iterator code, the JSON codec, first-use code into lazy modules; the release build tuned | Both modules smaller by N6's estimate (3 KiB) or more, with no behaviour changed; each ceiling lowered to the measured size plus 3 KiB for N6 plus 1 KiB | dropped 2026-12-16 (owner, V28): size is not a goal, performance is; the ceilings became guards (pad 256 KiB, drafting 384 KiB, analysis 64 KiB); findings in `lab/research/pad-size/` |
| N6 | Modes, first version (BACKLOG V11–V15, V17, and stage D5's mark with its row of keys): mode keys beside the mark, top left. The split as data: each `ops` row names its modes, a profile is named groups of row ids. Design loads the drafting module on the first switch (fallback: reload into `?tools=drafting` with the book). One board for the owner's look first | On the site: the pad switches Sketch and Design and the sheet's items carry over; Ludwig 2D opens with the Design groups and a Sketch key that opens the pad; its 3D key shows and does nothing; each module under its ceiling | [below](#modes-first-version) |
| C3 | Critique fix (V27): research splitting `sketchbook` (23.8 k of 56.7 k Rust lines, two layers) into the document (book, items, codec, edits) and the pad (session, gestures, tools, desk) | A note in `lab/research/` with the cut, the moved items and the wasm size before and after; built only if it pays | deferred 2026-12-16 (owner, V30): not before the document and the pad are both ready and have little left to evolve together; see decision "The sketchbook stays one crate until the document and the pad have settled" |
| N7 | M12 dimensions in the current pen | Each kind measures exactly and follows its snaps after an edit | [PLANE M12](docs/PLANE.md#m12-dimension) |
| N8 | M13 stroke lettering after ISO 3098 type B | Digits, signs and capitals as exact lines and arcs; the same bits on WASI | [PLANE M13](docs/PLANE.md#m13-lettering) |
| N9 | M14 SVG page at true scale, in a module loaded on first export; starts with research, as saving as SVG is not settled (V32) | An A4 at 1:50 with the sheet's curves as native arcs | [PLANE M14](docs/PLANE.md#m14-the-issued-page) |
| N10 | M14 PDF page and the independent reader; PDF import and export researched first (V31) | A separate reader measures a 1,000 mm model line at 20 mm, and the page's measure viewport reads 1:50 | [PLANE M14](docs/PLANE.md#m14-the-issued-page) |
| N11 | 2D acceptance | In Ludwig's 2D view and through MCP: a closed line-and-arc profile with a hole, snapped and dimensioned, saved and reopened, issued at 1:50 | this file |

After N11, in order: M9 offset and M10 array, into the Modify and Transform groups; the screen arranged once 2D is
complete (V16): every command's place, the groups that rest, custom profiles imported and exported in the same
format (V13); Pad routing (one line across three painted papers, one undo, reopen); then basic 3D
([MASTERPLAN](docs/MASTERPLAN.md) §6 step 2: K1 topology in `crates/kernel`, own extrusions, OCCT kept for
comparison), when the 3D key wakes. The pad's media and paper (BACKLOG S6.4 onward) and material M2's cell patterns
have no slot yet. The agent build (N3's direct loop and the owner's host) starts after N11 (owner, 2026-12-16). During the 2D queue Preview 0 takes only the fixes that keep it a trustworthy comparison host.
Engineering evidence behind the baseline is in [ENGINEERING-REVIEW](docs/ENGINEERING-REVIEW.md).

### Modes, first version

A mode chooses which groups show, never what a command does. Each group is one key with its last-used command on
top and a flyout for the rest (S2); a group not in use rests (V15). The pad has Sketch and Design; Ludwig has 2D
(Design) and 3D, and reaches the sketch tools only through its PAD command over the view, never as a mode.

| Mode | Groups |
|---|---|
| Sketch (pad) | Draw: free line and the media · Instruments: scale rule, set squares, drafting head, protractor, shape template, compass, glasses · Erase · Hatch by hand · Notes: text, sticky note, paper tape · Dimension, plain · Paper and sheets |
| Design (pad, Ludwig 2D) | Draw: line, polyline, rectangle, polygon, circle, arc · Modify: trim, extend, fillet, chamfer, offset · Transform: move, copy, rotate, mirror, scale, array · Annotate: dimension, text, section hatch, boundary · Inquire: area · Snap: its kinds and tracking, as toggles · Issue: sheets, SVG, PDF |
| 3D (Ludwig, inactive) | View, work plane, solids; it wakes at basic 3D |

In every mode: the mark, file (save, open, import, export, print), undo and redo, select, delete, pan and zoom,
underlays, match properties, the current pen, display settings, ask. Commands not built yet hold their place in a group and stay hidden. The split moves to
[COMMANDS](docs/COMMANDS.md) when N6 builds it. Ludwig shows a Sketch key that opens the pad (owner,
2026-12-16). Open for the owner at the board: the keys' look.

## Follow-on architecture milestones

These milestones run in the established product order. Early tests can inform later decisions.

| Milestone | Decision and acceptance |
| --- | --- |
| Rust runtime | Retain one synchronous writer per document behind bounded queues. Run heavy geometry and export work off the UI thread. Tag output with document revision and job inputs and publish only current results. Add async I/O at the host boundary when a provider or transport needs it. Compare in-process and restartable OCCT workers with crash, hang, restart and stale-output tests before offering hard cancellation or crash recovery. [Runtime contract](docs/ARCHITECTURE.md#threads-and-jobs) |
| Desktop shell | Package the existing browser UI in a thin shell. Test offline installation and startup, physical pen and touch, graphics, save/reopen, and print/export scale on macOS, Windows and one Linux LTS. Use the results to decide whether specific native viewport work or a broader UI rewrite is justified. |
| Own kernel | Qualify K2 on polygonal extrusions, cuts and sections before the K3 arched-frame workload. Keep OCCT for workflows awaiting Rust qualification. Gate each capability on valid topology, correct measurements, stable lineage, typed refusals, rollback and native/WASI conformance. Measure compressed Wasm growth, native binary size and peak edit memory before assigning budgets. [Kernel stages](docs/KERNEL.md#operations-and-queries-by-stage) |
| Native agent and MCP | The 2D tools come first over local stdio MCP (N2), then the direct loop and the owner's host over the same tool table (N3). Route edits to the existing writer. Compare identical fixtures, model configurations and grants. Score final-state accuracy, unintended writes, tool rounds, tokens, engine and transport latency, and model time separately. [Agent evaluation](docs/AGENT-MODEL.md#delivery-and-evidence) |
| Dependencies and distribution | Prefer existing code, the Rust standard library and focused first-party implementations. Use published specifications, analytic fixtures and permitted black-box tests. Record provenance and follow the lab’s clean-room separation when reference source was studied. For each new dependency or bundled asset, including native libraries and fonts, review licences and redistribution terms before adoption, record the decision and preserve required notices. [Distribution policy](docs/MASTERPLAN.md#7-dependencies-and-licences) |

## 1. Qualify the 3D comparison backends

Run the same headless sequence on two open-source kernel candidates: sketch, extrude, cut, instance, edit one shared dimension, section and export STEP. Include a near-coincident cut and an invalid profile. Check valid topology, dimensions within a declared tolerance, failure recovery and units after reopening the export in an independent tool. Record reference hardware, build and redistribution requirements, timings and peak memory. Record the comparison backends and measured tradeoffs once reproducible. Ludwig develops its own kernel in the order above. Machine-specific research stays local.

- [x] Fixture: invented arched frame detail in `fixtures/modeling/frame-detail.md` and `.json` (`ludwig.fixture/1`). Local origin, profile 1200 × 1600 with a radius 1275 arc, depth 90, 980 × 1180 through opening edited to 1000, six occurrences at 1350 × 1750 pitch, section at z = 45, separate EPSG:28992 map conversion. Oracle values derived analytically; 0.01 mm linear, 1e-6 relative with absolute floors; six failure cases plus a nearby valid cut.
- [x] Harness: one neutral runner that reads `frame-detail.json` and drives a candidate through the eight operations. Kernel-specific code sits behind a narrow adapter; the runner, expectations and report format are shared. The failure cases run in fresh documents and must not mutate state.
- [x] Candidate A, Open CASCADE 7.9.3 behind the owned bridge (`crates/geometry-occt`). Shapes stay in a C++ session; Rust holds transient `ShapeKey`s; OCCT exceptions become typed `KernelError`s. 139/139 checks pass on one Mac; repeated runs give identical numbers.
- [x] Candidate B, Truck, same fixture and runner, no special-cased operations.
- [x] First receiving-app import: an open-source CAD application on OCCT 7.8.1 opened the millimetre and metre AP242 frame files. Both returned one valid solid, 1,200 × 1,600 × 90 mm bounds, 63,457,819.06423 mm³ volume and two R1275 circular edges.
- [ ] Exchange: qualify second-round-trip losses through a receiving application, additional fixtures and the supported entity subset.
- [ ] Reproduce the better run on a second machine or a clean build with the same numbers.
- [ ] Decision record in `docs/decisions/kernel.md`: backend, license and redistribution obligations, measured tradeoffs, rejected candidate and why. No selection before the reproduced numbers exist.

**Qualification (2026-12-09):** Preview 0 is runnable (see below). `ludwig qualify` runs the fixture end to end on OCCT 7.9.3: `pass`, 139/139 checks, volume deltas below 1e-6 mm³ (2e-5 mm³ via the metre file); without `--features occt` it exits 3. Truck 0.6 fails 22 of 88 checks plus 5 steps (`crates/geometry-truck/README.md`). The kernel runs on a worker thread; past `--timeout` seconds the report ends with a failing `watchdog` step. Timings are recorded per step; peak memory is not yet.

**Acceptance:** operations 1 to 6 and the exchange check hold within tolerance, every failure case is a typed error with the document unchanged, and the run repeats with identical numbers. Timings and peak memory are recorded per step but not yet gated; the reference budgets come from the selected candidate's reproducible run.

## Preview 0: first testable build

```bash
cargo run -p ludwig-cli --features occt -- serve [DOCUMENT.json]   # Truck without --features occt
```

It prints a loopback URL with a session token. Open it in a browser with WebGL2. It runs the section 2 engine path on whichever kernel the binary was built with. OCCT is the default when built in, because it is the only candidate that passes milestone 1.

**Base features, in build order.** IDs refer to [docs/spec/FEATURES.md](docs/spec/FEATURES.md).

| # | Feature | IDs | State |
|---|---|---|---|
| 1 | Parametric part: arched or flat outline (width, side height, rise) or any line/arc loop, extruded to a depth, with rectangular through-openings | D-01, D-02, D-03 | Built |
| 2 | One shared definition placed as a grid of instances; one edit updates every instance, and transform-only edits rebuild no geometry | C-11 | Built |
| 3 | Typed commands (`ludwig_engine::command`), validated before any kernel call; named errors; the document is unchanged on failure | C-06, F-08 | Built |
| 4 | Dry-run preview while typing, commit on Enter | C-07, C-14 | Built |
| 5 | Revisions with stale-proposal rejection; undo and redo as new revisions | C-08, C-09, C-10 | Built |
| 6 | Volume per part and per instance set, area and bounds | 04 | Built in preview. Quality and backend capability reporting tracked under U5 |
| 7 | Versioned JSON save and reopen (`ludwig.document/1`) | C-01, C-05 | Built in preview. Save races and permanent identities tracked under U4 |
| 8 | STEP export per part in mm or m (AP242 on OCCT) | 09 | Built |
| 9 | Viewport: orbit, pan, zoom, fit, outlines, and a section plane on x, y or z | V-03, V-12 | Mesh clipping and analytic section overlay built (WebGL2). Filled cut faces follow the section projection milestone |
| 10 | Exact section loops and dimensions drawn on the cut: line lengths and arc radii from the kernel, one kernel call per distinct cut | 04, D-03 | Built (OCCT; Truck reports `kernel_unsupported`) |
| 11 | Picking, selection, and a measure tool snapping to exact vertices, edges and arc centres | V-08, D-08 | Naming built (OCCT): generative face and edge names in the mesh API, see DECISIONS. Next: face id-buffer picking, screen-space snapping to engine-sent targets, measure by name |
| 12 | Openings of any profile, and blind pockets | 03, 04 | Next |
| 13 | Per-instance placement: move, rotate, and mirror for handing | 11, C-02 | Next |
| 14 | Several parts and an outliner | 11 | Next |
| 15 | Sketching outlines in a construction plane with snapping | D-04, D-08, D-09 | Next |
| 16 | MCP over the same commands, with propose, approve and commit | C-13, 15 | 2D tools at N2; 3D commands after basic 3D |
| 17 | DXF profile in; DXF and dimensioned PDF out | 09, milestone 4 | Later |

**What to test:**
1. Change the width, side height, rise, depth, an opening, or the grid. All instances update, and the measured volume changes.
2. Try invalid values: an opening outside the outline, one within 0.1 mm of an edge, two overlapping openings, depth 0, or a rise over half the width. Each gives a named error, and the revision does not move.
3. Undo and redo with the buttons or Ctrl/Cmd+Z.
4. Turn on a section and move the slider. The blue loops and labels are the kernel's exact cut; at z = 45 the arc reads R1275.
5. Save, stop the server, then start it again on the same file.
6. Export STEP and open it in another tool.

`crates/cli/tests/engine_occt.rs` asserts the fixture volumes through this path (63457819.06421 mm³, and 61333819.06421 mm³ after the opening edit) to within 1e-6 relative. It also asserts the exact sections at z = 45 (R1275; 980, 1180, 1200, 1450) and x = 600 (90, 200, 220). `crates/preview/tests/session_api.rs` covers the API on Truck.

## 2. Establish the document and commands

Implement the minimum document for the fixture, typed modeling commands, expected-revision checks, preview, undo/redo and versioned save/reopen. Verify that changing a shared definition updates every instance, a failed edit preserves prior state, and a reopened document reproduces geometry and units. UI, MCP and the AI client submit the same commands through one validated dispatcher. See [the document and job contracts](docs/ARCHITECTURE.md), [scene graph](docs/spec/11-scene-graph-and-objects.md) and [operators](docs/spec/12-operator-tool-and-input.md).

## 3. Qualify the native harness and MCP

During shared 2D, serve the drafting tools over stdio MCP (N2) and score saved drafting tasks through the same command session. After basic 3D, exercise drawing, snapping, sectioning, measuring and editing a solid in the native host. Run the same edit through local MCP and the built-in harness. Verify the proposed changes, final dimensions, rejection of a stale proposal and single-step undo from either client.

**What to test (MCP, N2):** add `ludwig draft mcp /path/to/book.json --approve ask` as a stdio server in an MCP
client that shows forms, and ask it to draw a line from (0,0) to (30,40) with a length check of 50. The client
shows a form, "Commit this drawing proposal? line on sheet-1: makes 1 item (length 50); 1 check passed.": untick
or decline it and the book stays as it was; tick it and the line is in the book when the pad opens it. A
headless client closes the form and is refused `not_answered`, nothing saved. With `--approve checked` the same
request commits once the client's own prompt allows the call.

Measure p95 frame time, snap latency and edit latency separately on the fixture and a larger instanced scene. Target a 16.7 ms frame budget for interactive orbit on the documented reference laptop. Establish edit and memory budgets from the first measurements.

Expose the implemented operators and commands to the AI client through a generated tool schema, bounded inspection and exact measurement, typed plans validated before execution, and propose/approve/commit with provenance. See [operators](docs/spec/12-operator-tool-and-input.md) and [AI and agent integration](docs/spec/15-ai-and-agent-integration.md).

## 4. Ship the offline desktop workflow

Package the browser editor and local engine for downloadable desktop builds. Validate on clean target machines. A user should open a DXF profile, model a part, save and reopen the project offline, then issue a STEP solid and a dimensioned vector PDF. Verify units, placement, curves and dimensions in independent receiving tools. Publish the subset of entities tested for each format.

## 5. Connect projects to construction workflows

Link IFC models, preserve source identities across revisions and issue BCF findings. Test a changed opening against its schedule and factory export. Open the issue in two independent viewers. Pilot the workflow with a work preparer and measure unaided completion, time per revision and accepted discrepancies.

## 6. Pilot the paid service

Use the same engine in a hosted worker for repeatable checks, batch fabrication packages and revision-linked client presentations. Start with one repeated handoff from a pilot firm. Expand when a customer pays to continue and the outputs can be reproduced from the project revision and workflow settings.
