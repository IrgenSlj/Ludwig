# Workspace map

Ludwig is split so that a person or agent can work on one part by reading that
part and the interfaces it depends on, not the whole tree. Each crate owns one
concern, exposes a narrow public API and depends only in the directions below.

## Crates

| Crate | Owns | May depend on | Status |
|---|---|---|---|
| `crates/geometry` (`ludwig-geometry`) | Units, acceptance budgets, validated profiles (lines, arcs, persistent segment IDs), placement, map conversion, the `KernelAdapter` trait | `glam`, `robust` only. No native code, no serde, no engine | Built |
| `crates/geometry-occt` (`ludwig-geometry-occt`) | The only place OCCT, C++ and `unsafe` exist: `cxx` bridge (`src/native.rs`, `cpp/`) behind the off-by-default `native` feature; without it `open()` returns `BackendUnavailable` | `ludwig-geometry`, `cxx` | Built, passes the fixture on OCCT 7.9.3 |
| `crates/geometry-truck` (`ludwig-geometry-truck`) | Truck 0.6 adapter (candidate B), pure Rust, no `unsafe`; occurrences share their base solid; mass from a cached mesh | `ludwig-geometry`, Truck crates, `serde` | Built, fails the fixture (see its README) |
| `crates/engine` (`ludwig-engine`) | Document, typed commands, revisions, undo (PLAN section 2). Today: base containers and mesh representations | `ludwig-geometry` | Mesh code kept |
| `crates/qualify` (`ludwig-qualify`) | Typed fixture schema, harness revision state (`part.rs`), the single runner, JSON report, `ludwig` CLI | `ludwig-geometry`, kernel adapter crates, `serde` | Built |
| `crates/mcp` (`ludwig-mcp`) | Protocol adapter over the engine command path | `ludwig-engine` | Scaffold |

## Rules

- Dependencies point down: `geometry` → adapters (`geometry-occt`, `geometry-truck`) →
  `qualify`/`engine` → `mcp`/apps. Nothing depends on `qualify`. Only adapter
  crates and backend selection in the `ludwig` binary name a kernel.
- A kernel handle, C++ type or arena index never crosses a crate boundary or
  enters a file. Callers hold `ShapeKey`s and persistent IDs.
- The Rust-only workspace build never needs a native package. Native backends
  are opt-in features.
- Keep source files small enough to read in one pass (aim < 600 lines). Split by
  concern before a file grows past that.
- A crate's public items are its contract. Change them deliberately and update
  this table when ownership or dependencies change.
- Every crate passes `RUSTFLAGS="-D warnings" cargo test -p <crate>` on its own.
- `crates/qualify/tests/layering.rs` enforces the dependency table: a new
  crate or dependency edge fails it until both the test table and this file
  are updated.
- One formatter: `cargo fmt --all` with the root `rustfmt.toml`.
