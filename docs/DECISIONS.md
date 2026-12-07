# Decisions

One entry per irreversible choice: what was decided, the evidence, what was
rejected, and what would reverse it. Reproducible detail and acceptance
criteria live here; machine-specific measurements stay in the ignored
`research/` directory.

## Open: modeling kernel

- **Status:** open. Candidates: Open CASCADE behind an owned bridge; Truck.
- **Fixture:** `fixtures/modeling/frame-detail.md`.
- **Evidence required:** the plan's kernel checklist in PLAN.md section 1,
  run twice with identical numbers.
- **Recorded tradeoffs:** license and redistribution obligations, import
  fidelity, near-coincident cuts, open shells, section curves, peak memory,
  incremental meshing, build and packaging cost.

## Open: application shape

- **Status:** open. The application core is specified in `docs/spec/10`–`16` but
  a few choices stay open until a prototype measures them.
- **UI framework and layout model:** retained vs immediate-style. Judge on
  text/layout cost, native/WebGPU parity, accessibility, and the schema-driven
  property editor.
- **Scene and evaluation ownership:** confirm that modifiers belong to the object
  or the data per kind, and that transform-only edits never rebuild geometry.
- **Job pool sizing and priority policy:** measured against the fixture and a
  large instanced scene; pick aging and per-kind caps from data.
- **Plugin/script target:** a portable sandboxed target and API versioning scheme
  for extensions; confirm the command dispatcher is the only core entry point.
- **AI routing and approval defaults:** which models run on-device vs remote, and
  the default approval policy per risk class.

## Accepted

None yet.

## Superseded

None yet.
