# Development plan

[Product map](docs/MASTERPLAN.md) · [Rust boundaries](docs/WORKSPACE.md#migration-boundaries) · [Contracts](docs/ARCHITECTURE.md#project-architecture) · [Requests](docs/BACKLOG.md)

**Status (2026-12-22).** Ludwig 2D is qualified through N11: Line through Offset and Array, regions, the section hatch,
every dimension kind and the issued page (SVG and PDF at true size), by hand, by typed call and over stdio MCP
(`ludwig draft mcp BOOK`). Saves, region boundaries, hover and the section cache meet the V51 rows done so far. N3's five
tasks replay from a script and over loopback, saving only on the person's yes at the terminal, and no, cancel, a
stale base and each budget stop leave the file byte for byte (N3.1 to N3.3). A local 9B model got four of the
five books right with no wrong save (N3.4). Offset and Array work by pick and by call (M9, M10).
Our own solid kernel has its first code (K1): it checks a body of flat faces, names what is wrong with a damaged one
and measures a sound one. It also sweeps a region with holes, cuts sections and runs the 3D engine for parts with straight
outlines (K2a). The agent also reaches a hosted model over HTTPS (N3.6),
replayed but not yet tried on a real server. The fixes from that trial are in (N3.5). A pad stroke lands on the papers it crosses (Pad routing). An agent draws in an open window beside the hand (`ludwig draft open BOOK`, N3.7a to c). Next is Linked 2D; N3.7d follows once its look is chosen. Waiting on the owner: V64 (workflow ranking, holds V16 and V13)
and a look at the ten changes built 2026-12-16 (V34–V38, V40–V43, V47). Ludwig is one program on
one site: the root is Ludwig 2D, and the key at the bottom left opens the pad in front while Ludwig sleeps
(decision "Ludwig is one program; the pad is its sketch supermode").
Preview 0 runs the 3D comparison host.

## Now and next

This queue is the one order of work. [PLANE](docs/PLANE.md) (the 2D kernel's steps), [AGENT-MODEL](docs/AGENT-MODEL.md)
(the agent's contracts) and [BACKLOG](docs/BACKLOG.md) (requests and their state) each keep a **Now** line that
points here. An item is done when its exit holds, its gates are green, and its sub-plan has a review line; an item
that reaches a client also says what to try on the test site, checked on the published build.

Each step: its exit only; types and the test first; `cargo check` and `cargo test -p` on one crate, the full
gates once at the end; review the diff, commit and push on green; a three-line receipt (step, exit, commit). A
geometry step writes its exact invariants first: input order and reversal equal to the bit, Euler's count,
closed-form areas.

Done steps keep their exits and receipts in git, BACKLOG and [PLANE "Reviews"](docs/PLANE.md#reviews). The order
comes from the reviews in `lab/research/plan-review-2026-12-15/` and `engineering-review-2026-12-18/` (the V51
rows); each V51 fix starts with a failing regression in the owning crate. On 2026-12-21 the owner left the order
to us: K1 came straight after offset, because our own solid kernel is the largest unknown on the way to a linked
project; array (done) and Pad routing, which nothing else needs, follow it. Later that day the order changed again, to
build nothing twice and meet the largest unknown sooner. V51.7 joined K2a: our sweep knows which segment made a face,
while the comparison kernels can only guess it back; until then they go on reporting such faces as ambiguous. The
linked opening comes before Booleans, because the sweep alone makes it. U4 and U5 are partly built; what is left moved
to the step that needs it. A step that waits on the owner never holds the next one. Deferred: C3, splitting
`sketchbook` (V30).

Measured 2026-12-21: the workspace tests take 22 s warm, CI's Rust gates 3 min and the site 2 min. Since then each
crate's integration tests are one binary (`tests/<crate>/main.rs`): the five gates side by side went from 84 to 59 s.

| Step | Work | Done when |
|---|---|---|
| N3.7 | The agent beside the hand | The app's agent panel and the owner's host form 2 over one loopback JSON-RPC with the session token ([hosts](docs/AGENT-MODEL.md#hosts)): an agent's commit and a hand edit meet in one writer, a stale proposal is refused, and the panel's yes saves. Form 3, linking the crate, follows when the table has a versioned interface. The writer lives where the hand draws: the open page makes every change, the program on the computer passes the agent's calls to it (owner, 2026-12-22). Steps: **a** a document port that asks an open page, passing the same tests as the port over a book (done 2026-12-22: `PageDocument`, `Pad::answer`); **b** the page's side: it answers, and an inspection says what the hand changed (done 2026-12-22: `apps/pad/beside.js`, `since`); **c** MCP by HTTP POST on the local server, a foreign `Origin` refused with 403 (done 2026-12-22: `ludwig draft open BOOK`, which also loads and saves the file); **d** the proposal shown on the drawing, and the panel, after the owner has seen a draft. |
| Pad routing | Draw through painted papers | Done 2026-12-22: lines, pen strokes (freehand, along a rule, stabilized) and compass arcs across three papers, with no jump, thinning or broken dash at a cut; one undo, reopen (`route`, `crossing`). Try on the test site: two sheets, the lower one selected, a wide marker or a dashed pen over the edge of the upper one. |

V16 and V13 (arrange the screen, custom profiles) wait for the owner's workflow review (V64); the layout stays
until then.

Then qualify the handoff from 2D and the comparison host.

| Step | Work | Done when |
|---|---|---|
| V51.6 | Profile and section integration (U3) | Done 2026-12-22: 3D profiles and sections measure with the shared local-origin maths; squares of 0.05 and 0.1 mm at 8.5 km keep direction and area within the spacing of stored coordinates, with shallow arcs, holes, loose joints, reversal, separate outers and islands. Two planes that meet near the edge of model space are no longer called parallel. `geometry` depends on `math`. |

### From profiles to a linked project

| Step | Work | Done when |
|---|---|---|
| K2a | Sweep a region with holes, and cut a section, in our own kernel | Done 2026-12-22: the flat frame's volume and section match their closed forms, and two openings with aligned heads and sills keep four distinct faces (V51.7's fixture) through edits, undo and reopen ([KERNEL](docs/KERNEL.md#k2a-sweep-and-section)). Nothing writes by a face's name yet, so refusing a write on an ambiguous one moved to Linked 2D. |
| Linked 2D | Extract authored data at the first shared figure | Two scaled views share one editable figure. Old files open, paper annotations stay fixed and ambiguous dimensions are unresolved. Occurrence IDs survive a grid change (the open part of U4). A missing or ambiguous face name gives a typed answer and blocks the write that depends on it. |
| Linked opening | The first linked project | Pass [the linked opening](docs/ARCHITECTURE.md#the-first-linked-project) by hand and through the same command port. The page wakes 3D only for qualified tools; first check in a browser what U5 still lacks: measurement quality shown apart from validity, and reopen. |
| K2b | Union, cut and common of flat-faced bodies | The flat frame cut from a box equals the swept one in volume, faces, winding and names. Near-coincident and touching cases give a checked body or a named refusal. |
| U7 | Optional cleanup and meaning | Preserve rough intent. Review a proposed repair independently of classification. Reopen, undo and replay with the agent disabled. |
| K3, K4 | Arches, then drawing sets | Reproduce the curved fixture, then issue pinned plans and sections. Verify a revision across the set and a repeatable offline job. |
| K5, K6 | Detail, exchange and later geometry | Qualify by consuming use and independent checks under [KERNEL](docs/KERNEL.md#operations-and-queries-by-stage). Retire comparison code by capability. |

Keep Pad media and paper (S6.4 onward), cell patterns (material M2), tracing chosen views (V45) and standalone
export in the backlog. Review their next slice at Pad routing and again when linked views exist. Product
workflow selection stays with the owner. The milestones below give scope and evidence.

## Follow-on architecture milestones

These milestones record scope and evidence. The queue above owns the order.

## 1. Qualify the 3D comparison backends

Run the same headless sequence on two open-source kernel candidates: sketch, extrude, cut, instance, edit one shared dimension, section and export STEP. Include a near-coincident cut and an invalid profile. Check valid topology, dimensions within a declared tolerance, failure recovery and units after reopening the export in an independent tool. Record reference hardware, build and redistribution requirements, timings and peak memory. Record the comparison backends and measured tradeoffs once reproducible. Ludwig develops its own kernel in the order above. Machine-specific research stays local.

- [x] Fixture: invented arched frame detail in `fixtures/modeling/frame-detail.md` and `.json` (`ludwig.fixture/1`). Local origin, profile 1200 × 1600 with a radius 1275 arc, depth 90, 980 × 1180 through opening edited to 1000, six occurrences at 1350 × 1750 pitch, section at z = 45, separate EPSG:28992 map conversion. Oracle values derived analytically; 0.01 mm linear, 1e-6 relative with absolute floors; six failure cases plus a nearby valid cut.
- [x] Harness: one neutral runner that reads `frame-detail.json` and drives a candidate through the eight operations. Kernel-specific code sits behind a narrow adapter; the runner, expectations and report format are shared. The failure cases run in fresh documents and must not mutate state.
- [x] Candidate A, Open CASCADE 7.9.3 behind the owned bridge (`crates/geometry-occt`). Shapes stay in a C++ session; Rust holds transient `ShapeKey`s; OCCT exceptions become typed `KernelError`s. 139/139 checks pass on one Mac; repeated runs give identical numbers.
- [x] Candidate B, Truck, same fixture and runner, no special-cased operations.
- [x] First receiving-app import: an open-source CAD application on OCCT 7.8.1 opened the millimetre and metre AP242 frame files. Both returned one valid solid, 1,200 × 1,600 × 90 mm bounds, 63,457,819.06423 mm³ volume and two R1275 circular edges.
- [ ] Exchange: qualify second-round-trip losses through a receiving application, additional fixtures and the supported entity subset.
- [ ] Reproduce the better run on a second machine or a clean build with the same numbers.
- [ ] Record the reproducible baseline and retire comparison code from the product build as our own capabilities qualify. Retain independent fixtures and a separate test runner until the comparison work ends.

**Qualification (2026-12-09):** Preview 0 is runnable (see below). `ludwig qualify` runs the fixture end to end on OCCT 7.9.3: `pass`, 139/139 checks, volume deltas below 1e-6 mm³ (2e-5 mm³ via the metre file); without `--features occt` it exits 3. Truck 0.6 fails 22 of 88 checks plus 5 steps (`crates/geometry-truck/README.md`). The kernel runs on a worker thread; past `--timeout` seconds the report ends with a failing `watchdog` step. Timings are recorded per step; peak memory is not yet.

**Acceptance:** operations 1 to 6 and the exchange check hold within tolerance, every failure case is a typed error with the document unchanged, and the run repeats with identical numbers. Timings and peak memory are recorded per step but not yet gated; the reference budgets come from the selected candidate's reproducible run.

## Preview 0: first testable build

```bash
cargo run -p ludwig-cli --features occt -- serve [DOCUMENT.json]   # Truck without --features occt
```

It prints a loopback URL with a session token. Open it in a browser with WebGL2. It runs the section 2 engine path on whichever kernel the binary was built with. OCCT is the default when built in, because it is the only candidate that passes milestone 1.

**What to test:**
1. Change the width, side height, rise, depth, an opening, or the grid. All instances update, and the measured volume changes.
2. Try invalid values: an opening outside the outline, one within 0.1 mm of an edge, two overlapping openings, depth 0, or a rise over half the width. Each gives a named error, and the revision does not move.
3. Undo and redo with the buttons or Ctrl/Cmd+Z.
4. Turn on a section and move the slider. The blue loops and labels are the kernel's exact cut; at z = 45 the arc reads R1275.
5. Save, stop the server, then start it again on the same file.
6. Export STEP and open it in another tool.

`crates/cli/tests/cli/engine_occt.rs` asserts the fixture volumes through this path (63457819.06421 mm³, and 61333819.06421 mm³ after the opening edit) to within 1e-6 relative. It also asserts the exact sections at z = 45 (R1275; 980, 1180, 1200, 1450) and x = 600 (90, 200, 220). `crates/preview/tests/preview/session_api.rs` covers the API on Truck.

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

First run a pinned drawing job twice offline with no server or model provider. Compare it with the same
job in an isolated worker. Pass [publication and recovery](docs/ARCHITECTURE.md#headless-jobs-and-publication)
and the [Studio review](docs/PROCESS.md#studio-records). Pilot one repeated client handoff through a
separate subscription host. Require repeat use and reproducible delivery before expanding the service.
