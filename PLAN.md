# Development plan

Modes, module map, flows and build order: [docs/MASTERPLAN.md](docs/MASTERPLAN.md). The engineering spec, which the milestones below consume: [docs/spec/README.md](docs/spec/README.md). Every owner request for the pad, the design and the base, with its stage and state: [docs/BACKLOG.md](docs/BACKLOG.md).

**Status (2026-12-15).** Ludwig 2D and Pad share commands, data and tests. Line, Polyline, Move, Copy, Rotate,
Mirror, Scale, Circle and Arc work by hand and through typed proposals. CLI and loopback inspection read saved books.
Browser autosave follows committed edits and protects unreadable or newer browser copies.
The [Screen layer](docs/SKETCHBOOK.md#screen-layer) shows a user-selected live view beneath the browser Pad's sheets.
Pad's [instrument edges and controls](docs/SKETCHBOOK.md#drawing-against-instruments) have width-aware alignment,
repositionable move and rotate controls, and custom shaper and protractor sizes.
The [stroke stabilization range](docs/SKETCHBOOK.md#stroke-stabilization) keeps original samples and offers
raw, medium-specific and adjustable assisted ink.
Pad's view pass adds the wider touch band, paper-only opacity, the rounded-square keys, direct zoom/pan, and
raster Plot view. Selected keys use one inner outline, and Zoom to selection uses a framed object icon.
Touch taps release the hover face. Paper hit tests use the painted cut or torn edge. Visible ink
keeps its stored opacity through translucent overlays. The size wheel shows the full nominal
stroke width at the top stop.
Live sharing has its own button and a floating stop control.
The [next document work](docs/SKETCHBOOK.md#layers-references-and-recent-projects) covers routing a stroke across
visible sheets, placed images and PDF pages, freezing Screen into an attachment, and recent projects.

Circle and arc constructions, pointer tools and saved carriers are verified. Polyline tangent continuation and
the fixed-radius solver for two tangent carriers are built.

The [small native 2D harness](docs/AGENT-MODEL.md#the-native-loop) starts during shared 2D. The scaffold has model
stream types and a document port over the Pad session's callable rows, checked dry proposals and commit by
proposal ID and base revision. Bounded live inspection, stream decoding and a runnable loop are future slices.
Basic 3D follows shared 2D. The full native harness and MCP complete the base package after basic 3D. CAD, BIM
and CNC enter through phase-specific workflows. Standalone Pad release follows Ludwig 2D.

**Next session**

- **2D kernel and drafting.** Resume [step 4.3b](docs/PLANE.md#m4-circle-and-arc). Qualify branch selection on finite spans and
  verify the same analytic circle through pointer preview, a checked call and reopen. The Linux Pages build
  at `5ce92a3` measured 204,619 of 204,800 B gzip for drafting and 164,874 of 165,888 B for Pad. Check
  transfer headroom before enabling the drafting tool and verify the published build ID after pushing.
- **2D harness.** Begin [U11's command contracts](docs/AGENT-MODEL.md#the-native-loop) with callable examples and
  reference discovery. Add distinct refusal codes and share bounded inspection with the saved-book CLI.
  Qualify the loop on scripted drafting tasks before running it against a local model. Keep the provider and loop
  outside the drawing Wasm.
- **Pad.** Qualify a three-paper straight line before freehand routing, including undo and reopen. The
  [engineering backlog](docs/BACKLOG.md#u-model-drawing-and-agent) tracks durability, references and drawing work.

## Where each part stands

**Own kernel (2026-12-12):** stage K0 is the base crate `crates/math`, under material and the sketchbook (numeric model, typed values, exact predicates, rigid transforms, closed-form line/plane/circle intersections, loop areas). It reproduces the fixture's areas and arch intersections, bit-identical on native and wasm. Next: K1 topology in a new `crates/kernel`, after its data model is agreed (docs/KERNEL.md); R7.8 frames it.

**Sketchbook and Ludwig Pad (2026-12-13):** `crates/sketchbook` holds every rule in layers, with the `pad` session as single writer ([docs/SKETCHBOOK.md](docs/SKETCHBOOK.md)); `crates/sketchbook-web` compiles it to wasm and `apps/pad/` only paints. Done: S1–S5, the size pass, W0–W1, S6.1–S6.3, R1–R6 and R7.1–R7.4 (each item's state in BACKLOG, the reasons in DECISIONS). After the base: S6.4 WebGL2 sheets, S6.5–S6.7, S7, S8, W2.

**Materials (2026-12-12):** `crates/material` M1: section hatches as line families in the common hatch-pattern text format, an exact clip with holes, a 15-material metric catalogue after DIN 1356-1 practice, pens by scale; hatch bits pinned on wasm. Next: M2 cell patterns (insulation, timber along the grain, gravel), then drawings call it.

## 1. Qualify the 3D comparison backends

Run the same headless sequence on two open-source kernel candidates: sketch, extrude, cut, instance, edit one shared dimension, section and export STEP. Include a near-coincident cut and an invalid profile. Check valid topology, dimensions within a declared tolerance, failure recovery and units after reopening the export in an independent tool. Record reference hardware, build and redistribution requirements, timings and peak memory. Record the comparison backends and measured tradeoffs once reproducible. Ludwig develops its own kernel in the order above. Machine-specific research stays local.

- [x] Fixture: invented arched frame detail in `fixtures/modeling/frame-detail.md` and `.json` (`ludwig.fixture/1`). Local origin, profile 1200 × 1600 with a radius 1275 arc, depth 90, 980 × 1180 through opening edited to 1000, six occurrences at 1350 × 1750 pitch, section at z = 45, separate EPSG:28992 map conversion. Oracle values derived analytically; 0.01 mm linear, 1e-6 relative with absolute floors; six failure cases plus a nearby valid cut.
- [x] Harness: one neutral runner that reads `frame-detail.json` and drives a candidate through the eight operations. Kernel-specific code sits behind a narrow adapter; the runner, expectations and report format are shared. The failure cases run in fresh documents and must not mutate state.
- [x] Candidate A, Open CASCADE 7.9.3 behind the owned bridge (`crates/geometry-occt`). Shapes stay in a C++ session; Rust holds transient `ShapeKey`s; OCCT exceptions become typed `KernelError`s. 139/139 checks pass on one Mac; repeated runs give identical numbers.
- [x] Candidate B, Truck, same fixture and runner, no special-cased operations.
- [ ] Exchange: reopen each STEP AP242 export in an independent tool. Check units, volume, bbox, circle entity for the arc, and second-round-trip losses. Publish the tested entity subset.
- [ ] Reproduce the better run on a second machine or a clean build with the same numbers.
- [ ] Decision record in `docs/decisions/kernel.md`: backend, license and redistribution obligations, measured tradeoffs, rejected candidate and why. No selection before the reproduced numbers exist.

**Qualification (2026-12-09):** Preview 0 is runnable (see below). `ludwig qualify` runs the fixture end to end on OCCT 7.9.3 (Homebrew, Apple Silicon): profile, prism, through-cut, validation, measurement, six occurrences, width edit with a stale-revision rejection, section with an analytic R1275 edge, AP242 STEP in mm and m with a second round trip, six failure cases with the state unchanged, the nearby valid cut and the georeference check. Verdict `pass`, 139/139 checks, volume deltas below 1e-6 mm³ (2e-5 mm³ via the metre file). Without `--features occt` it exits 3. Truck 0.6 (`--backend truck`) runs in 1.1 s and fails 22 of 88 checks plus 5 steps: no exact volume, no boolean verification, no analytic circle or plane section, STEP AP214 in mm only (`crates/geometry-truck/README.md`). `ludwig qualify` runs the kernel on a worker thread and writes a partial report with a failing `watchdog` step if nothing completes within `--timeout` seconds. Next: an independent STEP analyser and a receiving application on the exported files; a clean second build reproducing the numbers; then the decision record. Timings are recorded per step; peak memory is not yet.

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
| 9 | Viewport: orbit, pan, zoom, fit, outlines, and a section plane on x, y or z with capped cuts | V-03, V-12 | Built (WebGL2) |
| 10 | Exact section loops and dimensions drawn on the cut: line lengths and arc radii from the kernel, one kernel call per distinct cut | 04, D-03 | Built (OCCT; Truck reports `kernel_unsupported`) |
| 11 | Picking, selection, and a measure tool snapping to exact vertices, edges and arc centres | V-08, D-08 | Naming built (OCCT): generative face and edge names in the mesh API, see DECISIONS. Next: face id-buffer picking, screen-space snapping to engine-sent targets, measure by name |
| 12 | Openings of any profile, and blind pockets | 03, 04 | Next |
| 13 | Per-instance placement: move, rotate, and mirror for handing | 11, C-02 | Next |
| 14 | Several parts and an outliner | 11 | Next |
| 15 | Sketching outlines in a construction plane with snapping | D-04, D-08, D-09 | Next |
| 16 | MCP over the same commands, with propose, approve and commit | C-13, 15 | After basic 3D |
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

Implement the minimum document for the fixture, typed modeling commands, expected-revision checks, preview, undo/redo and versioned save/reopen. Verify that changing a shared definition updates every instance, a failed edit preserves prior state, and a reopened document reproduces geometry and units. Build the document and scene model, the operator/tool dispatch path and the job scheduler alongside it, so UI, MCP and the AI client all submit the same commands through one validated dispatcher; the shell, scene-graph, operator and job specifications are documents 10, 11, 12 and 14.

## 3. Qualify the native harness and MCP

During shared 2D, prove the small native harness against saved drafting tasks through the same command session. After basic 3D, exercise drawing, snapping, sectioning, measuring and editing a solid in the native host. Run the same edit through local MCP and the built-in harness. Verify the proposed changes, final dimensions, rejection of a stale proposal and single-step undo from either client.

Measure p95 frame time, snap latency and edit latency separately on the fixture and a larger instanced scene. Target a 16.7 ms frame budget for interactive orbit on the documented reference laptop. Establish edit and memory budgets from the first measurements.

Expose the same operator and command surface to the AI client: a generated tool schema, bounded inspection and exact measurement, typed plans validated before execution, and propose/approve/commit with provenance. The AI seam must not gain any edit the UI lacks. See documents 12, 13 and 15.

## 4. Ship the offline desktop workflow

Package the browser editor and local engine for downloadable desktop builds. Validate on clean target machines. A user should open a DXF profile, model a part, save and reopen the project offline, then issue a STEP solid and a dimensioned vector PDF. Verify units, placement, curves and dimensions in independent receiving tools. Publish the subset of entities tested for each format.

## 5. Connect projects to construction workflows

Link IFC models, preserve source identities across revisions and issue BCF findings. Test a changed opening against its schedule and factory export. Open the issue in two independent viewers. Pilot the workflow with a work preparer and measure unaided completion, time per revision and accepted discrepancies.

## 6. Pilot the paid service

Use the same engine in a hosted worker for repeatable checks, batch fabrication packages and revision-linked client presentations. Start with one repeated handoff from a pilot firm. Expand when a customer pays to continue and the outputs can be reproduced from the project revision and workflow settings.
