# Development

Rust 1.95.0, edition 2024. The crate map and dependency rules are in [docs/WORKSPACE.md](docs/WORKSPACE.md); the
order of work in [PLAN.md](PLAN.md).

## Build and test

The gates every change passes are in [AGENTS.md "Steps and gates"](AGENTS.md#steps-and-gates). On every push to
main and every pull request, Linux CI runs the native checks with default features and runs the WASI suite in
parallel using `tools/wasi-run.mjs` under Node. The site run holds the pad check and the page check; the OCCT
tests run locally.
Use the owning crate's tests while editing a core library. For saved 2D books, the real CLI and stdio tests run
without the comparison backend. Set the same `RUSTFLAGS` for focused and full test runs so Cargo can reuse
artifacts with matching features.

```bash
RUSTFLAGS="-D warnings" cargo test --locked --no-default-features -p ludwig-cli --test cli draft
```

Run the base maths' properties with more cases:

```bash
PROPTEST_CASES=50000 cargo test --release -p ludwig-math --test math properties::
```

## Kernel qualification

```bash
brew install opencascade                        # OCCT 7.9.3 on Apple Silicon
cargo run -p ludwig-cli --features occt -- qualify [--out report.json]
cargo run -p ludwig-cli -- qualify                           # our own kernel: all but the exchange files
```

Prints a `ludwig.report/1` JSON report (stdout or `--out`); steps and failures stream to stderr. If none
finishes within `--timeout` seconds (default 600), the run stops with a partial report and a failing `watchdog`
step. Exit codes: 0 pass, 1 checks failed or timed out, 2 fixture or usage error, 3 backend unavailable (built
without `--features occt`). The fixture defaults to `fixtures/modeling/frame-detail.json` from any working
directory. `crates/geometry-occt/build.rs` finds OCCT through `OCCT_PREFIX` or the Homebrew prefix.

## Test site

Every push to main publishes Ludwig to the repository's GitHub Pages site, under `/Ludwig/`
(`.github/workflows/site.yml`). One page, `apps/pad/`, serves both programs: the site's root is Ludwig 2D (the
build sets `data-program="ludwig"`; it loads the second module, `drafting.wasm`, the region search it asks for,
`analysis.wasm`, what writes its files, `files.wasm`, and `solid.wasm` when 3D is first opened, all built by `tools/pad.sh`), and `?program=pad` gives the pad. Each program keeps its own book
and settings in the browser.
To build the same site locally:

```bash
tools/pad.sh && node tools/site.mjs && python3 -m http.server -d target/site
```

### 3D to try

On the test site, or locally (above), with a browser that has WebGL2:

1. In the sheets make a figure with New figure, and draw a closed path on it, with another in it as its opening.
2. Tap 3D. Type a depth, then pick the outline: its solid stands beside the drawing, with its size and volume.
3. Take Move edge, choose "Opposite edge too", and pull a side of the opening. The solid follows; one undo brings both back.
4. Turn the solid by a drag, move it with Shift or two fingers, zoom with the wheel or a pinch. A tap names a face.
5. Reload. The drawing, the solid and 3D are there again.

## Native agent hosts

```bash
cargo run -p ludwig-cli -- draft open BOOK.mies [--new-token]   # after tools/pad.sh: a window and an agent on one drawing
cargo run -p ludwig-cli -- draft new BOOK.mies       # an empty drawing; prints its sheet's id
cargo run -p ludwig-cli -- draft call BOOK.mies line '{"refs":[[0,0],[100,0]]}' [--sheet ID] [--then ROWS]   # one row, or several as one step, checked and saved
cargo run -p ludwig-cli -- draft mcp BOOK.mies [--approve checked|ask|propose]   # stdio MCP; each commit saved
cargo run -p ludwig-cli -- draft agent BOOK.mies --script fixtures/agent/draw-line.json
cargo run -p ludwig-cli -- draft agent BOOK.mies --model NAME --url http://localhost:PORT/v1 --task "Draw a 3 m line"
cargo run -p ludwig-cli -- draft agent BOOK.mies --model NAME --url https://SERVER/v1 --task "Draw a 3 m line"  # key in LUDWIG_MODEL_KEY
```

The script writes a JSON line for each tool result, approval and terminal outcome. A turn can read an earlier
successful tool result with `"$result": ["call-id", "/json/pointer"]`. The script's `approvals` supply
`yes`, `no` or `cancel` in order. A checked commit saves through the same local transaction as MCP.
With `--model`, a chat server on this machine answers instead, the same lines go to stdout, and each proposal is
asked at the terminal: `yes` saves it, `no` tells the model, `cancel` ends the run. An `https://` URL reaches a
hosted server through the system's `curl` (8.2 or newer takes requests up to 10 MB); set the key in the shell's
environment or from a key store, so it stays out of the shell's history.

**By hand over MCP:** add `ludwig draft mcp /path/to/book.mies --approve ask` as a stdio server in an MCP
client that shows forms, and ask it to draw a line from (0,0) to (30,40) with a length check of 50. The client
shows a form, "Commit this drawing proposal? line on sheet-1: makes 1 item (length 50); 1 check passed.": untick
or decline it and the book stays as it was; tick it and the line is in the book when the pad opens it. A
headless client closes the form and is refused `not_answered`, nothing saved. With `--approve checked` the same
request commits once the client's own prompt allows the call.

## Icons

```bash
python3 -I tools/icons/pad.py            # regenerates apps/pad/icons.js
python3 -I tools/icons/mark.py [--check] # both apps' tab icon, from the mark's one source
```

## Focused replays

```sh
cargo test --locked -p ludwig-agent --test agent pad::
cargo test --locked -p ludwig-cli --test cli draft::
cargo test --locked -p ludwig-plane --test plane tangent_three::
cargo test --locked --target wasm32-wasip1 -p ludwig-plane --test plane tangent_three::
cargo test --locked --target wasm32-wasip1 -p ludwig-plane -p ludwig-drafting -- cut:: straight_shapes::
cargo test --locked -p ludwig-plane -p ludwig-drafting corner::
cargo test --locked --target wasm32-wasip1 -p ludwig-plane -p ludwig-drafting corner::
cargo test --locked -p ludwig-geometry-occt --features native --test parallel_open
cargo run --locked --no-default-features --features occt -p ludwig-cli -- qualify --backend occt
```

The last two commands require the pinned OCCT 7.9.3 installation for matching qualification results. Run the
parallel-opening test as a fresh process for each startup sample. The three-tangent tests read the committed
analytic and oracle fixture, so those tests also run on hosts without OCCT.
