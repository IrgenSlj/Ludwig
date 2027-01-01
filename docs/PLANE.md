# The 2D kernel

`crates/plane` (`ludwig-plane`) holds exact curves in model millimetres, on `ludwig-math` alone: what they are, where they meet, what a pick means, which faces they
enclose, and the constructions of the 2D commands. Each command is a pure function here, tested against a closed form and an independent kernel. A host only
collects picks or a call's references and hands them over, so both get the same bits. Research: `lab/research/kernel-2d/`.

It is no second numeric model: points, predicates and tolerances are those of `math`, and sines and roots come from `ludwig_math::num`, equal on wasm to the bit.

## The modules

| Module | Holds |
|---|---|
| `curve` | `Seg`, `Arc`, `Circle`, `Free` (a piece of an ellipse or a cubic): checked when made; point, tangent, length, box, reverse, nearest point, split |
| `path` | Curves end to end, the body of a drawn line; `parts` cuts one at places along it |
| `hit`, `gap` | Where two curves cross, touch or run together; how far apart they are |
| `snap`, `guide` | The point a pick means, with its construction; tracking lines at whole degrees |
| `place`, `array`, `spiral` | Moves, turns, mirrors and scales; the places of a row, a ring, a climb; a spiral of arcs |
| `scale` | A path so many times as wide one way and the other: a circle to an ellipse, and back |
| `build`, `tangent`, `smooth` | Circles, arcs, rectangles and polygons from points; circles that touch two or three curves; a smooth curve through points |
| `cut`, `corner`, `edge` | Trim and extend; fillet and chamfer; an edge moved with its neighbours following |
| `offset`, `biarc` | A path at a distance; two arcs in place of a piece that no arc or line can be, for an offset and for a solid's side |
| `graph`, `region`, `nest`, `shapes` | The arrangement: curves cut at every meeting into vertices, edges and faces; the face under a point; what lies inside what; union, cut and common of closed shapes |
| `roof` | The faces over an outline whose sides lean in, each by a slope of its own, or stand as a gable: hips, valleys and ridges with their heights |
| `snip` | A sheet of paper cut along a line |
| `letter` | Our own lettering after ISO 3098 type B, each stroke exact |
| `bytes` | The exact bytes between the page's modules |

A spatial index comes when a snap over 10,000 curves takes more than 1 ms; it takes about 0.2.

## How a curve is kept

- A segment shorter than the tolerance is refused. An arc keeps centre, start, end and sense, so neighbours share the very same point; equal ends are refused, for that is a circle.
- Every curve takes `t` in [0, 1], the fraction of its length, and returns its stored ends exactly at 0 and 1. A circle's `t` is its angle from +x in turns.
- No curve is stored as short segments. A straight line and an arc stay so through every command. An offset of a free curve is arcs within 0.01 mm of it, and so is a file's spline that has
  weights or a degree above 3; both are told.

## What each part promises

- **Hits.** Lines and circles are decided in closed form. A hit within the tolerance of an end that lies on both curves is that end, bit for bit. An overlap is one answer with its two ends.
- **Snaps.** Priority: end, crossing, middle, centre, quadrant, perpendicular, tangent, guides crossing, nearest, along a guide, grid. The result keeps its construction (`On`), which finds the point again after the
  curves move and answers nothing once they no longer make it. An agent names a point the same way.
- **Motions.** One fixed point and a linear part kept as numbers, never as an angle, so quarter turns and mirrors on the axes are exact. A mapped curve is checked again; what shrinks below the tolerance is refused by name.
- **Trim** removes what is under the pick between the nearest hits; a circle needs two. **Extend** takes a free end on to the first hit along its own line or circle.
- **Fillet** follows the offsets through the sharp corner. A radius too large gives the largest that fits, and says so; one of nothing makes the corner sharp. **Chamfer** measures along the spans. Ends that fall short run on
  to where they meet.
- **Offset** joins corners sharp, round or bevelled. Under 29° a sharp one is bevelled. A closed loop keeps the faces of positive winding.
  Each separate piece gives one result. If none remains, the offset has collapsed.
  When a convex polygon shrinks, the intersections of neighbouring sides can give the answer directly.
  The same rule applies to a hole as its region grows. An open path loses the pieces that lie nearer than the distance.
  Where a distance lies so near a change of the outline's shape that the pieces left are no longer than the tolerance, the
  nearest distance beside it that resolves gives the answer. A distance within the tolerance moves nothing.
- **The arrangement** puts its input in one order first, so its answer doesn't depend on theirs. A point joins the first vertex within the tolerance, never by a chain; one within reach of two is refused by name.
  A face has its holes; a point in no face is answered with the two open ends nearest it.
- **Regions.** Area, perimeter and centre in closed form, holes taken off. A hatch keeps its rings' arcs, and its dashes end on them.
- **Dimensions** (`sketchbook::dimension`) keep the constructions of their points and are measured again in the same undo step. One whose curve is gone says UNRESOLVED instead of a number.
- **The issued page** (`book::page`): SVG, PDF and DXF from one list of strokes and fills in paper mm. A PDF carries the scale of each view, so a reader's own ruler shows model millimetres.

## Rules

1. A module grows when a command needs it, never ahead.
2. A test checks a closed form exactly; the independent kernel within the tolerance, by areas, points and membership, never by counting its pieces. Properties run on random input, and every decided edge case has its own test.
3. The same bits run backwards, in any order, on wasm, and 8.5 km from the origin within 1e-9.
4. What can't be done is refused by name, and the drawing stays as it was.
5. A new row's call brings an example and the codes of its refusals ([the agent](AGENT.md)).

Why paths live in the book, why a transform rewrites coordinates and how a circle is stored: [decisions/pad](decisions/pad.md) and [decisions/instruments](decisions/instruments.md).
