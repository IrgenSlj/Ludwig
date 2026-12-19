# Development plan

[Product map](docs/MASTERPLAN.md) · [Rust boundaries](docs/WORKSPACE.md#migration-boundaries) · [Contracts](docs/ARCHITECTURE.md#project-architecture) · [Requests](docs/BACKLOG.md)

**Status (2026-12-19).** Architecture approved. Start V51.4 with the two-writer regression below.
The approved structure guides incremental changes. Keep both existing file readers and the Pad working.
Ludwig is one program on one site: the root is Ludwig 2D, and the key at the bottom left
opens the pad in front while Ludwig sleeps (decision "Ludwig is one program; the pad is its sketch supermode").
Ludwig 2D's commands (Line through Chamfer, Boundary, Area, the section hatch, dimensions) run by hand and by typed
call, equal to the bit on native and WASI, and over stdio MCP (`ludwig draft mcp BOOK`). The pad traces what
Ludwig shows and keeps a stopped share's last frame; a saved file carries its pictures. Every dimension kind is
measured, drawn and placed by pick and by call, and qualified far out and in the page (N7); its number is drawn in
our own lettering (N8). A paper sheet saves as SVG and PDF at true size, from the file panel and `ludwig draft
svg|pdf`; the browser reads the SVG back in CI, and a PDF reader the PDF on this machine (N9, N10).
N11 is the next product acceptance. The agent build waits until after N11. Preview 0 runs the 3D comparison host.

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

Done 2026-12-15/17: N1–N10, V22, R8, V26, C1, C2, N5 and N5a (exits and receipts in git and BACKLOG). Dropped:
P1, the size pass (V28). Deferred: C3, splitting `sketchbook` (V30, decision "The sketchbook stays one crate until
the document and the pad have settled"). The modes are data (`ludwig_ops::modes`, COMMANDS "Modes"); the one Ludwig
plan's sharpen pass is in `lab/research/plan-review-2026-12-16/sharpen-one-ludwig.md`.

V51 numbers match the engineering review in `lab/research/engineering-review-2026-12-18/`. Read the rows in order.
Each fix starts with a failing regression in the owning crate. The rows carry the cases for a clean checkout.

**First session, V51.4.** Start in `crates/cli/tests/draft_mcp.rs` and `crates/cli/src/draft/mcp.rs`.
Use two stdio clients, distinct endpoints and a barrier after both proposals. Force contention at the file
transaction boundary. Assert the winner's actual coordinates on disk. Also inspect from an idle client
before it attempts a write. Today `Document::inspect` in `crates/agent/src/port.rs` borrows a snapshot.
Test the [save protocol](docs/ARCHITECTURE.md#evaluation-recovery-and-growth) across interruption and retry.
Then trace native open in `crates/cli/src/serve.rs` and save in `crates/preview/src/api.rs` through
`crates/engine/src/persist.rs`. Test competing first saves to a missing path. Split commits at green tests.
Run `cargo test --locked -p ludwig-cli --test draft_mcp` first. The full gates are in [AGENTS](AGENTS.md#steps-and-gates).

| Step | Work | Done when |
|---|---|---|
| V51.4 | Saved-book transactions (U4) | Two processes propose different lines from one base. The acknowledged line alone survives reopen, the loser sees a conflict, and a fresh inspection sees the winner. Test interruption and retry around replacement. Cover the native model save under the same rules. |
| V51.1 | Region construction | Close a radius 10 mm semicircle with its diameter shifted along itself by 0.0000008 mm. Both orders and directions give a valid loop or a named refusal through Rust, Wasm and MCP. The session remains usable. |
| V51.2 | True region boundaries | In a 10 mm square add a 3 mm inward spur and a loose stroke with displacement (2,1) mm. Boundary gives one outline, Area gives 100 mm² and 40 mm, and hatch agrees. Also test a real divider and a bridge to a hole. |
| V51.3 | Dimension references (U6) | Trim the right edge of a rectangle while keeping four spans. The dimension on the bottom midpoint stays there through undo, redo and reopen. Split or lost targets with no unique successor are visibly unresolved. Cover old books. |
| V51.9 | Placed vectors on paper | A 1 mm path scaled by 0.0000005 survives page conversion or returns a specific printable-geometry refusal. Verify omissions in the browser and CLI. |
| V51.8 | Issue calibration | An independent check reads the PDF viewport and converts 20 paper mm to 1,000 model mm. Changing only the conversion factor tenfold fails it. Retain the rendered page checks and track reader availability under Q22. |
| N11 | 2D acceptance | From a fresh sheet, set A4 and 1:50 by hand and through MCP. Snap and dimension a closed line-and-arc profile with a hole, edit a different edge, save, reopen and issue. Check references, lengths, holes and actual PDF calibration in both runs. |
| V51.10 | Interactive regions | Benchmark 64, 256 and 1,024 separate circles in the optimized analysis module. Repeated picks reuse unchanged geometry, agree with a clean build after edits and undo, and meet the existing hover gate. Record cold and warm work and peak memory separately. |

Continue in order. The screen review waits for the owner's workflow discussion (V64). Leave the layout
in place until then. Other work can proceed.

| Step | Work | Done when |
|---|---|---|
| N3 | Direct loop and owner's host after N11 | Replay the five drawing tasks through the [agent table](docs/AGENT-MODEL.md#hosts). Check the saved book, cancellation, stale input and budget stops. Keep live provider trials separate. |
| M9, M10 | Offset, then array | Each passes [PLANE](docs/PLANE.md#m9-offset-and-m10-array-after-the-2d-acceptance) by hand and by call. |
| V16, V13 | Screen and profiles | Review the owner's frequent commands. Round-trip a custom profile without changing command semantics. |
| Pad routing | Draw through painted papers | One line across three papers, one undo, reopen. Keep the existing pen, instrument, tracing and sleep checks. |
| U4, U5 | Prepare the comparison host | Preserve occurrence IDs through grid changes. Check mesh invalidation, reported measurement quality and browser reopen before relying on Preview 0. |

Then qualify the handoff from 2D and the comparison host.

| Step | Work | Done when |
|---|---|---|
| V51.6 | Profile and section integration (U3) | Use the shared local-origin maths. Squares of side 0.05 and 0.1 mm at 8.5 km retain orientation and area within the stored-coordinate budget. Include shallow arcs, holes and reversal. Update workspace edges and their checks together. |
| V51.5 | Section cache | Compare cached and individual cuts at Z = 45 mm. Include a second occurrence offset by 0.0005 mm and a 1,200 mm part tilted by 0.00004 rad. Check plane residuals, closure, dimensions and quality, also under mirror and reordered instances. |
| V51.7 | Generated face identity | Two openings with aligned heads and sills resolve to four distinct faces through edits, undo and reopen. Use generating spans and bounded support. Genuine ambiguity blocks dependent writes. Carry the fixture into our extrusion and cut stages. |

### From profiles to a linked project

| Step | Work | Done when |
|---|---|---|
| K1 | [Topology and checker](docs/KERNEL.md#k1-topology-and-validity) | Compare corner representations before fixing storage. Both box and opening pass. Deliberately damaged bodies fail for the right reason. |
| Linked 2D | Extract authored data at the first shared figure | Two scaled views share one editable figure. Old files open, paper annotations stay fixed and ambiguous dimensions are unresolved. |
| K2 | Region sweep and section, then separate Boolean tests | Check the polygonal prism and holes against analytic volume and cuts. Pass [the linked opening](docs/ARCHITECTURE.md#the-first-linked-project) by hand and through the same command port. Wake 3D only for qualified tools. |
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

First run a pinned drawing job twice offline with no server or model provider. Compare it with the same
job in an isolated worker. Pass [publication and recovery](docs/ARCHITECTURE.md#headless-jobs-and-publication)
and the [Studio review](docs/PROCESS.md#studio-records). Pilot one repeated client handoff through a
separate subscription host. Require repeat use and reproducible delivery before expanding the service.
