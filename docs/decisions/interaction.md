# Interaction

## A solid is scaled and stretched by the lines it is made from (T11, V252, 2026-12-30)

- **Decision.** New sizes go into what a solid is made from: its lines, its depth or height, its places. No solid is kept as a scaled copy of another, so
  the kernel, the drawings and the files know nothing new, and every size can still be read and typed.
- **Linked copies change together.** They are one part in many places. "Only this one" (`C`, `alone`) makes the picked place a part of its own first.
- **Lines that something else is made from too stay for that one.** The solid that changes gets lines of its own; two that change alike keep sharing theirs.
- **Stretch has no window in 3D.** The plane through the middle of what is picked takes its place: one click says which end goes, where a window would need a box
  in space. A window or a cut goes whole with the end it is by, as a builder expects of an opening in a wall that gets longer.
- **Refused before anything is written, by the solid's name:** sizes that would need a surface we don't have (a round one wider one way), a slab that would
  lean over, an outline that would fold over or run into a hole, a cut that another solid is made with too.
- **Evidence:** `crates/cli/tests/cli/scaled.rs` and `pulled.rs` (each kind of solid, with its volume), `in_space/scale.rs` and `pull.rs` (by hand, `drafting`).
- **Would reverse:** a wish for solids that are scaled askew, which lines and depths can't say.

## Keep the two drawing choices and the hand settings independent (V297, V347, 2026-12-29)

A person alternating pen strokes and exact outlines should be able to return to either tool with one tap.
Shapes therefore sits beside Draw in Sketch. They keep separate histories.

Tracing a perspective line needs fine rotation even close to level. A ruler starts free and a person
can choose stepped rotation independently of line guides. A temporary change with Shift lasts only
for the gesture. These preferences belong to the hand. A call has its own context so a different
person opening the same book can repeat it with the same coordinates.
