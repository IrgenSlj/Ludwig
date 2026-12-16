# Development

Rust 1.95.0, Edition 2024. The crate map and dependency rules are in
[docs/WORKSPACE.md](docs/WORKSPACE.md); the milestones in [PLAN.md](PLAN.md).

## Build and test

```bash
cargo test --workspace --locked
RUSTFLAGS="-D warnings" cargo test --workspace --locked   # the CI gate
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all --check
cargo deny check
```

The Rust-only workspace needs no native package. CI (`.github/workflows/rust.yml`) runs these four on
Linux for every push to main and every pull request, with default features. The OCCT tests and clippy
on the native bridge, and the wasm runs below, still run only locally.

The tests of these crates also run on wasm, to check their results are bit-identical across
targets (needs Node; `tools/wasi-run.mjs` is the runner):

```bash
cargo test --target wasm32-wasip1 -p ludwig-math -p ludwig-plane -p ludwig-sketchbook -p ludwig-drafting -p ludwig-material
PROPTEST_CASES=50000 cargo test --release -p ludwig-math --test properties
```

## Kernel qualification

```bash
brew install opencascade                        # OCCT 7.9.3 on Apple Silicon
cargo run -p ludwig-cli --features occt -- qualify [--out report.json]
cargo run --release -p ludwig-cli -- qualify --backend truck   # pure Rust, always built
```

Prints a `ludwig.report/1` JSON report (stdout or `--out`); steps and failures stream to stderr. If none
finishes within `--timeout` seconds (default 600), the run stops with a partial report and a failing `watchdog`
step. Exit codes: 0 pass, 1 checks failed or timed out, 2 fixture or usage error, 3 backend unavailable (built
without `--features occt`). The fixture defaults to `fixtures/modeling/frame-detail.json` from any working
directory. `crates/geometry-occt/build.rs` finds OCCT through `OCCT_PREFIX` or the Homebrew prefix.

## Preview

```bash
cargo run -p ludwig-cli --features occt -- serve [DOC.json] [--port N] [--backend occt|truck]
```

Serves `apps/web/index.html` (embedded at build time; rebuild after editing it)
on `127.0.0.1` and prints the URL with its session token. Without a document
path it starts from the frame detail and saves to `frame-detail.ludwig.json`.
Ctrl-C ends the session; unsaved changes are lost. What to test is in PLAN.md
under Preview 0.

## Test site

Every push to main publishes Ludwig to the repository's GitHub Pages site, under `/Ludwig/`
(`.github/workflows/site.yml`). One page, `apps/pad/`, serves both programs: the site's root is Ludwig 2D (the
build sets `data-program="ludwig"`; it loads the second module, `drafting.wasm`, and the region search it asks for,
`analysis.wasm`, all built by `tools/pad.sh`), and `?program=pad` gives the pad. Each program keeps its own book
and settings in the browser. The 3D test page (`apps/web`, the engine on the test kernel in `crates/preview-web`)
is off the site until 3D is a mode; `node tools/web-check.mjs` still checks it.
To build the same site locally:

```bash
tools/pad.sh && node tools/site.mjs && python3 -m http.server -d target/site
```

## The agent's tools over MCP

```bash
cargo run -p ludwig-cli -- draft mcp BOOK.json [--approve checked|ask|never]   # stdio MCP; each commit saved
```

## Icons

```bash
python3 -I tools/icons/pad.py            # regenerates apps/pad/icons.js
python3 -I tools/icons/mark.py [--check] # both apps' tab icon, from the mark's one source
```

## Local research

Machine-specific results, vendor comparisons and drafts go in the ignored
`lab/research/` directory, e.g. `lab/research/modeling-kernel/<candidate>/<date>/`.

## Focused replays

```sh
cargo test --locked -p ludwig-agent --test pad
cargo test --locked -p ludwig-cli --test draft
cargo test --locked -p ludwig-plane --test tangent_three
cargo test --locked --target wasm32-wasip1 -p ludwig-plane --test tangent_three
cargo test --locked --target wasm32-wasip1 -p ludwig-plane -p ludwig-drafting --test cut --test straight_shapes
cargo test --locked -p ludwig-plane -p ludwig-drafting --test corner
cargo test --locked --target wasm32-wasip1 -p ludwig-plane -p ludwig-drafting --test corner
cargo test --locked -p ludwig-preview --test session_history
cargo test --locked -p ludwig-geometry-occt --features native --test parallel_open
cargo run --locked --no-default-features --features occt -p ludwig-cli -- qualify --backend occt
```

The last two commands require the pinned OCCT 7.9.3 installation for matching qualification results. Run the
parallel-opening test as a fresh process for each startup sample. The three-tangent tests read the committed
analytic and oracle fixture, so those tests also run on hosts without OCCT.
