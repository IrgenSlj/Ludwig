# Ludwig engineering review

15 December 2026 · Baseline `2a7b204` · Preparation for the next implementation session

This review records the baseline and the engineering evidence used to set priorities. [The current
plan](../PLAN.md#now-and-next) owns implementation order and follow-on milestones.

## What existed at the baseline

At `2a7b204`, fixed-radius tangency was available on the `circle` row. The CLI reported nine callable rows and
11 reference kinds. The CLI and loopback server inspected a saved snapshot, and the agent port offered callable
rows, dry proposals and commit. Live inspection, a stream decoder and an executable agent loop were open.
The [checkpoint](../PLAN.md#now-and-next) records which slices passed since.

The crate split still fits the work. `plane` and `math` own analytic construction. `drafting` resolves book
references for hand tools and typed calls. `sketchbook` owns the 2D writer and persistence. The agent consumes a
narrow document port, and the native host owns provider I/O and approval. The 3D engine has its own typed commands
and a revision-checked dry run. Keep both writers and qualify a common protocol when the first 3D operation can
meet it. [Workspace map](WORKSPACE.md) · [2D command steps](PLANE.md) · [3D
session](../crates/engine/src/session.rs)

## Highest-priority findings

| Priority | Evidence | Fix and acceptance |
| --- | --- | --- |
| Before relying on native OCCT | The first parallel integration run aborted. The crash stack reaches OCCT’s shared `Message_Messenger::RemovePrinters` from `new_session`. One serial and three parallel retries passed. Every open mutates the shared messenger. | Fix in `geometry-occt`. Prefer scoped diagnostics. If the bridge needs process-wide initialization, do it once and fix its order relative to first kernel use. Stress parallel opens, sections and STEP translation in fresh processes. Verify qualification stdout stays valid JSON. [Bridge](../crates/geometry-occt/cpp/bridge.cpp#L112) |
| Before durable 3D references | Reproduced through the Wasm preview routes. Expanding the fixture array to 4 × 2 allocates instance IDs 9 and 10. Undo and then expanding to 3 × 3 reuses both for a new layout. At exactly 200 edits only 199 were undoable. | In `engine`, make the committed allocator high-water mark independent of restored snapshots and keep it on save. Separate transition application from history bookkeeping so undo applies no forward-history trimming. Test branching, the full history boundary, redo, failed edits and reopen. Keep grid-cell identity under repitch and column changes before drawings name occurrences. [History](../crates/engine/src/session.rs#L145) · [Allocator](../crates/engine/src/model.rs#L196) |
| Before a live 2D model can write | `Document::propose` has no expected base or explicit sheet. A drafting Wasm replay kept the same base when switching sheets, then committed the same Line request on the newly active sheet. `Pad::call` binds the base after running the call. The approval must carry the read context as well as the proposal identity. | Pin the session, revision and target sheet at inspection. Validate them before preview and apply, and put the actual sheet in the proposal record. Route approval by exact ID and base through the host. Exercise an intervening hand edit, same-revision sheet switch, supersession, malformed model tool output and failed checks. [Document port](../crates/agent/src/port.rs) · [Proposal writer](../crates/sketchbook/src/pad/call.rs#L131) |
| Before publishing changes to both browser modules | The Pages run has **463 B** of compressed Pad headroom and **1,037 B** for drafting. The build, interaction and transfer checks run only on `main` or dispatch. The published graph contains Truck, which the shipped-graph `cargo deny` configuration excludes. | Build and run the Wasm checks on PRs before publishing. Measure the staged HTML, JS and selected module as well as each Wasm budget. Add a deployed dependency inventory and advisory check with an explicit policy for the test build. Keep the shipped-graph gate. [Site workflow](../.github/workflows/site.yml) · [Supply-chain policy](../deny.toml) |

## Architecture and engineering work

**Build a shared, small read path.** Move sheet and item summaries into `sketchbook` and keep the saved CLI's
formats and offsets compatible. The live adapter adds session/revision scope, deterministic ordering, bounded page
and byte counts, units/frame and placed bounds. Separate full detail from list summaries. The CLI bounds list
counts to 64 and can return a whole exact item. Start with line and path measurements, including authored circles
and item scale. Label unsupported measurements explicitly. Live reads say which revision produced them. Add an
index only when dense fixtures show the cost. [Saved reader](../crates/cli/src/draft.rs) · [Geometry
cache](../crates/sketchbook/src/cache.rs)

**Use outcome evidence for approvals.** Keep legacy length checks readable when adding a tagged check. Add radius
and closure when a task uses them. Return measurement units and the affected IDs. Today length checks address newly
made paths, and a move can pass an empty list of checks, so the first transform acceptance must assert final
geometry independently. Keep one approval and one undo for one accepted transaction. Add reference-based checks
when exact measurements exist for them. The 2D proposal path clones a book and 3D preview can rebuild twice.
Measure both on dense drawings before changing the snapshot strategy or adding job infrastructure. [Checks and
proposal](../crates/sketchbook/src/pad/call.rs) · [3D transition](../crates/engine/src/session.rs#L221)

**Keep constructions, references and display consistent.** The next `plane` change is an M4.4 experiment with fixed
three-line, two-line/one-circle, one-line/two-circle and three-circle cases. Record expected distinct candidates
and contact residuals. Cover no solution, degenerate families, nearly coincident inputs and large translations. Use
closed-form expectations and the pinned OCCT oracle. Fix answer ordering and contact validity before adding
bounded-span selection to drafting. If the experiment overruns its timebox, keep the fixture and move on to M4.5's
analytic hit and drawing agreement. Keep the open large-coordinate plane and profile cases under U3 before they
feed qualified 3D. [M4 plan](PLANE.md#m4-circle-and-arc) · [Numeric backlog](BACKLOG.md#u-model-drawing-and-agent)

**Finish one Pad routing operation end to end.** Use painted paper footprints and one set of exact line interval
boundaries for both preview and commit. Cover transparent sheets, locked opaque occlusion, hidden sheets,
edge/corner contacts and the fallback endless sheet. A three-paper gesture, every fragment and any new sheet share
one undo step and survive reopen with the same endpoints. Keep freehand as a later slice with continuity, raw
pressure and taper fixtures. For durability, keep the current recovery copy and sequential stale-tab checks. Prove
simultaneous writes and migrations in a real browser before adding recent projects. [Sheet-routing
contract](SKETCHBOOK.md#layers-references-and-recent-projects) · [Autosave](../apps/pad/autosave.js)

**Harden Preview 0 before treating it as a 3D comparison host.** Key rendered geometry by a mesh content generation
and ignore asynchronous responses for stale scene or cut inputs. The client uses the part report as its mesh-change
signal. Separate topology and measurement quality in the public capability response, and add file reopen to the
browser host. Native saves use a fixed sibling temp filename and have no on-disk base comparison. Set exclusive
temporary creation, replacement and durability semantics, and cover a concurrent or intervening save before
offering shared writers. Keep `ludwig.document/1` migration fixtures when adding durable document and
saved-revision identity. [Mesh refresh](../apps/web/index.html#L96) · [Browser save](../apps/web/index.html#L492) ·
[Native save](../crates/engine/src/persist.rs#L27)

**Use CI to enforce the host boundaries.** Add a PR build-only site job and a WASI lane for math, plane and
drafting. Pin the Node version used to measure transfer. Put OCCT in a separate pinned job using the shipped
feature selection. Record crash artifacts and qualification output. Keep timing gates generous on shared runners
and publish samples. Move the dependency rule test to Cargo metadata so it resolves package aliases and tells
normal, optional, build and dev edges apart. Assert that the Pad and drafting Wasm graphs stay isolated from
`agent` and `llm`. [Rust CI](../.github/workflows/rust.yml) · [Layering test](../crates/qualify/tests/layering.rs)
· [Current spec map](spec/README.md)

## The optional AI module

Use one native harness with composable configuration. Keep provider event decoding in `llm`, document tools and
bounded orchestration in `agent`, and sockets, approval, cancellation and outputs in the host. Reuse tested stream
assembly and loop behavior from the project owner’s other Rust agent project where it fits. Start with one tested
dialect and a scripted driver. Apply the prior Pi-style lessons in Ludwig terms: a small tool surface, short
context, recoverable task state and fresh scoped workers when a workflow needs them. Keep one coordinator
responsible for acceptance and budget. A specialist receives only the task, selected objects, allowed tool scope,
revision and expected result.

| Axis | Responsibility | First useful combinations |
| --- | --- | --- |
| Role | Focus, vocabulary, tool subset and escalation | Drafter, architect/designer, engineer, contractor, visualizer/artist, CNC controller |
| Phase | Evidence required, artifact policy and finish criteria | Concept alternatives, design development and dimensions, technical coordination, production and fabrication, presentation and issue |
| Host capabilities and project grants | Assist, Pro or Studio capabilities, actual read scope, available commands, approval and output permissions | A 2D drafter doing technical detailing can propose a checked path. An engineer can review exact section evidence once the 3D host qualifies it. A fabrication role can prepare a reviewable package when export qualifies. |

Implement the intersection as a small typed recipe for an actual workflow. Effective access is the intersection of
role, phase, host and explicit grants. Descriptions guide the model; the dispatcher enforces access. For the first
task, use one drafter recipe with a sheet scope and an exact check. Add another combination after a fixture shows
what changes. Specialists, when introduced, can inspect and propose. The host approves the tied proposal. The first
scripted host can supply a test approval. A live model waits for host approval unless a future scoped workflow
grants it explicitly.

Turning AI off cancels its worker and invalidates unapproved agent work. The native editing session, manual
commands, deterministic local rules and saved books stay usable. Offline automation submits typed operations
through the same writer. Keep provider responses, role prompts and private working context outside document files.
Validate tool argument assembly, cancellation and limits before forwarding work. Budget returned bytes, tool calls
and elapsed time per task. Report token usage if the provider supplies it. Evaluate speed and token use alongside
final geometry, check satisfaction and unintended writes. [Native loop plan](AGENT-MODEL.md#hosts)

## Export quality and cost

Keep the viewport's raster Plot for visual snapshots. For an issued scaled drawing, start with one vector A4 page
with a known 1:50 view. Use one revision-bound projection for drawing and export and keep analytic lines/arcs,
lineweights, paper dimensions, units and scale where supported. Rasterize only layers that require it, such as a
frozen screen image, at a documented effective resolution. An independent reader must measure a 1,000 mm model line
at **20 mm** on the page across viewport zooms and device densities. Check page dimensions, legible text, clipping,
and arc fidelity. [Drawings and edit-through](AGENT-MODEL.md#drawings-and-edits-through-drawings) · [Plot
behavior](SKETCHBOOK.md)

Start the 3D handoff with the existing arched frame, one opening change and its affected instances. Capture source
revision, units, projection/export settings and the output result. Qualify AP242 in an independent tool and a
receiving application before advertising exchange. Check circle preservation, placement, units, volume and
round-trip loss. Record bytes and export time on that fixture. Export work can be retried from the approved
revision without replaying the edit. [Qualification milestone](../PLAN.md#1-qualify-the-3d-comparison-backends) ·
[Drawing fixture](../fixtures/modeling/frame-detail.md)

## Verified baseline

| Check | Result at `2a7b204` |
| --- | --- |
| Rust and supply chain | Format, workspace Clippy, workspace tests with warnings denied (**547**), and shipped-graph `cargo deny` passed. |
| WASI and local browser | **183** tests across math, plane and drafting. The staged site’s Wasm checks passed. Chrome at 390 × 844 reproduced the numeric two-tangent circle, matched its typed geometry and undid it once. |
| Native OCCT 7.9.3 | Frame qualification **139/139**. Engine integration passed on serial and repeated parallel retries after one native abort. With shipped features, the serial engine tests and the 139 checks also passed. Independent exchange and a second-machine build remain open. |
| GitHub Actions and Pages | Rust and Test site succeeded for the audited commit. The live landing, Pad, drafting and Ludwig pages reported build `2a7b204`. The Pages runner measured **165,425 / 165,888 B** gzip for Pad, **209,907 / 210,944 B** for drafting and **527,585 / 786,432 B** for the 3D test engine. |

Local checks ran on macOS ARM64 with Rust 1.95.0 and Node 26.14.0. On the staged local site, Pad’s 30 HTML/JS files
total about 104 KB when gzipped separately, before the selected Wasm module. Deployed transfer, browser paint and
time to first useful input still need measurement. The code review and targeted probes leave independent STEP
import, physical print, simultaneous browser writes and physical pen testing open. [Development
commands](../DEVELOPMENT.md) · [Pad Wasm budget](../tools/pad-check.mjs) · [Preview Wasm
budget](../tools/web-check.mjs)
