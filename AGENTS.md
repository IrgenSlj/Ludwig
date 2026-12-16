# AGENTS.md

Ludwig is a 2D/3D precision modelling application. A native Rust engine owns the document; a browser client
(later a desktop shell, MCP and an agent) sends it commands. Ludwig Pad, its sketchbook, also runs alone in a
browser. Before work, read the **Status** paragraph of `PLAN.md` (the state, the next step, what waits on the
owner), then `docs/WORKSPACE.md` (each crate's ownership, allowed dependencies and the workspace rules).

## Shared rules

The same in every one of the owner's repositories; change them everywhere at once. If a rule costs
more than it saves, say so in your report and follow it meanwhile. The owner's instructions beat any
tool default, attribution lines included.

- **Steps.** One at a time, each with a done-when test; done means the test passes. Commit to `main`
  and push after every green step. No version bumps, tags or releases unless the owner asks.
- **Context.** Compact or clear only between steps, with the plan's next step as the hand-off; a
  step that needs two compactions is too big, so split it. Read by address (search, then read the
  range), never a whole file over 200 lines. Batch independent reads; keep tool output short.
- **Effort.** High. Raise it one level only to retry a verified failure (a red check, a failed
  test), best right after compacting or clearing: a change mid-session voids the prompt cache.
- **Thinking.** Research only before a choice that is costly to reverse; reuse local notes first.
  One light critique pass when a step's design is set; the full loop for core decisions only.
- **Helpers.** A precise spec and the cheapest model that can do it; the smallest for read-only
  search. They write results to files and return paths. Their worktrees stay git-ignored.
- **Safety.** No secrets, keys, personal data or private paths in tracked files or tests. No
  avoidable dependency; name any new one and why. No copied code. Name the owner by role; their
  name appears only in licence notices.
- **Words.** Plain English, short sentences; define a term on first use.
- **This file.** The one source for every agent tool: a tool's own instruction file only imports it
  and adds tool-only lines. Keep it under 32 KiB, where some tools stop reading.

## Ground rules

- Code, specs and tracked docs name no external product or upstream source; write original code against the
  described engineering. Vendor comparisons, timings and drafts go in the ignored `lab/research/` (index
  `lab/research/INDEX.md`).
- `lab/sources/` is reference code: read only, never built, run or imported. The provenance rule in
  `lab/README.md` binds: read, write a note in our own words in `lab/kernel/`, implement from the note and the
  paper, never translate. OCCT serves only as a black-box oracle in tests.
- Decisions go in `docs/decisions/<area>.md` (kernel, application, sketchbook, pad), each with its line in the
  `docs/DECISIONS.md` index; DECISIONS "Title" names an entry there.
- Record each owner message before working on it: verbatim in `lab/research/owner-notes/verbatim.md`, and each
  request in it as a `docs/BACKLOG.md` row with a review stage.
- Stop for the owner only on a look or brand choice with no clear winner, a new dependency, a change to a
  ground rule, or a gate that cannot be made green. Write any other question in full under BACKLOG "Waiting
  on the owner", then go on.

## Steps and gates

- `PLAN.md` "Now and next" is the one order of work; `docs/PLANE.md`'s **Now** line names the next 2D step.
- A commit changes up to about 400 lines, tests and goldens aside; split a bigger step.
- A step is green when CI's four gates pass and, locally, the wasm tests, plus the pad check after a pad change,
  the web check after a preview change and the OCCT tests after an engine or kernel change.

```bash
cargo fmt --all --check                                  # CI: Linux, default features (no OCCT)
cargo clippy --workspace --all-targets --locked -- -D warnings
RUSTFLAGS="-D warnings" cargo test --workspace --locked
cargo deny check                                         # the shipped graph: OCCT, no Truck, no preview-web
cargo test --target wasm32-wasip1 -p ludwig-math -p ludwig-plane -p ludwig-sketchbook -p ludwig-drafting -p ludwig-material
tools/pad.sh && node tools/pad-check.mjs                 # builds the pad's two modules, drives them
tools/web.sh && node tools/web-check.mjs                 # builds the test site's engine (Truck), checks it
cargo test -p ludwig-cli --features occt                 # OCCT 7.9.3: brew install opencascade, or OCCT_PREFIX
cargo test -p ludwig-engine <name>                       # one test; --test <file> for one test file
```

Rust 1.95.0, edition 2024, with the wasm32 targets (`rust-toolchain.toml`); the wasm tests run under Node.
Every crate passes `RUSTFLAGS="-D warnings" cargo test -p <crate>` on its own. OCCT is off by default: the
default build runs Truck through `ludwig-cli/truck`, which never ships. `apps/web/index.html` is embedded at
build time, so rebuild after editing it. Qualify, serve, the MCP server, the test site, icons and focused
replays: `DEVELOPMENT.md`.

## Invariants

Crate ownership and edges are in `docs/WORKSPACE.md`, enforced by `crates/qualify/tests/layering.rs`: a new
crate or edge updates both. A crate's public items are its contract; change them deliberately. Across crates:

- **One direction.** Each `Cargo.toml` names its layer (`[package.metadata.agora] layer`, 0 primitives to 7
  interface) and no crate uses a higher one. `math` is under every 2D and 3D crate; 3D runs `geometry` →
  kernel adapters → `engine`/`qualify` → `preview` → `cli`, 2D `sketchbook`/`drafting` → `agent` → `mcp` → `cli`.
- **Exact in Rust.** What must be exact lives in Rust; `apps/pad/` and `apps/web/` only paint, hold view
  state and forward input: no rule in JavaScript. Results are bit-identical on wasm: no platform maths,
  transcendentals only through `ludwig-math`.
- **One writer, one table.** A session is the single writer (`engine::session::Session`, the pad session); a
  command is the only way to change a document, and undo is a new revision. UI, MCP and the agent share the
  command table (`crates/ops`): a surface binds ids and never redefines a command, and the AI seam never gains
  an edit the UI lacks (`docs/spec/12`, `docs/spec/15`).
- **Kernel seam.** `ludwig_geometry::kernel::KernelAdapter` is the only interface to a 3D kernel; its handles,
  C++ types and arena indices never cross a crate boundary or reach a file. All C++ and `unsafe` live in
  `crates/geometry-occt`; the only other `unsafe` is the wasm exports of `sketchbook-web` and `preview-web`.
  Only the adapters, `cli`'s backend selection and `preview-web` name a kernel; tests may use Truck.
- **Exact authority.** Exact B-rep is the only authority for measurement and export; meshes and GPU buffers
  are derived and never persisted.

## Docs map

- `PLAN.md`: status, "Now and next", milestones, the Preview 0 features and what to test.
- `docs/BACKLOG.md`: every owner request and its stage, findings T1–T10, the owner's open questions.
- `docs/WORKSPACE.md`: the crates, their ownership and dependency edges, the workspace rules.
- `docs/PLANE.md`: the 2D kernel's steps. `docs/KERNEL.md`: the own B-rep kernel, stages K0–K6.
- `docs/SKETCHBOOK.md`: the Pad's layers, wasm bridge and thin client. `docs/COMMANDS.md`: the command table
  and the operator/tool/aid lifecycle. `docs/AGENT-MODEL.md`: the agent's contracts.
- `docs/ARCHITECTURE.md`: foundation contracts. `docs/MASTERPLAN.md`: the modes (Assist, Pro, Studio), planned
  modules, build order, and in §5 the active spec documents. `docs/PROCESS.md`: the design stages each
  module serves.
- `docs/spec/` (01–16, active only), `docs/DECISIONS.md`, `DEVELOPMENT.md` (the commands for people);
  `apps/fonts/` holds the OFL outline faces both programs load.
