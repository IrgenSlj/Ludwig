# Decisions: kernel, base maths and materials

The kernel and its provenance, the base maths (K0), the numeric model, topology names and drawing
materials. The index is [DECISIONS.md](../DECISIONS.md).

## Accepted: kernel provenance

- **Rule:** reference kernels may be read to understand algorithms, data
  models and failure modes. Each is summarised in our own words in the
  ignored `lab/kernel/`, citing the paper or book. Code is written from that
  note and the paper: never with a source file open, never by line-by-line
  translation, and with no code, comments or identifiers carried over.
- **Why:** code translated from a copyleft source is a derived work, and
  only ideas and algorithms are free to reuse. The rule also forces
  understanding over transcription.
- **Oracles:** other kernels run only as black-box test oracles that compare
  exact numbers on shared fixtures.

## Accepted direction: modeling kernel

- **Status:** our own Rust kernel, built in stages (`docs/KERNEL.md`,
  MASTERPLAN P1). OCCT, behind the owned bridge, is the test oracle and the
  stopgap backend. Each stage passes the fixture checklist below before the
  engine uses it.
- **Fixture:** `fixtures/modeling/frame-detail.md`.
- **Evidence required:** the plan's kernel checklist in PLAN.md section 1,
  run twice with identical numbers.
- **Recorded tradeoffs:** license and redistribution obligations, import
  fidelity, near-coincident cuts, open shells, section curves, peak memory,
  incremental meshing, build and packaging cost.

## K0 is the base maths; sketch and material values are typed (2026-12-12)

- **Decision:** the kernel's stage K0 becomes the bottom crate `crates/math` (`ludwig-math`). Material and the
  sketchbook depend on it and never on the B-rep kernel; K1 onward starts `crates/kernel` on top of it. One set of
  values (`Point2`, `Vec2`, `Dir2`, `Point3`, `Vec3`), one angle module (`math::angle`), one polygon area and one
  even-odd test serve every crate. `geometry` and `engine` stay on their vector library until K2.
- **Type rules:**
  - a position is a `Point2`; an offset, extent or size is a `Vec2`; a computed unit direction is a `Dir2`;
  - a stored "unit" vector that is checked only to a tolerance (a template axis, a desk pose, a view turn) stays a
    `Vec2` in the record and becomes a `Dir2` where it is read, so files keep their bytes and nothing is
    normalised again on read;
  - no conversions from bare arrays: points are built with `Point2::new`.
- **Criteria:** one meaning per type (a point is not an offset); the same bits on native and wasm; files and
  pinned bits unchanged; the pad inside its budget; the crates the kernel stages will grow into already in place.
- **Evidence:** the sketchbook's wire bytes, outline bits and hatch bits, material's hatch bits and math's
  determinism pins are all unchanged, on native and wasm, without a re-pin. The pad grew 2.4 KB gzip to
  160.8 KB (3.0 KB under budget): math's `atan2` is the K0 one through the shared pure-Rust maths library, not
  the pad's old series, and lengths are scaled so huge or tiny vectors neither overflow nor underflow.
- **Rejected:** keeping the pad's own arctangent beside math's (two answers to one question); moving the
  sketchbook onto the B-rep kernel crate (it needs values, not topology); converting persisted vectors to
  directions on the wire (changes bytes for no gain).
- **Would reverse:** the pad's budget needing the 2.4 KB back; then the angle readouts (the only callers of
  `atan2` in the pad) move to a turn count with no arctangent, not to a second implementation.

## Materials crate, M1: section hatches as line families (2026-12-12)

- **Decision:** `crates/material` holds drawing materials, starting with
  section hatches. A pattern is a list of line families (angle, origin, shift
  along the line, pitch, dash list where 0 is a dot); no families means solid.
  It reads and writes the common hatch-pattern text format, adding two comment
  directives that older readers skip: `;%UNITS=MM|INCH` and
  `;%TYPE=DRAFTING|MODEL`. Drafting patterns are paper millimetres and scale
  with the drawing; model patterns are fixed in model millimetres.
