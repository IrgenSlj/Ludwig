# AGENTS.md

Ludwig is one program for sketching, drafting and solid modelling: Sketch, 2D and 3D are modes over one project, a **book** that one Rust session writes. No code twice; a sketch pad of its own can still be made
from `sketchbook` and `paint`, which never use `drafting`, `kernel` or `engine`.

**Start here:** `PLAN.md` (where it stands, the groups, the one order of work), then the page its group names, then the code and its tests. Which crate owns what: `docs/ARCHITECTURE.md`.

## Shared rules

The same in every one of the owner's repositories; change them everywhere at once. They are
defaults: break one when it clearly costs more than it saves, and say why in your report. The owner
leads; their word beats these rules and any tool default.

- **Work.** One step at a time, each with a done-when test that passes before the step counts.
  Commit to `main` and push each green step, then go on: read CI once when the next step starts,
  never wait on it. No versions, tags or releases unless the owner asks. Work on through the plan
  alone; stop when a talk with the owner would serve better than a guess. Before you ask, do all
  that does not hang on the answer; then ask everything at once.
- **Context.** Compact or clear between steps, with the next step as the hand-off; split a step
  that outgrows that. Read by address (search, then the range). Keep output small: quiet checks
  (`-q`), counts before lists, several reads in one command.
- **Files.** A hand-written file stays under 1,000 lines and 40 KB (about 10k tokens), so an agent
  reads it whole in one go. Split one that has grown past that, by responsibility, when you next
  change it; data and generated files are exempt.
- **Tests.** Tests are the contract. A new test fails before its fix. A test you did not write
  changes only when the task says so, and the report names it. A golden-file update shows its
  diff. After a second red run in a row, find the cause before you run again.
- **Feedback.** In a test session, write the owner's comments down and fix only what stops the test.
  Then sort them: those about one place become one step, and its module is named before any code.
  Over a round, five numbers may not grow: files over 1,000 lines, functions over 100, the share of
  code in them, copied lines, uses against the module order. A round ends with one clean-up, only of
  files it touched. A comment made twice becomes a check.
- **CI.** Until a product ships, a red run means broken: format, build or tests failed. Lints,
  supply-chain checks and slow suites (mutation, model checking, browsers, phones, release builds)
  run as advice or nightly; fix what they find when you next touch that code.
- **Speed.** Measure before you tune; the numbers before and after go in the commit. Edit and
  test one crate; the full check runs once per step. What takes over 30 seconds runs in the
  background while you go on with the next part.
- **Numbers.** A number told to the owner comes from a saved result (a file, a commit, a CI run),
  never from memory; without one, say that it is an estimate.
- **Effort.** High for faults, design and what is costly to reverse. Medium is on trial for planned
  steps with a clear test (from 2027-01-02, ten steps). One level up only to retry a verified failure.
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
- Decisions go in `docs/decisions/<area>.md`, each with its line in the `docs/DECISIONS.md` index; DECISIONS "Title" names an entry there.
- **Owner messages:** write each one down word for word before working on it, in the ignored `lab/research/owner-notes/verbatim.md`, with its number (V1, V2, ...). What it asks for is built at once or becomes a row
  of `PLAN.md`; there is no second list. A V number in a comment or a document names that message.
- Stop for the owner (shared rule "Work") on a look or brand choice with no clear winner, a ground-rule change or a gate that can't be made green. Any other question goes, in full, into the ignored `lab/NEXT.md`, and work goes on.
- **One place for each truth.** `PLAN.md` has what is open and nothing finished; a document has what holds now; a decision has why; git has the history. A step that is done leaves the plan and changes the page it touched.

## Steps and gates

- `PLAN.md` is the one order of work. Its steps come in groups that share code and checks; build in rounds of 4 to 8 steps of a group.
- A commit changes up to about 400 lines, tests and goldens aside; split a bigger step.
- For Ludwig the green step in the shared rules is a coherent round (V338). Commit each small change after its focused tests.
  Run the full check once and push the round together. A blocker fix, a change to the saved format or a geometry
  invariant gets its own round. Build only what PLAN.md has decided.
- A round is green when `tools/check.sh` ends with `check: green`, before the push. On CI the Rust run must be green; what
  the advice run finds is fixed when that code is next touched.

