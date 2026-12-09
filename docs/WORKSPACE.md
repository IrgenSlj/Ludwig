# Workspace map

Ludwig is split so that a person or agent can work on one part by reading that
part and the interfaces it depends on, not the whole tree. Each crate owns one
concern, exposes a narrow public API and depends only in the directions below.

## Crates

| Crate | Owns | May depend on | Status |
|---|---|---|---|
| `crates/geometry` (`ludwig-geometry`) | Units, acceptance budgets, validated profiles (lines, arcs, persistent segment IDs), placement, map conversion, the `KernelAdapter` trait | `glam`, `robust` only. No native code, no serde, no engine | Built, 19 tests |
| `crates/engine` (`ludwig-engine`) | Document, typed commands, revisions, undo (PLAN section 2). Today: base containers and mesh representations | `ludwig-geometry` | Mesh code kept, 15 tests |
| `crates/mcp` (`ludwig-mcp`) | Protocol adapter over the engine command path | `ludwig-engine` | Scaffold |

Planned next (PLAN section 1):

| Crate | Owns | May depend on |
|---|---|---|
| `crates/geometry-occt` | The only place OCCT, C++ and `unsafe` exist. `cxx` bridge behind an off-by-default `native` feature; without it, a typed `BackendUnavailable` | `ludwig-geometry`, `cxx` |
| `crates/qualify` | Typed fixture schema, the single runner, harness revision state, JSON report, `ludwig` CLI | `ludwig-geometry`, kernel adapter crates, `serde` |

## Rules

- Dependencies point down this list: `geometry` → adapters → `qualify`/`engine`
  → `mcp`/apps. Nothing depends on `qualify`. Only adapter crates name a kernel.
- A kernel handle, C++ type or arena index never crosses a crate boundary or
  enters a file. Callers hold `ShapeKey`s and persistent IDs.
- The Rust-only workspace build never needs a native package. Native backends
  are opt-in features.
- Keep source files small enough to read in one pass (aim < 600 lines). Split by
  concern before a file grows past that.
- A crate's public items are its contract. Change them deliberately and update
  this table when ownership or dependencies change.
- Every crate passes `RUSTFLAGS="-D warnings" cargo test -p <crate>` on its own.
