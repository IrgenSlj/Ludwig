# Backlog ledger: engineering and the agent

Part of the [backlog](../BACKLOG.md): Q–V: base and kernel, engineering, hosting, the model and agent, session follow-through, plan review. One row per owner request: id, the request in
our words, how, its stage and its state.

# Q. Base and kernel
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| Q1 | Clean the codebase of old and extra code and mark the base complete | Remove what nothing uses and what a later module replaced; one commit marks the base | R7 | planned |
| Q2 | Discuss the kernel's modules and compartments, so the 2D and then the 3D commands are built right | A paper for the owner: the kernel stages, the 2D compartments the commands need, the order | R7 | after Q1 |
| Q3 | Start the next session fresh with a retrospective and a critique, so the engineering improves | PLAN.md Status lists the measured inputs; findings go here or into "How the work runs"; a ground rule changes only with the owner | R7 | done (T1–T10) |
| Q4 | Start the kernel's research and development; write the commands one by one, most important first; the 2D part (x, y) first, which shares commands and features with the pad; clean room from the lab's studies, only the parts we need (owner, 2026-12-13) | The 2D compartments on K0 (curves, arrangement, regions, constructions, snaps) as the floor of K2–K4; commands ranked by dependency, then by use; a lab note per compartment from the papers; a de-risk experiment on the arrangement first; Q2's paper first | R7.6, R7.8 | accepted; planned below |
| Q5 | Coordinates precise to a millimetre at least; a strong snapping system; the vector depth the industry needs; each 2D command in Rust with the fewest dependencies, open source only; each tool's behaviour taken from the oracle first; the command order ours (owner, 2026-12-13) | Research in `lab/research/kernel-2d/` (done 2026-12-13). The model is f64 in mm: one step is 1.9e-9 mm at the ±10 km edge, decisions at 1e-6 mm; site coordinates stay a map conversion; only the screen's f32 is short (T11). Geometry is exact lines and circular arcs first, ellipses and splines at K6. A crate `plane` on `ludwig-math` alone (curves, intersections, index, arrangement, regions, constructions, snaps), no new dependency until text outlines. Snaps after snap-dragging: exact targets from the kernel, classes in priority then distance, tracking lines, each point keeps its construction. Before each command a black-box probe of the oracle into `fixtures/plane/`; tests compare areas, points and membership, never topology counts; the oracle's faults (fillet side by argument order, silent empty chamfers, collapse three ways, sharp miters that fail, crossings as zones) are decided our way. Order: `plane` P1–P3; line, polyline, erase with the core snaps; move, copy, rotate, mirror, scale; circle and arc; rectangle and polygon; trim and extend; fillet and chamfer; the arrangement experiment; offset; array; boundary, area, measure, hatch; dimension; text | R7.6, R7.8 | planned |
| Q6 | A good, detailed plan, then development and implementation; make sure we don't get lost in the complexity (owner, 2026-12-13) | `docs/PLANE.md`: the crate's modules, guard rails (one step per commit, only what the next command uses, a working slice before the arrangement, the hard part boxed with a stop rule, decisions at fixed steps, two milestones planned ahead, a review per milestone), the steps of M0–M2 and a line for each later milestone | R7.8 | planned; the work follows the file |
| Q7 | Old kernels' engineering is decades old: how Rust and today's technology change how their logic is built; agents may reach the kernel better than through command lists; yet Ludwig is for architects who realise their visions precisely with an agent, so their own hand on the 2D/3D model matters as much (owner, 2026-12-13) | The kernel is built for programs: typed, pure, deterministic functions with exact answers. Two equal surfaces sit over it: the architect's hand (tools, snaps, the pen) and the agent (batches whose inputs are references and values, never screen points; exact queries; checks; proposals with a diff). A snap's construction is the reference both use. `docs/PLANE.md` D5 at the M2 review, the experiment at step 2.4, research in `lab/research/agent-access/` | R7.8 | D5 decided at the M2 review (DECISIONS "An agent drives the 2D commands by references and batches, the hand by tools"); the dry call is PLANE 3.2 |

# T. Engineering (retrospective, 2026-12-13)

