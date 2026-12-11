# Masterplan

How the three ways of using Ludwig share one engine, which modules exist and
how information moves between them, and the order to build them in. It sits
above [PLAN.md](../PLAN.md) (milestones) and [spec/](spec/README.md) (module
engineering). Decisions marked **Proposed** become entries in
[DECISIONS.md](DECISIONS.md) once their spike passes. The evidence and
comparisons behind them are in the local `research/masterplan/`.

## 1. Three modes, one engine

The modes do not need separate architectures. They differ in which clients are
switched on and how much of the interface is visible.

| Mode | Who | What is on screen | Clients of the engine |
|---|---|---|---|
| **Assist** | Anyone | The model in a viewport, and one input bar | Agent runtime, viewport |
| **Pro** | Drafters, modellers, BIM users | The same window, plus properties, outliner, sheets, modal tools and keymap presets | Agent runtime, viewport, manual tools |
| **Studio** (later, commercial) | Project teams, clients | Drawing sets, views, renders and documents per project phase | Headless engine, production pipeline, hosted agent |

The switch from Assist to Pro is progressive disclosure inside one shell, not a
second application. Studio is the same engine and document format run
headless. The only thing it needs from today's work is that the engine never
depends on the UI and that every output is a deterministic function of a
revision.

### The input bar

There is one text field. It accepts, in this order:

1. **A prompt answer** while a command is running: a length, `@dx,dy`,
   `@d<angle`, an option letter or an expression with units.
2. **A command name or alias**, for example `L`, `EXT` or `offset`. Matching is
   mid-string, and a list of candidates appears as the user types.
3. **Anything else is sent to the agent** as a request in plain language.
   Prefixes force a route: `/` for a command, `?` for the agent.

This field is the command line, the search palette and the chat at once. Users
with keyboard-command habits keep them, newcomers type a sentence, and both
paths produce the same typed commands. The routing order above is a proposal to
test with users.

### Proposals, not surprises

Every edit by the agent, and every multi-step manual tool, arrives as a
**proposal**. The viewport draws it as a ghost overlay. Next to it the shell
lists the structured diff: created, changed and deleted entities by name, key
dimensions, and validity. The user accepts the proposal, edits its parameters,
or rejects it. Accepting it commits one undoable revision. This is the existing
dry-run, propose and commit contract (spec/07, spec/15) made visible.

## 2. Modules

```
                    ┌──────────── clients ─────────────┐
   shell (egui) ── viewport ── input bar ── panels      agent runtime      mcp      cli      produce (later)
        │              │                                     │              │        │          │
        └──────── render (wgpu) ◄── display meshes           └──────┬───────┴────────┘          │
                                                                    ▼                           │
                              ops: command registry (params schema, prompts, bindings, ai docs) │
                                                                    │                           │
                                         link: in-process or WebSocket, same messages ◄─────────┘
                                                                    │
            engine: document · session (single writer) · evaluation · query · naming · persist
                                                                    │
                     sketch (2D + constraint solver)     geometry (units, tolerances, profiles, KernelAdapter)
                                                                    │
                                                      geometry-occt (the only C++ and unsafe code)
```

