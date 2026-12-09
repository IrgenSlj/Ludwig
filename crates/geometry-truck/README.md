# ludwig-geometry-truck

Truck 0.6 implementation of `ludwig_geometry::kernel::KernelAdapter`
(qualification candidate B). Pure Rust, `#![forbid(unsafe_code)]`, always
built.

Boundary: shapes live in `TruckKernel`'s store; callers hold `ShapeKey`s.
A stored shape is a shared `Base` (the solid, a measurement mesh built once,
the cached consistency result) plus an optional placement. `place` creates an
occurrence that shares the base. It does not transform the solid, because
Truck hangs when it transforms the intersection curves its booleans produce
(`IntersectionCurve::transform_by` → `solve_quartic`). Booleans and STEP
export on an occurrence return `Unsupported`. Every Truck call runs under
`catch_unwind`, so a panic inside Truck becomes `NativeException`. Truck's
default panic hook still prints the message to stderr.

## What Truck 0.6 lacks (reported, not worked around)

- No analytic circle: arcs are rational NURBS, so `edges` reports no radius
  or centre.
- No plane section: `section` returns `Unsupported`.
- `is_geometric_consistent` panics (`unimplemented!`) on intersection
  curves, so a solid with booleans cannot be verified and is reported not
  valid.
- No exact mass properties: mass and bounds integrate a mesh at
  `MESH_TOL_MM`. Fixture base volume error and cost on Apple Silicon (release
  build):

  | tolerance | volume error | run time | peak memory |
  |---|---|---|---|
  | 1e-2 mm | −700.9 mm³ | 1.1 s | 58 MB |
  | 1e-3 mm | −43.8 mm³ | 12 s | 553 MB |
  | 1e-4 mm | did not finish in 120 s | — | > 1.8 GB |

  The 1 mm³ budget would need about 1e-5 mm, which is out of reach.
- STEP: the writer emits `ISO-10303-042` with `automotive_design` (AP214, not
  AP242) and millimetres only. The reader returns private types, reports no
  file units, and rejects Truck's own export of the cut solid ("This wire is
  not closed").

## License

Truck crates are Apache-2.0. A distributed binary ships the license text and
any NOTICE files from the crates.
