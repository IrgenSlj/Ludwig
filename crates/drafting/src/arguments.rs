//! How a program writes each row's arguments, as JSON Schema for an agent's tools: the fields the readers in
//! [`crate::call`] and the rows' own modules take, and the parts they share. Only native hosts name it.

use ludwig_sketchbook::tool::catalogue::Arguments;

/// The drafting rows' arguments (docs/AGENT-MODEL.md "Tools").
pub const ARGUMENTS: Arguments =
    Arguments { references: crate::call::REFERENCES, fields: FIELDS, parts: PARTS, rows: ROWS };

const ROWS: &[(&str, &[&str])] = &[
    ("line", &["refs"]),
    ("polyline", &["refs", "closed", "tangent_ends"]),
    ("construction_line", &["from", "to", "degrees", "one_way"]),
    ("circle", &["center", "radius", "diameter", "through", "tangent"]),
    ("arc", &["through", "center", "start", "end", "ccw", "radius", "side"]),
    ("ellipse", &["center", "axis_ends", "half_width"]),
    ("smooth_curve", &["refs", "closed"]),
    ("rectangle", &["corners", "side_height"]),
    ("polygon", &["sides", "vertex", "side_midpoint"]),
    ("trim", &["pick", "boundaries"]),
    ("extend", &["pick", "boundaries"]),
    ("break", &["item", "at", "to"]),
    ("join", &["items"]),
    ("equal_parts", &["item", "count"]),
    ("combine", &["items", "how"]),
    ("cut_paper", &["refs", "at", "paper", "torn"]),
    ("scissors", &["refs", "closed", "torn", "item"]),
    ("screen_print", &["refs", "at", "tone", "colour"]),
    ("laser", &["item", "refs", "closed", "at", "job", "engraving", "off"]),
    ("neon", &["refs", "closed", "item", "glow", "off"]),
    ("leds", &["refs", "closed", "item", "glow", "apart", "off"]),
    ("typewriter", &["text", "height", "start", "middle"]),
    ("fillet", &["picks", "radius"]),
    ("chamfer", &["picks", "setbacks"]),
    ("offset", &["item", "at", "side", "distance", "join"]),
    ("move_edge", &["edges", "by", "view"]),
    ("stretch", &["corners", "base", "target"]),
    ("boundary", &["at"]),
    ("area", &["at"]),
    ("move", &["items", "base", "target"]),
    ("copy", &["items", "base", "target"]),
    ("rotate", &["items", "base", "degrees"]),
    ("mirror", &["items", "base", "target", "copy"]),
    ("scale", &["items", "base", "factor"]),
    ("align", &["items", "points", "onto", "fit"]),
    ("array", &["items", "columns", "rows", "spacing", "base", "count", "degrees"]),
    ("hatch", &["at", "material"]),
    ("dimension", &["view", "measures", "a", "b", "c", "line", "along", "text"]),
    ("leader", &["view", "a", "at", "text"]),
    ("level_mark", &["view", "a", "at", "zero", "text"]),
    ("text", &["text", "height", "start", "middle", "item"]),
    ("new_figure", &["name"]),
    ("import_dxf", &["dxf", "name", "unit", "weights"]),
    ("title_block", &["studio", "project", "drawn_by", "number", "revision", "date", "title", "remove"]),
    ("print_look", &["look", "rest", "but", "name", "legend", "remove"]),
    ("layer", &["layer", "name", "kind", "weight", "dash", "colour", "hidden", "locked", "items", "view", "remove"]),
    ("view", &["kept", "stand", "dress", "name", "remove", "beyond", "hidden_lines"]),
    ("place_view", &["figure", "scale", "middle", "within", "titled", "view"]),
    ("lay_out", &["figures", "scale"]),
    ("part_list", &["role", "asks", "at", "remove"]),
    ("make_block", &["items", "base", "name"]),
    ("place_block", &["block", "at", "degrees", "size", "mirrored", "type", "values"]),
    ("take_apart", &["item"]),
    ("named_value", &["name", "across", "both", "moves", "least", "most", "rename", "remove"]),
    ("block_type", &["type", "values", "rename", "remove"]),
    ("copy_type", &["items", "type", "values"]),
    ("section", &["from", "to", "name"]),
    ("elevation", &["from", "to", "name"]),
    ("floor_plan", &["level", "name"]),
    ("extrude", &["outline", "depth", "holes", "name", "origins"]),
    ("revolve", &["outline", "axis", "degrees", "holes", "name", "origins"]),
    ("union", &["part", "with", "remove"]),
    ("subtract", &["part", "with", "remove"]),
    ("intersect", &["part", "with", "remove"]),
    ("split", &["part", "by_line", "keep", "name"]),
    ("shell", &["part", "thick", "open"]),
    ("rim", &["part", "face", "round", "cut"]),
    ("level", &["name", "level", "rename", "remove"]),
    ("describe", &["part", "place", "name", "number", "role", "material", "layer", "on_level", "about"]),
    ("edit_paper", &["format", "landscape", "scale"]),
    ("group", &["items"]),
    ("ungroup", &["items"]),
];

