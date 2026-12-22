# Modeling and Preview — Engineering Specification

This directory is the implementation specification for Ludwig's 2D/3D modelling
and interactive preview subsystems, written to be built in Rust by an
independent engineering session. It is written from first principles: it names
no external product, library or upstream project, and an implementer should not
introduce such references into code, comments, or documentation.

The specification targets the direction recorded in [PLAN.md](../../PLAN.md)
and [ARCHITECTURE.md](../ARCHITECTURE.md): precise profile drawing, exact
solid editing, revisioned commands, a native Rust engine with a browser and
desktop client, and geometry that another tool can consume. It deliberately
stops before final photorealistic rendering; only interactive preview is in
scope.

Start with [PLAN](../../PLAN.md#now-and-next) and [WORKSPACE](../WORKSPACE.md). Read only the
relevant section below. Rust examples here illustrate contracts. Use current public types at each boundary.

## What this specification covers

| Area | In scope | Document |
|---|---|---|
| Numeric, container and handle foundations | `f64` exact / `f32` preview split, units, tolerance, arenas, index masks, offset tables, spatial trees, parallelism | [01-foundations](01-foundations.md) |
| 2D drafting | Profiles with analytic curves, sketch entities, optional constraint solver, 2D editing operators, snapping, validation | [03-profile-and-2d-drafting](03-profile-and-2d-drafting.md) |
| Exact solids | Boundary representation, kernel adapter boundary, extrude/revolve/loft/sweep/shell, robust booleans, sections, stable topological naming, tessellation | [04-exact-solids-and-booleans](04-exact-solids-and-booleans.md) |
| Document and commands | Commands, preview and commit, versioned persistence, revisions, undo and redo, references, diagnostics | [07-document-commands-undo](07-document-commands-undo.md) |
| AI and agents | Agent as a command client, generated tool surface, inspection/measurement, typed plans, propose/approve/commit, provenance, guardrails, local-first privacy, evaluation harness | [15-ai-and-agent-integration](15-ai-and-agent-integration.md) |

Out of scope for this specification: final offline rendering (path tracing,
global illumination bake), animation, rigging, simulation, sculpting brushes,
video sequencing, and construction-workflow formats (handled in later
milestones).

## Representations

Authored intent can include open sketches, annotations and provisional forms. Exact 2D queries use
analytic curves. Exact solid queries use the evaluated boundary representation. Derived meshes and GPU
buffers are disposable. Follow the [authority table](../ARCHITECTURE.md#what-owns-a-value).

Test the same authored result on native and Wasm. Keep viewport conversions explicit. Presentation,
manufacturing and exchange consume checked results through [workflow blocks](../MASTERPLAN.md#3-workflow-blocks).

## Vocabulary

These terms are the only names used in code. Do not substitute external
project names.

| Term | Meaning |
|---|---|
| **Document** | The persisted project: the drawing book, with its sheets, items, views and parts (V93). |
| **Entity** | A typed, identity-bearing record (part definition, instance, profile, sheet, material, construction plane, group). |
| **Stable ID** | A document-scoped identity that survives regeneration, editing and save/reopen. |
| **Handle** | A runtime generational index into an arena; not persisted. |
| **Command** | A typed, unit-bearing request that names targets, a base revision, an operation and parameters. |
| **Proposal** | The result of previewing a command: affected entities, geometric change, diagnostics, without mutating the document. |
| **Transaction** | One undoable commit of one or more commands that produces exactly one new revision. |
| **Revision** | A monotonic document version. Commands carry an expected base revision. |
| **XGeo** | Exact geometry: boundary representation with analytic curves and surfaces, kernel-backed. |
| **AttrMesh** | Evaluated attribute mesh: split arrays plus per-domain attribute layers. |
| **Kernel Adapter** | The narrow owned boundary to a boundary-representation kernel; kernel handles never escape. |
| **Preview Renderer** | The interactive rasterised viewport renderer. Not a final offline renderer. |
| **Base** | The utility layer: math, units, tolerance, containers, spatial structures, parallelism, errors. |
| **Mode** | A profile of command groups and gestures in [COMMANDS](../COMMANDS.md#modes). |
| **Context** | The derived answer to "what is the operator acting on, in which mode and editor". |
| **Operator** | The unit that turns an intent into a validated command and transaction; has a poll, exec and optional modal loop. |
| **Tool** | A persistent, mode-like operator that stays active across gestures (select, draw, measure). |
| **Material** | A reusable appearance or drawing pattern referenced by the document. |
| **Job** | A pure, cancellable unit of background work with immutable inputs and outputs; never touches the document. |
| **Plan** | A typed, validated sequence of operator steps an agent proposes; executes atomically as one transaction. |
| **Provenance** | Recorded authorship of a transaction (person, agent with model/plan, or import) that survives undo. |

## Ground rules for implementers

1. **No external names.** Code, comments, docs, identifiers and commit messages
   must not mention any external product or upstream source.
2. **Precision first, determinism always.** Exact geometry is `f64`; preview is
   `f32`. The same input must produce byte-identical evaluated output on the
   same target.
3. **No raw pointers across module boundaries.** Use handles, arenas and
   copy-on-write shared ownership. Validate at every FFI boundary; never unwind
   across it.
4. **Everything is a command.** UI, the MCP adapter and the AI client share one
   dispatcher and one validation path. No hidden mutation from any client.
5. **Disposable derivatives.** GPU buffers, tessellations and caches are
   regenerate-only. Never persist them as authority.
6. **Typed errors, no panics for user input.** Every failure the user can cause
   returns a named error and leaves the document unchanged.
7. **Measure before gating.** Performance budgets are set from reproducible
   measurements on reference hardware, not guesses.
8. **Test by analytics.** Every geometric operation has hand-derivable expected
   values from the existing fixture, not snapshots taken from the implementation.

## Definition of done

Follow [the active queue](../../PLAN.md#now-and-next) and [repository gates](../../AGENTS.md#steps-and-gates).
Pass the step's own done-when. For geometry, check analytic fixtures, deterministic
results and typed failures with the document unchanged. Record durable [decisions](../DECISIONS.md).
