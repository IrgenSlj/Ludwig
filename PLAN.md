# Development plan

Start with precise, interactive modeling. Joinery provides the first test detail. The core accepts general curves, solids and instances so the same tools serve other trades and makers.

## 1. Qualify the modeling kernel

**Next session:** define an invented frame detail under `fixtures/modeling/` with a dimensioned profile, curved edge, opening, repeated instances and a large survey offset. Specify the expected dimensions and section shape on paper before testing a backend.

Run the same headless sequence on two open-source kernel candidates: sketch, extrude, cut, instance, edit one shared dimension, section and export STEP. Include a near-coincident cut and an invalid profile. Check valid topology, dimensions within a declared tolerance, failure recovery and units after reopening the export in an independent tool. Record reference hardware, build and redistribution requirements, timings and peak memory. Commit the selected backend decision and measured tradeoffs once reproducible. Machine-specific research stays local.

## 2. Establish the document and commands

Implement the minimum document for the fixture, typed modeling commands, expected-revision checks, preview, undo/redo and versioned save/reopen. Verify that changing a shared definition updates every instance, a failed edit preserves prior state, and a reopened document reproduces geometry and units.

## 3. Prove interactive editing and MCP

Connect the browser viewport to the native engine. Draw and snap in a construction plane, orbit, section, measure and edit a solid with numeric input. Run the same edit through local MCP. Verify the proposed changes, final dimensions, rejection of a stale proposal and single-step undo from either client.

Measure p95 frame time, snap latency and edit latency separately on the fixture and a larger instanced scene. Target a 16.7 ms frame budget for interactive orbit on the documented reference laptop. Establish edit and memory budgets from the first measurements.

## 4. Ship the offline desktop workflow

Package the browser editor and local engine for downloadable desktop builds. Validate on clean target machines. A user should open a DXF profile, model a part, save and reopen the project offline, then issue a STEP solid and a dimensioned vector PDF. Verify units, placement, curves and dimensions in independent receiving tools. Publish the subset of entities tested for each format.

## 5. Connect projects to construction workflows

Link IFC models, preserve source identities across revisions and issue BCF findings. Test a changed opening against its schedule and factory export. Open the issue in two independent viewers. Pilot the workflow with a work preparer and measure unaided completion, time per revision and accepted discrepancies.

## 6. Pilot the paid service

Use the same engine in a hosted worker for repeatable checks, batch fabrication packages and revision-linked client presentations. Start with one repeated handoff from a pilot firm. Expand when a customer pays to continue and the outputs can be reproduced from the project revision and workflow settings.