const FIELDS: &[(&str, &str)] = &[
    (
        "layer",
        r#"{"type":["string","null"],"description":"The layer's name; one not there yet is made. null takes the items off their layers."}"#,
    ),
    (
        "kind",
        r#"{"enum":["none","wall","door","window","stair","structure","furniture","site","axis","dimension","text","hatch"],"description":"What lies on it. New dimensions, text and hatches find the layer of their kind by themselves."}"#,
    ),
    (
        "look",
        r#"{"type":["string","null"],"description":"The name of the print look this page prints in; one not there yet is made. Omit it to change the one the page has. null prints the page as drawn."}"#,
    ),
    (
        "rest",
        r#"{"enum":["black","grey","drawn"],"description":"How all that but does not name prints. A new look's is black."}"#,
    ),
    (
        "but",
        r##"{"type":"array","minItems":1,"items":{"type":"object","properties":{"layer":{"type":"string","description":"A layer's name. It beats its kind."},"kind":{"enum":["wall","door","window","stair","structure","furniture","site","axis","dimension","text","hatch"]},"colour":{"type":["string","null"],"description":"As #rrggbb, drawn for the colour it is drawn in, or null to print as the rest."}},"required":["colour"],"additionalProperties":false},"description":"What prints otherwise, a layer or a kind of layer each. What the look said of others stays. The drawing keeps its colours."}"##,
    ),
    (
        "legend",
        r#"{"type":"boolean","description":"Whether the page has a legend, in its bottom right corner over the title block: a sample and the name of each layer on it that its look prints otherwise."}"#,
    ),
    (
        "weight",
        r#"{"type":"integer","minimum":1,"maximum":211,"description":"How wide its lines are on paper, in hundredths of a mm: 13, 18, 25, 35, 50, 70 and 100 are usual."}"#,
    ),
    ("dash", r#"{"enum":["solid","dashed","dotted","dash_dot"]}"#),
    ("colour", r##"{"type":"string","description":"As #rrggbb, or medium for the pen's own."}"##),
    (
        "hidden",
        r#"{"type":"boolean","description":"Not shown where it is drawn. With view: that view leaves it out."}"#,
    ),
    ("locked", r#"{"type":"boolean","description":"Shown, but nothing on it can change."}"#),
    ("format", r#"{"type":"string","description":"An existing paper format by name, or endless."}"#),
    (
        "landscape",
        r#"{"type":"boolean","description":"Set landscape orientation. Omit to keep the current orientation."}"#,
    ),
    (
        "scale",
        r#"{"anyOf":[{"type":"number","exclusiveMinimum":0},{"type":"null"}],"description":"N in 1:N, or null for a page without a model scale. For lay_out omit it: the largest standard scale at which all views fit."}"#,
    ),
    (
        "figures",
        r#"{"type":"array","items":{"type":"string"},"minItems":1,"description":"The ids of the drawings to lay out, in their order, beside the views on the page. Omit for the page's own views, or on a page without one for all sections, elevations and floor plans."}"#,
    ),
    (
        "figure",
        r#"{"type":"string","minLength":1,"description":"The id of a sheet whose units are model_mm. The view shows it and follows its changes."}"#,
    ),
    (
        "view",
        r#"{"type":"string","minLength":1,"description":"The id of a placed view on this sheet. Curves and points (a, b, c) are then those of the figure it shows, in model mm; a dimension's line stays on the page. For a layer: change only whether this view shows it."}"#,
    ),
    (
        "titled",
        r#"{"type":"boolean","description":"Whether the figure's name and the scale are written under what the view shows, and follow both. Omit for true on a new view."}"#,
    ),
    (
        "kept",
        r#"{"type":"string","minLength":1,"description":"The name of a view of the solids that the project keeps: a new one with stand, or one kept before."}"#,
    ),
    (
        "dress",
        r#"{"type":"object","properties":{"style":{"enum":["paper","white","see-through","lines","element"]},"by":{"type":"string","minLength":1,"description":"For element, what its colours go by: role, material, layer, level or the name of a property. Omit for role."},"figures":{"type":"boolean","description":"Whether the lines drawn on the plans, sections and elevations are seen in their place among the solids. Omit for false."}},"required":["style"],"additionalProperties":false,"description":"What the solids look like in a kept view. Omit it on a new one for paper."}"#,
    ),
    (
        "stand",
        r#"{"type":"object","properties":{"middle":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3,"description":"The point of the model in the middle of the view, x, y, z in mm; z is up."},"turn":{"type":"number","description":"Degrees the eye stands round the upright axis from +x: -90 looks along +y."},"tilt":{"type":"number","minimum":-90,"maximum":90,"description":"Degrees the eye stands above the middle: 90 looks straight down."},"height":{"type":"number","exclusiveMinimum":0,"description":"How many mm of the model show from top to bottom, at the middle."},"perspective":{"type":"boolean","description":"Omit for a parallel view."}},"required":["middle","turn","tilt","height"],"additionalProperties":false,"description":"Where the solids are looked at from."}"#,
    ),
    (
        "beyond",
        r#"{"type":"boolean","description":"Whether the section or floor plan in hand shows what lies beyond its cut, not the cut alone. Given without kept."}"#,
    ),
    (
        "hidden_lines",
        r#"{"type":"boolean","description":"Whether the section, elevation or floor plan in hand shows, dashed, the lines that are hidden from there; true shows what lies beyond the cut too. Given without kept."}"#,
    ),
    (
        "middle",
        r##"{"$ref":"#/$defs/ref","description":"Where the middle goes: of what a placed figure shows, in paper mm; of a label's box, in the sheet's units."}"##,
    ),
    (
        "within",
        r#"{"type":["array","null"],"items":{"type":"number"},"minItems":4,"maxItems":4,"description":"Only this part of the figure: a box [least x, least y, most x, most y] in its model mm, as a measurement gives it. With view, given alone with it: that placed view shows this part, null all of it again."}"#,
    ),
    (
        "outline",
        r#"{"type":"string","minLength":1,"description":"The id of a closed path on this sheet, a figure in model mm."}"#,
    ),
    (
        "depth",
        r#"{"type":"number","exclusiveMinimum":0,"description":"How far the solid goes from the figure's plane, in model mm."}"#,
    ),
    (
        "axis",
        r##"{"$ref":"#/$defs/curve","description":"The straight line the outline is turned about: an item drawn for it, or a side of a path by its span. The outline may touch it but lies on one side."}"##,
    ),
    ("part", r#"{"type":"string","minLength":1,"description":"The id of the part to change."}"#),
    (
        "thick",
        r#"{"type":"number","minimum":0,"description":"How thick the wall is that stays, in mm, inside the faces as drawn; zero makes the part solid again."}"#,
    ),
    (
        "open",
        r#"{"type":"array","items":{"enum":["front","back"]},"description":"The ends with no wall. The back lies on the figure's plane, the front is towards the viewer: the top of what a plan draws. Closed all round when left out."}"#,
    ),
    (
        "face",
        r#"{"enum":["front","back"],"description":"The end whose edges all change, round its holes too. The back lies on the figure's plane, the front is towards the viewer: the top of what a plan draws."}"#,
    ),
    (
        "round",
        r#"{"type":"number","minimum":0,"description":"The radius in mm; zero leaves the edges as drawn. The outline has no sharp corner: fillet it first."}"#,
    ),
    (
        "cut",
        r#"{"type":"number","minimum":0,"description":"How far from the edge the slope begins on both sides, in mm; zero leaves the edges as drawn. Sharp corners are fine."}"#,
    ),
    (
        "level",
        r#"{"type":"number","description":"In mm. For a floor plan, how high over the figure's plane the parts are cut: 1000 when left out. For a level, how high over the model's zero it lies."}"#,
    ),
    (
        "by_line",
        r#"{"type":"string","minLength":1,"description":"The id of one straight line on the figure the part is made from. It cuts upright and goes on past its ends; both halves follow it."}"#,
    ),
    (
        "role",
        r#"{"enum":["wall","slab","roof","column","beam","stair","railing","door","window","opening","covering","furniture",null],"description":"What the part is in the building; null for none of these. For a list, which parts are in it; null or left out, all of them."}"#,
    ),
    (
        "asks",
        r#"{"type":"object","properties":{"name":{"type":["string","null"]},"number":{"type":["string","null"]},"role":{"type":["string","null"]},"material":{"type":["string","null"],"description":"By its catalogue name, such as LW-CONCRETE."},"layer":{"type":["string","null"]},"level":{"type":["string","null"]},"props":{"type":"array","items":{"type":"object","properties":{"name":{"type":"string","minLength":1},"to":{"type":["string","number","boolean","null"]}},"required":["name","to"],"additionalProperties":false},"description":"Properties, such as Fire rating, each with what it is to say."}},"additionalProperties":false,"description":"Which parts, where role alone does not say it: each fact with what it is to say, and null where it is to say nothing. A place of a part may answer where its other places do not."}"#,
    ),
    (
        "about",
        r#"{"type":"array","minItems":1,"items":{"type":"object","properties":{"name":{"type":"string","minLength":1,"description":"Such as Fire rating or Supplier."},"to":{"type":["string","number","boolean","null"],"description":"A number with its unit is a measure: 30 min, 2.1 m, 0.18 W/m²K. null takes the property away."}},"required":["name","to"],"additionalProperties":false},"description":"What is known of the part, by name. Those not listed stay."}"#,
    ),
    (
        "keep",
        r#"{"enum":["left","right"],"description":"The side of the line, as it runs, that the part keeps: left when omitted. The other half is the new part, called name."}"#,
    ),
    (
        "with",
        r#"{"type":"array","items":{"type":"string","minLength":1},"minItems":1,"description":"The ids of the parts it is joined with, cut by or compared with, where they stand. They are seen in it alone then, and it follows their drawings too."}"#,
    ),
    (
        "holes",
        r#"{"type":"array","items":{"type":"string","minLength":1},"description":"The ids of closed paths that go right through. Omit for every closed path that lies in the outline; [] for none."}"#,
    ),
    (
        "studio",
        r#"{"type":"string","description":"Whose drawing it is. Studio, project and drawn_by are typed on one page: left empty, a page shows those of the book's first page that has them. The scale and the paper's size are read from the page."}"#,
    ),
    ("project", r#"{"type":"string"}"#),
    ("drawn_by", r#"{"type":"string"}"#),
    (
        "number",
        r#"{"type":["string","null"],"description":"The drawing's number, such as A-101; for a part or one place of it, its own, such as D-04. null takes a part's away."}"#,
    ),
    (
        "place",
        r#"{"type":"integer","minimum":0,"description":"The number of one place of the part, as inspect gives it: what is said is of that one alone, and null has it as its part again. Omit it for all of them."}"#,
    ),
    (
        "on_level",
        r#"{"type":["string","null"],"description":"The name of the level the part stands on. Omit it where the height of its foot tells; null has that tell again."}"#,
    ),
    ("revision", r#"{"type":"string"}"#),
    (
        "date",
        r#"{"type":"string","description":"As it is to be read, such as 2026-12-22. Ask the person rather than guess it."}"#,
    ),
    ("title", r#"{"type":"string","minLength":1,"description":"What the drawing shows. It is the sheet's name."}"#),
    (
        "remove",
        r#"{"type":"boolean","description":"Take the title block off this page; or remove the layer, whose items stay as they look; or the print look, once no page prints in it; or the kept view; or the named value or the type, once no copy uses it; or have the part made with those others no more; or take the list of that role off the page."}"#,
    ),
    (
        "weights",
        r##"{"type":"array","items":{"type":"object","properties":{"colour":{"type":"string","description":"As #rrggbb, or medium for black."},"weight":{"type":"integer","minimum":1,"maximum":211}},"required":["colour","weight"],"additionalProperties":false},"description":"For a file that states no line weights: the weight of each colour's lines, in hundredths of a mm. The first proposal names the colours; ask the person which weight each stands for."}"##,
    ),
    ("dxf", r#"{"type":"string","minLength":1,"description":"A DXF file's whole text, in its ASCII form."}"#),
    (
        "unit",
        r#"{"enum":["mm","cm","m","in","ft"],"description":"What one unit of the file is. Omit it when the file states its own; never guess it: ask the person."}"#,
    ),
    (
        "name",
        r#"{"type":"string","minLength":1,"description":"What the part, the block, the section, the elevation, the floor plan or the figure is called; which named value; another name for the layer, the print look or the kept view."}"#,
    ),
    (
        "origins",
        r#"{"type":"array","items":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3},"description":"Where it stands: the figure's origin in the model, [x,y,z] in mm, once for each occurrence. Omit for one, on the figure's own plane."}"#,
    ),
    ("refs", r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"description":"The points in order."}"##),
    ("closed", r#"{"type":"boolean","description":"Close the path back to its first point."}"#),
    (
        "tangent_ends",
        r#"{"type":"array","items":{"type":"integer","minimum":2},"description":"Ascending indices of the points reached by an arc tangent to the segment before; the closing point is refs' length."}"#,
    ),
    ("center", r##"{"$ref":"#/$defs/ref"}"##),
    ("radius", r#"{"type":"number","exclusiveMinimum":0}"#),
    (
        "diameter",
        r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"maxItems":2,"description":"The diameter's two ends."}"##,
    ),
    (
        "axis_ends",
        r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":1,"maxItems":2,"description":"One end of an axis of the ellipse with its center, or both ends without it."}"##,
    ),
    (
        "half_width",
        r#"{"type":"number","exclusiveMinimum":0,"description":"How far the ellipse goes to either side of that axis."}"#,
    ),
    (
        "through",
        r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":3,"maxItems":3,"description":"Three points on it, in order."}"##,
    ),
    (
        "tangent",
        r##"{"type":"array","items":{"$ref":"#/$defs/pick"},"minItems":2,"maxItems":3,"description":"Curves it touches: two with a radius, or three."}"##,
    ),
    (
        "start",
        r##"{"$ref":"#/$defs/ref","description":"Where an arc starts; where a label's first base line starts."}"##,
    ),
    ("end", r##"{"$ref":"#/$defs/ref"}"##),
    ("ccw", r#"{"type":"boolean","description":"Counter-clockwise from start to end."}"#),
    (
        "side",
        r#"{"enum":["left","right","inside","outside"],"description":"Seen from the start to the end. For an arc by its radius, the side of the chord its centre lies on; for an offset, the side of the path to put it. Inside or outside is for the offset of the region at a point: narrower or wider, its islands too."}"#,
    ),
    (
        "corners",
        r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"maxItems":2,"description":"Opposite corners; for a stretch, of the window whose corners and ends go from base to target."}"##,
    ),
    (
        "points",
        r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"maxItems":2,"description":"Two points of the items: the first goes onto the first of onto, the second sets the turn."}"##,
    ),
    ("onto", r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"maxItems":2}"##),
    ("fit", r#"{"type":"boolean","description":"Scale too, so that the second point lands on the second of onto."}"#),
    (
        "side_height",
        r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":3,"maxItems":3,"description":"Two ends of a side, then a point that sets the height and the side it lies on."}"##,
    ),
    ("sides", r#"{"type":"integer","minimum":3,"maximum":65535}"#),
    (
        "vertex",
        r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"maxItems":2,"description":"The centre, then a vertex."}"##,
    ),
    (
        "side_midpoint",
        r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"maxItems":2,"description":"The centre, then a side's midpoint."}"##,
    ),
    ("pick", r##"{"$ref":"#/$defs/pick"}"##),
    (
        "boundaries",
        r##"{"type":"array","items":{"$ref":"#/$defs/curve"},"description":"The curves to cut at; every other curve when left out."}"##,
    ),
    ("picks", r##"{"type":"array","items":{"$ref":"#/$defs/pick"},"minItems":2,"maxItems":2}"##),
    (
        "setbacks",
        r#"{"type":"array","items":{"type":"number","exclusiveMinimum":0},"minItems":2,"maxItems":2,"description":"Along the first pick's curve, then the second's."}"#,
    ),
    (
        "item",
        r#"{"type":"string","minLength":1,"description":"The id of the path to offset, break or part, of the label that says something else, of the copy to take apart, or of the paper to cut where another lies over it."}"#,
    ),
    ("distance", r#"{"type":"number","exclusiveMinimum":0,"description":"In the sheet's units."}"#),
    (
        "edges",
        r##"{"type":"array","items":{"$ref":"#/$defs/curve"},"minItems":1,"description":"Edges of one path, straight or arcs. They move together, an arc about its centre to another radius, and the edges beside them grow or shrink on their own lines."}"##,
    ),
    (
        "by",
        r#"{"type":"number","description":"How far, in the sheet's units: above zero out of a closed path, or to the left of an open one as it runs; below zero the other way. Both sides of an opening by 10 make it 20 wider about its centre."}"#,
    ),
    (
        "join",
        r#"{"enum":["miter","round","bevel"],"description":"How the outer side of a corner is filled; miter, sharp, when left out."}"#,
    ),
    (
        "items",
        r#"{"type":"array","items":{"type":"string","minLength":1},"minItems":1,"description":"The ids of the items to change, or to lay on the layer. Joined or combined, the first keeps its id and its look."}"#,
    ),
    (
        "how",
        r#"{"enum":["union","cut","common"],"description":"Of closed paths: all of them as one, the first without the others, or only what all of them cover."}"#,
    ),
    (
        "paper",
        r#"{"enum":["white","black","red","orange","yellow","green","blue","pink","kraft","newsprint","rose_tissue","sky_tissue"],"description":"From the drawer; tissue is seen through."}"#,
    ),
    (
        "glow",
        r#"{"enum":["red","ruby","gold","green","turquoise","blue","violet","pink","warm_white","cool_white"],"description":"The colour of the light; red is neon's own."}"#,
    ),
    ("apart", r#"{"type":"boolean","description":"Lamps one by one on a wire, not a strip."}"#),
    (
        "tone",
        r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"maxItems":2,"description":"Prints in dots, from full at the first point to hardly any at the second. Left out, the ink is even."}"##,
    ),
    (
        "job",
        r#"{"type":"string","enum":["cut","score","engrave"],"description":"Cut is through, along the line; score is a thin line into the face; engrave burns an area away, or a line."}"#,
    ),
    (
        "engraving",
        r#"{"type":"string","enum":["shallow","medium","deep"],"description":"How deep an engraving goes. Power and speed are set at the machine."}"#,
    ),
    (
        "off",
        r#"{"type":"boolean","description":"Puts the item's light out, or takes the laser off it; it stays a line."}"#,
    ),
    ("torn", r#"{"type":"boolean","description":"Torn by hand along that line, not cut."}"#),
    ("one_way", r#"{"type":"boolean","description":"From its point on, not both ways."}"#),
    (
        "from",
        r##"{"$ref":"#/$defs/ref","description":"The point a construction line goes through; or where the line starts that the parts are cut along, or seen from, upright on this figure. They are seen from its right as it runs: it shows what lies to its left."}"##,
    ),
    (
        "to",
        r##"{"$ref":"#/$defs/ref","description":"Where it ends. For a break, what lies between at and here goes, of a closed path the shorter way round; left out, nothing goes. Else it only sets the direction: a construction line has no end, a section and an elevation are as wide as the model."}"##,
    ),
    (
        "at",
        r##"{"$ref":"#/$defs/ref","description":"A point inside the region, whose islands count; for a break, where on the path; for a block, where its origin goes; for a leader or a level mark, where its words or its mark stand, on the page; for a list, its top left corner, or left out the page's."}"##,
    ),
    (
        "block",
        r#"{"type":"string","minLength":1,"description":"The name or sheet id of the block to place. It is a figure of its own: open it to change every copy."}"#,
    ),
    (
        "size",
        r#"{"type":"number","exclusiveMinimum":0,"description":"How many times as large as drawn; 1 when left out."}"#,
    ),
    (
        "mirrored",
        r#"{"type":"boolean","description":"Mirrored across its own upright line first, then turned: a door that opens the other way."}"#,
    ),
    (
        "across",
        r##"{"type":"array","minItems":1,"maxItems":2,"items":{"$ref":"#/$defs/curve"},"description":"What the value is measured on: two parallel straight edges of the open block, first the one that stays and then the one that goes, or one arc or circle for its radius."}"##,
    ),
    (
        "both",
        r#"{"type":"boolean","description":"Both edges go half the way each, so the middle stays, as a window about its middle."}"#,
    ),
    (
        "moves",
        r##"{"type":"array","minItems":1,"items":{"type":"object","properties":{"item":{"type":"string"},"span":{"type":"integer","minimum":0},"by":{"type":"number","description":"An edge: how far out of a closed path, or to the left of an open one, for each mm the value grows."},"end":{"enum":["first","last"],"description":"A free end of an open path."},"along":{"$ref":"#/$defs/point","description":"An end, or without one the whole item: how far it goes for each mm."}},"required":["item"],"additionalProperties":false},"description":"What goes along with the value. Leave it out to have it worked out from the drawing: what lies past the middle slides, what crosses it stretches, a door's swing and leaf grow."}"##,
    ),
    ("least", r#"{"type":["number","null"],"description":"The least a copy may have; null for no limit."}"#),
    ("most", r#"{"type":["number","null"],"description":"The most a copy may have; null for no limit."}"#),
    ("rename", r#"{"type":"string","minLength":1,"description":"Another name for it."}"#),
    (
        "type",
        r#"{"type":["string","null"],"description":"The name of a type of the block. For a copy, null shows the block as drawn; a type given takes the place of values of its own."}"#,
    ),
    (
        "values",
        r#"{"type":"array","minItems":1,"items":{"type":"object","properties":{"name":{"type":"string","minLength":1},"to":{"type":["number","null"]}},"required":["name","to"],"additionalProperties":false},"description":"Named values in mm, each with the number it gets; null takes it away, so it is the type's or as drawn again."}"#,
    ),
    (
        "material",
        r#"{"anyOf":[{"enum":["LW-MASONRY","LW-STONE","LW-CONCRETE","LW-RC","LW-PRECAST","LW-LWC","LW-PLASTER","LW-SEALANT","LW-METAL","LW-TIMBER","LW-PANEL","LW-GLASS","LW-GROUND","LW-MADEGROUND","LW-SAND"]},{"type":"null"}],"description":"What the section or the part is of, by its catalogue name. For a part, null for none."}"#,
    ),
    ("base", r##"{"$ref":"#/$defs/ref"}"##),
    ("target", r##"{"$ref":"#/$defs/ref"}"##),
    (
        "degrees",
        r#"{"type":"number","description":"Counter-clockwise. For a construction line without to, its direction from x. For an array round base, from the original to the last copy, at most 360; a full turn, shared evenly, when left out. For a revolved part, right-handed about axis as it runs, from -360 to 360; all the way when left out."}"#,
    ),
    ("columns", r#"{"type":"integer","minimum":1,"description":"Places along x, the original's included."}"#),
    ("rows", r#"{"type":"integer","minimum":1,"description":"Places along y, the original's included."}"#),
    (
        "spacing",
        r#"{"type":"array","items":{"type":"number"},"minItems":2,"maxItems":2,"description":"From one column to the next along x, then from one row to the next along y, in the sheet's units. One row or one column alone follows both as a slanted line."}"#,
    ),
    (
        "count",
        r#"{"type":"integer","minimum":2,"description":"Places round base, the original's included; give base and count in place of columns, rows and spacing. Or how many even parts, 1000 at most."}"#,
    ),
    ("copy", r#"{"type":"boolean","description":"Keep the originals."}"#),
    ("factor", r#"{"type":"number"}"#),
    (
        "measures",
        r#"{"enum":["angle","radius","diameter","arc_length"],"description":"A round dimension, a its centre. Left out, it is straight."}"#,
    ),
    (
        "a",
        r##"{"$ref":"#/$defs/ref","description":"The first point measured; the centre of a round one; what a leader points at; the point whose height a level mark gives."}"##,
    ),
    (
        "zero",
        r##"{"$ref":"#/$defs/ref","description":"A point of a curve whose height counts as zero; left out, the figure's own zero."}"##,
    ),
    ("b", r##"{"$ref":"#/$defs/ref","description":"The second point measured; on the curve of a round one."}"##),
    (
        "c",
        r##"{"$ref":"#/$defs/ref","description":"An angle's second arm, counter-clockwise from b's; an arc length's end, counter-clockwise from b."}"##,
    ),
    (
        "line",
        r##"{"$ref":"#/$defs/ref","description":"A point the dimension line passes through, off the points; where a round one's number stands."}"##,
    ),
    (
        "along",
        r#"{"type":"integer","description":"Measure along this direction, in whole degrees counter-clockwise from +x: a linear dimension. Left out, it is aligned with its points."}"#,
    ),
    (
        "text",
        r#"{"type":"string","description":"What a label says, \\n between lines; a leader's words, in one line; or a dimension's or level mark's number as typed. Left out, the number is measured, a length in whole millimetres and a height in metres, which needs a sheet to scale."}"#,
    ),
    (
        "height",
        r#"{"type":"number","exclusiveMinimum":0,"description":"How high a label's capitals are, in the sheet's units: 3.5 on a page is usual. Label a figure on the page that shows it: a view shows no text."}"#,
    ),
];

const PARTS: &str = r##"{
"point":{"type":"array","items":{"type":"number"},"minItems":2,"maxItems":2,"description":"[x, y] in the sheet's units."},
"curve":{"type":"object","properties":{"item":{"type":"string","minLength":1},"span":{"type":"integer","minimum":0,"description":"The span's name: its place in the path as first drawn, from 0. A cut keeps it."}},"required":["item"],"additionalProperties":false},
"guide":{"type":"object","properties":{"through":{"$ref":"#/$defs/point"},"deg":{"type":"number"}},"required":["through","deg"],"additionalProperties":false},
"curve_or_guide":{"anyOf":[{"$ref":"#/$defs/curve"},{"$ref":"#/$defs/guide"}]},
"construction":{"type":"object","properties":{"on":{"enum":["end","intersection","middle","centre","quadrant","perpendicular","tangent","nearest","guides","guide_curve","along"]},"curve":{"$ref":"#/$defs/curve"},"a":{"$ref":"#/$defs/curve_or_guide"},"b":{"$ref":"#/$defs/curve_or_guide"},"guide":{"$ref":"#/$defs/guide"},"t":{"type":"number"},"t1":{"type":"number"},"t2":{"type":"number"},"quarter":{"enum":[0,1,2,3]},"from":{"$ref":"#/$defs/point"},"d":{"type":"number"}},"required":["on"],"additionalProperties":false},
"ref":{"anyOf":[{"$ref":"#/$defs/point"},{"$ref":"#/$defs/construction"}]},
"pick":{"type":"object","properties":{"curve":{"$ref":"#/$defs/curve"},"near":{"$ref":"#/$defs/point"}},"required":["curve","near"],"additionalProperties":false}
}"##;
