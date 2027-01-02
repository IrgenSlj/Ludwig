//! The fields more than one command takes, each with its one meaning and its JSON Schema (2020-12). A field only one command
//! takes is written with that command. `description` holds for every command that takes the field; `for` says what only some
//! are told besides, by their ids with a space between, so that no command's help tells of another.

use ludwig_sketchbook::tool::catalogue::Field;

pub(crate) const LAYER: Field = (
    "layer",
    r#"{"type":["string","null"],"description":"The layer's name; one not there yet is made. null takes the items off their layers."}"#,
);
pub(crate) const COLOUR: Field = (
    "colour",
    r##"{"type":"string","description":"As #rrggbb, medium for the pen's own or a solid's view's, or none for a hatch without a fill."}"##,
);
pub(crate) const WEIGHT: Field = (
    "weight",
    r#"{"type":"integer","minimum":1,"maximum":211,"description":"How wide its lines are on paper, in hundredths of a mm: 13, 18, 25, 35, 50, 70 and 100 are usual."}"#,
);
pub(crate) const DASH: Field = (
    "dash",
    r#"{"type":"string","pattern":"^((solid|dashed|dotted|dash_dot)( [0-9.]+){0,2}|made( -?[0-9.]+(@[0-9]+)?){1,8})$","description":"solid, dashed, dotted or dash_dot; then at will how long its line and its gap are, in line widths: dashed 10 5, dotted 4. Or made of pieces, a gap below 0, a dot 0, @ percent of strength: made 10 -3 0 -3 6@40 -3."}"#,
);
pub(crate) const HIDDEN: Field = (
    "hidden",
    r#"{"type":"boolean","description":"Not shown where it is drawn.","for":{"layer":"In 3D and in every view of the model; a drawing of one's own keeps what it shows. With view: there alone."}}"#,
);
pub(crate) const FADED: Field =
    ("faded", r#"{"type":"boolean","description":"Drawn thin, as a guide; no hand takes it."}"#);
pub(crate) const SYSTEM: Field = (
    "system",
    r#"{"type":"string","description":"The system it is listed under: Structure, Facade, Interior, Services or one's own; empty for none. Without layer: hidden, faded and locked are for all its layers."}"#,
);
pub(crate) const FOLDER: Field =
    ("folder", r#"{"type":"string","description":"The folder it lies in, made by its name; empty for none."}"#);
pub(crate) const LOCKED: Field =
    ("locked", r#"{"type":"boolean","description":"Shown, but nothing on it can change."}"#);
pub(crate) const OTHERS: Field = (
    "others",
    r#"{"enum":["hide","show"],"description":"All other layers as well: hide them, so that this one is alone, or show and unlock them."}"#,
);
pub(crate) const SCALE: Field = (
    "scale",
    r#"{"anyOf":[{"type":"number","exclusiveMinimum":0},{"type":"null"}],"description":"N in 1:N, or null for a sheet without a model scale.","for":{"lay_out":"Omit it: the largest standard scale at which all views fit."}}"#,
);
pub(crate) const VIEW: Field = (
    "view",
    r#"{"type":"string","minLength":1,"description":"The id of a placed view on this sheet.","for":{"move_edge leader level_mark":"Curves and points are then those of the figure it shows, in model mm.","dimension":"Curves and points (a, b, c) are then those of the figure it shows, in model mm; its line stays on the sheet.","layer":"Change only whether this view shows it, or with the id of this sheet, whether this drawing does."}}"#,
);
pub(crate) const MIDDLE: Field = (
    "middle",
    r##"{"$ref":"#/$defs/ref","for":{"place_view":"Where the middle of what it shows goes, in paper mm.","typewriter text":"Where the middle of its box goes, in the sheet's units."}}"##,
);
pub(crate) const OUTLINE: Field = (
    "outline",
    r#"{"type":"string","minLength":1,"description":"The id of a closed path on this sheet, a figure in model mm."}"#,
);
pub(crate) const PART: Field = ("part", r#"{"type":"string","minLength":1,"description":"The id of the solid."}"#);
pub(crate) const PARTS: Field = (
    "parts",
    r#"{"type":"array","items":{"type":"string","minLength":1},"minItems":1,"description":"The ids of solids, or a name for all called so; not with part.","for":{"move copy":"Their lines go along.","rotate":"Their lines go along; turned without base, about their middle.","scale":"What they are made with goes along; without base, from the middle of their foot.","stretch":"What lies beyond their middle goes, what runs through it gets longer or shorter, holes and cuts keep their size. Give positions, and no corners."}}"#,
);
pub(crate) const PLACE: Field = (
    "place",
    r#"{"type":"integer","minimum":0,"description":"The number of one place of the one solid named, as inspect gives it.","for":{"move copy rotate delete_solid":"That one alone goes; omit it for all of them.","describe":"That one alone is described, and null has it as its part again; omit it for all of them.","measure":"That one alone is measured; omit it for all of them together.","scale":"The axes and the base are said of that one; all of them change unless `alone`.","stretch":"The positions are said of that one; all of them change unless `alone`."}}"#,
);
/// How a plane in the model is said ([`crate::work_plane`]).
pub(crate) const NORMAL: Field =
    ("normal", r#"{"enum":["x","y","z"],"description":"Normal of a plane through one point."}"#);
pub(crate) const POSITIONS: Field = (
    "positions",
    r#"{"type":"array","minItems":1,"maxItems":3,"items":{"type":"array","minItems":3,"maxItems":3,"items":{"type":"number"}},"description":"World coordinates in mm. One origin with normal, or origin, point along X and point towards Y.","for":{"measure":"Two give a length, three the angle at the middle one.","stretch":"Two: a place near the end that goes, and where that goes, along the figure or square to it."}}"#,
);
pub(crate) const FRAME: Field = (
    "frame",
    r#"{"type":"object","description":"An exact plane instead of points. Give kind plane, origin, u and v as triples with perpendicular unit axes."}"#,
);
pub(crate) const LEVEL: Field = (
    "level",
    r#"{"type":"number","minimum":-10000000,"maximum":10000000,"description":"In mm.","for":{"floor_plan":"How high over the figure's plane the parts are cut: 1000 when left out.","level move_drawing":"How high over the model's zero it lies.","site":"How high water stands over the figure's plane, in place of `heights`.","box cylinder cone sphere ring helix":"How high over the figure's plane it stands: 0 when left out."}}"#,
);
pub(crate) const STOREY: Field = (
    "storey",
    r#"{"type":"number","exclusiveMinimum":0,"maximum":10000000,"description":"In mm.","for":{"level":"How high the floor of that level is up to the next level over it; the levels over that go along.","stair":"How high it climbs, where no levels say so."}}"#,
);
pub(crate) const ROLE: Field = (
    "role",
    r#"{"enum":["wall","slab","roof","column","beam","stair","railing","door","window","opening","covering","furniture","plate","fastener","shading","plant","sanitary","machine",null],"for":{"describe":"What the part is in the building: shading keeps the sun off, a machine heats, cools or pumps; null for none of these.","part_list":"Which parts are in the list; null or left out, all of them."}}"#,
);
pub(crate) const HOLES: Field = (
    "holes",
    r#"{"type":"array","items":{"type":"string","minLength":1},"description":"The ids of closed paths that go right through. Omit for every closed path that lies in the outline; [] for none."}"#,
);
pub(crate) const NUMBER: Field = (
    "number",
    r#"{"type":["string","null"],"for":{"title_block":"The drawing's number, such as A-101.","describe":"The number of the part, or of one place of it, such as D-04. null takes it away."}}"#,
);
/// For solids it is not `remove`: that was read as taking the other solid away (V463).
pub(crate) const APART: Field = (
    "apart",
    r#"{"type":"boolean","for":{"leds":"Lamps one by one on a wire, not a strip.","union subtract intersect":"Undoes it: each solid is whole again."}}"#,
);
pub(crate) const REMOVE: Field = (
    "remove",
    r#"{"type":"boolean","for":{"title_block":"Take it off this sheet.","sheet":"Delete it.","layer":"Remove it; its items stay as they look.","print_look":"Remove it, once no sheet prints in it.","view":"Remove the kept view.","material":"Remove it, once nothing is of it.","named_value block_type":"Remove it, once no copy uses it.","part_list":"Take the list of that role off the sheet.","level grid line_type":"Remove it.","keep_recipe":"Remove it; what it made stays."}}"#,
);
pub(crate) const NAME: Field = (
    "name",
    r#"{"type":"string","minLength":1,"for":{"named_value":"Which named value.","recipe":"Which recipe.","keep_recipe":"What it is called. One of that name is changed in what is given; `inspect` it by this name, as an `item`, for what it has.","layer print_look":"Another name for it.","view":"Another name for the kept view.","new_figure work_plane new_sheet import_dxf make_block section elevation floor_plan extrude revolve loft roof site panel bar stair box cylinder cone sphere ring helix sweep split level describe line_type":"What it is called."}}"#,
);
pub(crate) const ORIGINS: Field = (
    "origins",
    r#"{"type":"array","items":{"anyOf":[{"type":"array","items":{"type":"number","minimum":-10000000,"maximum":10000000},"minItems":3,"maxItems":3},{"type":"object","properties":{"origin":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3},"u":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3},"v":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3}},"required":["origin"]}]},"description":"Where it stands: the figure's origin in the model, [x,y,z] in mm, once for each occurrence; or a place as `inspect` tells it. Omit for one, on the figure's own plane. With `part`, all its places; `copy` and `delete_solid` add or take one."}"#,
);
pub(crate) const SHIFTS: Field = (
    "shifts",
    r#"{"type":"array","items":{"oneOf":[{"type":"array","items":{"type":"number","minimum":-10000000,"maximum":10000000},"minItems":2,"maxItems":3},{"type":"object","properties":{"at":{"type":"array"},"u":{"type":"array"},"v":{"type":"array"},"mirrored":{"type":"boolean"}},"required":["at","u","v"],"additionalProperties":false}]},"description":"In place of `origins`: how far each occurrence is from where its outline is drawn, [x,y] or [x,y,out] along that drawing's own directions. For one that is turned, {at,u,v}: where its x and its y go."}"#,
);
pub(crate) const REFS: Field =
    ("refs", r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"description":"The points in order."}"##);
pub(crate) const CLOSED: Field =
    ("closed", r#"{"type":"boolean","description":"Close the path back to its first point."}"#);
pub(crate) const CENTER: Field = ("center", r##"{"$ref":"#/$defs/ref"}"##);
pub(crate) const HEIGHT: Field = (
    "height",
    r#"{"type":"number","exclusiveMinimum":0,"for":{"text typewriter":"How high a label's capitals are, in the sheet's units: 3.5 on a sheet is usual. With an item and no text, that label's letters become so high. Label a figure on the sheet that shows it: a view shows no text.","box cylinder cone loft helix":"In model mm."}}"#,
);
pub(crate) const WIDE: Field = (
    "wide",
    r#"{"type":"number","exclusiveMinimum":0,"for":{"stair":"How wide it is, in mm: 1000 when left out. Round a point it lies inward from `to`; as wide as that is far, it has no eye.","box rectangle":"Left to right, of one there; its middle stays."}}"#,
);
pub(crate) const LONG: Field =
    ("long", r#"{"type":"number","exclusiveMinimum":0,"description":"The other way, of one there."}"#);
pub(crate) const RADIUS: Field = ("radius", r#"{"type":"number","exclusiveMinimum":0}"#);
pub(crate) const CCW: Field = (
    "ccw",
    r#"{"type":"boolean","description":"Counter-clockwise from start to end.","for":{"spiral":"True when left out.","helix":"As it climbs, seen from above; true when left out."}}"#,
);
pub(crate) const TURNS: Field = (
    "turns",
    r#"{"type":"number","minimum":0,"maximum":100,"description":"How often it goes round.","for":{"spiral":"With `to` the whole turns before it goes on to that point, with radius any number."}}"#,
);
pub(crate) const THROUGH: Field = (
    "through",
    r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":3,"maxItems":3,"description":"Three points on it, in order."}"##,
);
pub(crate) const START: Field = (
    "start",
    r##"{"$ref":"#/$defs/ref","for":{"arc":"Where it starts.","typewriter text":"Where the first base line starts."}}"##,
);
pub(crate) const SIDE: Field = (
    "side",
    r#"{"enum":["left","right","inside","outside"],"description":"Seen from the start to the end.","for":{"arc":"By its radius: the side of the chord its centre lies on.","offset":"The side of the path to put it. Inside or outside is for the region at a point: narrower or wider, its islands too."}}"#,
);
pub(crate) const CORNERS: Field = (
    "corners",
    r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"maxItems":2,"for":{"rectangle box":"Opposite corners.","stretch":"Opposite corners of the window whose corners and ends go from base to target."}}"##,
);
pub(crate) const GRID: Field = (
    "grid",
    r#"{"type":"string","minLength":1,"for":{"grid":"Which one changes, by its name, where there are several; a name that is not there yet, with the steps, lays one more.","take_apart":"The name of the building's grid to take apart into plain lines and names on every figure that shows it, which ends it.","restore":"The name of a grid that was taken apart or deleted."}}"#,
);
pub(crate) const ITEM: Field = (
    "item",
    r#"{"type":"string","minLength":1,"for":{"break equal_parts offset":"The id of the path.","sweep":"The id of the path it goes along.","loft":"The id of the closed path it goes up to, drawn in the same figure: as many corners, or none inward in either.","scissors":"The id of the paper to cut, where another lies over it.","laser neon leds":"The id of the item it works on.","hatch":"The id of the one whose material changes.","dimension text":"The id of the one whose text changes.","rectangle polygon circle ellipse polyline":"The id of one to draw anew; what is made of it follows.","take_apart":"The id of the copy of a block to take apart."}}"#,
);
pub(crate) const ITEMS: Field = (
    "items",
    r#"{"type":"array","items":{"type":"string","minLength":1},"minItems":1,"description":"The ids of the items.","for":{"join combine":"The first keeps its id and its look.","layer":"They are laid on it."}}"#,
);
pub(crate) const OFF: Field = (
    "off",
    r#"{"type":"boolean","for":{"neon leds":"Puts the item's light out; it stays a line.","laser":"Takes the laser off the item; it stays a line."}}"#,
);
pub(crate) const FROM: Field = (
    "from",
    r##"{"$ref":"#/$defs/ref","for":{"spiral":"Where it begins.","stair":"The middle of its foot; with degrees, the point it goes round.","construction_line":"The point it goes through.","section":"Where the line starts that the parts are cut along, upright on this figure. They are seen from its right as it runs: it shows what lies to its left.","elevation":"Where the line starts that the parts are seen from, upright on this figure. They are seen from its right as it runs: it shows what lies to its left."}}"##,
);
pub(crate) const TO: Field = (
    "to",
    r##"{"$ref":"#/$defs/ref","for":{"spiral":"Where it ends; or give radius, how far from center that is.","break":"What lies between at and here goes, of a closed path the shorter way round; left out, nothing goes.","stair":"Which way it goes; with degrees, where the front of its first step reaches.","construction_line":"It only sets the direction: the line has no end.","section elevation":"It only sets the direction: the drawing is as wide as the model."}}"##,
);
pub(crate) const AT: Field = (
    "at",
    r##"{"$ref":"#/$defs/ref","for":{"cut_paper screen_print laser offset boundary area hatch":"A point inside the region, whose islands count.","break":"Where on the path.","sweep":"In place of rise: the point of the outline's drawing that runs on the path.","loft":"In place of item: the point it goes up to.","place_block":"Where its origin goes.","recipe":"Where its base goes; 0,0 when left out.","leader":"Where its words stand, on the sheet.","level_mark":"Where its mark stands, on the sheet.","part_list":"Its top left corner; left out, the sheet's."}}"##,
);
pub(crate) const GAP: Field = (
    "gap",
    r#"{"type":"number","minimum":0,"description":"The widest gap in the region's edge that is closed by a straight piece, in the sheet's units. Left out, a region with a gap is refused, and the refusal says where.","for":{"stair":"How far apart its two flights lie where it comes back: 100 mm when left out."}}"#,
);
pub(crate) const ALONE: Field = (
    "alone",
    r#"{"type":"boolean","for":{"level":"Only the level moves. Without it, what stands there goes along as far as the grid `binds` it.","grid":"Only its lines move. Without it, what stands there goes along as far as the grid `binds` it.","move_drawing":"The solids drawn on it stay. Without it they go along.","scale stretch":"The place named becomes a solid of its own, and the others stay as they are."}}"#,
);
pub(crate) const RENAME: Field = ("rename", r#"{"type":"string","minLength":1,"description":"Another name for it."}"#);
pub(crate) const TYPE: Field = (
    "type",
    r#"{"type":["string","null"],"description":"The name of a type of the block.","for":{"place_block copy_type":"null shows the block as drawn; a type given takes the place of values of its own."}}"#,
);
pub(crate) const VALUES: Field = (
    "values",
    r#"{"type":"array","minItems":1,"items":{"type":"object","properties":{"name":{"type":"string","minLength":1},"to":{"type":["number","null"]}},"required":["name","to"],"additionalProperties":false},"description":"Named values in mm, each with the number it gets; null takes it away, so it is the type's or as drawn again.","for":{"recipe":"What is left out is as drawn."}}"#,
);
pub(crate) const LIKE: Field = (
    "like",
    r#"{"type":"string","minLength":1,"for":{"match":"The id of the item or solid whose look they take.","material":"The material that a new one begins as."}}"#,
);
pub(crate) const MATERIAL: Field = (
    "material",
    r#"{"anyOf":[{"enum":["LW-MASONRY","LW-STONE","LW-CONCRETE","LW-RC","LW-PRECAST","LW-LWC","LW-PLASTER","LW-SEALANT","LW-METAL","LW-TIMBER","LW-PANEL","LW-GLASS","LW-GROUND","LW-MADEGROUND","LW-SAND"]},{"type":["string","null"],"minLength":1}],"for":{"hatch":"What the section is of, by its catalogue name.","describe":"What the part is of: a material of the project or of the library by its name, as Oak, or its kind alone; null for none.","material":"Its name: one of the project, of the library, or a new one. The library: Painted steel, Stainless steel, Rusted steel, Aluminium, Zinc, Copper, Smooth concrete, Rough concrete, White concrete, Oak, Pine, Walnut, Plywood, Clear glass, Tinted glass, Milky glass, Red brick, Yellow brick, White brick, White plaster, Grey plaster, Travertine, Slate, Grass, Gravel."}}"#,
);
pub(crate) const BASE: Field = ("base", r##"{"$ref":"#/$defs/ref"}"##);
pub(crate) const TARGET: Field = ("target", r##"{"$ref":"#/$defs/ref"}"##);
pub(crate) const THICK: Field = (
    "thick",
    r#"{"type":"number","minimum":0,"description":"In mm.","for":{"shell":"How thick the wall is that stays, inside the faces as drawn; zero makes the part solid again.","stair":"How thick each tread is: 40 when left out.","panel":"Towards the side from where its corners go round to the left."}}"#,
);
pub(crate) const DEGREES: Field = (
    "degrees",
    r#"{"type":"number","description":"Counter-clockwise.","for":{"recipe":"About `at`.","construction_line":"Without to, its direction from x.","array":"Round base, from the original to the last copy, at most 360 without a rise; whole turns are shared evenly, and one is meant when left out.","stair":"Goes round `from`, from its first step to the floor it leads to; below zero clockwise. Omit for a straight one.","revolve":"Right-handed about axis as it runs, from -360 to 360; with a rise up to 100 times round. All the way when left out."}}"#,
);
pub(crate) const PITCH: Field = (
    "pitch",
    r#"{"type":"number","exclusiveMinimum":0,"for":{"revolve":"With a rise, in place of degrees: how much of it one whole turn takes, in mm.","spiral":"With radius, in place of turns: how far each turn lies from the one before."}}"#,
);
pub(crate) const RISE: Field = (
    "rise",
    r#"{"type":"number","description":"In mm, up from a plan.","for":{"recipe":"How far over where its steps stand.","move copy":"How far it goes square to the drawing, each copy as far again; without base and target, that alone.","array":"How much higher each stands than the one before, in one row, one column or round base; the treads of a stair.","sweep":"How high the middle of the outline's foot goes over the path; 0 when left out.","revolve":"How far it goes along axis, as that runs, while it turns: a ramp, a round rail, a spring. The outline keeps clear of axis.","stair":"About how high a step is to be: 175 when left out. The height is shared evenly by as many steps as come nearest."}}"#,
);
pub(crate) const MIRRORED: Field = (
    "mirrored",
    r#"{"type":"boolean","for":{"place_block":"Mirrored across its own upright line first, then turned: a door that opens the other way.","sweep":"What is right on the outline's drawing goes to the left of the path as it runs. Without it, to the right, and outside round a closed path.","panel":"Thick to its other side."}}"#,
);
pub(crate) const COUNT: Field = (
    "count",
    r#"{"type":"integer","minimum":2,"for":{"equal_parts":"How many even parts, 1000 at most.","array":"Places round base, the original's included; give base and count in place of columns, rows and spacing."}}"#,
);
pub(crate) const A: Field = (
    "a",
    r##"{"$ref":"#/$defs/ref","for":{"dimension":"The first point measured; the centre of a round one.","leader":"What it points at.","level_mark":"The point whose height it gives."}}"##,
);
pub(crate) const TEXT: Field = (
    "text",
    r#"{"type":"string","for":{"typewriter text":"What it says, \\n between lines.","keep_recipe":"What it makes, in a sentence.","leader":"Its words, in one line.","dimension":"Its number as typed. Left out, it is measured, in whole millimetres, which needs a sheet to scale.","level_mark":"Its number as typed. Left out, it is measured, in metres, which needs a sheet to scale."}}"#,
);
pub(crate) const FORMAT: Field =
    ("format", r#"{"type":"string","description":"A paper size by name, such as A3, or endless."}"#);
pub(crate) const SKETCH: Field = (
    "sketch",
    r#"{"type":"boolean","description":"Tracing paper over the sheet of the call instead of a sheet, to sketch on."}"#,
);
pub(crate) const LANDSCAPE: Field =
    ("landscape", r#"{"type":"boolean","description":"Lying or standing. Left out, as it is; a new sheet lies."}"#);
