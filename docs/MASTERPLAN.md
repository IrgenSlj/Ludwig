# Masterplan

How the three ways of using Ludwig share one engine, which modules exist and
how information moves between them, and the order to build them in. It sits
above [PLAN.md](../PLAN.md) (milestones) and [spec/](spec/README.md) (module
engineering). The contracts every module builds on (document model, edits and
proposals, the command registry, the session protocol) are in
[ARCHITECTURE.md](ARCHITECTURE.md). Decisions marked **Proposed** become entries in
[DECISIONS.md](DECISIONS.md) once their spike passes. The evidence and
comparisons behind them are in the local `lab/research/masterplan/`.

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

### One program: 2D, 3D and the pad

Ludwig is one program with supermodes: Ludwig (2D, and 3D when it does something) and the pad, its sketch
supermode. The pad opens in front of Ludwig; the one in front runs and the one behind sleeps. They share the 2D
section: the pad's Design mode is Ludwig 2D's tools, the same module. Each has what the other lacks (the pad its
hand media and instruments, Ludwig its exact views and sheets), and the pad can trace what Ludwig shows. Until the
2D and 3D kernels and views are done they are built as one, with no code twice. A standalone pad is exported from
this repository when it ships alone, never forked. Decision: "Ludwig is one program; the pad is its sketch
supermode" in [decisions/application.md](decisions/application.md).

### The process spine

Modes say how a person works. The design process ([PROCESS.md](PROCESS.md))
says what the model must be at each point: from brief, feasibility and
massing options through schematic, developed and technical design, to
tender, shop drawings, handover and use. **Every module is traced to the
stages it serves.** One model grows through all of them:
- the level of information is set per element;
- decisions are frozen at gates;
- options are branches;
- every package (drawing set, schedule, bill of quantities) is a function of
  a revision;
- local rules (zoning, fire, codes, drawing standards, element types) are
  data packs loaded per project;
- each stage is a preset of the project (commands shown, precision, drawing
  styles, checks), chosen in its settings and never switched on the main
  screen (DECISIONS "A design stage is a preset of the project").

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

### The command line (Pro)

In Pro the input bar can dock at the bottom as a collapsible command line
(toggle with a key; collapsed, it is the single bar). Expanded, it shows:

- Scrollback of commands, prompts, typed answers and results, the way a
  drafting command line does. Every line is echoed in the canonical form,
  `extrude(depth=100)`, so history is a runnable script
  ([ARCHITECTURE.md](ARCHITECTURE.md), Command language).
- The active prompt with its option letters, for example
  `Specify depth or [Both sides/Up to face] <100>:`.
- History (up/down), mid-string completion, repeat-last on an empty Enter,
  and several commands on one line separated by `;`. A line with several
  commands runs as one `run` batch, so it is one undo step.

**One language for the terminal, setup and the agent.** Typing `EXT 100`,
clicking a tool, running a script and an agent step all produce the same
canonical line. Aliases, keymaps, harness settings and agent skills are TOML
data whose command bodies are in that same form. The agent learns one
language, and every one of its steps can be read, edited and re-run by a
person.

**A shell from outside, not a shell inside.** The command line speaks the
`ops` grammar, not bash: a CAD command is not a process, and an embedded
shell would let any pasted text run programs on the machine. Shell power
comes the other way round: `ludwig ctl <command>` sends a command to a
running session over `link` from any terminal. Bash scripts, pipes and
`watch` can then drive Ludwig, for example
`for h in 2700 3000; do ludwig ctl "set(w.height=$h)"; ludwig ctl 'export(format="pdf")'; done`.
Inside the app, `!` stays reserved, and no system commands run from the
command line.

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
| `sketchbook` | Hand sketches and notes on sheets over views, drawing sheets, tables or blank pages; pen geometry, eraser, lasso, undo, merge, `ludwig.sketch/1`. Never edits the model: a sketch reaches the agent as strokes plus what they lie on, and the answer is a proposal | Started |
| `model` | Document types, ids, `Edit`, `ChangeSet`, pure `apply`, schema migrations. Pure, builds for wasm | New (split from `engine::model`) |
| `engine` | `Session` (single writer), propose/commit, evaluation, exact queries, generative names, save, engine thread and kernel workers. Native | Built (Preview 0 scope) |
| `ops` | The command registry: typed parameters, prompt sequences, bindings per keymap preset, preconditions, AI descriptions and examples; the canonical command-language parser and printer. Pure | New (split from `engine::command` and the client code) |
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

