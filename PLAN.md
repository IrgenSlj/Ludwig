# Development plan

[Product map](docs/MASTERPLAN.md) · [Rust boundaries](docs/WORKSPACE.md#migration-boundaries) · [Contracts](docs/ARCHITECTURE.md#project-architecture) · [Requests](docs/BACKLOG.md)

**Status (2026-12-22).** Ludwig is one program on one site: Ludwig 2D at the root, the pad in front of it by the key at the
bottom left.

- **2D** is qualified through N11, with Offset and Array since: by hand, by typed call and over stdio MCP
  (`ludwig draft mcp BOOK`), down to the issued page (SVG and PDF at true size).
- **The agent** draws in a saved book or beside the hand in an open window (`ludwig draft open BOOK`). A local 9B model got
  four of five tasks right with no wrong save. A hosted model is replayed, not yet tried on a real server.
- **3D:** our own solid kernel checks and measures bodies of flat faces, sweeps a region with holes, cuts sections and runs the
  3D engine for parts with straight outlines (K2a). Preview 0 runs the 3D comparison host.
- **Next: the ground under the linked opening**, steps G2 and G3, then L1. The drawing book is the one project document (V93).
- **Waiting on the owner:** the agent's look (N3.7d), V64 (holds V16 and V13), and a look at the changes listed in
  [BACKLOG](docs/BACKLOG.md#waiting-on-the-owner). None of them holds the next step.

## Now and next

This queue is the one order of work, and the one place for a step's state. [PLANE](docs/PLANE.md) (2D),
[KERNEL](docs/KERNEL.md) (solids), [AGENT-MODEL](docs/AGENT-MODEL.md) (the agent) and [BACKLOG](docs/BACKLOG.md) (requests)
point here. Done steps keep their receipts in git, BACKLOG and [PLANE "Reviews"](docs/PLANE.md#reviews).

**Each step.** Its exit only; types and the test first; one crate at a time; the diff reviewed; a three-line receipt (step,
exit, commit). A geometry step writes its exact invariants first: input order and reversal equal to the bit, Euler's count,
closed-form areas. A fix starts with a failing regression in the owning crate. A step that waits on the owner never holds
the next one. A step that reaches a client says what to try on the test site, checked on the published build.

**Checks.** The full checks run on the commit in the background while the next part is written; the push waits for green.
Measured 2026-12-22: 982 tests run in 15 s and a rebuild after an edit takes under 3 s, so no test is worth cutting. Waiting
on full checks took 95 minutes of 4.9 active hours. Measure again after the linked opening.

### The ground first (V95 to V97)

Why before L1: step L4 would make the 3D engine import the pad, and five specs with half of ARCHITECTURE describe a program we no
longer build. G1, a book kept in the browser's database, is done (2026-12-22).

| Step | Work | Done when |
|---|---|---|
| G2 | `sketchbook` splits: `book` (document, derived geometry, pages) and the pad (session, tools, instruments) | Every test passes unchanged but for its imports, the wasm modules keep their size within 1 %, and `book` names neither the pad nor `ops`' tools. |
| G3 | The general specs go (08, 09, 11, 12, FEATURES), and ARCHITECTURE's second document; rules still in force move to the documents in use | No link is dead, and no document describes a second project format. |

### The linked opening (Linked 2D, Linked opening and U5 in one)

One figure, one test scene that grows with the steps: the [flat frame](docs/KERNEL.md#flat-frame), shown at 1:50 and 1:10, six
copies in 3D, its opening widened to 1,000 mm. Rules: decision "The project is a book, and a page shows a figure through a
placed view". Done when [the acceptance test](docs/ARCHITECTURE.md#the-first-linked-project) passes by hand and by typed call.

| Step | Work | Done when |
|---|---|---|
| L1 | A placed view in the book, on screen and on the issued page | The frame is 24 mm wide at 1:50 and 120 mm at 1:10, in the scene and in the SVG, its lines equally wide in both. A view on scaled paper, of paper or with a scaling place is refused. Old books keep their bytes. |
| L2 | A span keeps its name through a trim, then dimensions through a view | A trimmed or split path keeps its spans' names, and old files keep their bytes. One edit on 10,000 paths with 1,000 dimensions takes under 2 ms (79 before). Both views read 1,000 after the edit, 20 mm and 100 mm on paper. The dimension moves with its view and a paper note stays put. A lost curve or figure leaves it unresolved, undo restores it, and points through two views are refused. |
| L3 | Placing a view, picking through it, and **Move edge** (V96): one side of a path moves by a distance and its neighbours follow | An opening goes from 980 to 1,000 mm about its centre in one undo, and an edge that would fold the shape is refused by name. For both commands one row serves the hand, the typed call and MCP, equal to the bit. A pick in either view names the same jamb. |
| L4 | Parts in the book, evaluated by the engine | Each of the six solids is 52,524,000 mm³ and loses 2,124,000 mm³. One undo restores drawing and solids. Reopening and rebuilding give the same geometry. The pad builds without 3D. |
| L5 | The edit as a proposal, and the browser | The proposal names the two jambs, six occurrences and the sheets it changes; a hand edit makes it stale. A missing or ambiguous face name blocks the write that needs it. The page wakes 3D only when asked, shows measurement quality apart from validity, and reopens. The separate 3D page goes, with `preview-web`, its check and the engine's own session and file; the local server and the file lock stay. |

### Drawings that can leave (V98)

| Step | Work | Done when |
|---|---|---|
| D1 | Text on Ludwig's drawings, and a title block | A label and a title block are placed by hand and by call, and issue as SVG and PDF in our lettering. The owner says what the block holds. |
| D2 | DXF out, then in, for a stated subset | The linked opening's sheets open in an independent reader with true sizes and arcs kept as arcs. Each loss is listed. Research the subset first. |

### Solids with arcs, then cuts (K2b and K3 in one)

Arcs come first: they change what a body stores, and a cut reads it. Nothing in the 3D engine cuts bodies yet, so no step waits.

| Step | Work | Done when |
|---|---|---|
| S1 | Curved edges and cylinder faces: sweep, section, measures, body check, display | The arched frame runs through the engine on our kernel with the fixture's values. A pair of faces the check can't judge is refused by name. The default build then uses our kernel, and Truck goes with its five libraries. OCCT stays as the independent check. |
| S2 | Union, cut and common of flat faces, on bodies that may have curved ones elsewhere | The arched-frame qualification passes on our kernel, STEP aside (K5). The flat frame cut from a box equals the swept one in volume, faces, winding and names. Near-coincident and touching cases give a checked body or a named refusal. First test: a box standing in the notch of a U-shaped prism is two shells. |
| S3 | Cuts through curved faces | A round column and a curved wall with an opening match closed forms and OCCT. |

### After that

| Step | Work | Done when |
|---|---|---|
| Drawing sets | K4, the shared plot (O4, O4a), Ludwig's views to trace in the pad (P4, V45): all three need projected views | Issue pinned plans and sections. Verify a revision across the set and a repeatable offline job. |
| The agent's panel | N3.7d, the chat (O6), the platen (N3) and the key layout (V16, V13), in one round once the owner's look and ranking (V64) are here; it may come earlier | The proposal shows on the drawing, and the panel's yes saves. Later the owner's host links the crate, when the table has a versioned interface. |
| U7 | Optional cleanup and meaning (V57) | Preserve rough intent. Review a proposed repair independently of classification. Reopen, undo and replay with the agent disabled. |
| K5, K6 | Detail, exchange and later geometry | Qualify by consuming use and independent checks under [KERNEL](docs/KERNEL.md#operations-and-queries-by-stage). Retire comparison code by capability. |

Kept in the backlog until linked views exist: Pad media and paper (S6.4 onward), cell patterns (material M2) and standalone
export. Deferred: C3, splitting `sketchbook` (V30). Product workflow selection stays with the owner. The milestones below give
scope and evidence.

## Follow-on architecture milestones

These milestones record scope and evidence. The queue above owns the order.

## 1. Qualify the 3D comparison backends

One neutral runner reads `fixtures/modeling/frame-detail.json` and drives any kernel through the same eight operations: sketch,
extrude, cut, instance, edit a shared dimension, section, STEP out and back. The values are derived by hand
([frame-detail.md](fixtures/modeling/frame-detail.md)); six failure cases and a near-coincident cut run in fresh documents.

- **OCCT 7.9.3 passes** 139 of 139 checks on one Mac (2026-12-09), volumes within 1e-6 mm³ (2e-5 through the metre file),
  with identical numbers on repeated runs. Without `--features occt` the command exits 3. Another program built on OCCT
  7.8.1 read both STEP files with the same bounds, volume and two R1275 edges.
- **Truck 0.6 fails** 22 of 88 checks and 5 steps (`crates/geometry-truck/README.md`). It goes at step S1.
- **Ours** passes the straight-outline fixtures; the arched one comes with S1 and S2.
- The kernel runs on a worker thread; past `--timeout` seconds the report ends with a failing `watchdog` step.

Open:

- [ ] Exchange: losses on a second round trip through a receiving application, more fixtures, the supported subset.
- [ ] The better run repeated on a second machine or a clean build with the same numbers.
- [ ] The baseline recorded with timings and peak memory, and comparison code out of the product build as our own
  capabilities qualify. Independent fixtures and a separate test runner stay until the comparison work ends.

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
