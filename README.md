# Ludwig

Ludwig is a planned open-source 2D and 3D design application for architects, engineers, designers and makers. The first release will focus on drawing precise profiles, editing solids and issuing geometry that another tool can use.

Development starts with a browser interface connected to a local Rust engine. The downloadable desktop app will package both for offline use. The same engine will support optional paid services for construction workflows, fabrication checks and client presentations.

## Development

This checkout contains the workspace scaffold and design documents. With a Rust toolchain supporting edition 2024, run `cargo check --workspace --locked` from the root to verify the scaffold.

Start with [the first milestone](PLAN.md#1-qualify-the-modeling-kernel) and [the engine boundaries](docs/ARCHITECTURE.md). Keep technology comparisons, external sources and working research in the ignored local `research/` directory. Put reproducible decisions and acceptance criteria in the tracked plan.

The earlier pre-production checker is available at the `pre-rust-checker` tag. View its documentation with `git show pre-rust-checker:README.md`.

See [LICENSE](LICENSE) and [NOTICE](NOTICE) for distribution terms.
