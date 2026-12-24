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
| `scaled` | measured on the scan, as no sheet writes it | about 1/2 in for positions, 1/16 in for the steel profile, a few inches for the ground |
| `assumed` | not read from a sheet: the channel is a common rolled section of the written depth, the roof's stands 1 in above the ceiling, and the paving's joints are 1/4 in, open | a guess, to be replaced when a sheet says it |

## Elements

Levels count from the lower terrace's floor: main floor 2'-4", ceiling 11'-9", top of cornice 13'-6".

| Element | Size | Notes |
|---|---|---|
| House floor and roof | 77'-4 1/8" × 28'-8" | each edged by a 15" steel channel |
| Lower terrace | 55'-3" × 22'-7 3/4" | 8 1/2" south of the house, the depth of a column |
| House columns | 8, in 4 pairs about 22'-0" apart | 8" wide flange, outside the edge, web across the house |
| Terrace columns | 4 of its own, plus 2 of the house's | the same profile |
| Glass | four sides, floor to ceiling | the west side stands 22'-0 1/2" in from the edge, behind the upper terrace |
| East side | three bays | two hopper windows at the foot of the middle one |
| Entrance | double door in the west glass | a little south of the middle |
| Paving | 2'-0" × 2'-9" × 1 1/4" travertine | the long side runs east to west; 28 × 14 on the house, 20 × 11 on the terrace |
| Stairs | 12'-0 1/4" wide | five treads to the house, the first a landing level with its floor; four to the terrace |
| Core | 24'-7 1/2" × 12'-6 1/4", top at 10'-4" | primavera; a smaller block above it reaches the ceiling |
| Wardrobe | 12'-0" × 2'-2 1/2", top at 8'-4" | teak |

**A trap:** the plan (sheet 3) leaves out the terrace's north-west column. The north elevation (sheet 4)
and the landmark form both have it, so it is in the file.

Not read yet: the doors' and the hopper windows' sizes, the roof's machinery, the utility shaft, the
bathrooms and the kitchen.
