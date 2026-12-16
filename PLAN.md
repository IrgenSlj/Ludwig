# Development plan

Modes, module map, flows and build order: [docs/MASTERPLAN.md](docs/MASTERPLAN.md). The engineering spec, which the milestones below consume: [docs/spec/README.md](docs/spec/README.md). Every owner request for the pad, the design and the base, with its stage and state: [docs/BACKLOG.md](docs/BACKLOG.md).

**Status (2026-12-16).** Ludwig is one program on one site: the root is Ludwig 2D, and the key at the bottom left
opens the pad in front while Ludwig sleeps (decision "Ludwig is one program; the pad is its sketch supermode").
Ludwig 2D's commands (Line through Chamfer, Boundary, Area, the section hatch, dimensions) run by hand and by typed
call, equal to the bit on native and WASI, and over stdio MCP (`ludwig draft mcp BOOK`). The pad traces what
Ludwig shows and keeps a stopped share's last frame; a saved file carries its pictures. N7: every dimension kind is
measured, drawn and placed by pick and by call (12.1–12.4); next its qualification (12.5), then N8–N11. The agent
build waits until after N11. Preview 0 runs the 3D comparison host.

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

Done 2026-12-15/16: N1–N6c, V22, R8, V26, C1, C2, N5 and N5a (exits and receipts in git and BACKLOG). Dropped:
P1, the size pass (V28). Deferred: C3, splitting `sketchbook` (V30, decision "The sketchbook stays one crate until
the document and the pad have settled"). The modes are data (`ludwig_ops::modes`, COMMANDS "Modes"); the one Ludwig
plan's sharpen pass is in `lab/research/plan-review-2026-12-16/sharpen-one-ludwig.md`.

| # | Work | Exit | Plan |
|---|---|---|---|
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
have no slot yet, nor V45 (the pad picks Ludwig's sheets and views to trace). The agent build (N3's direct loop and the owner's host) starts after N11 (owner, 2026-12-16). During the 2D queue Preview 0 takes only the fixes that keep it a trustworthy comparison host.

## Follow-on architecture milestones

These milestones run in the established product order. Early tests can inform later decisions.

| --- | --- |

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
