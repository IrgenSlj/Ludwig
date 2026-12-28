# Development

Rust 1.95.0, edition 2024 (`rust-toolchain.toml`), Node for the page's checks. The gates a change passes are in [AGENTS.md](AGENTS.md#steps-and-gates), the crates in [ARCHITECTURE](docs/ARCHITECTURE.md), the order of work in [PLAN](PLAN.md).

## Build and try

```bash
tools/pad.sh                                        # the page's four wasm modules
node tools/site.mjs && python3 -m http.server -d target/site   # the site as it is published
tools/mac-app.sh                                    # Ludwig.app in ~/Applications; a double click on a .mies file opens it
cargo test -p ludwig-drafting -q corner::           # one crate, one file of tests: quick while editing
node tools/pad-check.mjs                            # the page's check, including timings in ms
node tools/pad-check/layers.mjs                     # one part of it, by its file in tools/pad-check/
PROPTEST_CASES=50000 cargo test --release -p ludwig-math --test math properties::   # more random cases
```

Use `RUNS=5 FOCUS=turned_shapes_anywhere tools/repeat.sh` or `FOCUS=slanting_bodies_add_up` for the two geometry properties.
Without `FOCUS` the script repeats the workspace. For two or more workspace runs it builds just the kernel at level 1,
with debug and overflow checks on. Single runs and focused properties use the usual settings. Each failed iteration prints the full output before continuing. To replay a
property failure, set `PROPTEST_RNG_SEED` to the printed seed on the test command printed at the start of that run, including any `--config` argument. Keep the minimized
input as a regression case. The manual repeat workflow runs the same script and fails if any iteration fails.

Choose `compare_kernel` in the same workflow for one comparison on a single runner. It ignores the repeat count.
`tools/kernel-time.sh` builds two clean copies of the current commit with the kernel at levels 0 and 1.
For each it times a cold workspace test build, the kernel integration suite with a fixed seed, then the
workspace test build after a comment edit in the copy. Both keep debug and overflow checks. Neither uses
incremental compilation or changes the working tree. Compare build and test times separately.

The pad report's `timings` gives elapsed milliseconds per browser case, including browser startup.
Cases overlap. Run one by filename for diagnosis. Keep the pen and house opening timings isolated.

Give focused and full runs the same `RUSTFLAGS`, so that Cargo builds once.

Every push to `main` runs the checks on Linux, natively and on wasm, and publishes the page to this repository's GitHub Pages site under `/Ludwig/` (`.github/workflows/site.yml`), after the page's own checks. The comparison tests run on a developer's
computer.

## An agent and the command line

```bash
ludwig() { cargo run -q -p ludwig-cli -- "$@"; }
ludwig draft help                                   # every command; draft help ROW tells of one drawing command
ludwig draft new BOOK.mies                          # an empty drawing; prints its sheet's id
ludwig draft call BOOK.mies line '{"refs":[[0,0],[100,0]]}'      # one row, checked and saved; --then ROWS for several as one step
ludwig draft open BOOK.mies                         # a window, and an agent on the same drawing (after tools/pad.sh)
ludwig draft mcp BOOK.mies --approve ask            # an agent over standard input and output; no window
ludwig draft agent BOOK.mies --script fixtures/agent/draw-line.json
ludwig draft agent BOOK.mies --model NAME --url http://localhost:PORT/v1 --task "Draw a 3 m line"
```

- Exit codes: 0 done, 1 the drawing refuses, 2 a wrong use, 3 a file that fails.
- `draft agent` prints a JSON line for each result and proposal and asks at the terminal: `yes` saves, `no` tells the model, `cancel` ends. A script brings its own answers (`approvals`) and reads earlier results with `"$result": ["call-id", "/json/pointer"]`.
- An `https://` address goes through the system's `curl`. The key is read from `LUDWIG_MODEL_KEY`; set it from a key store, so that it stays out of the shell's history.
- With `--approve ask` a client that shows forms asks before each step is saved; one without forms is refused `not_answered`, and nothing is saved.

## Against the independent kernel

```bash
brew install opencascade                            # 7.9.3; or OCCT_PREFIX
cargo test -p ludwig-cli --features occt --no-fail-fast
cargo run -p ludwig-cli --features occt -- qualify --backend occt [--out report.json]
cargo run -p ludwig-cli -- qualify                  # our own kernel: all but the exchange files
```

`qualify` runs `fixtures/modeling/frame-detail.json` and prints a JSON report. Codes: 0 pass, 1 a check failed or took over `--timeout` seconds (600), 2 a wrong use, 3 a kernel that is not built in.

## Icons

```bash
python3 -I tools/icons/pad.py [--sheet OUT.svg]     # writes apps/pad/icons.js; the sheet is for looking
python3 -I tools/icons/mark.py [--check]            # the tab's icon, from the mark's one source
```