| Module | Owns | State |
|---|---|---|
| `geometry` | f64 math, units, tolerance budgets, profiles, placements, the `KernelAdapter` trait | Built |
| `geometry-occt` | Exact solids, booleans, sections, STEP, hidden-line projection | Built (OCCT 7.9.3) |
| `sketch` | 2D entities, snapping maths, constraint solver | New |
| `engine` | Document, revisions, undo, dry run, evaluation, exact queries, generative names, save | Built (Preview 0 scope) |
| `ops` | The command registry: typed parameters, prompt sequences, bindings per keymap preset, preconditions, AI descriptions and examples | New (split from `engine::command` and the client code) |
| `link` | The session protocol: commands, proposals, change sets, mesh deltas, queries. Runs in-process on desktop and over WebSocket for the web and hosted sessions | New (grows out of `preview`'s JSON API) |
| `render` | wgpu renderer: meshes, edges, picking, sections, overlays. Works offscreen too, so the agent can request views | New |
| `shell` | egui application: viewport host, input bar, panels, modal tool runtime, keymaps | New; replaces `apps/web` after the spike |
| `agent` | Model loop, tool set, context assembly, project memory, evaluation suite | New |
| `mcp` | Exposes the same tool set to external agents (rmcp) | Scaffold |
| `produce` | Views, hidden-line linework, annotations, sheets, PDF, SVG and DXF | Later (Studio's core, built locally first) |
| `cli` | `ludwig` binary: qualify, serve, run scripts, headless jobs | Built |

Dependency direction stays as in [WORKSPACE.md](WORKSPACE.md): geometry, then
engine, then ops and link, then clients. `render` depends only on mesh types,
not on the engine. The agent, MCP and the shell are peers: none can do
anything the others cannot.

## 3. Information flows

**Edit.** A key, the input bar, a tool, the agent or MCP selects an `ops`
command. The command's parameters are filled by prompts, modal drag, typed
values or the model. `Session::propose` validates the parameters before any
kernel call and runs the command on a working copy. It returns a proposal:
the diff, diagnostics and preview meshes. Accepting the proposal commits
revision N+1. Evaluation rebuilds only the dirty definitions. A change set goes
out over `link`, the renderer replaces the affected GPU buffers, and the agent
receives the same diff as structured data.

**Truth flows down; pictures flow up.** Dimensions, volumes, sections and
snap targets come from exact engine queries. A mesh is only ever drawn; no
client measures anything from it.

**Agent perception.** The agent sees the following, cheapest first:

1. A bounded scene summary: named entities, bounding boxes, key parameters and
   the active selection.
2. Exact queries.
3. Deterministic checks: dimension assertions, clearances and validity.
4. Rendered views from `render` at checkpoints.

Published work found exact feedback more useful than images. Renders help with
layout and intent.

**Production (Studio, later).** A revision plus a view definition (camera,
cut, scope, style) goes to hidden-line projection on the exact solids. That
produces linework, then annotations from exact queries, then a sheet, then
PDF, SVG or DXF. Each output is cached by revision and view. Hidden-line jobs
run supervised, because they can be slow on large models.

**Threads.** The UI thread never waits on the kernel. The engine is the single
writer on its own thread. Kernel jobs (rebuilds, sections, projection, export)
run on workers and are tagged with the revision they were computed from, so a
stale result is dropped.

## 4. Proposed decisions

Each entry gives the reason, the evidence summary, the spike that confirms it
and what would reverse it.

**P1. Kernel: OCCT stays, as the one non-Rust component.**
- **Reason:** it is the only candidate with exact booleans, exact sections,
  AP242 and exact hidden-line projection. The last of these is what the
  drawing sets need.
- **Evidence:** it passed the fixture 139/139. Truck failed the fixture. The
  main pure-Rust kernel effort was shut down in 2026 after six years.
- **Consequences:** move to OCCT 8.0.x. Link it as a replaceable shared library
  (LGPL-2.1 with the OCCT exception; a hosted service has no source
  obligation). Run any newer Rust kernel through the qualification harness
  instead of trusting its README.
- **Reverses if:** a Rust kernel passes the fixture, including exact sections,
  AP242 export and hidden-line projection.

**P2. UI: egui + eframe + wgpu, on native and web from one codebase.**
- **Evidence:** a shipped open-source viewer uses this exact stack on desktop
  and in the browser. The other Rust frameworks lack web support,
  accessibility or a permissive licence, or describe themselves as
  experimental.
- **Costs:**
  - Immediate mode, so we own the state of complex widgets.
  - No screen-reader support on the web build.
- **Spike (about 2 days each):**
  1. A wgpu viewport drawing the engine's meshes inside the egui layout.
  2. The input bar with IME on native and on wasm.
  3. A docked Pro layout.

  Run the same spike on GPUI, the runner-up (Apache-2.0, now has web support),
  to compare.
- **Reverses if:** GPUI can host our own wgpu viewport, or accessibility on
  the web becomes a requirement. In that case the web build gets a DOM UI.

**P3. Renderer: our own on wgpu.**
- **Techniques:**
  - Reversed-Z with a 32-bit float depth buffer.
  - Camera-relative positions computed in f64 on the CPU per part.
  - Edges drawn as screen-space quads, because WebGPU has no wide lines.
  - Id-buffer picking of object, instance and face.
  - Jump-flood selection outlines.
  - Exact section loops from the engine.
- **Fallback:** keep WebGL2, because Firefox on Linux still lacks WebGPU.
- **Note:** the renderer also runs offscreen, both for agent views and for
  Studio renders.

**P4. One command registry (`ops`).**
- **Model:** a command is `typed params → one transaction`. Prompts, modal
  input, adjust-last, scripts and the agent are all ways of filling one
  parameter record. The JSON schema for MCP and the agent is generated from
  the same parameters.
- **Two input namespaces:**
  - **Launch:** aliases and keys that start a command.
  - **In-command:** option letters, axis locks, typed lengths, relative and
    polar coordinates, and precision and snap modifiers.
- **Conflicts:** they occur almost only in the launch namespace. They are
  resolved by keymap presets over one registry (command-line drafting, modal
  modelling, push-pull), never by merging traditions into one map.
- **Default preset:** command-line first, because it carries the most
  muscle memory and suits the input bar.
- **Starter set:** about 40 commands, listed in `research/masterplan/commands-ux.md`.

**P5. Agent interface: a few coarse tools, with a command batch at the centre.**
- **Tools:**
  - `run`: a batch of typed commands with named results and references between
    steps. It is dry-run by default and returns the diff.
  - `inspect`
  - `measure`
  - `check`
  - `render_view`
  - `commit`
  - `undo`
  - `search_docs`
  - `ask_user`
- **Evidence:** in published work, CAD agents that write multi-step programs
  against a curated API beat those that make single-operation tool calls.
  Deterministic checkers and structured state gave the largest gains.
  Selection accuracy falls as the number of tools grows.
- **Not adopted yet:** a scripting language. The `run` batch gets most of the
  benefit with no new language. A sandboxed pure-Rust script engine is added
  only if the evaluation suite shows a gain.
- **Guards:**
  - Repair loops stop after three attempts and then ask the user.
  - A proposal that deletes entities the request did not mention is flagged.
- **Memory:**
  - A project brief file.
  - The revision log with authors and reasons.
  - User preferences.
- **Model calls:** they go through a provider-neutral client, with the key in
  the user's settings.
- **MCP:** exposes the same tools through rmcp (spec 2026-07-28; its stateless
  handles map to revision ids).
- **Reverses if:** on the suite of about 30 tasks, typed single calls match the
  batch on accuracy and tokens.

**P6. Drawings: exact projection in the kernel, everything else in Rust.**
- **In the kernel:** hidden-line projection, run as a supervised job with a
  polygonal fallback.
- **Rust-owned:** sheets, line styles and annotations.
- **Output formats:**
  - PDF with krilla.
  - SVG.
  - DXF with dxf-rs.
  - No DWG writer unless customers require one (only commercial libraries
    write current versions).
- **Dimensions:** always from exact queries.

**P7. Constraint solver: our own, in Rust.**
- **Method:** Levenberg–Marquardt or dog-leg on the Jacobian, with
  rank-revealing QR to report redundant and conflicting constraints, and
  decomposition before solving.
- **Sources:** the algorithms come from the published surveys. The open-source
  solvers are copyleft, so we study them but copy nothing.

**P8. Mesh booleans: deferred.**
- **Why:** exact solids cover the first products.
- **When needed:** benchmark against the leading open-source mesh boolean
  library (Apache-2.0) before writing our own on the `robust` predicates.

## 5. Spec scope

The sixteen spec documents describe a complete modelling suite. For the first
two modes, the active set is:
- 01 foundations
- 03 drafting
- 04 solids
- 07 commands
- 08 preview
- 09 interchange and tests
- 11 scene graph: definitions, instances and collections only
- 12 operators
- 15 AI

The rest stay as reference and are not built until a mode needs them:
- 02 attribute mesh, beyond display meshes
- 05 edit mesh
- 06 modifier graph and fields
- 10 shell: workspaces beyond a single window
- 13 material graphs
- 14 jobs: beyond revision-tagged workers
- 16 plugins

Phase B in spec/09 is replaced by the order below.

## 6. Build order

Each step ends in something runnable and tested.

1. **Close milestone 1.**
   - Run the exchange check in an independent tool.
   - Reproduce the numbers on a clean build.
   - Upgrade to OCCT 8.0.x and re-run the fixture.
   - Record the kernel decision.
2. **Assist without a new UI.**
   - Extract `ops` from `engine::command`.
   - Add `Session::propose` returning a structured diff, and the `run` batch.
   - Build the `agent` runtime with its tools, driving the engine from
     `ludwig chat` in a terminal.
   - Build an evaluation suite of about 30 tasks on parts like the fixture.
     Each task has an analytic answer, and the suite is scored by exact checks.

   This proves the core of mode 1 before any interface work. The current
   browser client keeps working through `preview`.
3. **Shell spike (P2), then the shell.**
   - The egui window with the viewport.
   - The input bar routing to commands or the agent.
   - Proposals drawn as ghost overlays.
   - Picking, plus snapping to targets sent by the engine.

   `link` carries the session in-process on desktop.
4. **Modelling breadth for Pro.**
   - Sketches with constraints.
   - Features: extrude, revolve, cut, fillet.
   - Several parts and placements.
   - Measurement.
   - Keymap presets.

   Every tool is an `ops` command, so the agent gains it at the same time.
5. **Drawings.**
   - Views and sheets as document objects.
   - Hidden-line projection.
   - Annotations.
   - PDF and DXF export.

   This runs locally first and becomes the Studio pipeline later.
6. **Web build and Studio** (no hosting work until the earlier steps hold).
   - The shell compiled to wasm, talking to an engine over `link`/WebSocket.
   - Headless production jobs.

## 7. Open questions

- The input-bar routing order and prefixes: test them with users from each
  tradition.
- Whether the `run` batch needs loops and expressions, or whether array and
  pattern commands cover them. The evaluation suite decides.
- Which architecture objects come first: levels, grids, walls, openings as
  hosted features, or the general part tools.
- Agent model routing: which tasks need the largest model, and whether any can
  run locally.
