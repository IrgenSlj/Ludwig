# Development plan

Start with precise, interactive modeling. Joinery provides the first test detail. The core accepts general curves, solids and instances so the same tools serve other trades and makers. The engineering specification for the modelling and preview subsystems is in [docs/spec/README.md](docs/spec/README.md); the milestones below consume it.

## 1. Qualify the modeling kernel

Run the same headless sequence on two open-source kernel candidates: sketch, extrude, cut, instance, edit one shared dimension, section and export STEP. Include a near-coincident cut and an invalid profile. Check valid topology, dimensions within a declared tolerance, failure recovery and units after reopening the export in an independent tool. Record reference hardware, build and redistribution requirements, timings and peak memory. Commit the selected backend decision and measured tradeoffs once reproducible. Machine-specific research stays local.

- [x] Fixture: invented arched window frame in `fixtures/modeling/frame-detail.md` and `.json`. Profile 1200 × 1600 with a radius 1275 arc, 980 × 1180 through opening, six instances at 1350 × 1750 pitch, EPSG:28992 origin. Expected areas, volumes, section area and exchange results derived analytically; tolerance 0.01 mm linear, 1e-6 relative; six failure cases.
- [ ] Harness: one neutral runner that reads `frame-detail.json` and drives a candidate through the eight operations. Kernel-specific code sits behind a narrow adapter; the runner, expectations and report format are shared. The failure cases run in fresh documents and must not mutate state.
- [ ] Candidate A, Open CASCADE behind the owned bridge. Record the bridge boundary and how shapes are kept private.
- [ ] Candidate B, Truck, same fixture and runner, no special-cased operations.
- [ ] Exchange: reopen each STEP AP242 export in an independent tool. Check units, volume, bbox, circle entity for the arc, and second-round-trip losses. Publish the tested entity subset.
- [ ] Reproduce the better run on a second machine or a clean build with the same numbers.
- [ ] Decision record in `docs/DECISIONS.md`: backend, license and redistribution obligations, measured tradeoffs, rejected candidate and why. No selection before the reproduced numbers exist.

**Status (2026-12-09):** the workspace builds and tests clean with `-D warnings`. `ludwig-geometry` holds units, budgets, profile validation (robust predicates, exact arc area, clearance for the near-coincident cut policy), placement, map conversion and the `KernelAdapter` trait. Removed the placeholder harness and demo. Next: rewrite `frame-detail.json`/`.md` to the revised fixture (90 mm depth, local origin, opening 980 → 1000, section z = 45, six failure cases plus a nearby valid cut, georeference test), then add `crates/geometry-occt` (cxx bridge, OCCT 7.9.3 via Homebrew) and `crates/qualify` (runner, report, `ludwig` CLI) per [docs/WORKSPACE.md](docs/WORKSPACE.md). The fixture values in spec documents 03, 04 and 07 still use the earlier parameterisation; align them with the fixture when it is rewritten.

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