```bash
cargo nextest run -p ludwig-engine NAME                  # while editing: one crate, or one test of it
tools/check.sh code                                      # before a commit that other crates feel: format, lints, native tests in one wait
tools/pad.sh && node tools/pad-check/layers.mjs          # after a page change: that part alone
tools/check.sh                                           # once a round, of a commit: all of it (OCCT=1 for the comparison kernel too)
node tools/wasm-size.mjs drafting                        # where a module's bytes go (drafting, analysis, files, solid)
```

`tools/check.sh` holds formatting, clippy, licences, the native and wasm tests, the pad's check and the page check. The comparison
kernel's tests join by themselves when the solids' code changed (OCCT 7.9.3: `brew install opencascade`, or `OCCT_PREFIX`).
It needs `cargo-nextest` and `cargo-deny`. Don't build beside it: the pad's check measures times.

Rust 1.95.0, edition 2024, with the wasm32 targets (`rust-toolchain.toml`); the wasm tests run under Node.
Every crate passes `RUSTFLAGS="-D warnings" cargo test -p <crate>` on its own. OCCT is off by default: the
default build runs our own kernel. The rest of the commands (qualify, an agent on a book, the test site, icons): `DEVELOPMENT.md`.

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

In the page, `drafting.wasm` has the sketch and the drawing; the files, the region search and the solids are modules of their
own that load later. `tools/pad-check.mjs` fails when one outgrows its limit.

## Invariants

Crate ownership and edges are in `docs/ARCHITECTURE.md`, enforced by `crates/qualify/tests/qualify/layering.rs`: a new
crate or edge updates both. A crate's public items are its contract; change them deliberately. Across crates:

- **One direction.** Each `Cargo.toml` declares its layer (`[package.metadata.agora] layer`).
  Import only allowed crates at the same or a lower layer. Hosts supply a kernel through `geometry`
  to `engine` and `qualify`. The 2D kernel depends on `math` alone. See [the crates](docs/ARCHITECTURE.md#the-crates)
  before moving code.
- **Exact in Rust.** What must be exact lives in Rust; `apps/pad/` only paints, holds view
  state and forwards input: no rule in JavaScript, save timers that only show and hide keys. Results are
  bit-identical on wasm: no platform maths, transcendentals only through `ludwig-math`.
- **One writer, one table.** The pad session is a book's single writer, and the engine only follows the book; a
  command is the only way to change a document, and undo is a new revision. UI, MCP and the agent share the
  command table (`crates/ops`): a surface binds ids and never redefines a command, and the AI seam never gains
  an edit the UI lacks (`docs/COMMANDS.md`, `docs/AGENT.md`).
- **Kernel seam.** `ludwig_geometry::kernel::KernelAdapter` is the only interface to a 3D kernel; its handles,
  C++ types and arena indices never cross a crate boundary or reach a file. All C++ and `unsafe` live in
  `crates/geometry-occt`; the only other `unsafe` is the wasm exports of `sketchbook-web`, `analysis-web`,
  `files-web`, `solid-web` and `paint-web`, and `sketchbook-web`'s two imports from the page.
  Only the adapters, `cli`'s backend selection and `solid-web` name a kernel; tests may use ours.
- **Exact authority.** Measure and issue from analytic 2D geometry or checked solid boundaries. Keep loose design
  input and label estimates. Display meshes and GPU buffers are derived and never persisted.

## Documents

| Page | What it holds |
|---|---|
| `PLAN.md` | What is open, in groups, and how the work runs |
| `docs/PRODUCT.md` | What Ludwig is for, and the way from brief to building |
| `docs/ARCHITECTURE.md` | The crates, what is true, how a change happens, the file, precision, rules for crates |
| `docs/PLANE.md`, `docs/KERNEL.md` | The 2D and the solid kernel |
| `docs/SKETCHBOOK.md` | The session and the page |
| `docs/COMMANDS.md`, `docs/EACH-COMMAND.md`, `docs/COMMAND-LINE.md` | The commands and their keys, what each does, and what can be typed |
| `docs/AGENT.md` | The agent's port, tools and hosts |
| `docs/DECISIONS.md` | Why: an index into `docs/decisions/` |