- The clip is exact in f64 (even-odd, holes, half-open across each line so a
  line on an edge runs along it on the material side), anchored to a placement
  origin so neighbouring regions line up. Directions come from an exact table
  or a Taylor series, so results match on wasm; a test pins the bits.
- The catalogue is metric and follows DIN 1356-1 practice (masonry, stone,
  concrete plain/reinforced/precast/lightweight, plaster, sealant, metal,
  timber across the grain, wood panels, glass, ground, made ground, sand)
  with ISO 128 general rules: thin lines, 45° where possible, no two lines
  closer than 0.7 mm on paper (density clamps), hatch pen 0.35 mm at 1:50 and
  larger, 0.25 mm below. Pattern names and geometry are our own.
- Not line families, so deferred to M2: insulation (soft and rigid), timber
  along the grain, gravel (cells along a path or scattered), the damp-proof
  layer (a line style). National tables that differ (other EU or market
  conventions) come as remap profiles onto the same materials, not as new
  materials.
- **Rejected:** copying vendor pattern files or descriptions (only their text
  format is common ground); raster tiles (not exact, not measurable).
- **Would reverse:** a profile that needs geometry line families cannot express;
  then M2's cell patterns take it.

## Kernel numeric model (2026-12-11)

- **Decision:** the own kernel (K0 in `crates/math`) works in mm, `f64`, inside a
  model space of ±10 km around the local origin, with a resolution of
  1e-6 mm and a tolerance per entity (no global epsilon). Unbounded
  primitives are parallel when they do not meet inside model space, so no
  angular epsilon exists. Decisions on stored points use exact
  adaptive-precision predicates; decisions on constructed points compare a
  distance with the joined tolerance of the entities. Transcendentals come
  from one pure-Rust implementation, and angles in degrees are reduced
  exactly, so right angles are exact and every target gives the same bits.
  Details: `docs/KERNEL.md`, "Numeric model".
- **Evidence:** at 10 km one ulp is 1.9e-9 mm, so the resolution is more
  than 500 ulps above rounding. `crates/math/tests/determinism.rs` pins
  the bits of results through sin, cos, atan2 and acos; they are equal on
  aarch64-apple-darwin and wasm32-wasip1, debug and release. The fixture's
  outer area and arch intersections come out of K0 to 1e-6 mm² and exactly.
- **Rejected:** a global epsilon (fails at both small and large scales);
  platform math libraries (differ in the last place between systems);
  a shared vector library (no point/vector distinction, platform `hypot`).
- **Reverses if:** a project needs more than ±10 km in one model; that is a
  second model with its own map conversion, not a larger extent.

## Topology references are generative names (2026-12-09)

- **Decision:** selections, measurements and dimensions refer to a face by
  what generated it (`outer.<segment>`, `opening<id>.<side>`, `cap.start`,
  `cap.end`), an edge by its two faces, never by kernel enumeration order.
  The engine matches kernel faces to names by their exact carrier surface
  (`ludwig_engine::naming`), so the scheme is kernel-neutral.
- **Evidence:** generic naming for sweeps (Capoyleas, Chen, Hoffmann 1994/96);
  production systems treat entity IDs as transient. `crates/cli/tests/engine_occt.rs`
  `generative_names_survive_edits`: all 10 faces and 24 edges of the fixture
  get unique names, which follow the faces through a width edit, an opening
  edit and undo. Notes: `lab/research/picking-and-naming/`.
- **Rejected for now:** kernel history (OCCT `BRepTools_History`, and the
  open-source modellers that build on it), because it is OCCT-only behind the trait and not needed while
  every face has a closed-form carrier.
- **Reverses if:** fillets, chamfers or imported solids arrive; those parts
  need history-based names from the adapter. A name that stops resolving
  marks its measurement unresolved rather than rebinding it.
