# 09 — Interchange, testing and roadmap

This document closes the specification: how geometry leaves and enters the
document, how the work is tested, how performance is measured, and how the checks
support [PLAN.md](../../PLAN.md). Nothing here gates on performance
before a reproducible baseline exists.

## 1. Interchange boundary

Exchange happens at the document boundary and is translated, never wired
directly into internal structures. Each format has an adapter that reports what
was preserved, transformed or lost.

```rust
pub trait FormatAdapter {
    fn id(&self) -> FormatId;
    fn can_import(&self) -> bool;
    fn can_export(&self) -> bool;
    fn import(&self, bytes: &[u8], opts: &ImportOpts) -> Result<ImportResult>;
    fn export(&self, doc: &Document, sel: &[EntityId], opts: &ExportOpts) -> Result<ExportResult>;
}

pub struct ImportResult { pub entities: Vec<Entity>, pub report: ExchangeReport }
pub struct ExportResult { pub bytes: Vec<u8>, pub report: ExchangeReport }

pub struct ExchangeReport {
    pub units_in: LengthUnit, pub units_out: LengthUnit,
    pub transform_applied: Option<Transform>,
    pub preserved: Vec<String>,       // ids, attributes, curves
    pub transformed: Vec<String>,
    pub lost: Vec<String>,            // unsupported entities / approximations
    pub approximations: Vec<String>,  // e.g. spline subdivided
}
```

Formats and policy:

| Format | Direction | Use | Policy |
|---|---|---|---|
| STEP AP242 | export/import | exact solids | Preserve analytic faces/edges and units; publish the tested entity subset; reopen in an independent tool. |
| DXF | export/import | 2D profiles | Preserve arcs/circles exactly; record lost constraints/dimensions. |
| glTF/GLB | export | preview/presentation | Tessellated PBR; units scaled; record approximation. |
| OBJ | import/export | mesh exchange | Triangles/n-gons; no units in format, record assumed unit. |
| STL | import/export | mesh exchange | Triangles only; record loss of topology/attributes. |
| Native document | save/load | authority | Exact intent, stable ids, versioned schema (doc 07). |

Rules:

- Units are explicit at the boundary; convert at the edge and report both.
- The survey/placement transform is applied or recorded separately as specified;
  never bake it into part coordinates silently.
- Identifiers and provenance are preserved when the format allows; losses are
  listed, never silent.
- Reopen exports in an independent tool as part of acceptance (documented in the
  fixture exchange check).
- Publish the tested entity subset per format; do not claim broad support.

## 2. Fixtures

The tracked fixture in `fixtures/modeling/` is the integration spine: an arched
window-frame profile, through-opening, six repeated instances, a shared
dimension edit, a section, a STEP round-trip and an undo. Each step maps to a
subsystem and an analytic expectation.

| Fixture step | Subsystem exercised | Doc |
|---|---|---|
| Sketch profile with arc | profiles, analytic curves, validation | 03 |
| Extrude +Z | exact builder, tessellation | 04 |
| Cut opening | robust boolean | 04 |
| Instance ×6 | shared definition, evaluation, instancing | 07, 11 |
| Edit shared dimension | stable naming, overrides, command | 04, 07 |
| Section | plane section, loops | 04 |
| Export/reopen | STEP adapter, units, provenance | 09 |
| Undo | transactions, undo stack | 07 |
| Failure cases | typed errors, no mutation | 01, 03, 04, 07 |

Rules:

- Expected numbers are derived analytically, never snapshotted from the
  implementation. A fixture that cannot be checked by hand is not a fixture.
- The machine-readable JSON and the markdown must stay identical; change the pair
  together and record why.
- Run results are machine-specific and stay untracked in
  `lab/research/modeling-kernel/<candidate>/<date>/`; only the decision and its
  acceptance criteria are committed.

## 3. Test strategy

Layered, cheapest first:

1. **Unit tests** per operation with analytic expectations (lengths, areas,
   volumes, topology counts, normals).
2. **Property tests**: random meshes/profiles; assert invariants (Euler
   characteristic, manifoldness, face_offsets monotonicity, no duplicate edges,
   attribute lengths).
3. **Round-trip tests**: Attr↔Topo, profile→exact→tessellate, save→load,
   export→import, with declared tolerances and loss reports.
