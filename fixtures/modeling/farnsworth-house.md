# The Farnsworth House, as surveyed

The sizes for Ludwig's showpiece (PLAN FH1): Ludwig Mies van der Rohe, Plano, Illinois, 1951. The
machine-readable form is `farnsworth-house.json`, in inches as the survey writes them; 1 in = 25.4 mm
exactly. `cargo test -p ludwig-qualify farnsworth` checks that the sizes agree with each other.

## Source

Historic American Buildings Survey, *Edith Farnsworth House*, IL-1105, eight measured sheets, drawn in
summer 2009 by Jenna Cellini, Elizabeth Milnarik and Brad Roeder, National Park Service. Public domain;
the sheets ask for a credit to the survey, the National Park Service, the drafters and the date.

- Record: <https://www.loc.gov/item/il0323/>
- Scans, 7200 × 4800: <https://commons.wikimedia.org/wiki/Category:Plans_of_Farnsworth_House>
- The house in words: its landmark form,
  <https://npgallery.nps.gov/GetAsset/bdafd4cc-bd13-457f-92d5-24df171df7b6>

Sheet 3 is the plan, 4 and 5 the elevations and sections, 6 the core, 7 the wardrobe and stairs, 8 the
details. No sheet is copied here; the drawings Ludwig makes are its own.

## How sure each number is

| Group in the file | Meaning | Sure to |
|---|---|---|
| `written` | printed on a sheet | 1/8 in; `off` is what a chain's sum has over its printed total, 7/8 in at most. The glass on the north side has no printed total: its total is the house less the first span |
| `derived` | sums of written sizes | 1/2 in |
| `scaled` | measured on the scan, as no sheet writes it | about 1/2 in for positions, 1/16 in for what sheet 8 draws at 1:4 and 1:2 (the column, the channel, the floor's and the roof's edge, the glass's bars), a few inches for the ground |
| `assumed` | not on any sheet, or not read off one: the open joint between two paving stones, and in the core the inner walls' thickness, the boxes behind the fronts, the bath's wall and the wardrobe's foot, and how thick the stairs' side bars are | a guess, to be replaced when a source says it |

## Elements

Levels count from the lower terrace's floor: main floor 2'-4", ceiling 11'-9", top of cornice 13'-6".

| Element | Size | Notes |
|---|---|---|
| House floor and roof | 77'-4 1/8" × 28'-8" | each edged by a 15" steel channel |
| Lower terrace | 55'-3" × 22'-7 3/4" | 8 1/2" south of the house, the depth of a column |
| House columns | 8, in 4 pairs about 22'-0" apart | 8" wide flange, outside the edge, web across the house |
| Terrace columns | 4 of its own, plus 2 of the house's | the same profile |
| Glass | four sides, floor to ceiling, 1/4" plate in 3" deep bars | the west side stands 22'-0 1/2" in from the edge, behind the upper terrace |
| East side | three bays | two hopper windows at the foot of the middle one, up to 2'-4" above the floor |
| Entrance | double door in the west glass, 6'-7 1/4" clear between its bars, floor to ceiling | a little south of the middle; two equal leaves |
| Paving | 2'-0" × 2'-9" × 1 1/4" travertine | the long side runs east to west; 28 × 14 on the house, 20 × 11 on the terrace |
| Stairs | 12'-0 1/4" wide | five treads to the house, the first a landing level with its floor; four to the terrace |
| Core | 24'-7 1/2" × 12'-6 1/4", top at 10'-4" | primavera; a smaller block above it reaches the ceiling |
| Wardrobe | 12'-0" × 2'-2 1/2", top at 8'-4" | teak |

**Materials.** Steel for the frame, the channels, the glass's bars, the roof's edge and the stairs' bars and plates; travertine for the
paving and the treads; plate glass. The floors' and the roof's beds are one body each here and count as concrete, which is an
assumption. The cupboards and the wardrobe are wood panels round a hollow, but whole blocks here: they say no material, as a cut would
show them solid. Nor does what is not in this list, such as the chimney.

**The edges** (sheet 8). The floor's steel ends 1/4" below the stone, and the stone stops 1/4" short of the steel. The glass stands
flush with the outer face of the steel, on a sill of its own in the west, where the paving leaves a gap: 8 rows of stones west of it
and 20 east make the 28. So a stone is up to 1/2" shorter than the 2'-9" the plan prints. The roof's steel begins 1/2" above the
ceiling. By sheet 8 its edge would then end 5/8" lower than the printed 13'-6"; the file keeps the printed level.
The two bars behind a column leave a gap that the column's own flange closes.

**The stairs** (sheets 5 and 7). Each tread is a slab on a thin plate, and stands on short posts over two flat bars, 5" in from its ends.
The upper bars start level under the landing and end on the terrace; the lower ones start at the terrace's steel and end in a foot.

**The core** (sheet 6) is written as boxes, `[west, south, east, north, from, to]`, from its south-west corner and the main floor. The
living room looks at eight panels over an open hearth, the kitchen at a counter 16'-0" long between two tall cupboards; a door
in each side wall leads to a bathroom, and the mechanical room lies between them.

**A trap:** the plan (sheet 3) leaves out the terrace's north-west column. The north elevation (sheet 4)
and the landmark form both have it, so it is in the file.

The roof's long hood stands on many ducts, which the file takes as one foot. Not read yet: a small vent beside it, the steel beams
within the floors, the basins, and the stove and the sink.
