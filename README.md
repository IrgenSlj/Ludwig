# Ludwig

Ludwig is an open-source 2D and 3D design application for architects, engineers,
designers and makers. It combines precision drafting, exact solid modelling,
general polygon mesh editing and an interactive preview in one native Rust engine.
The first release targets drawing precise profiles, editing solids and meshes, and
issuing geometry that another tool can consume.

Development starts with a browser interface connected to a local Rust engine. The
downloadable desktop app will package both for offline use. The same engine will
support optional paid services for construction workflows, fabrication checks and
client presentations, and a first-class AI client that drives the same editing
commands a person does.

## Development

This checkout contains the workspace scaffold and design documents. With a Rust
toolchain supporting edition 2024, run `cargo check --workspace --locked` from the
root to verify the scaffold.

- [docs/PROCESS.md](docs/PROCESS.md) — the design process spine every module serves.
- [docs/KERNEL.md](docs/KERNEL.md) — the own Rust kernel: principles, data model, stages.
- [docs/MASTERPLAN.md](docs/MASTERPLAN.md) — the three modes, module map, information flows and build order.
- [PLAN.md](PLAN.md) — the staged milestones and acceptance criteria.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — foundation contracts: invariants,
  document model, proposals, command registry and session protocol.
- [docs/spec/README.md](docs/spec/README.md) — the implementation-ready engineering
  specification for modelling, the application core and interactive preview; start
  here to build.
- [docs/DECISIONS.md](docs/DECISIONS.md) — recorded irreversible choices and open
  questions.

The specification is written from first principles and names no external product or
upstream source: an implementer writes original code against the described
engineering. Keep technology comparisons and working research in the ignored local
`lab/research/` directory; put reproducible decisions and acceptance criteria in the
tracked docs.

See [LICENSE](LICENSE) and [NOTICE](NOTICE) for distribution terms.