Kept, as measured: the exact rules in Rust behind a thin client (259 tests in `ludwig-sketchbook`, goldens, a
budget check that drives the module as the client does); one writer (the client only stores what `pad.book()`
returns); steps pushed one by one (R7: 23 commits, median 346 changed lines, against 2,800–4,200 for each of
S1–S5); undo as new edits; the own JSON reader and float parser (the module went from 639 to 435 KB raw).

| Id | Finding | Change | Stage | State |
|---|---|---|---|---|
| T1 | The sketchbook's inner layers are a rule with no test, and have drifted: 9 imports run against the table in `docs/SKETCHBOOK.md` (`model` uses `dimension` and `hatch`; `pen` uses `model` and `paint`; `view` uses `model`; `paper` uses `ground`; `pad`, `tool` and `tool/framer` use `scene`), and 5 modules sit in no layer (`cache`, `json`, `keyed`, `table`, `wire`; `sorted` moved to `ludwig-math`) | Give each module its layer; move the types that sit a layer too low, or correct the table where its order is wrong; then a test in the crate checks every `crate::` use against the table, as `crates/qualify/tests/layering.rs` does for crates | R7.7 | planned |
| T2 | Rules in the client: `keys.js` holds the hold, peek and leave timers and `full.js` reuses the hold; `rest.js` decides which keys rest, in what order, and that a press near resting keys wakes them and draws nothing | The press that wakes keys and draws nothing moves into the pad session, since it decides input; the timers wait on the owner (question 12) | R7.7 | decided 2026-12-16: the page may keep timers that only show and hide keys, their times from the display settings; the press that wakes keys moves into the session; built: each press carries `Resting` (clear, near, on), `Pad::wakes` decides, `rest.js` only shows and hides |
| T3 | Behaviour in the browser was checked by screenshots. The client's 3,259 lines of JavaScript have no test, and a scripted mouse drag cannot draw without the pen latch, so some behaviour (a stroke held to the glasses' rim) is pinned only by a Rust test | Replay scripted pen sessions (press, drag, latch, wake, rim) through the wasm bridge in Node, as `tools/pad-check.mjs` already drives it, and check the scene | R7.7 | planned |
| T4 | The budget checks run nowhere in CI: `site.yml` builds both modules but never runs `node tools/pad-check.mjs` or `node tools/web-check.mjs`, so a module over budget can be published | Run both in `site.yml` after the builds, so a broken budget stops the publish; measure the timing limits on the runner first | first | done: both run in `site.yml` and stop the publish, timings included: two runs sat under half of every timing budget (`docs/PLANE.md` 0.1) |
| T5 | 5 KB of headroom (155.0 of 160 KB gzip). Five commits bought bytes back, two of them inside features (17fb29a, e46fcbf). S6.4 paints sheets with WebGL2 in the client, which adds JavaScript that no budget counts | Before S6.4: the budget check also counts the client's JavaScript (gzip); what does not fit loads on first use (a second module, such as the desk's instruments), chosen by measurement, not trimmed inside feature commits | before S6.4 | planned |
| T6 | Files over the ~600-line rule: `crates/geometry/src/profile.rs` (791) and `docs/DECISIONS.md` (1,141, read whole by every agent) | Split `profile.rs` by concern; split DECISIONS by area (kernel, sketchbook and pad, application) behind an index | R7.7 | done: `profile/` is `mod.rs` (448), `curve.rs` (213), `intersect.rs` (158), public paths unchanged; DECISIONS.md is a 76-line index over `docs/decisions/` kernel (125), application (296), sketchbook (353), pad (369) |
| T7 | One public library function returns a `String` error, `ludwig_geometry::kernel::DisplayMesh::check`; every other library error is an enum | An error enum for it | R7.7 | planned |
| T8 | Pace: 84 commits in three days, 66 on 2026-12-12; 13 commits changed 1,000 lines or more (S1–S5, K0, the JSON codec, the contracts), too large to review | Commits of up to about 400 lines ("How the work runs") | — | done |
| T9 | Owner questions lost: 11 wait, and five of six parked in session notes were lost when the context was compressed | Each question gets its line under "Waiting on the owner" when it arises ("How the work runs") | — | done |
| T10 | The gates named neither `cargo deny` nor the budget checks, and no workflow ran the tests until 044a20f | The gates named in full ("How the work runs"); CI runs fmt, clippy, the tests and `cargo deny` | — | done (044a20f) |
| T11 | The web client multiplies view and model matrices in `Float32Array` (`apps/web/index.html`, `mul`, `lookAt`, `modelOf`). The eye and each instance's origin pass through f32, whose step is 1 mm at 10 km, so a part far from the origin jumps by up to 1 mm when zoomed in; the model itself is f64 (Q5) | Compose view × model in JavaScript numbers (f64) and upload one f32 matrix, which puts the eye at the origin (relative to the eye); a check in `tools/web-check.mjs` with a part at 9 km | after T4 | done: 2.5e-5 mm off at 9 km, against 0.6 mm before (`docs/PLANE.md` 0.2) |

