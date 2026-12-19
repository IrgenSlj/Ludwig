# Masterplan

This is the product direction. [PLAN](../PLAN.md#now-and-next) owns the build order.
[WORKSPACE](WORKSPACE.md) describes the actual crates. [ARCHITECTURE](ARCHITECTURE.md) holds the contracts
and the accepted path from separate documents to a linked project. [DECISIONS](DECISIONS.md) distinguishes
accepted choices from experiments. Original comparisons live in the local `lab/research/masterplan/`.

## 1. One application

The target experience lets an architect start with a pencil, a measured profile or a rough volume. Each can stay useful on
its own. Add precision, information and coordination when they serve the design. Keep all manual tools
available offline. An agent is optional.

| Question | Where it belongs |
|---|---|
| What am I drawing with? | Sketch, Design and 3D select tool groups in [COMMANDS](COMMANDS.md#modes). Pad opens in front. |
| How much help do I want? | Assist and Pro describe degrees of guidance and visible controls. Both use the same commands and can work without a model provider. |
| What does the project need now? | A project stage preset selects expectations and checks. A workflow combines existing commands to produce a deliverable. |
| Who does what, and what have we issued? | Studio coordinates work across projects, including local projects. |
| Where does it run? | A browser, local desktop, command line or hosted worker composes the required Rust libraries. A subscription belongs to a service host. |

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

The [workspace map](WORKSPACE.md#crates) is the inventory. The [project architecture](ARCHITECTURE.md#project-architecture)
describes which Rust boundaries grow out of it. Follow the path of a design change through the current modules.

- `ops` gives every command an identity. The drafting handlers use `plane` and the sketchbook writer. The 3D
  preview has typed commands in `engine`. Its comparison adapters sit behind `geometry`.
- `math` supplies the common numerical model. The future solid kernel builds on it and reuses planar geometry.
- `sketchbook` owns the current book, dimensions, display records and vector page. `material` supplies hatching.
- `agent` exposes the document tools and `mcp` serves them. The optional model loop consumes the same tools.
  Browser bridges and the native CLI compose their hosts. A headless document operation needs no renderer.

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

**Production.** A revision plus a view definition (camera,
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

**Ludwig owns its Rust kernel.** The [kernel stages](KERNEL.md#operations-and-queries-by-stage)
advance by qualified operation. Keep the comparison harness while it provides independent evidence. If a
stage proves too broad, narrow the supported geometry, return a named refusal and add the missing fixture.
The [retirement criteria](KERNEL.md#retiring-the-comparison-backends) govern removal from the build.

**Shell and rendering.** Keep thin platform bindings. Test native text entry, accessibility, pen latency,
docking and browser parity before choosing a new shell. Measure camera-relative coordinates, reversed depth,
screen-space edges, selection outlines, ID picking with exact refinement and offscreen output against real
scenes. A drawing export runs without a viewport.

**People and agents share commands.** Today the tool table exposes discovery, inspection, measurement,
proposal and controlled commit. The [agent plan](AGENT-MODEL.md#hosts) owns the surface and its evaluation.
Qualify a batch on one base revision with named intermediate results when a real workflow needs it. Compare
the resulting document and evidence across hosts. A model provider is optional.

Evaluate named batches, bounded inspection and optional rendered checkpoints against typed single calls.
Measure unintended changes, time, interventions and context cost on held-out tasks. Keep scripts and
extensions conditional on evidence. Record the project brief and decisions separately from private prompts.

**Drawings.** Derive sections and visible curves from exact geometry. Keep page layout, annotations,
lettering, SVG and PDF in our Rust pipeline. Reuse that pipeline for model views. Qualify each exchange format
against a defined subset and an independent receiving tool.

**Future experiments.** Test an owned solver on a real driving dimension with redundant and conflicting
constraints. Evaluate decomposition, rank diagnostics and nonlinear least squares. Revisit editable meshes,
mesh operations and procedural materials only when a consumer needs them. Keep them outside solid authority.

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

1. Complete the shared 2D commands in [PLANE](PLANE.md), with naming and recovery regressions in [BACKLOG](BACKLOG.md). Reuse one session implementation and catalogue for the separate Ludwig and Pad books. Prove a headless book reader, editable planar views, print scale and independently readable vector output. Serve the drafting tools over stdio MCP first ([hosts](AGENT-MODEL.md#hosts)), with scripted transcripts before a local model trial; the order is [PLAN](../PLAN.md#now-and-next). Plan standalone Pad packaging after Ludwig 2D.
2. Qualify the 2D profile handoff and build basic 3D for Ludwig in order of tested need. Keep OCCT and the existing 3D preview for comparison and qualification. Start with polygonal extrusion, then analytic arcs and sections. Prove a model input driven from a 2D view and verify exchange separately.
3. Complete the base package with the direct model loop and the owner's agent host over the same tool table, and MCP for the 3D commands. Extend the 2D baseline to the qualified 3D commands. Prove contextual inspection, reviewable proposals, user intervention and revision conflicts through both surfaces.
4. Add CAD, BIM and CNC capabilities as phase workflows demonstrate demand. Issue revision-bound drawings and quantities. Pilot a phase-specific handoff in independent consuming software before expanding exchange or fabrication coverage.
5. Qualify the [thin desktop shell](../PLAN.md#follow-on-architecture-milestones) around the existing browser UI. Use the desktop results to scope native UI work. Hosted packaging follows local document, drawing and handoff tests.

### Studio and deployment

[Studio records](PROCESS.md#studio-records) link projects, responsibilities, milestones, reviews and issued
packages. The planned open local runner executes pinned jobs without a window or model provider. A hosted
service adds accounts, tenant isolation, subscriptions, scheduling, metering, storage and client access
outside the open modelling libraries. The client can retrieve an approved issue
without access to working files. [Job contract](ARCHITECTURE.md#headless-jobs-and-publication).

## 7. Dependencies and licences

Keep product logic in owned Rust. The manifests and lockfile describe today's build. The licence allowlist
in `deny.toml` is authoritative for the checked graph. The current gate checks the native comparison graph.
At the [kernel switch](KERNEL.md#retiring-the-comparison-backends), check the actual product features and
verify the browser and worker separately. Review native libraries and bundled assets separately.

- Before adding any dependency, obtain owner approval. Record purpose, provenance, licence, notices,
  maintenance risk, replacement effort and measured build and runtime cost. Keep comparison data in the lab.
- Remove unused features and isolate temporary adapters first. Replace vector conversions with shared
  `math` at K2. Protect numerical primitives with independent results and native/Wasm parity before removal.
- Keep prior framework, renderer and library comparisons in research. A candidate has no standing approval.
