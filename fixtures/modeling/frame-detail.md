# Arched frame detail fixture

Executable fixture for milestone 1 kernel qualification. The machine-readable
form is `frame-detail.json` (schema `ludwig.fixture/1`), loaded by
`crates/qualify`. Every length is millimetres; every key carries its unit.

## Part

- Outer profile in local XY, base at y = 0, x 0–1200, straight sides to
  y = 1450, minor arc through (600, 1600) centred at (600, 325), R1275.
  Segment IDs `base`, `right`, `crown`, `left`.
- Extruded along +Z from z = 0, depth 90.
- Through opening x 110–1090, y 200–1380, cutter z −10 to 100.
- Edit: opening width 980 → 1000 about x = 600 (x 100–1100).
- Six occurrences, 3 columns × 2 rows, pitch 1350 × 1750, identity rotation.
- Section at z = 45: two closed loops; the outer loop contains one circular
  edge of radius 1275.

## Oracle

Outer area = 1200·1450 + 1275²·asin(600/1275) − 600·1125 = 1,861,486.878491 mm².

| Quantity | Base | Edited (1000) |
|---|---|---|
| Net area (mm²) | 705,086.878491 | 681,486.878491 |
| Volume (mm³) | 63,457,819.064210 | 61,333,819.064210 |
| Bounding box | (0,0,0)–(1200,1600,90) | same |

The runner recomputes the outer area from the profile and refuses the fixture
if the stated value disagrees beyond budget.

## Budgets

0.01 mm linear; 1e-6 relative for area and volume, with absolute floors
0.01 mm² and 1 mm³ so that values near zero still have a defined budget.

## Failure cases

Each runs against the committed state and must return the named typed error
with the document revision and fingerprint unchanged.

| Case | Edit | Error |
|---|---|---|
| open_loop | left side ends at (0, 5) | `open_boundary` |
| self_crossing_loop | bow-tie outer profile | `self_intersection` |
| zero_depth | depth 0 | `non_positive_depth` |
| non_finite | opening width NaN | `non_finite` |
| singular_placement | occurrence 4 with a zero z axis | `singular_placement` |
| near_coincident_cut | opening edge 0.005 mm from the outer side | `near_coincident_cut` |

Ludwig policy: a cut whose boundary lies within 0.1 mm of the part boundary
(but not on it by construction) is rejected before it reaches the kernel. The
nearby valid cut (opening edge at 1.0 mm) must succeed with net area
576,466.878491 mm² and volume 51,882,019.064210 mm³.

## Exchange

Write AP242 STEP in mm and in m; reopen each; check schema identifier, units
found, validity, box, volume and a circular edge of radius 1275; write and read
a second round trip and compare. Pending outside the runner: NIST STEP File
Analyzer and import into a receiving application.

## Georeference

Separate from placement: local (2700, 1750, 0) mm, the origin of occurrence 5,
maps under EPSG:28992 map conversion (E 155000, N 463000, H 2.5 m, x axis
0.8/0.6, scale 1) to E 155001.11, N 463003.02, H 2.5.