4. **Differential tests**: compare two strategies (e.g. exact section vs
   tessellated approximation within tolerance; kernel boolean vs validated
   result).
5. **Fuzz tests**: booleans, triangulation, profile validation, solver — must
   return typed errors, never panic.
6. **Golden render/pick tests**: headless offscreen, fixed camera/resolution,
   compare within pixel tolerance.
7. **Determinism tests**: same input → byte-identical evaluated mesh/export;
   across thread counts.

Rules:

- No test depends on wall-clock timing for correctness (timing lives in
  benchmarks).
- Tests run in the workspace verification command; failures name the operation
  and the violated invariant.
- Every feature row in [FEATURES](FEATURES.md) has at least one automated check.

## 4. Benchmarks

Measure, record, then budget.

- Per-step wall time (cold and warm) for the fixture operations.
- Peak resident memory per step and per representation.
- p95 frame time, pick latency and snap latency, measured separately.
- Upload bytes/frame and draw calls in the preview.
- Hardware, OS, build flags, kernel version/commit, GPU and driver recorded per
  run.

Rules:

- Timings and memory are recorded, not gated, until a reproducible baseline
  exists on the reference laptop.
- Record reproducible baselines per operation and host. Include cold and warm runs and peak memory.
- Machine-specific measurements stay in the ignored `lab/research/` directory.

## 5. Roadmap

[PLAN](../../PLAN.md#now-and-next) owns sequencing. [FEATURES](FEATURES.md) indexes checks for
the subject in hand. A new stage adds acceptance cases for the capabilities it changes. Retain the
analytic fixture, typed refusals, previous file versions and hand/agent parity as regression tests.
Use [KERNEL](../KERNEL.md) for supported operations and [WORKSPACE](../WORKSPACE.md) for boundaries.

## 6. Risk register

| Risk | Impact | Mitigation |
|---|---|---|
| Robust boolean fails on near-coincident geometry | Invalid solids, lost trust | Kernel robustness, explicit heal/reject policy, fixture sliver case, fuzz tests |
| Stable topological naming is unreliable | Dimensions unbind after edits | Layered naming (feature provenance + history + geometric signature), unresolved state, measured success rate |
| Exact/double precision cost on large scenes | Slow interaction | Preview at `f32` with LOD; exact only for authority; measure and budget |
| Web target feature limits | Preview parity gaps | Capability detection, fallback modes, shared shader source |
| Undo memory growth | Memory blowup on big docs | Copy-on-write snapshots of touched entities only; bounded stack |
| Attribute propagation gaps | Silent data loss in operators | Per-operator propagation contract + tests |
| Two precision paths drift | Preview disagrees with export | Single conversion boundary; differential tests |
| Over-abstraction of the GPU layer | Perf and complexity cost | Thin wrappers over the platform API; measure |
| UI bypasses the command path | Divergent behaviour and undo bugs | Operators are the only input→command path; single dispatcher |
| Job scheduler starves or serves stale results | Frozen or wrong preview | Priority aging, per-kind caps, revision/context tagging on results |
| An agent applies a destructive plan | Data loss, lost trust | Generated tools, `requires_approval`, dry-run diff, plan atomicity, evaluation gate |
| Plugin escapes its capability boundary | Corruption or exfiltration | Sandboxed portable target, capability grants, no direct document/GPU/FS |
| Shell and native/web drift | Broken offline build | One shell, one editor set; platform differences confined to `PlatformServices` |

## 7. Decisions

Use [DECISIONS](../DECISIONS.md) before reopening an engineering choice. The kernel direction and
undo semantics are settled. Record new choices with evidence and conditions for revisiting them.

## 8. Acceptance for this document

- [ ] STEP export reopens in an independent tool; arc is a circle entity; units
      are millimetres; losses reported.
- [ ] DXF/OBJ/STL/glTF each round-trip within declared policy and report losses.
- [ ] Every fixture step and failure case is automated.
- [ ] Property, fuzz and determinism suites pass; no panics on user input.
- [ ] Benchmarks recorded with hardware/build metadata; budgets set from a
      reproducible run.
- [ ] The active step meets its exit and relevant FEATURES rows.
- [ ] Every irreversible decision is recorded with evidence and reversal criteria.