**P1. Kernel: our own Rust kernel is the product kernel; OCCT is the oracle
and the stopgap.**
- **Reason:** the kernel is the core of a precision tool. Owning it gives
  the web build, determinism, provenance that feeds generative names, and
  features no general kernel offers (building elements, drawings from
  sections). OCCT is 3.1 M lines, and Ludwig needs an estimated 5–10 % of the
  relevant parts.
- **Evidence:** OCCT passed the fixture 139/139 and Truck failed it. A
  single-author Rust kernel built with agents reached analytic booleans,
  fillets and STEP in about three months (unverified until it runs our
  fixture). The main earlier pure-Rust effort was shut down after six years,
  so scope discipline is the risk.
- **Consequences:** a `kernel` crate is built in the stages of
  [KERNEL.md](KERNEL.md):
  - K0: math and predicates (built 2026-12-11; since W0 the base crate `crates/math`, `ludwig-math`);
  - K1: half-edge topology and the checker;
  - K2: prismatic booleans and sections;
  - K3: cylinders;
  - K4: hidden-line drawings;
  - K5: layers, fillets, clash and STEP write;
  - K6: freeform and fabrication.

  Each stage is driven by the process stage that needs it. Each stage is a second `KernelAdapter` that must match OCCT on the same
  fixture before the engine uses it. OCCT stays an optional backend and the
  test oracle. It is never extended with features our kernel cannot plan
  for. It is clean room by rule: reference code is read, never translated
  (DECISIONS, "Kernel provenance").
- **Reverses if:** a stage overruns its budget twice. Then we fall back to
  OCCT for that stage, or adopt a permissive Rust kernel that passes the
  fixture.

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
- **Starter set:** about 40 commands, listed in `lab/research/masterplan/commands-ux.md`.

**P5. Agent interface: a few coarse tools, with a command batch at the centre.**
- **Tools:**
  - `run`: a batch in the canonical command language, with named results.
    It is dry-run by default and returns the diff. Code-shaped actions beat
    JSON tool calls for multi-step agent work in published comparisons, and
    the language is the subset of Python that models already write well.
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
- **MCP:** exposes the same tools through our own sans-I/O server (`ludwig-mcp`),
  stateless 2026-07-28 and the versions that open with `initialize`; a proposal
  is named by its id and pinned to its revision.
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

The active spec documents are:
- 01 foundations
- 03 drafting
- 04 solids
- 07 commands
- 08 preview
- 09 interchange and tests
- 11 scene graph: definitions, instances and groups only
- 12 operators
- 15 AI

Documents 02 (attribute and edit meshes), 05 (mesh editing), 06 (modifier
graph), 10 (multi-workspace shell), 13 (material graphs), 14 (job scheduler)
and 16 (plugins) were removed in December 2026. They described a general
mesh-modelling suite that no mode needs yet. They remain in git history
(before this change) if a mode later needs one. Phase B in spec/09 is
replaced by the order below.

## 6. Build order

The [model, drawing and agent plan](AGENT-MODEL.md) specifies the Rust boundaries and the passing evidence for each step.

