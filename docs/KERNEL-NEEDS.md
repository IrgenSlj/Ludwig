# What a building asks of a kernel

One list (PLAN B1, 2026-12-25): what a general solid kernel can do, held against ours, with a reason for each yes and no. It says when our
kernel is whole, and so when the comparison one can go. How ours works is in [KERNEL](KERNEL.md); a step's state is
in [PLAN](../PLAN.md) alone.

**The rule.** A yes names a part of a building that needs it, and that the parts we have cannot make as well. What is only usual in such
kernels is no reason. A no says what serves instead. Before a yes is built it gets a note in our own words from its papers
([provenance](decisions/kernel.md#accepted-kernel-provenance)), and a test in closed form or against a bound of our own.

## There, and enough

| What | How far it goes |
|---|---|
| Edges | Line, arc, part of an ellipse |
| Faces | Plane, cylinder, cone, ball, ring |
| Solids from an outline | Drawn up, turned, cut out of each other, holes and all |
| Union, cut, common | Flat faces with all, a cylinder at any slant; round ones about one axis or along each other |
| Sections | Any plane through any solid, but a ring at a slant |
| Seen from a side | Exact lines, hidden ones too, but a ring at a slant |
| Layers and hollow solids | Each face by a distance of its own |
| Rounded and cut edges | Uprights and rims, one radius |
| Volume, area, middle, gap, clash | Exact, and between two real points |
| Triangles for the screen | As near as is asked for |
| The check of a solid | After each step; a wrong solid is refused, never kept |
| What made each face | Through every step, so that names last |
| Files out | STEP |

## Yes: to be built

| What | The part of a building | Now | Step |
|---|---|---|---|
| Along a path, flat and rising | Handrail, gutter, moulding, ramp | Flat paths of lines and arcs (Sweep) | B2: OC15g |
| Turned with a rise | Spiral stair, its rail, a round ramp | Refused | B2: OC15e |
| Through outlines, to a point, a slope for each side | Roof, tapered column, hopper | Refused | B2: OC15h |
| Any one edge rounded or cut | Worktop, step's nose, bevelled beam | Uprights and rims | B2: OC15h |
| A flat body from corners in space | Glass roof, folded sheet, bracing plate | Refused | B2: OC15i |
| A flat face cuts a cone, a ball or a ring anywhere | A dome on a square room, a tapered column in a wall | Level or through the axis; a round face keeps four sides | B4 |
| Two round bodies that cross at an angle | Pipes, tube frames, crossing vaults, a round dormer | Refused by name; the parts can stand in each other uncut | B5 |
| A ring cut and seen at a slant | A round table's edge or a bent pipe in an oblique view | Refused by name | B5, by the same curve |
| An outline with an ellipse or a smooth curve | A curved wall or slab drawn by hand | The 2D has it; a solid refuses it | B6 |
| STEP read | A consultant's part, a maker's window | Only written | B3 |
| Free surfaces | A twisted panel, a shell roof, ground over points | Refused | B3, last, with a use |

## No, and what serves instead

| What | Why not |
|---|---|
| A radius that changes along an edge | Rare in a building. A loft makes the few there are |
| Faces that lean for a mould | For casting. A slope for each side (OC15h) covers walls and roofs that lean |
| Ready features: rib, groove, boss, drilled hole | Each is a join of what is there. The commands know them, not the kernel |
| Push or remove a face of a finished solid | Ludwig keeps how a part is made, so the outline or the opening changes, and the solid follows |
| Mending of broken foreign solids | It guesses. A file read in is taken when it passes our check, or else shown and not joined |
| Solids that share a face or an edge inside one body | Two parts that touch are two parts. Which touch is asked for (`beside.rs`) and needs no shared body |
| Two parts that touch along a line or in a point made one | That is no solid. The refusal tells it; the two can stay as they are, in one group |
| Other old exchange formats | STEP carries the same shapes better |
| Triangles as solids | A mesh may be shown and cut for a drawing one day (KERNEL, "Doors kept open"), but is never joined |
| Unequal scale of a finished solid | It would turn cylinders into another kind of face. The outline and the depth are scaled instead (T11) |
| A document, a viewer, a script shell | The book, the pad, and the commands are ours already |

## Later, when a use asks

| What | What it would be for |
|---|---|
| Sheet laid flat | Cladding and ducts in the workshop; flat faces and cylinders only |
| Triangles as a file | A printed model |
| A drawing on a face | Signs, joints, a tiled wall (PLAN X13) |

## When it is whole

B2, B4, B5 and B6 are built and each has a test of our own. STEP is read back by our own reader as it was written. Then C1 and C2 can take
the comparison kernel out. Free surfaces are not a condition: nothing the product does today leans on them.
