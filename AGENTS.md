# AGENTS.md

Ludwig is a 2D/3D precision modelling application. One Rust session owns each document. The Pad book stays
independent. Linked figures, solids and sheets share one project revision. **Ludwig is one program: 2D, 3D and the pad.** The pad,
its sketchbook, is Ludwig's sketch supermode: it opens in front of Ludwig, the one behind sleeps, and they share the
2D section. One codebase, no code twice; a standalone pad is later exported from this repository, never forked
(decision "Ludwig is one program; the pad is its sketch supermode"). Before work, read the **Status** paragraph of `PLAN.md` (the state, the next step, what waits on the
owner), then `docs/WORKSPACE.md` (each crate's ownership, allowed dependencies and the workspace rules).
Read the active queue row, its linked contract and the relevant code and tests. The migration table describes
future imports. Add a crate when its first fixture moves real code. Keep one next step in PLAN and link to it.

## Shared rules

The same in every one of the owner's repositories; change them everywhere at once. They are
defaults: break one when it clearly costs more than it saves, and say why in your report. The owner
leads; their word beats these rules and any tool default.

- **Work.** One step at a time, each with a done-when test that passes before the step counts.
  Commit to `main` and push each green step, then go on: read CI once when the next step starts,
  never wait on it. No versions, tags or releases unless the owner asks. Work on through the plan
  alone; stop when a talk with the owner would serve better than a guess.
- **Context.** Compact or clear between steps, with the next step as the hand-off; split a step
  that outgrows that. Read by address (search, then the range). Keep output small: quiet checks
  (`-q`), counts before lists, several reads in one command.
- **Files.** A hand-written file stays under 1,000 lines and 40 KB (about 10k tokens), so an agent
  reads it whole in one go. Split one that has grown past that, by responsibility, when you next
  change it; data and generated files are exempt.
- **Tests.** Tests are the contract. A new test fails before its fix. A test you did not write
  changes only when the task says so, and the report names it. A golden-file update shows its
  diff.
- **Feedback.** In a test session, write the owner's comments down and fix only what stops the test.
  Then sort them: those about one place become one step, and its module is named before any code.
  Over a round, five numbers may not grow: files over 1,000 lines, functions over 100, the share of
  code in them, copied lines, uses against the module order. A round ends with one clean-up, only of
  files it touched. A comment made twice becomes a check.
- **CI.** Until a product ships, a red run means broken: format, build or tests failed. Lints,
  supply-chain checks and slow suites (mutation, model checking, browsers, phones, release builds)
  run as advice or nightly; fix what they find when you next touch that code.
- **Speed.** Measure before you tune; the numbers before and after go in the commit. Edit and
  test one crate; the full check runs once per step.
- **Numbers.** A number told to the owner comes from a saved result (a file, a commit, a CI run),
  never from memory; without one, say that it is an estimate.
- **Effort.** High. One level up only to retry a verified failure, best after a compaction or
  clear: a change mid-session voids the prompt cache.
- **Thinking.** Research before a choice that is costly to reverse, reusing local notes first. A
  light critique when a design is set; the full loop for core decisions.
- **Helpers.** A precise spec and the cheapest model that can do it. Short answers come back
  inline, long results in files. Their worktrees stay git-ignored.
- **Own code.** We write our own. Copied code and new dependencies are rare exceptions that the
  owner approves first: name the need and what writing it ourselves would cost.
- **Safety.** No secrets, keys, personal data or private paths in tracked files or tests. Name the
  owner by role; their name appears only in licence notices.
- **Commits.** In the owner's name alone: no AI co-author line, no AI mention.
- **Words.** Plain English, short sentences; define a term on first use.
- **This file.** The one source for every agent tool; a tool's own file only imports it and adds
  tool-only lines. Keep it under 32 KiB, where some tools stop reading.

## Ground rules

- Code, specs and tracked docs name no external product or upstream source; write original code against the
  described engineering. Vendor comparisons, timings and drafts go in the ignored `lab/research/` (index
  `lab/research/INDEX.md`).
- `lab/sources/README.md` lists reference code by address: fetch one when needed, delete it after the note.
  Read only, never built, run or imported. The provenance rule in `lab/README.md` binds: read, write a note
  in our own words in `lab/kernel/`, implement from the note and the paper, never translate. OCCT serves only
  as a black-box oracle in tests.
- Decisions go in `docs/decisions/<area>.md` (kernel, project, data, views, application, art, agent, issue, sketchbook, size, pad), each with its line in the
  `docs/DECISIONS.md` index; DECISIONS "Title" names an entry there.
- Record each owner message before working on it: verbatim in `lab/research/owner-notes/verbatim.md`, and each
  request in it as a row with a review stage in the ledger `docs/BACKLOG.md` lists.
- Stop for the owner (shared rule "Work") on a look or brand choice with no clear winner, a ground-rule change
  or a gate that can't be made green. Write any other question in full under BACKLOG "Waiting on the owner",
  then go on.

## Steps and gates

- `PLAN.md` "Now and next" is the one order of work; `docs/PLANE.md`'s **Now** line names the next 2D step.
- A commit changes up to about 400 lines, tests and goldens aside; split a bigger step.
- A step is green when the five gates pass here, before the push (the first five commands below), and with them the
  pad check after a pad or 3D change, the page check after a page change and the OCCT tests after an engine or kernel change. On CI the Rust run must be green; what the advice run finds is fixed when
  that code is next touched.

```bash
cargo fmt --all --check                                  # these five: default features (no OCCT); CI runs them on Linux
cargo clippy --workspace --all-targets --locked -- -D warnings
RUSTFLAGS="-D warnings" cargo test --workspace --locked -q --no-fail-fast
cargo deny check                                         # licences, advisories, sources
cargo test --target wasm32-wasip1 --no-fail-fast -p ludwig-math -p ludwig-plane -p ludwig-kernel -p ludwig-book -p ludwig-sketchbook -p ludwig-drafting -p ludwig-material -p ludwig-paint
tools/pad.sh && node tools/pad-check.mjs                 # builds the pad's four modules, drives them
node tools/wasm-size.mjs pad                             # where a module's bytes go (pad, drafting, analysis, solid)
node tools/page-check.mjs                                # the issued page's SVG and PDF read back by other readers
cargo test -p ludwig-cli --features occt --no-fail-fast  # OCCT 7.9.3: brew install opencascade, or OCCT_PREFIX
cargo test -p ludwig-engine <name>                       # one test; <file>:: for one test file
```

Rust 1.95.0, edition 2024, with the wasm32 targets (`rust-toolchain.toml`); the wasm tests run under Node.
Every crate passes `RUSTFLAGS="-D warnings" cargo test -p <crate>` on its own. OCCT is off by default: the
default build runs our own kernel. Qualify, the MCP server, the test
site, icons and focused replays: `DEVELOPMENT.md`.

## How a feature runs through the crates

A command touches these in order; most steps are a slice of this path, and each stop has its own tests:

1. **Record** (`crates/book`): the item, sheet or project record with its JSON (`format/`, or beside the type), the `Edit` that
   changes it (`edit/mod.rs`, a line in `edit/change.rs`, the work in `edit/heads.rs`, `items.rs` or `named.rs`), and what is
   derived from it for every painter and file (`cache.rs`, `placed.rs`, `paint.rs`, then `page.rs` for SVG and PDF, `dxf.rs`
   for DXF).
2. **Row** (`crates/ops/src/table/`): the command's one id, name and key.
3. **Tool and call** (`crates/drafting`, or `sketchbook/src/tool` for the pad's own): the hand's `Tool` and the typed `call` build
   the same edits. Both stand in the command's own module, as one `Command` record: what it does, its entry and the fields of
   its call; shared fields are in `fields.rs`. `COMMANDS` (`lib.rs`) lists the records, and the line, the agent's tools and
   the help are made from it. The proposal's line for the person is `sketchbook/src/pad/summary.rs`.
4. **Page** (`apps/pad/`): what is no tool, such as a setting, is a `Command` of the session (`pad/command.rs`, read in
   `pad/envelope.rs`), and what the page shows comes back in `pad/chrome.rs`.
5. **Agents** read the same rows through `crates/agent` and `crates/mcp`: a new row or field changes the transcripts in
   `fixtures/mcp`. `BLESS=1 cargo test -p ludwig-mcp transcripts` writes them again; read the diff.

In the page, `drafting.wasm` serves Ludwig and `pad.wasm` the pad; the files, the region search and the solids are modules of
their own that load later. `tools/pad-check.mjs` fails when one outgrows its limit.

## Invariants

Crate ownership and edges are in `docs/WORKSPACE.md`, enforced by `crates/qualify/tests/qualify/layering.rs`: a new
crate or edge updates both. A crate's public items are its contract; change them deliberately. Across crates:

- **One direction.** Each `Cargo.toml` declares its layer (`[package.metadata.agora] layer`).
  Import only allowed crates at the same or a lower layer. Hosts supply a kernel through `geometry`
  to `engine` and `qualify`. The 2D kernel depends on `math` alone. See [current imports](docs/WORKSPACE.md#crates)
  and [migration boundaries](docs/WORKSPACE.md#migration-boundaries) before moving code.
- **Exact in Rust.** What must be exact lives in Rust; `apps/pad/` only paints, holds view
  state and forwards input: no rule in JavaScript, save timers that only show and hide keys. Results are
  bit-identical on wasm: no platform maths, transcendentals only through `ludwig-math`.
- **One writer, one table.** The pad session is a book's single writer, and the engine only follows the book; a
  command is the only way to change a document, and undo is a new revision. UI, MCP and the agent share the
  command table (`crates/ops`): a surface binds ids and never redefines a command, and the AI seam never gains
  an edit the UI lacks (`docs/COMMANDS.md`, `docs/spec/15`).
- **Kernel seam.** `ludwig_geometry::kernel::KernelAdapter` is the only interface to a 3D kernel; its handles,
  C++ types and arena indices never cross a crate boundary or reach a file. All C++ and `unsafe` live in
  `crates/geometry-occt`; the only other `unsafe` is the wasm exports of `sketchbook-web`, `analysis-web`,
  `files-web` and `solid-web`, and `sketchbook-web`'s two imports from the page.
  Only the adapters, `cli`'s backend selection and `solid-web` name a kernel; tests may use ours.
- **Exact authority.** Measure and issue from analytic 2D geometry or checked solid boundaries. Keep loose design
  input and label estimates. Display meshes and GPU buffers are derived and never persisted.

## Docs map

Every document, one line each: README "Documents". Start with `PLAN.md` (Status, "Now and next"), then the sub-plan
it names: `docs/PLANE.md` (2D; finished steps in `docs/plane/`), `docs/KERNEL.md` (3D kernel), `docs/AGENT-MODEL.md` (agent); requests and owner
questions in `docs/BACKLOG.md`; decisions in `docs/DECISIONS.md`.
