# Development

Rust 1.95.0, Edition 2024. The crate map and dependency rules are in
[docs/WORKSPACE.md](docs/WORKSPACE.md); the milestones in [PLAN.md](PLAN.md).

## Build and test

```bash
cargo test --workspace --locked
RUSTFLAGS="-D warnings" cargo test --workspace --locked   # the devcontainer setting
```

The Rust-only workspace needs no native package.

## Native kernel (milestone 1, not yet wired)

Open CASCADE is the first exact-kernel candidate. On Apple Silicon the
available pinned package is Homebrew `opencascade` 7.9.3 (bottle 7.9.3_1;
LGPL-2.1 with the Open CASCADE exception, files in
`/opt/homebrew/opt/opencascade`). STEP translation is in `TKDESTEP`.

```bash
brew install opencascade
```

The adapter will build only with an explicit feature and find OCCT through
`OCCT_PREFIX` or the Homebrew prefix.

## Local research

Machine-specific results, vendor comparisons and drafts go in the ignored
`research/` directory, e.g. `research/modeling-kernel/<candidate>/<date>/`.
