# Development plan

Start with precise, interactive modeling. Joinery provides the first test detail. The core accepts general curves, solids and instances so the same tools serve other trades and makers. The engineering specification for the modelling and preview subsystems is in [docs/spec/README.md](docs/spec/README.md); the milestones below consume it.

## 1. Qualify the modeling kernel

Run the same headless sequence on two open-source kernel candidates: sketch, extrude, cut, instance, edit one shared dimension, section and export STEP. Include a near-coincident cut and an invalid profile. Check valid topology, dimensions within a declared tolerance, failure recovery and units after reopening the export in an independent tool. Record reference hardware, build and redistribution requirements, timings and peak memory. Commit the selected backend decision and measured tradeoffs once reproducible. Machine-specific research stays local.

- [x] Fixture: invented arched frame detail in `fixtures/modeling/frame-detail.md` and `.json` (`ludwig.fixture/1`). Local origin, profile 1200 × 1600 with a radius 1275 arc, depth 90, 980 × 1180 through opening edited to 1000, six occurrences at 1350 × 1750 pitch, section at z = 45, separate EPSG:28992 map conversion. Oracle values derived analytically; 0.01 mm linear, 1e-6 relative with absolute floors; six failure cases plus a nearby valid cut.
- [x] Harness: one neutral runner that reads `frame-detail.json` and drives a candidate through the eight operations. Kernel-specific code sits behind a narrow adapter; the runner, expectations and report format are shared. The failure cases run in fresh documents and must not mutate state.
- [x] Candidate A, Open CASCADE 7.9.3 behind the owned bridge (`crates/geometry-occt`). Shapes stay in a C++ session; Rust holds transient `ShapeKey`s; OCCT exceptions become typed `KernelError`s. 139/139 checks pass on one Mac; repeated runs give identical numbers.
- [x] Candidate B, Truck, same fixture and runner, no special-cased operations.
- [ ] Exchange: reopen each STEP AP242 export in an independent tool. Check units, volume, bbox, circle entity for the arc, and second-round-trip losses. Publish the tested entity subset.
- [ ] Reproduce the better run on a second machine or a clean build with the same numbers.
- [ ] Decision record in `docs/DECISIONS.md`: backend, license and redistribution obligations, measured tradeoffs, rejected candidate and why. No selection before the reproduced numbers exist.

**Status (2026-12-09):** `ludwig qualify` runs the fixture end to end on OCCT 7.9.3 (Homebrew, Apple Silicon): profile, prism, through-cut, validation, measurement, six occurrences, width edit with a stale-revision rejection, section with an analytic R1275 edge, AP242 STEP in mm and m with a second round trip, six failure cases with the state unchanged, the nearby valid cut and the georeference check. Verdict `pass`, 139/139 checks, volume deltas below 1e-6 mm³ (2e-5 mm³ via the metre file). Without `--features occt` it exits 3. Truck 0.6 (`--backend truck`) completes the run in 1.1 s and fails 22 of 88 checks plus 5 steps. It has no exact volume (the mesh at 1e-2 mm is 700.9 mm³ low; 1e-3 mm is 43.8 mm³ low and takes 12 s and 553 MB; 1e-4 mm does not finish). It cannot verify a boolean result, and it has no analytic circle and no plane section. Its STEP is AP214 in mm only, and it cannot re-read its own export of the cut solid. Occurrences share the base solid because transforming boolean output hangs in Truck. Details are in `crates/geometry-truck/README.md`. `ludwig qualify` runs the kernel on a worker thread and writes a partial report with a failing `watchdog` step if nothing completes within `--timeout` seconds. Next: the NIST STEP File Analyzer and a receiving application on the exported files; a clean second build reproducing the numbers; then the decision record. Timings are recorded per step; peak memory is not yet.

**Acceptance:** operations 1 to 6 and the exchange check hold within tolerance, every failure case is a typed error with the document unchanged, and the run repeats with identical numbers. Timings and peak memory are recorded per step but not yet gated; the reference budgets come from the selected candidate's reproducible run.

## 2. Establish the document and commands

Implement the minimum document for the fixture, typed modeling commands, expected-revision checks, preview, undo/redo and versioned save/reopen. Verify that changing a shared definition updates every instance, a failed edit preserves prior state, and a reopened document reproduces geometry and units. Build the document and scene model, the operator/tool dispatch path and the job scheduler alongside it, so UI, MCP and the AI client all submit the same commands through one validated dispatcher; the shell, scene-graph, operator and job specifications are documents 10, 11, 12 and 14.

## 3. Prove interactive editing and MCP

Connect the browser viewport to the native engine. Draw and snap in a construction plane, orbit, section, measure and edit a solid with numeric input. Run the same edit through local MCP. Verify the proposed changes, final dimensions, rejection of a stale proposal and single-step undo from either client.

Measure p95 frame time, snap latency and edit latency separately on the fixture and a larger instanced scene. Target a 16.7 ms frame budget for interactive orbit on the documented reference laptop. Establish edit and memory budgets from the first measurements.

Expose the same operator and command surface to the AI client: a generated tool schema, bounded inspection and exact measurement, typed plans validated before execution, and propose/approve/commit with provenance. The AI seam must not gain any edit the UI lacks. See documents 12, 13 and 15.

## 4. Ship the offline desktop workflow

Package the browser editor and local engine for downloadable desktop builds. Validate on clean target machines. A user should open a DXF profile, model a part, save and reopen the project offline, then issue a STEP solid and a dimensioned vector PDF. Verify units, placement, curves and dimensions in independent receiving tools. Publish the subset of entities tested for each format.

## 5. Connect projects to construction workflows

Link IFC models, preserve source identities across revisions and issue BCF findings. Test a changed opening against its schedule and factory export. Open the issue in two independent viewers. Pilot the workflow with a work preparer and measure unaided completion, time per revision and accepted discrepancies.

## 6. Pilot the paid service

Use the same engine in a hosted worker for repeatable checks, batch fabrication packages and revision-linked client presentations. Start with one repeated handoff from a pilot firm. Expand when a customer pays to continue and the outputs can be reproduced from the project revision and workflow settings.
