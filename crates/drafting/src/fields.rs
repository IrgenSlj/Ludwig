//! The fields more than one command takes, each with its one meaning and its JSON Schema (2020-12). A field only one command
//! takes is written with that command.

use ludwig_sketchbook::tool::catalogue::Field;

pub(crate) const LAYER: Field = (
    "layer",
    r#"{"type":["string","null"],"description":"The layer's name; one not there yet is made. null takes the items off their layers."}"#,
);
pub(crate) const COLOUR: Field =
    ("colour", r##"{"type":"string","description":"As #rrggbb, or medium for the pen's own."}"##);
pub(crate) const WEIGHT: Field = (
    "weight",
    r#"{"type":"integer","minimum":1,"maximum":211,"description":"How wide its lines are on paper, in hundredths of a mm: 13, 18, 25, 35, 50, 70 and 100 are usual."}"#,
);
pub(crate) const DASH: Field = (
    "dash",
    r#"{"type":"string","pattern":"^(solid|dashed|dotted|dash_dot)( [0-9.]+){0,2}$","description":"solid, dashed, dotted or dash_dot; then at will how long its line and its gap are, in line widths: dashed 10 5, dotted 4."}"#,
);
pub(crate) const HIDDEN: Field = (
    "hidden",
    r#"{"type":"boolean","description":"Not shown where it is drawn. A layer with view: that view leaves it out."}"#,
);
pub(crate) const LOCKED: Field =
    ("locked", r#"{"type":"boolean","description":"Shown, but nothing on it can change."}"#);
pub(crate) const OTHERS: Field = (
    "others",
    r#"{"enum":["hide","show"],"description":"All other layers as well: hide them, so that this one is alone, or show and unlock them."}"#,
);
pub(crate) const SCALE: Field = (
    "scale",
    r#"{"anyOf":[{"type":"number","exclusiveMinimum":0},{"type":"null"}],"description":"N in 1:N, or null for a page without a model scale. For lay_out omit it: the largest standard scale at which all views fit."}"#,
);
pub(crate) const VIEW: Field = (
    "view",
    r#"{"type":"string","minLength":1,"description":"The id of a placed view on this sheet. Curves and points (a, b, c) are then those of the figure it shows, in model mm; a dimension's line stays on the page. For a layer: change only whether this view shows it."}"#,
);
pub(crate) const MIDDLE: Field = (
    "middle",
    r##"{"$ref":"#/$defs/ref","description":"Where the middle goes: of what a placed figure shows, in paper mm; of a label's box, in the sheet's units."}"##,
);
pub(crate) const OUTLINE: Field = (
    "outline",
    r#"{"type":"string","minLength":1,"description":"The id of a closed path on this sheet, a figure in model mm."}"#,
);
pub(crate) const PART: Field = ("part", r#"{"type":"string","minLength":1,"description":"The id of the solid."}"#);
pub(crate) const PARTS: Field = (
    "parts",
    r#"{"type":"array","items":{"type":"string","minLength":1},"minItems":1,"description":"In place of items or part: the ids of solids, or a name for all called so. Their lines go along; turned without base, about their middle."}"#,
);
pub(crate) const PLACE: Field = (
    "place",
    r#"{"type":"integer","minimum":0,"description":"The number of one place of the one solid named, as inspect gives it: that one alone goes, or is described, where null has it as its part again. Omit it for all of them."}"#,
);
pub(crate) const LEVEL: Field = (
    "level",
    r#"{"type":"number","minimum":-10000000,"maximum":10000000,"description":"In mm. For a floor plan, how high over the figure's plane the parts are cut: 1000 when left out. For a level, how high over the model's zero it lies."}"#,
);
pub(crate) const ROLE: Field = (
    "role",
    r#"{"enum":["wall","slab","roof","column","beam","stair","railing","door","window","opening","covering","furniture",null],"description":"What the part is in the building; null for none of these. For a list, which parts are in it; null or left out, all of them."}"#,
);
pub(crate) const HOLES: Field = (
    "holes",
    r#"{"type":"array","items":{"type":"string","minLength":1},"description":"The ids of closed paths that go right through. Omit for every closed path that lies in the outline; [] for none."}"#,
);
pub(crate) const NUMBER: Field = (
    "number",
    r#"{"type":["string","null"],"description":"The drawing's number, such as A-101; for a part or one place of it, its own, such as D-04. null takes a part's away."}"#,
);
pub(crate) const REMOVE: Field = (
    "remove",
    r#"{"type":"boolean","description":"Take the title block off this page; or remove the layer, whose items stay as they look; or the print look, once no page prints in it; or the kept view; or the named value or the type, once no copy uses it; or have the part made with those others no more; or take the list of that role off the page; or delete the sheet."}"#,
);
pub(crate) const NAME: Field = (
    "name",
    r#"{"type":"string","minLength":1,"description":"What the part, the block, the section, the elevation, the floor plan or the figure is called; which named value; another name for the layer, the print look or the kept view."}"#,
);
pub(crate) const ORIGINS: Field = (
    "origins",
    r#"{"type":"array","items":{"type":"array","items":{"type":"number","minimum":-10000000,"maximum":10000000},"minItems":3,"maxItems":3},"description":"Where it stands: the figure's origin in the model, [x,y,z] in mm, once for each occurrence. Omit for one, on the figure's own plane."}"#,
);
pub(crate) const REFS: Field =
    ("refs", r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"description":"The points in order."}"##);
pub(crate) const CLOSED: Field =
    ("closed", r#"{"type":"boolean","description":"Close the path back to its first point."}"#);
pub(crate) const CENTER: Field = ("center", r##"{"$ref":"#/$defs/ref"}"##);
pub(crate) const RADIUS: Field = ("radius", r#"{"type":"number","exclusiveMinimum":0}"#);
pub(crate) const THROUGH: Field = (
    "through",
    r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":3,"maxItems":3,"description":"Three points on it, in order."}"##,
);
pub(crate) const START: Field = (
    "start",
    r##"{"$ref":"#/$defs/ref","description":"Where an arc starts; where a label's first base line starts."}"##,
);
pub(crate) const SIDE: Field = (
    "side",
    r#"{"enum":["left","right","inside","outside"],"description":"Seen from the start to the end. For an arc by its radius, the side of the chord its centre lies on; for an offset, the side of the path to put it. Inside or outside is for the offset of the region at a point: narrower or wider, its islands too."}"#,
);
pub(crate) const CORNERS: Field = (
    "corners",
    r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"maxItems":2,"description":"Opposite corners; for a stretch, of the window whose corners and ends go from base to target."}"##,
);
pub(crate) const GRID: Field = (
    "grid",
    r#"{"type":"string","minLength":1,"description":"A grid of the building, by its name: which one changes, where there are several (a name that is not there yet, with the steps, lays one more), the one to take apart into plain lines and names on every figure that shows it, which ends it, or one to restore that was taken apart or deleted."}"#,
);
pub(crate) const ITEM: Field = (
    "item",
    r#"{"type":"string","minLength":1,"description":"The id of the one item it works on: a path to offset, break or part, a label or dimension whose text changes, a hatch whose material changes, a copy to take apart, a paper to cut where another lies over it."}"#,
);
pub(crate) const ITEMS: Field = (
    "items",
    r#"{"type":"array","items":{"type":"string","minLength":1},"minItems":1,"description":"The ids of the items to change, or to lay on the layer. Joined or combined, the first keeps its id and its look."}"#,
);
pub(crate) const OFF: Field = (
    "off",
    r#"{"type":"boolean","description":"Puts the item's light out, or takes the laser off it; it stays a line."}"#,
);
pub(crate) const FROM: Field = (
    "from",
    r##"{"$ref":"#/$defs/ref","description":"The point a construction line goes through; or where the line starts that the parts are cut along, or seen from, upright on this figure. They are seen from its right as it runs: it shows what lies to its left."}"##,
);
pub(crate) const TO: Field = (
    "to",
    r##"{"$ref":"#/$defs/ref","description":"Where it ends. For a break, what lies between at and here goes, of a closed path the shorter way round; left out, nothing goes. Else it only sets the direction: a construction line has no end, a section and an elevation are as wide as the model."}"##,
);
pub(crate) const AT: Field = (
    "at",
    r##"{"$ref":"#/$defs/ref","description":"A point inside the region, whose islands count; for a break, where on the path; for a block, where its origin goes; for a leader or a level mark, where its words or its mark stand, on the page; for a list, its top left corner, or left out the page's."}"##,
);
pub(crate) const GAP: Field = (
    "gap",
    r#"{"type":"number","minimum":0,"description":"The widest gap in the region's edge that is closed by a straight piece, in the sheet's units. Left out, a region with a gap is refused, and the refusal says where."}"#,
);
pub(crate) const ALONE: Field = (
    "alone",
    r#"{"type":"boolean","description":"Only the lines of the grid, or the level, move. Without it, what stands there goes along as far as the grid `binds` it."}"#,
);
pub(crate) const RENAME: Field = ("rename", r#"{"type":"string","minLength":1,"description":"Another name for it."}"#);
pub(crate) const TYPE: Field = (
    "type",
    r#"{"type":["string","null"],"description":"The name of a type of the block. For a copy, null shows the block as drawn; a type given takes the place of values of its own."}"#,
);
pub(crate) const VALUES: Field = (
    "values",
    r#"{"type":"array","minItems":1,"items":{"type":"object","properties":{"name":{"type":"string","minLength":1},"to":{"type":["number","null"]}},"required":["name","to"],"additionalProperties":false},"description":"Named values in mm, each with the number it gets; null takes it away, so it is the type's or as drawn again."}"#,
);
pub(crate) const MATERIAL: Field = (
    "material",
    r#"{"anyOf":[{"enum":["LW-MASONRY","LW-STONE","LW-CONCRETE","LW-RC","LW-PRECAST","LW-LWC","LW-PLASTER","LW-SEALANT","LW-METAL","LW-TIMBER","LW-PANEL","LW-GLASS","LW-GROUND","LW-MADEGROUND","LW-SAND"]},{"type":"null"}],"description":"What the section or the part is of, by its catalogue name. For a part, null for none."}"#,
);
pub(crate) const BASE: Field = ("base", r##"{"$ref":"#/$defs/ref"}"##);
pub(crate) const TARGET: Field = ("target", r##"{"$ref":"#/$defs/ref"}"##);
pub(crate) const DEGREES: Field = (
    "degrees",
    r#"{"type":"number","description":"Counter-clockwise. For a construction line without to, its direction from x. For an array round base, from the original to the last copy, at most 360; a full turn, shared evenly, when left out. For a revolved part, right-handed about axis as it runs, from -360 to 360; all the way when left out."}"#,
);
pub(crate) const COUNT: Field = (
    "count",
    r#"{"type":"integer","minimum":2,"description":"Places round base, the original's included; give base and count in place of columns, rows and spacing. Or how many even parts, 1000 at most."}"#,
);
pub(crate) const A: Field = (
    "a",
    r##"{"$ref":"#/$defs/ref","description":"The first point measured; the centre of a round one; what a leader points at; the point whose height a level mark gives."}"##,
);
pub(crate) const TEXT: Field = (
    "text",
    r#"{"type":"string","description":"What a label says, \\n between lines; a leader's words, in one line; or a dimension's or level mark's number as typed. Left out, the number is measured, a length in whole millimetres and a height in metres, which needs a sheet to scale."}"#,
);
pub(crate) const FORMAT: Field =
    ("format", r#"{"type":"string","description":"A paper size by name, such as A3, or endless."}"#);
pub(crate) const LANDSCAPE: Field =
    ("landscape", r#"{"type":"boolean","description":"Lying or standing. Left out, as it is; a new sheet lies."}"#);