1. Complete the shared 2D commands in [PLANE](PLANE.md), with naming and recovery regressions in [BACKLOG](BACKLOG.md). Use one session and catalogue for Ludwig and Pad. Prove a headless book reader, editable planar views, print scale and independently readable vector output. Serve the drafting tools over stdio MCP first ([hosts](AGENT-MODEL.md#hosts)), with scripted transcripts before a local model trial; the order is [PLAN](../PLAN.md#now-and-next). Plan standalone Pad packaging after Ludwig 2D.
2. Qualify the 2D profile handoff and build basic 3D for Ludwig in order of tested need. Keep OCCT and the existing 3D preview for comparison and qualification. Start with polygonal extrusion, then analytic arcs and sections. Prove a model input driven from a 2D view and verify exchange separately.
3. Complete the base package with the direct model loop and the owner's agent host over the same tool table, and MCP for the 3D commands. Extend the 2D baseline to the qualified 3D commands. Prove contextual inspection, reviewable proposals, user intervention and revision conflicts through both surfaces.
4. Add CAD, BIM and CNC capabilities as phase workflows demonstrate demand. Issue revision-bound drawings and quantities. Pilot a phase-specific handoff in independent consuming software before expanding exchange or fabrication coverage.
5. Qualify the [thin desktop shell](../PLAN.md#follow-on-architecture-milestones) around the existing browser UI. Use the desktop results to scope native UI work. Hosted packaging follows local document, drawing and handoff tests.

## 7. Dependencies and licences

Ludwig's repository is open source under MIT or Apache-2.0. Its dependency
policy also supports commercial distribution and hosting.
`deny.toml` enforces the dependency policy on every crate in the shipped build, transitive
ones included: `cargo deny check` runs licences, known vulnerabilities and
unsound code, banned crates, and sources (crates.io only). The shipped build
is `--no-default-features --features occt`. The Truck adapter is a
development-only feature and never ships: it pulls a C library and crates
with open security advisories.

**Allowed:** MIT, Apache-2.0 (with or without the LLVM exception), BSD-2/3,
ISC, Zlib, Unicode-3.0, BSL-1.0, CC0. **Not allowed:** GPL, AGPL, SSPL,
BUSL, "non-commercial" or field-of-use terms, and dual licences where the
permissive side is missing.

| Component | Licence (checked 2026-12-11) | Use |
|---|---|---|
| OCCT 7.9.3 (8.0.x next, PLAN milestone 1) | LGPL-2.1 + OCCT exception | **The one exception.** Link as a shared library the user can replace, ship its licence and source offer, and publish any change we make to OCCT itself. Ludwig's own kernel is developed separately against black-box oracle tests. |
| egui, eframe, egui-wgpu, egui_tiles 0.19 | MIT OR Apache-2.0 | Shell. Turn off `default_fonts`: `epaint_default_fonts` adds the Ubuntu Font Licence and OFL-1.1, so ship our own OFL font with its licence text instead. |
| egui_dock 0.23 | MIT | Alternative docking |
| wgpu 30, winit 0.30 (what egui 0.38 requires; wgpu 31 and winit 0.31 betas are newer but unusable with it) | MIT OR Apache-2.0 / Apache-2.0 | Renderer, windowing |
| accesskit 0.25 | MIT OR Apache-2.0 | Native accessibility |
| rmcp 3.13 | Apache-2.0 | MCP |
| krilla 0.8, dxf 0.6 | MIT OR Apache-2.0 / MIT | PDF, DXF |
| serde, serde_json, schemars 1.2, glam, robust, cxx, tiny_http | MIT and/or Apache-2.0 | Core |
| truck 0.6 | Apache-2.0 | Second qualification backend only |

**Excluded, by licence:** Slint (GPL-3.0, or a royalty-free licence with
attribution and limits on exposing its API), the copyleft releases of the
newer Rust B-rep kernels (study only, through the qualification harness),
copyleft constraint solvers (we read the published algorithms, not their
code), and any DWG library.

**Rules for adding dependencies or bundled assets:**

- Record provenance and the alternative using existing code. Review and record licence and redistribution terms before adoption, including for fonts and native libraries. Preserve required notices.
- It replaces code we would otherwise have to maintain.
- It passes `deny.toml`.
- It has more than one active maintainer or is small enough to fork.
- Its source is never copied into ours. Vendored code keeps its own licence
  file.

## 8. Borrowed from the sibling audio project

The owner's audio workstation runs the same kind of Rust core (about 38k lines
of Rust and two runtime dependencies). These parts carry over:

| Pattern | In Ludwig |
|---|---|
| One descriptor per module, which UI controls and schemas are generated from | `OpSpec` in `ops` ([ARCHITECTURE.md](ARCHITECTURE.md)) |
| One control protocol for every caller: one registry, check before change, base revision, one gesture = one undo step, jobs off the edit path, granted scopes | `link`, nearly rule for rule |
| Versioned schema with pure migrations on read | `ludwig.document/N` |
| Gesture coalescing in history | Propose per pointer move, commit once |
| Pinned toolchain, release profile, CI that runs the same gates as local | Added with this plan |
| A CI check that native and wasm builds give the same result | For the web build: the same fixture through both, compared exactly |
| A plain `extern "C"` wasm export with a zero-imports check | Option for an engine-in-browser build, if the web shell does not embed the engine directly |
| egui chosen behind a time-boxed art spike, with a named fallback | P2's spike and its reversal condition |
| Adopt a framework only when a stated trigger fires | Applies to scripting, mesh booleans and the plugin system |

Not carried over: its own JSON crate (serde is permissive and already in our
tree; the sketchbook alone writes its JSON itself, for the size of its wasm
module: DECISIONS, "Ludwig Pad reads and writes its JSON itself"), and its web
UI stack (Ludwig's UI is Rust).

## 9. Open questions

- The input-bar routing order and prefixes: test them with users from each
  tradition.
- Whether the `run` batch needs loops and expressions, or whether array and
  pattern commands cover them. The evaluation suite decides.
- Which architecture objects come first: levels, grids, walls, openings as
  hosted features, or the general part tools.
- Agent model routing: which tasks need the largest model, and whether any can
  run locally.