# P. Hosting, the file key and the agent
| Id | Request | How | Stage | State |
|---|---|---|---|---|
| P1 | Ludwig and the pad on a public test site under the owner's GitHub Pages, to try on a tablet before they are ready | `.github/workflows/site.yml` builds the pad's module and `tools/site.mjs` the site on every push to main; each file carries the build id so a device never mixes two builds; Ludwig runs its engine in the page on the test kernel (`crates/preview-web`, `apps/web/engine.js`) | R3 | done |
| P2 | A round key with an X at the very bottom closes the pad and goes back to Ludwig, or to whichever program opened it; standalone there is no X | A host opens the pad with `?host=<name>`; only then is there a close key, at the very bottom under the rail. In a frame it posts `{ludwig:'pad', event:'close'}` to the host; opened as a page it goes back (`apps/pad/host.js`) | R3 | done |
| P3 | A key in Ludwig opens the pad; its command is PAD | Ludwig-only row `pad`, alias PAD (in the table, planned); opens the pad over the current view | R3 | row in; key planned |
| P4 | With Ludwig, the pad traces over the current view, with a key to reach any of Ludwig's sheets, plots and views | The pad's sheet takes the view's frame (O2); a key lists Ludwig's views to trace over | R3 | planned |
| P5 | A round key top left with the cross mark and no name is the file key: save, import, export; Settings (gear) inside it opens the settings; the book key at the foot goes | The file key heads the rail with the mark's red angles (from `tools/icons/mark.py`); its panel saves, opens, copies, pastes and exports an image, and its Settings row opens the settings (the pen latch, the screen size). The book key is gone. Import joins with W2 | R3 | done |
| P6 | Let the agent and the user work on the same drawing and see each other's changes | One document writer. The agent makes a dry proposal tied to a revision, the host approves that proposal, and a later hand edit makes the old proposal stale. The native 2D scaffold serves this through U11. Full native and MCP coverage follows Ludwig's basic 3D. | U11, then after basic 3D | 2D document port built |
| P7 | Rewrite the main README | What Ludwig is, how to try it, where it stands, how to build it (65862bf) | R3 | done |
| P8 | Recent projects with names and preview tiles in the File menu | [Project records, previews and autosave migration](../SKETCHBOOK.md#layers-references-and-recent-projects) | Pad document | planned |

# U. Model, drawing and agent

The [2D-first plan](../AGENT-MODEL.md) describes the contracts and acceptance tests. The existing command sequence in
[PLANE](../PLANE.md) remains the implementation order. Work from the review enters the crate or host that can
reproduce it.

| ID | Work | Order |
| --- | --- | --- |
| U1 | Bind approval to the actual proposal and require requested checks. Exercise same-revision supersession and stale commit across WASM. | Built with PLANE 3.3c |
| U2 | Protect Pad recovery and surface browser save failures. Validate historical books and physical print. Use atomic storage when simultaneous writers become a supported workflow. Keep standalone release after shared Ludwig 2D. | Restore, quota/retry and sequential stale-tab behavior verified in both browser modules. Atomic writes and print remain queued |
| U3 | Fix tangent residual, bounded plane intersection and large-origin profile cancellation. Add reproducible fixtures including disjoint section outers and nested loops. | Done 2026-12-22 (V51.6): areas from the boundary's own first point, sections with separate outers and islands, planes that meet near the edge of model space |
| U4 | Durable saved revision and identity migration, stable grid occurrences under array edits, and exclusive native save with an intervening-edit check. | Preview 0 now preserves allocated IDs across undo, redo, branch and reopen. The full 200-edit history boundary passes. The native save locks and checks for an intervening edit. A grid cell that survives a change keeps its occurrence's ID (since `4c6bd1e`, 2026-12-15). Done |
| U5 | Invalidate GPU geometry by content generation, separate shape validity from measurement quality, surface backend-specific capabilities, add reopen on the public preview and exercise each in a browser. | Mesh generations are built and tested. Left: measurement quality apart from validity, and reopen in a browser, in PLAN's Linked opening |
| U6 | Durable subentity lineage, deliberate profile handoff, associative sheets, driving vs measured dimensions, vector SVG/PDF with a physical-scale test and curve-aware hatch error. Pilot numeric input, close snaps and real pen/touch recovery. | Shared 2D, followed by derived 3D sections |
| U7 | Phase-specific typed assertions and lineage for concept refinement, anchored markup and the native host beyond U11. Compare live provider and MCP workflows against resulting state with scoped access and budgets. | After shared 2D and basic 3D |
| U8 | Public conformance packets, pinned oracle CI, independent STEP analysis and reopen, clean second build and timing/memory profiles. Cover native and WASM smoke tests before merge. Budget hosted/packaged graphs and page transfer, improve resolved layering checks, run a differential JSON compatibility corpus, measure dense snap and avoid duplicate geometry builds when justified. | Incrementally at each host and operation gate |
| U9 | Revision-linked vector issue, exact and qualified quantities and external IDs with map conversion. Verify a modest IFC/BCF exchange and run a human handoff pilot before expanding integrations. | After the first qualified 3D workflow |
| U10 | Ground inspection in saved sheet frames, stable IDs and the current command catalogue. | Saved-book CLI, loopback and scoped live inspection share the reader. Placed line and path measurements pass. |
| U11 | Small native 2D harness over the shared catalogue and writer, scored by scripted tasks on the final book. | Re-planned 2026-12-15 (V6, V7): one tool table in `ludwig-agent` served over stdio MCP first (PLAN N2), the direct loop and the owner's agent host drafted over it (N3). The scoped Line fixture and its refusals pass in Ludwig. |

# Session follow-through (2026-12-15)

- **Pad ink and instruments.** D13–D14: all usable edges, width-aware Outer/Centre/Inner alignment, movable
  handles, custom sizing and the touch band. B23–B24: key shape and states, redo, zoom and the full-width sample.
  E6: the raw-to-assisted range and the later model curve-fit command. O1c and O4a: authored opacity, visible-sheet
  drawing and faithful viewport Plot. The first open routing case is a line over three papers followed by one undo
  and reopen. A freehand split must preserve samples, pressure and taper across internal boundaries.
- **Screen, files and projects.** O1a–O1b: the red Share screen key, black stop state, floating Pad stop control,
  and browser-managed capture and focus. The attachment work still owns import, stacking, artboard, lock and
  freezing on stop. The same-viewport Ludwig overlay and a transparent desktop window have separate host tests. P8
  owns project names, preview tiles and migration of the single-slot autosave; the existing book must reopen before
  migration removes its old slot.
- **Product and engineering.** Q4–Q7 and [PLANE](../PLANE.md) own clean-room 2D commands and oracle evidence.
  [WORKSPACE](../WORKSPACE.md) keeps the shared Pad/Ludwig crate boundaries. U4–U11 and the [agent/model
  plan](../AGENT-MODEL.md) own stable IDs, phase-specific labels and lineage, scoped inspection, checked edits,
  revision-bound vector sheets and driving edits from 2D. The 2D tools reach agents over stdio MCP first (PLAN N2);
  basic 3D follows the 2D acceptance. CAD, BIM and CNC enter as workflow modules. Pad standalone packaging follows
  Ludwig 2D.
- **Research and delivery.** The repo review, 2D oracle, agent, Sculta and Excalidraw studies live at
  `lab/research/INDEX.md`. The shipped design decisions live in the tracked plans and tests. P1 and T4 cover the
  test site, checked on a fresh build ID after pushing.

# V. Plan review and the long session (2026-12-15)

The owner's message and answers are in `lab/research/owner-notes/verbatim.md`; the review, research and sharpening
in `lab/research/plan-review-2026-12-15/`. The order is [PLAN](../../PLAN.md#now-and-next).

| ID | Work | Order |
| --- | --- | --- |
| V1 | Critique and restructure the draft plan: one owner of order, dead anchors, missing reviews, commit size | Done 2026-12-15 (PLAN N1) |
| V2 | Research the plan's open and weak points | Done 2026-12-15 (`plan-review-2026-12-15`) |
| V3 | Ask the owner's questions | Done 2026-12-15: Q-A to Q-D answered (V6–V10) |
| V4 | Sharpen the conclusions; update the plan and its files | Done 2026-12-15 (PLAN, PLANE, AGENT-MODEL, MASTERPLAN, DECISIONS) |
| V5 | Build autonomously from the plan, compacting often, sharpening before a big task closes, researching at a new talk; own code over dependencies | Running: PLAN N2 onward |
| V6 | Build the MCP adapter to a high standard | PLAN N2 |
| V7 | Draft the architecture for direct API-model inference and for native control by the owner's agent host | PLAN N3: drafted 2026-12-15 (AGENT-MODEL "Hosts", DECISIONS "Proposed: the direct loop…"); questions 13–15 |
| V8 | Order after M8: the shortest way to an issued drawing | M8 → M11 → M12 → M13 → M14 → acceptance, then M9, M10 |
| V9 | Our own stroke lettering for drawing text | PLANE M13 (D4) |
| V10 | A dimension takes the current pen | PLANE M12 |
| V11 | Mode buttons beside the app logo, top left, in Ludwig and the pad: Sketch and Design, more later | Built 2026-12-16 (N6): the keys beside the mark; Design loads its module on the first switch. Icons next |
| V12 | A first split of the commands per mode. Sketch: hand-drawn lines and compositions, the instruments drawn as themselves, few minimal buttons. Design: the advanced 2D commands with snap, Ludwig's core 2D | Built in the engine 2026-12-16 (`ludwig_ops::modes`, the pad follows its mode); the page next (N6) |
| V13 | More mode profiles later; custom ones imported and exported | After PLAN N11, with V16 |
| V14 | Ludwig's 2D view drops the pad's sketch mode, sketch tools and instruments, and looks like a 2D/3D modeller's 2D viewport | Built 2026-12-16 (N6): Ludwig 2D shows only the Design groups; its Sketch key opens the pad |
| V15 | Keep the minimalist language: grouped command buttons that hide when not needed | Rule for V11–V17 |
| V16 | Arrange all on-screen commands once 2D is complete | After PLAN N11, M9 and M10 |
| V17 | A 3D mode button, inactive until 3D is built | Built 2026-12-16 (N6): faint, does nothing |
| V18 | Check the deployment: the owner saw no change in the browser preview | Done 2026-12-15: the site builds green; M8 and M11 are kernel-only, so nothing shows yet |
| V19 | Work efficiently and methodically; ask in few words | Standing |
| V20 | Record every idea and comment of the session | Standing: this section and `verbatim.md` |
| V21 | Pause and stop orders | Done 2026-12-15: autonomous work stopped |
| V22 | `/clean`: compact the docs and agent instructions | Done 2026-12-16: agent instructions (V24), then the docs, 576,579 to 556,105 B |
| V23 | Push to main often | Standing |
| V24 | One compact `AGENTS.md` for every agent tool, with the shared rules of all the owner's repositories; `CLAUDE.md` only imports it | Done 2026-12-16; second version of the shared rules the same day |
| V25 | Ask me all the open questions | Asked 2026-12-16: "Waiting on the owner" and PLAN's open choices, in rounds |
| V26 | Raise the pad's gzip ceiling to fit the planned pad features, the estimate in "Ludwig Pad's module budget"; a size pass after the last pad feature, then the ceiling lowered to the measured size (agora, 2026-12-16) | Done 2026-12-16: 177 KiB, from the size map (`tools/wasm-size.mjs`); the size pass is PLAN P1, after N6 |
| V27 | Critique the project, put the fixes in the plan, ask what is needed, go on with the queue | Critique done 2026-12-16 (`plan-review-2026-12-16`); fixes in PLAN (C1–C4); questions 17–19 answered |
| V28 | Download size in kilobytes is not a goal unless it affects performance; the app's size matters only when unusually large | Done 2026-12-16: P1 dropped; the ceilings are guards (pad 256 KiB gzip and 768 KiB raw, drafting 384 KiB, analysis 64 KiB); the input and load gates bind |
| V29 | The material key (N5a): list B, a grid by group; the icons as drawn, comments later. How many steps until 2D is done and 3D starts | Done 2026-12-16 (N5a); the count answered in chat from PLAN "Now and next" |
| V30 | Don't split the pad (C3: `sketchbook` into the document and the pad) until both are ready and it is clear the two have little left to evolve together | Done 2026-12-16: C3 out of the queue; decision "The sketchbook stays one crate until the document and the pad have settled" |
| V31 | Research an open-source PDF tool the owner named (the name is in `lab/research/`), for PDF import and export | Done 2026-12-16 (lab `pdf-io`): our own writer for export, plus a measure viewport at the sheet scale; built 2026-12-17 (PLANE 14.5): Export PDF and `ludwig draft pdf`. Import stays on the reader approved for W2 (O1) |
| V32 | Saving as SVG is not settled: research it further when the step comes | Done 2026-12-17 (`lab/research/svg-page`): SVG first, sized in mm with arcs as arcs; Export SVG in the file panel and `ludwig draft svg` (PLANE 14.1–14.4). Owner: try one file in the laser or CAD programs you use |
| V33 | The plan is good; go on with it (the modes board, draft 1) | Building 2026-12-16 (N6): first read as A, word keys; corrected by V34 to B |
| V34 | The mode keys: the board's B, one switch whose inked thumb slides to the chosen mode | Built 2026-12-16 (N6); to review on the site |
| V35 | Modify's key looks like trim: Modify gets an icon of its own | Built 2026-12-16 (N6); to review on the site |
| V36 | Design's Inquire group is called Area | Built 2026-12-16 (N6); to review on the site |
| V37 | A key that does nothing in a mode does not appear; nothing shows greyed out (3D's key waits for the 3D work) | Built 2026-12-16 (N6); to review on the site |
| V38 | A key shared by modes looks the same in each, and shows where it is relevant | Built 2026-12-16 (N6); to review on the site |
| V39 | Ludwig is one program: 2D, 3D and the pad. One codebase until the 2D and 3D kernels and views are done; no double code | Building 2026-12-16: decision "Ludwig is one program; the pad is its sketch supermode" |
| V40 | The preview is one Ludwig site: it opens in Ludwig 2D, with the pad's launch key at the bottom left | Built 2026-12-16 (N6b); to review on the site |
| V41 | The pad opens in front of Ludwig on a blank infinite sheet, in Sketch | Built 2026-12-16 (N6b); to review on the site |
| V42 | "Share Ludwig" in the pad's layers, beside share screen: what Ludwig shows, live in the pad, to trace | Built 2026-12-16 (N6c.2); to review on the site |
| V43 | Stopping either share keeps its last frame as an image on an infinite-sheet layer, to go on tracing | Built 2026-12-16 (N6c); Save file carries them; to review on the site |
| V44 | The one in front runs, the one behind idles: the pad is Ludwig's sketch supermode, Ludwig its own; they share the 2D section | Built 2026-12-16 (N6b): the one behind runs no frames, timers or resize work |
| V45 | Later: pick Ludwig's sheets and views to trace in the pad, and more such links | Deferred: after N11 |
| V46 | The standalone pad is exported from this codebase, never forked; make the direction clear in every doc | Done 2026-12-16 (c1dc180): AGENTS, PLAN, MASTERPLAN, SKETCHBOOK, decisions |
| V47 | The mode switch (Design / 2D) hides with the other keys, and comes back when the cursor nears it or the main key is pressed | Built 2026-12-16; to review on the site |
| V48 | Clean the whole repo of old code, docs and text that are dead or clutter; README and every relevant doc updated, merged or rearranged so no clutter loads in every session | Done 2026-12-16: memory, AGENTS, README, DEVELOPMENT, PLAN, PLANE, BACKLOG compacted; the 2026-12-15 review moved to `lab/research/`; no dead code found |
| V49 | Sharpen the plan, then go on building | Done 2026-12-16: M13 steps 13.1–13.4 sharpened in PLANE |
| V50 | Wrap up the session; leave the repo clean and ready for the next | Done 2026-12-17: 14.5 committed, the tree clean, the next step N11 in PLAN Status |
| V51 | Review the 2D and 3D geometry and Rust engineering, identify defects and gaps, and propose fixes | Reviewed 2026-12-18 in `lab/research/engineering-review-2026-12-18/`; fixes queued in PLAN. Section cache done 2026-12-21 (V51.5): a copy only near another is cut for itself, and "exact" also means closed and on the plane |
| V52 | Schedule the ten review findings and implement them after the architecture discussion | PLAN, before N11 and basic 3D |
| V53 | Propose the Rust project structure for people and agents, with our own 2D and 3D kernel and temporary comparison backends | Approved 2026-12-19, ARCHITECTURE and WORKSPACE |
| V54 | Use local research and original implementations of the features we need | Architecture review and each kernel stage |
| V55 | Adopt the approved architecture and give future sessions one consistent plan. Leave implementation for later | Approved plan recorded 2026-12-19 |
| V56 | Preserve and improve the Pad and the 2D engine as first-class ways to work | N11, Pad routing and each linked workflow |
| V57 | Keep loose 3D modelling playful. Let an assistant offer cleanup and object definitions | First linked project and agent review |
| V58 | Organise studio work, people, agents, milestones and deliverables | First drawing set and studio review |
| V59 | Run the open engine headlessly for subscribers with a separate hosted product | Offline job proof, then service pilot |
| V60 | Map core modules and reusable workflows across design, building information, drawing sets, fabrication and animation | Masterplan and each workflow proof |
| V61 | Give the architect's most frequent 30% of work priority in commands, tools and interaction | Owner workflow review deferred under V64 |
| V62 | Keep research and working context small with clear hand-offs | Planning review and every step |
| V63 | Own the Rust system and reduce dependencies gradually | Q23 answered 2026-12-19. Gradual replacement, existing primitives reviewed at each boundary and kernel retirement |
| V64 | Discuss the everyday workflows and their ranking later | Deferred by owner, 2026-12-19. Keep the current layout pending owner review |
| V65 | Restructure the whole application as approved, including topology and module boundaries | Architecture and workspace migration plan now, executable moves at their gates |
| V66 | Give the approved restructuring and next session hand-off a final review | Reviewed 2026-12-19. Verified workspace imports and flat frame values. Start V51.4 in PLAN |
| V67 | Review the updated direction, develop the implementation with engineering suggestions and raise questions for the owner | Reviewed and implemented the first step, V51.4. See PLANE "Reviews" |
| V68 | Support direct project-file saves on local disks first | Done in V51.4 |
| V69 | Keep Rust development and CI fast as the application grows | WASI runs alongside native CI. The focused drafting CLI tests pass without the comparison backend. See DEVELOPMENT "Build and test" |
| V70 | Assess the CLI and whether Ludwig needs an SDK | Reviewed. The first native job is the proposed proof for an in-process Rust API |
| V71 | Wrap up the session and leave the repository up to date | Changes and checks recorded on `main`. Next step in PLAN |
| V72 | Resume the development queue | V51.1 and V51.2 implemented and qualified. See PLANE "Reviews" |
| V73 | Continue the scheduled work and carry recent performance, engineering, UI and agent improvements through it | V51.3, V51.8–V51.10 and N11 qualified. See PLANE "Reviews". N3 follows |
| V74 | Pause temporarily and leave a handoff for the next session | Paused at V51.10. Local checkpoint in `lab/research/region-hover-2026-12-20/README.md` |
| V75 | Resume the development queue | V51.10 passed. N3 follows in PLAN |
| V76 | Continue the development queue | N3 native script replays passed. The loopback transport follows in PLAN |
| V77 | Bring Ludwig up to the latest instructions, ready for a long session; sharpen its plan | Done 2026-12-21: PLANE split (`docs/plane/`), PLAN queue sharpened, M9–M10 steps proposed |
| V78 | Free PDF reader in CI, if it never limits commercial use (Q22) | Done 2026-12-21: `tools/pdf-svg` (hayro-svg) in place of poppler; the page check builds it, so it is never skipped |
| V79 | Critically review the project and prepare a long session for the next step | Done 2026-12-21: N3 split into N3.1–N3.4 with the faults found in it, M9 given its missing winding and open-path steps, the owner's review list in Status |
| V80 | Continue the plan alone in the best order for speed and safety; start N3.1; gather questions; sharpen before and clean after a big task | N3.1 to N3.4 done 2026-12-21; K1 moved to follow M9, before M10 and Pad routing. M9, K1, M10 and N3.6 done; N3.7 next in PLAN |
| V81 | Clear the ledger and the planned tasks in one continuous session; combine tests, CI and pushes for speed; ask questions, build nothing unapproved | Running: PLAN's order. The five gates run side by side once a step; green steps are pushed together. Approved 2026-12-21: a refused commit names the latest proposal; `--no-fail-fast` on the test lines |
| V82 | Show more of the work as it goes, to follow the progress and learn from it | Standing from 2026-12-21: each step says what it is for, what is expected and what came out, with a short tip from the code at hand |
| V83 | Research often while building the agent, from the lab's own notes first | Standing from 2026-12-21: each agent step starts from the lab's index, and a costly choice gets a sourced note before code. First done: N3.7, who holds the one writer (proposed, BACKLOG "Waiting on the owner"), and a map of the agent notes across the three labs |
| V84 | Sharpen the whole plan: find what speeds it up without affecting quality; then continue | Done 2026-12-21: V51.7 joined K2a, the linked opening comes before Booleans, U4 and U5 shrank to what is missing, and a step waiting on the owner no longer holds the next. Next /clean: link each open box in `docs/spec` to the test that proves it, or leave it open |
| V85 | A line goes to the selected sheet, also under a clear trace | Done 2026-12-22: the pens, the compass and the pad's line follow the rule (`route`, `crossing`). Try on the test site: two sheets, the lower one selected, a wide marker or a dashed pen over the edge of the upper one |
| V86 | A key in a sheet's Edit window turns a sheet into a trace and back; a trace differs only by a slider in Edit for its own opacity, which leaves lines and content as they are | Done 2026-12-22: **Make trace** and **Make paper** in the Edit window, one undo; the slider reads **Opacity** and shows for traces only |
| V87 | The agent beside the hand (N3.7) and the trial's three fixes (N3.5) as recommended | N3.5 done 2026-12-22: an empty reply is a failure, the guide says a passed check is the measurement, the check's description says a polyline is one item. N3.7 is built with the page as the writer: a to c done 2026-12-22 (`ludwig draft open`), d waits on the panel's look |
| V88 | Helper agents may work on separate parts, each use approved by the owner first | Standing from 2026-12-22 |
| V89 | The gates line in `AGENTS.md` says what counts on CI; tell the agora session | Done 2026-12-22 |
| V90 | A prompt for the next design round: what exists, what changed, which parts need options, the constraints | Relayed 2026-12-22. Written and handed over 2026-12-22, after N3.7c; N3.7d waits on the look that comes back |
| V91 | A fresh critical review of progress (quality and speed), then sharpen the plan: merge similar tasks and tests to save time; then resume | Relayed 2026-12-22. Open: the first work of the next session, before K2b |
