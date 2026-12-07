# Fixture: arched window frame unit

One invented joinery detail that both kernel candidates must reproduce exactly:
an arched frame profile, a through opening, six repeated instances and a large
survey offset. Nothing here depends on a particular kernel, file format or
library. The machine-readable copy is [frame-detail.json](frame-detail.json);
the two must stay identical. Change the pair together and record why.

## Conventions

| Item | Value |
|---|---|
| Length unit | millimetre (mm) |
| Area / volume | mm², mm³ |
| Angle | degree, exact circular arcs only |
| Linear tolerance | 0.01 mm |
| Area and volume tolerance | relative 1e-6 |
| Part coordinates | local, right-handed, Z up; part sits on Z = 0 |
| Survey transform | EPSG:28992 (RD New / NAP), stored separately from part coordinates |
| Survey origin | X = 121384.512 m, Y = 487205.337 m, Z = -2.150 m |

The part is modelled near the local origin. The survey transform is document
metadata; moving it must not change part geometry (see check 6).

## Profile

Closed profile in the XY plane, counter-clockwise. Straight edges and one
circular arc. Vertex list, in order:

| Vertex | X | Y |
|---|---|---|
| A | 0 | 0 |
| B | 1200 | 0 |
| C | 1200 | 1450 |
| D | 0 | 1450 |

| Segment | Kind | Value |
|---|---|---|
| A→B | line | 1200.000 |
| B→C | line | 1450.000 |
| C→D | arc, radius 1275.000, centre (0, 325), sagitta 150.000 | arc length 1249.391 |
| D→A | line | 1450.000 |

Perimeter 5349.391 mm. The apex of the arc is (0, 1600). The chord at
Y = 1500 is 989.949 mm wide. Arc radius, centre and chord width are the
sensitive quantities: a polyline approximation fails 5.3.

## Operation sequence

Run in one headless session, in order, without manual repair.

| # | Operation | Parameters | Expected result |
|---|---|---|---|
| 1 | Sketch profile | vertices and arc above, closed | 4 edges (3 line, 1 arc), 4 vertices, area 1861486.878 mm² |
| 2 | Extrude +Z | 114.000 mm | 1 solid, 1 closed shell, volume 212209504.148 mm³, bbox 1200 × 1600 × 114 |
| 3 | Cut through opening | rectangle X ∈ [-490, 490], Y ∈ [130, 1310], through all | volume 80379904.148 mm³, opening perimeter 4320.000, still 1 solid |
| 4 | Instance | 6 copies, pitch X 1350, pitch Y 1750, translation only, shared part definition | 6 instances, wall bbox 3900 × 3350 × 114 at the expected positions |
| 5 | Edit shared dimension | opening width 980 → 900, centre fixed (X ∈ [-450, 450]) | every instance updates; volume 91141504.148 mm³ per instance; no other face moves |
| 6 | Section | plane X = 0 (both sides of step 5) | area 47880.000 mm² before, after; 2 section loops, outer loop height 1600 |
| 7 | Export and reopen | STEP AP242, units mm | see "Exchange check" |
| 8 | Undo step 5 | one undo | volume back to 80379904.148 mm³ on all 6 instances, revision incremented once for step 5 only |

Checkpoint dimensions to measure on the result itself, not on the input data:
outer width 1200.000, outer height 1600.000, arc radius 1275.000, chord at
Y = 1500 = 989.949, opening 980.000 × 1180.000, depth 114.000, web between
opening and arc apex 290.000.

## Instance layout

| Instance | Translation X | Translation Y | Rotation |
|---|---|---|---|
| 1 | 0 | 0 | none |
| 2 | 1350 | 0 | none |
| 3 | 2700 | 0 | none |
| 4 | 0 | 1750 | none |
| 5 | 1350 | 1750 | none |
| 6 | 2700 | 1750 | none |

All six reference one part definition and one opening width parameter.

## Failure cases

Each runs in its own fresh document. All must leave the document unchanged and
return a typed error naming the cause. A crash, a silently accepted invalid
solid or an incremented revision is a failure.

| Case | Input | Expected |
|---|---|---|
| Self-intersecting sketch | bowtie (0,0), (100,0), (0,100), (100,100) | rejected at sketch, no solid created |
| Degenerate profile | zero-width slit polygon | rejected at sketch |
| Open boundary | profile missing the arc segment | rejected, error names the open boundary |
| Near-coincident cut | pocket 400 × 300, Y ∈ [700, 1000], from Z = 114 to Z = 0.001 | either a valid result of volume 66700024.148 mm³, or a clean rejection naming the sliver; the choice is recorded, not scored |
| Stale base revision | step 5 applied against revision before step 3 | rejected, no change |
| Mixed units | depth given in metres, document in mm | rejected or converted explicitly and reported; silent misinterpretation is a failure |

## Exchange check

Export the part after step 3 as STEP AP242 in millimetres. Reopen it in an
independent tool (not the exporting kernel). Record:

- one solid, one closed shell, two loops;
- volume and bounding box within tolerance;
- arc is a CIRCLE entity of radius 1275.000, not a spline or polyline;
- header units are millimetres and lengths survive the round trip;
- identifiers and the survey transform: state what is preserved, transformed
  or lost, and whether anything is lost in a second round trip;
- the entity subset actually exercised, named explicitly, as the published
  list of supported entities.

## Recorded per run

Hardware model, CPU, memory and OS; kernel name, version, commit and build
flags; bridge or wrapper version; per-step wall time (cold and warm) and peak
resident memory; resulting face, edge and vertex counts; every warning and
failure text verbatim. Measurements stay in the ignored local directory
`research/modeling-kernel/<candidate>/<date>/`; only the decision and its
acceptance criteria are committed.

## Pass criteria

The candidate passes when checks 1 to 6 and the exchange check hold within
tolerance, the failure cases behave as specified, and the run is reproducible
on a second machine or a fresh build. Timings and memory are recorded, not
yet gated; the reference budget is set from the fastest reproducible run of
the selected candidate.
