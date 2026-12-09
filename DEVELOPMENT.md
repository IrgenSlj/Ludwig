# Development

Rust 1.95.0, Edition 2024. The crate map and dependency rules are in
[docs/WORKSPACE.md](docs/WORKSPACE.md); the milestones in [PLAN.md](PLAN.md).

## Build and test

```bash
cargo test --workspace --locked
RUSTFLAGS="-D warnings" cargo test --workspace --locked   # the devcontainer setting
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

The Rust-only workspace needs no native package.

## Kernel qualification

```bash
brew install opencascade                        # OCCT 7.9.3 on Apple Silicon
cargo run -p ludwig-qualify --features occt -- qualify [--out report.json]
cargo run --release -p ludwig-qualify -- qualify --backend truck   # pure Rust, always built
```

Prints a `ludwig.report/1` JSON report (stdout or `--out`) and failures to
stderr. Steps stream to stderr as they finish; if none
finishes within `--timeout` seconds (default 600) the run stops with a partial
report and a failing `watchdog` step. Exit codes: 0 pass, 1 checks failed or
timed out, 2 fixture or usage error,
3 backend unavailable (e.g. built without `--features occt`). The fixture path
defaults to the repository's `fixtures/modeling/frame-detail.json` from any
working directory. `build.rs` in `crates/geometry-occt` finds OCCT through
`OCCT_PREFIX` or the Homebrew prefix.

## Local research

Machine-specific results, vendor comparisons and drafts go in the ignored
`research/` directory, e.g. `research/modeling-kernel/<candidate>/<date>/`.
