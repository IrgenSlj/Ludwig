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

The Pad opens in front on its own paper. The one behind sleeps. Its hand media, instruments, pressure,
scale and tracing remain first-class tools. Design shares Ludwig's exact 2D commands. A trace can remain
a trace. Transferring selected content to a project requires explicit scale, placement and approval.
The Pad book and its history survive independently. Ship a standalone Pad from the same source when ready.
See [the application decisions](decisions/application.md).

### The process spine

[PROCESS](PROCESS.md) follows work from brief to use. Each element can mature at its own pace. Keep
options comparable, record freezes and pin each issue. Local requirements and office standards belong
in project data. Choose the stage preset in project settings. Its defaults affect drawing conventions
and required checks while preserving stored geometry, tolerances and command access.

### Frequent work first

The owner will identify the everyday workflows later (V64). Preserve the current groups and gestures.
At that review, trace the frequent 30% from first pick to finished result. Give them direct controls,
shortcuts, repeat and useful defaults. Keep the rest searchable by command and discoverable in context.
Measure actions, interruptions, recovery from mistakes and completion by pen and keyboard on the same task.
A preset can change prominence. It cannot change command meaning, grant access or hide a command from search.

Keep the input bar experiment. Resolve a running prompt first, then a command or alias. Offer an explicit
agent route for plain language. An unmatched command stays local. Test docked history, completion, option
letters, typed coordinates, repeat and keymap profiles over one written form of a command, `name = op(key=value)`, with one
parser and one printer in `ops`. The form reaches no file, network or process.
A terminal client can submit the same typed requests. The in-app bar never executes system commands.

## 2. Core blocks

Use these blocks to assign responsibility. [WORKSPACE](WORKSPACE.md) names the actual crates and
[when they change](WORKSPACE.md#migration-boundaries). Each block has a result that another block can test.

| Block | Owner | Result |
|---|---|---|
| Maths and 2D | `math`, `plane` | Units, predicates, curves, snaps, bounded regions and source intervals |
| Pad and drafting | `book`, `sketchbook`, `drafting`, `material` | Independent books, gestures, exact editing, media, hatches and vector pages |
| Solid geometry | `geometry`, then `kernel` | Adapter contract, checked topology, analytic queries and provenance |
| Project | the book (`book`); `engine::model` for the preview | Durable figures, definitions, occurrences, views, annotations and assertions |
| Evaluation and transactions | `engine` | One writer per project, validated edits, history, rebuilds and receipts |
| Commands | `ops` and domain handlers | Shared IDs, typed arguments, checks and bindings for every enabled surface |
| Agents | `agent`, `mcp`, optional `llm` | Bounded reads, checked proposals, protocol framing and provider streams |
| Hosts and evidence | Web bridges, `preview`, `cli`, `qualify` | Input, display, files, job execution and repeatable fixtures |

## 3. Workflow blocks

Select capabilities by task. A phase sets expectations and an issue freezes results. A single project can
feed several workflows at once. These examples test coverage and leave priorities for the owner's review.

| Workflow | Adds above the common model | Evidence to require before relying on it |
|---|---|---|
| Sketch and concept | Tracing, options, rough volumes and design notes | Original marks and intentional irregularities survive refinement |
| CAD and technical drawing sets | Detail views, dimensions, sheet register and revisions | One change updates two scales. A prior issue stays fixed |
| Building information (BIM) | Roles, typed properties, external IDs, schedules and coordination issues | A quantity traces to the right occurrence, option, method and revision |
| 3D printing | Output units, tessellation tolerance and mesh checks | A receiving tool confirms closed oriented output and dimensions against the solid |
| CNC production | Stock, datum, tool and machine settings, reviewed contours | Independent verification of units, offsets and setup before any release to production |
| Presentation and animation | Camera tracks, timing and visibility over a pinned scene | A selected frame reproduces with the same settings. Playback leaves project geometry unchanged |

Keep each recipe small. Declare input scope, required capabilities, versioned settings, checks and outputs.
Start with typed Rust functions. A recipe cannot add a second geometry store or bypass a command.
Use [PROCESS](PROCESS.md) for phase requirements and [agent contracts](AGENT-MODEL.md) for review.

## 4. Engineering choices

**Interaction.** A gesture or typed call prepares the same change. Draw the preview and list the affected
objects, dimensions, uncertainties and omissions from one result. Accept once or discard. Build expensive
results on bounded workers. The [transaction contract](ARCHITECTURE.md#one-operation-from-either-surface)
defines validation, stale results and retry.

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

## 5. Specification scope

[Spec index](spec/README.md) maps a task to its engineering references. [KERNEL](KERNEL.md) owns supported
geometry. [ARCHITECTURE](ARCHITECTURE.md) owns application contracts. A sketch in a spec creates no import.

## 6. Studio and deployment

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
