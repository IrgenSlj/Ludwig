//! Commands only Ludwig hosts: views, exact construction, solids, transforms, site and building, analysis.

use crate::modes::Mode;
use crate::spec::{CommandSpec as C, Family as F, Key, Life as L, Needs, Tone as T};

/// Why what is cut, printed, burnt or lit cannot be made in 3D.
const ON_PAPER: &str = "works on the paper";
/// Nor what is typed where it stands.
pub(super) const TYPED: &str = "is typed on the drawing";

/// A Ludwig operator.
const fn op(id: &'static str, name: &'static str, family: F, tone: T, alias: &'static str) -> C {
    C::new(id, name, family, tone, L::Operator).alias(alias).needs(Needs::WRITE)
}

/// A Ludwig operator on the selection.
const fn on_selection(id: &'static str, name: &'static str, alias: &'static str) -> C {
    op(id, name, F::Change, T::Change, alias).needs(Needs::SELECTION)
}

/// A Ludwig drawing tool.
const fn draw(id: &'static str, name: &'static str, alias: &'static str) -> C {
    C::new(id, name, F::Sketch, T::Draw, L::Tool).alias(alias).needs(Needs::WRITE)
}

/// A layer command by hand: on what is picked, or it asks.
const fn by_layer(id: &'static str, name: &'static str, alias: &'static str) -> C {
    C::new(id, name, F::Sheet, T::Make, L::Instant).alias(alias).needs(Needs::WRITE)
}

/// A reading of the model.
const fn look(id: &'static str, name: &'static str, life: L, alias: &'static str) -> C {
    C::new(id, name, F::Check, T::Look, life).alias(alias)
}

/// One of the looks of a view, flat or in 3D: the page gives it to the view in hand, by its id (`apps/pad/looks.js`).
const fn dress(id: &'static str, name: &'static str, words: &'static str) -> C {
    C::new(id, name, F::View, T::Look, L::Instant).words(words)
}

/// In 2D these letters are the drawing tools'.
const IN_3D: &[Mode] = &[Mode::Solid];
const IN_2D: &[Mode] = &[Mode::Design];

/// P, while a command asks what it works on: the things of the command before.
pub static PREVIOUS: C = C::new("previous", "Previous selection", F::Change, T::Look, L::Instant)
    .keys(&[Key::canvas("p").in_hand()])
    .words("last again same things");
/// L, while Move, Copy or Bar asks for a place: held upright, then along x, along y, and free again.
pub static LOCK_AXIS: C = C::new("lock_axis", "Lock axis", F::Change, T::Look, L::Instant)
    .keys(&[Key::canvas("l").in_hand()])
    .words("ortho upright vertical level straight hold constrain");
/// Puts the drawing in hand at another height or on another plane, with the solids drawn on it.
pub static MOVE_DRAWING: C = C::new("move_drawing", "Move drawing", F::View, T::Make, L::Operator)
    .alias("MD")
    .keys(&[Key::canvas_shift("w")])
    .words("raise lift lower level height upright stand plan elevation section plane");
/// H, while a place is asked for: held along x, in 3D then along y, and free again.
pub static HORIZONTAL: C = C::new("lock_horizontal", "Horizontal lock", F::Change, T::Look, L::Instant)
    .keys(&[Key::canvas("h").in_hand()])
    .words("lock axis level across straight ortho");
/// V, while a place is asked for: held upright, and free again.
pub static VERTICAL: C = C::new("lock_vertical", "Vertical lock", F::Change, T::Look, L::Instant)
    .keys(&[Key::canvas("v").in_hand()])
    .words("lock axis upright up down straight ortho");
/// R, once Rotate or Scale has its origin: a place of what is there, and then what that has to match.
pub static REFERENCE: C = C::new("reference", "Reference", F::Change, T::Look, L::Instant)
    .keys(&[Key::canvas("r").in_hand()])
    .words("match onto absolute angle length");
/// Turns the solids on the screen, as a drag does: `orbit 30`, or `orbit 30,15` to rise too, in degrees.
pub static ORBIT: C = C::new("orbit", "Orbit", F::View, T::Look, L::Instant)
    .alias("O")
    .keys(&[Key::canvas("o")])
    .words("turn rotate view look around");
/// Keeps a view of the solids by its name, as a scene, or switches what the section, elevation or floor plan in hand shows. By
/// hand it opens the window of the scenes.
pub static VIEW: C = C::new("view", "Scenes", F::View, T::Look, L::Instant)
    .alias("V")
    .keys(&[Key::primary("6")])
    .needs(Needs::WRITE)
    .words("view camera perspective 3d look hidden beyond save saved keep show walk through tour");
pub static LOOK_DRAWING: C = dress("look_drawing", "Look drawing", "style drawing lines alone no solids under");
pub static LOOK_PAPER: C = dress("look_paper", "Look model", "style paper colours textures sketchy usual shaded");
pub static LOOK_WHITE: C = dress("look_white", "Look white", "style plaster model clay");
pub static LOOK_SEE_THROUGH: C =
    dress("look_see_through", "Look X-ray", "style xray x-ray seethrough ghosted glass faces");
pub static LOOK_LINES: C = dress("look_lines", "Look wireframe", "style lines edges x-ray no faces");
pub static LOOK_ELEMENT: C = dress("look_element", "Look by element", "style kind material layer level colours code");
pub static WORK_PLANE: C = C::new("work_plane", "Work plane", F::View, T::Make, L::Operator)
    .alias("WP")
    .keys(&[Key::canvas("w")])
    .words("drawing surface face plane axis");

pub static POLYLINE: C =
    draw("polyline", "Polyline", "P").keys(&[Key::canvas("p")]).words("path outline contour wall shape loop");
pub static RECTANGLE: C = draw("rectangle", "Rectangle", "REC")
    .pair(&["template"])
    .keys(&[Key::canvas("r")])
    .words("box square room slab block frame");
pub static POLYGON: C = draw("polygon", "Polygon", "POL").words("triangle hexagon octagon pentagon");
/// A line without end, or from a point on, to snap to and measure from; it never prints.
pub static CONSTRUCTION_LINE: C = draw("construction_line", "Construction line", "XL")
    .keys(&[Key::canvas_shift("x")])
    .words("guide axis infinite helper ray");
pub static ARC: C =
    draw("arc", "Arc", "A").pair(&["compass"]).keys(&[Key::canvas("a")]).words("curve round bow door swing");
pub static CIRCLE: C = draw("circle", "Circle", "CI")
    .pair(&["compass"])
    .keys(&[Key::canvas_shift("c")])
    .words("round disc column hole ring");
pub static ELLIPSE: C = draw("ellipse", "Ellipse", "ELL").words("oval round");
/// Its radius grows as much on every turn.
pub static SPIRAL: C = draw("spiral", "Spiral", "SPI").words("helix coil snail volute ramp");
/// A curve through every point picked, with one direction and one curvature at each.
pub static SMOOTH_CURVE: C = draw("smooth_curve", "Smooth curve", "SPL")
    .keys(&[Key::canvas_shift("a")])
    .words("spline freeform wave organic bezier");
pub static OFFSET: C = op("offset", "Offset", F::Sketch, T::Draw, "OF")
    .keys(&[Key::canvas("o")])
    .words("parallel wall thickness inset outset");
pub static TRIM: C =
    op("trim", "Trim", F::Sketch, T::Draw, "TR").keys(&[Key::canvas("k")]).words("cut shorten clip remove end");
pub static EXTEND: C =
    op("extend", "Extend", F::Sketch, T::Draw, "EXT").keys(&[Key::canvas_shift("k")]).words("lengthen longer reach");
pub static FILLET: C =
    op("fillet", "Fillet", F::Sketch, T::Draw, "F").keys(&[Key::canvas("i")]).words("round radius corner soften");
pub static CHAMFER: C =
    op("chamfer", "Chamfer", F::Sketch, T::Draw, "CHA").keys(&[Key::canvas_shift("i")]).words("bevel corner cut");
/// Cuts a path in two at a point, or takes out what lies between two.
pub static BREAK: C =
    op("break", "Break", F::Sketch, T::Draw, "BR").keys(&[Key::canvas("g")]).words("gap opening interrupt cut door");
/// Gives a path a corner at every even part of its length, to snap to.
pub static EQUAL_PARTS: C = op("equal_parts", "Equal parts", F::Sketch, T::Draw, "DIV")
    .keys(&[Key::canvas_shift("g")])
    .words("divide split evenly steps segments");
/// Makes one path of the selected lines whose ends meet.
pub static JOIN: C =
    on_selection("join", "Join", "J").keys(&[Key::canvas("j")]).words("connect merge weld chain close");
/// Makes one of closed paths, takes the others out of the first, or keeps what they share.
pub static COMBINE: C = op("combine", "Combine", F::Sketch, T::Draw, "CB")
    .keys(&[Key::canvas_shift("j")])
    .words("boolean merge union subtract intersect area shape");
/// A piece out of a drawer of papers, cut or torn to a closed line.
pub static CUT_PAPER: C = draw("cut_paper", "Cut paper", "PAP").words("collage card sheet tear").flat(ON_PAPER);
/// Parts the paper under a line, or cuts a window out of it.
pub static SCISSORS: C =
    op("scissors", "Scissors", F::Sketch, T::Draw, "SCI").words("collage snip tear").flat(ON_PAPER);
/// Ink through a screen: a closed shape is the stencil, and the squeegee is pulled across it.
pub static SCREEN_PRINT: C =
    draw("screen_print", "Screen print", "SCP").words("silkscreen poster dots tone fill").flat(ON_PAPER);
/// A laser's three jobs on a line, a label or an area: cut, score, engrave.
pub static LASER: C = draw("laser", "Laser", "LAS").words("cnc engrave score cut model").flat(ON_PAPER);
/// A glass tube of light along a line, drawn or there already.
pub static NEON: C = draw("neon", "Neon", "NEO").words("light lamp glow sign").flat(ON_PAPER);
/// Lamps along a line: a strip, or one by one.
pub static LEDS: C = draw("leds", "LEDs", "LED").words("light lamp strip glow").flat(ON_PAPER);
/// A label on a typewriter's type: a cell to each letter, struck unevenly.
pub static TYPEWRITER: C = C {
    family: F::Note,
    ..draw("typewriter", "Typewriter", "TYP")
        .words("text note type write label")
        .keys(&[Key::canvas_shift("w")])
        .flat(TYPED)
};
/// Moves straight edges of a path along their normals; the edges beside them follow.
pub static MOVE_EDGE: C = op("move_edge", "Move edge", F::Sketch, T::Draw, "EDG")
    .keys(&[Key::canvas_shift("o")])
    .words("push pull wall widen resize thickness thicker thinner edge");
/// Moves every corner and end in a window, or one end of solids; the rest follows.
pub static STRETCH: C = op("stretch", "Stretch", F::Sketch, T::Draw, "ST")
    .keys(&[Key::canvas("s").only(IN_2D)])
    .words("longer wider taller resize widen lengthen push pull");
/// Keeps the loops of the region under a point as closed paths.
pub static BOUNDARY: C = op("boundary", "Boundary", F::Sketch, T::Draw, "BO")
    .keys(&[Key::canvas("n")])
    .words("region room contour outline trace");
/// Makes a figure: a sheet drawn in model mm, on the plan. By hand it is a key of the sheets.
pub static NEW_FIGURE: C = C::new("new_figure", "New drawing", F::Sheet, T::Make, L::Instant)
    .alias("NF")
    .needs(Needs::WRITE)
    .words("figure model sheet plan new start");
/// Makes a page: paper with a size, to issue drawings on. By hand it is a key of the sheets too.
pub static NEW_SHEET: C = C::new("new_sheet", "New sheet", F::Sheet, T::Make, L::Instant)
    .alias("NS")
    .needs(Needs::WRITE)
    .words("page sheet layout new start sketch trace tracing overlay");
/// Makes a figure of a DXF file's model, at true size. By hand the file is opened as a book is, or dropped on the page.
pub static IMPORT_DXF: C = C::new("import_dxf", "Import DXF", F::Sheet, T::Make, L::Instant)
    .alias("DXFIN")
    .needs(Needs::WRITE)
    .words("open cad file load dwg");
/// Fills in the strip at a page's bottom right. By hand it is in the sheet's settings.
pub static TITLE_BLOCK: C = C::new("title_block", "Title block", F::Sheet, T::Make, L::Instant)
    .alias("TB")
    .needs(Needs::WRITE)
    .words("stamp name project number revision cartouche");
/// Hides, locks, moves or deletes a sheet. By hand it is in the list of sheets.
pub static SHEET: C = C::new("sheet", "Drawing settings", F::Sheet, T::Change, L::Instant)
    .words("page hide show lock order stack delete remove");
/// Says how a page prints: in black, in grey or as drawn, but for the layers and kinds named. By hand it is in the
/// sheet's settings.
pub static PRINT_LOOK: C = C::new("print_look", "Print look", F::Sheet, T::Make, L::Instant)
    .alias("PRL")
    .needs(Needs::WRITE)
    .words("plot style pen colour black grey legend");
/// Makes, changes or removes a layer, and lays items on one. By hand it is the list of layers.
pub static LAYER: C = C::new("layer", "Layer", F::Sheet, T::Make, L::Instant)
    .alias("LA")
    .needs(Needs::WRITE)
    .words("hide lock show lineweight colour organise");
/// Opens or closes the window with the layers, the drawings and the sketches.
pub static LAYERS: C = C::new("layers", "Layers", F::View, T::Look, L::Instant)
    .words("list window drawings sketches sheets views manager");
/// Hides every layer but those of what is picked; the same again brings the others back as they were.
pub static LAYER_ALONE: C = by_layer("layer_alone", "Layer alone", "LI").words("isolate only hide others focus back");
/// The same, but the others are faint and locked.
pub static LAYER_FADE: C = by_layer("layer_fade", "Layer alone, others faded", "LF").words("isolate dim others back");
pub static HIDE_LAYER: C = by_layer("hide_layer", "Hide layer", "LH").words("freeze invisible pick hide");
pub static LOCK_LAYER: C = by_layer("lock_layer", "Lock layer", "LK").words("protect freeze pick");
/// Draws on the layer of what is picked.
pub static WORK_ON_LAYER: C = by_layer("work_on_layer", "Work on layer", "LW").words("current active");
/// Lays what is picked on the layer of another thing.
pub static PUT_ON_LAYER: C = by_layer("put_on_layer", "Put on layer", "LP").words("match change move");
pub static SHOW_LAYERS: C =
    by_layer("show_layers", "Show all layers", "LS").words("unhide unlock thaw free everything unisolate");
/// Hides what is picked, in the model for 3D and all its views, in a drawing of one's own there alone (V555).
pub static HIDE: C = by_layer("hide", "Hide", "HI").words("invisible conceal");
pub static LOCK: C = by_layer("lock", "Lock", "KI").words("protect fix pin");
/// Hides all but what is picked; with nothing picked the others come back as they were.
pub static HIDE_OTHERS: C = by_layer("hide_others", "Hide others", "HO").words("isolate alone only back");
/// The same, but the others are locked.
pub static LOCK_OTHERS: C = by_layer("lock_others", "Lock others", "KO").words("isolate alone only back");
/// What is hidden is shown, and what is shown hidden.
pub static SWAP_HIDDEN: C = by_layer("swap_hidden", "Swap hidden", "HS").words("invert hide show");
pub static SWAP_LOCKED: C = by_layer("swap_locked", "Swap locked", "KS").words("invert lock unlock");
/// Shows what is hidden, to pick from: what is picked comes back.
pub static SHOW_SOME: C = by_layer("show_some", "Show some", "HP").words("unhide pick selected");
pub static UNLOCK_SOME: C = by_layer("unlock_some", "Unlock some", "KP").words("free pick selected");
pub static SHOW_ALL: C = by_layer("show_all", "Show all", "HA").words("unhide everything");
pub static UNLOCK_ALL: C = by_layer("unlock_all", "Unlock all", "KA").words("free everything");
/// The ten above by call.
pub static HIDDEN: C = C::new("hidden", "Hidden and locked", F::Sheet, T::Make, L::Instant)
    .needs(Needs::WRITE)
    .words("hide show lock unlock isolate invert");
/// Gives items a look of their own, over their layer's. By hand the style keys do it to what is selected.
pub static RESTYLE: C = C::new("restyle", "Restyle", F::Change, T::Change, L::Instant)
    .words("color colour thickness weight dash dashed line type width thick thin red");
/// Shows what the chosen things have in common, and sets it for all of it at once: a window beside its key.
pub static PROPERTIES: C = C::new("properties", "Properties", F::Change, T::Look, L::Instant)
    .alias("PR")
    .keys(&[Key::primary("1")])
    .words("inspect settings layer colour thickness size about what props");
/// Chooses all that a click could choose: on the drawing its lines, in 3D the solids. A command that asks for its things gets them.
pub static SELECT_ALL: C = C::new("select_all", "Select all", F::Change, T::Look, L::Instant)
    .alias("ALL")
    .keys(&[Key::primary("a")])
    .words("everything whole");
/// Chooses things by what they are, one step after the other: the lines, of those the red, of those the dashed.
pub static CHOOSE: C = C::new("choose", "Choose by", F::Change, T::Look, L::Instant)
    .alias("QS")
    .keys(&[Key::primary("2")])
    .words("quick select filter find similar kind type colour color layer every");
/// Chooses all that is as what is chosen: on one of its layers, of its kind, or of its material (V621).
const fn same(id: &'static str, name: &'static str, alias: &'static str, words: &'static str) -> C {
    C::new(id, name, F::Change, T::Look, L::Instant).alias(alias).words(words)
}
pub static SAME_LAYER: C = same("same_layer", "Same layer", "SAL", "select similar quick on layer");
pub static SAME_TYPE: C = same("same_type", "Same type", "SAT", "select similar quick kind role");
pub static SAME_MATERIAL: C = same("same_material", "Same material", "SAM", "select similar quick fill");
/// Holds the hand: every next place is level or upright from the one before, in 3D along x, y or z. Shift turns it round.
pub static ORTHO: C = C::new("ortho", "Ortho", F::Change, T::Look, L::Instant)
    .keys(&[Key::anywhere("F8")])
    .words("square straight level upright horizontal vertical lock right angle");
/// Draws a line, and an instrument where it is asked to, to the nearest of the angle steps.
pub static POLAR: C = C::new("polar", "Angle steps", F::Change, T::Look, L::Instant)
    .keys(&[Key::anywhere("F10")])
    .words("degrees tracking track increment 15 30 45 90 snap");
/// Draws a place to the exact point near the pointer.
pub static OSNAP: C = C::new("osnap", "Snap", F::Change, T::Look, L::Instant)
    .keys(&[Key::anywhere("F3")])
    .words("object end middle centre center midpoint endpoint intersection perpendicular tangent magnet");
/// Shows in a drawing how thick its lines print; off, they are thin and all alike there. A page always shows it.
pub static LINE_WEIGHTS: C = C::new("line_weights", "Line weights", F::Change, T::Look, L::Instant)
    .alias("WT")
    .words("lineweight thickness thick thin width hairline display plot");
/// Length and angle beside the pointer while one draws, or the two sides of a box, and what is typed.
pub static AT_POINTER: C = C::new("at_pointer", "Values at pointer", F::Change, T::Look, L::Instant)
    .words("dynamic input length angle cursor size live readout");
/// Shows the points of the one thing that is picked, or no longer: in all drawings, or in 3D and sketches too where one is in hand.
pub static POINTS: C = C::new("points", "Points", F::Change, T::Look, L::Instant)
    .keys(&[Key::anywhere("F9")])
    .words("grips handles control ends corners middles centres picked selection squares");
/// The three in one window beside its key: what helps the hand to be exact.
pub static ASSIST: C = C::new("assist", "Assist", F::Change, T::Look, L::Instant)
    .keys(&[Key::primary("4")])
    .words("drafting aids settings ortho polar snap angle help exact");
/// Shows a figure, a sheet drawn in model mm, on the page at 1:N.
pub static PLACE_VIEW: C = op("place_view", "Place view", F::Sheet, T::Draw, "PV")
    .words("viewport layout scale drawing sheet paper")
    .flat("lies on a page");
/// Lays the page's views out, or all sections, elevations and floor plans, at the largest scale at which they fit. By hand it
/// is a key in the sheet's settings.
pub static LAY_OUT: C = C::new("lay_out", "Lay out views", F::Sheet, T::Make, L::Instant)
    .alias("LOV")
    .needs(Needs::WRITE)
    .words("layout arrange viewport sheet print pages");
/// Lists the parts of a role on the page, with their size, count and properties; the list follows the model.
pub static PART_LIST: C = op("part_list", "List of parts", F::Sheet, T::Draw, "PT")
    .words("schedule table quantity door doors window windows list bill")
    .flat("lies on a page");
/// Cuts the parts along a line of a figure, and shows what lies beyond the cut: a figure of its own, which follows them and a
/// page can show.
pub static SECTION: C = op("section", "Section", F::Sheet, T::Draw, "SEC").words("cut slice cross vertical");
/// Shows the parts as seen from a line of a figure: a figure of its own, which follows them and a page can show.
pub static ELEVATION: C = op("elevation", "Elevation", F::Sheet, T::Draw, "EL").words("facade front side view outside");
/// Cuts the parts level at a height over the plan, as seen from above: a figure of its own, which follows them and a page can
/// show. The drawn outlines stay.
pub static FLOOR_PLAN: C =
    op("floor_plan", "Floor plan", F::Sheet, T::Draw, "FP").words("storey ground level cut horizontal");
/// Makes a block of the selected items: a figure of its own, and a copy of it where they lay.
pub static MAKE_BLOCK: C = on_selection("make_block", "Make block", "BL")
    .keys(&[Key::canvas_shift("b")])
    .words("create symbol component family group furniture reuse block")
    .low();
/// Places a copy of a block, which follows it.
pub static PLACE_BLOCK: C = op("place_block", "Place block", F::Sketch, T::Draw, "PB")
    .keys(&[Key::canvas("b")])
    .words("insert symbol component door window furniture tree")
    .low();
/// Turns a copy into items of the sheet's own.
pub static TAKE_APART: C =
    op("take_apart", "Take apart", F::Change, T::Change, "TA").words("explode ungroup separate").low();
/// Builds what was taken apart again from its pieces.
pub static RESTORE: C =
    on_selection("restore", "Restore", "RS").words("heal repair whole rebuild unexplode grid block").low();
/// Names a length of the open block, so a copy can have another; what goes along is worked out from the drawing.
pub static NAMED_VALUE: C = op("named_value", "Named value", F::Change, T::Change, "NV")
    .words("parameter width variable constraint parametric")
    .flat("belongs to a block, which is open on a drawing of its own");
/// Makes or changes a type of the open block, a named set of its values. By hand it is in the sheet's settings.
pub static BLOCK_TYPE: C = C::new("block_type", "Block type", F::Change, T::Change, L::Instant)
    .alias("BT")
    .needs(Needs::WRITE)
    .words("family variant size parameter");
/// Gives copies a type, or values of their own. By hand it is beside a copy that is picked.
pub static COPY_TYPE: C = C::new("copy_type", "Copy type", F::Change, T::Change, L::Instant)
    .alias("CT")
    .needs(Needs::WRITE)
    .words("family variant size parameter width");
/// Runs steps that were kept at a place, as one step; its values may be others than they were drawn with (3.3, V463).
pub static RECIPE: C = op("recipe", "Recipe", F::Building, T::Make, "RC")
    .words("repeat steps again bay macro script component parametric");
/// Keeps steps as a recipe of the project.
pub static KEEP_RECIPE: C = op("keep_recipe", "Keep recipe", F::Building, T::Make, "KR")
    .needs(Needs::SELECTION)
    .words("save record steps macro script parametric");
pub static MIRROR: C = on_selection("mirror", "Mirror", "MI").keys(&[Key::canvas("y")]).words("flip reflect symmetry");
pub static ARRAY: C = on_selection("array", "Array", "AR")
    .keys(&[Key::canvas_shift("y")])
    .words("pattern grid repeat many copies columns circular radial");

pub static EXTRUDE: C = op("extrude", "Extrude", F::Solid, T::Make, "EX")
    .keys(&[Key::canvas_shift("e")])
    .words("wall slab column height 3d volume raise pull solid roof")
    .low();
pub static REVOLVE: C = op("revolve", "Revolve", F::Solid, T::Make, "REV")
    .keys(&[Key::canvas_shift("r")])
    .words("lathe round turn dome ramp spring coil helix rail screw 3d solid")
    .low();
/// Straight bars between points in space.
pub static BAR: C = op("bar", "Bar", F::Solid, T::Make, "BA").words(
    "strut beam column rod pipe tube rail handrail banister bent truss lattice brace leaning slanted frame 3d solid",
);
pub static BOX: C =
    op("box", "Box", F::Solid, T::Make, "BOX").words("cube block cuboid prism simple shape primitive solid 3d");
pub static CYLINDER: C = op("cylinder", "Cylinder", F::Solid, T::Make, "CYL")
    .words("round column disc drum pipe simple shape primitive solid 3d");
pub static CONE: C = op("cone", "Cone", F::Solid, T::Make, "CONE")
    .words("round point taper spire frustum simple shape primitive solid 3d");
pub static SPHERE: C =
    op("sphere", "Sphere", F::Solid, T::Make, "SPH").words("ball globe dome round simple shape primitive solid 3d");
pub static RING: C =
    op("ring", "Ring", F::Solid, T::Make, "RING").words("torus donut tube round simple shape primitive solid 3d");
pub static HELIX: C = op("helix", "Helix", F::Solid, T::Make, "HX")
    .words("spring coil spiral screw winding handrail simple shape primitive solid 3d");
/// A stair between two levels: treads, one part in many places.
pub static TYPES: C = op("types", "Types", F::Building, T::Make, "TY")
    .keys(&[Key::canvas("t").only(IN_3D)])
    .words("wall slab beam column roof finish building concrete type");
pub static STAIR: C = op("stair", "Stair", F::Solid, T::Make, "STA")
    .words("steps treads flight spiral staircase climb floor up 3d solid")
    .on_a_plan("stands on a floor plan")
    .low();
/// Goes up from an outline to another one or a point, or with leaning sides.
pub static LOFT: C = op("loft", "Loft", F::Solid, T::Make, "LO")
    .words("taper lean pyramid frustum hopper roof blend point batter slope 3d solid")
    .low();
/// Every side of an outline leans in by its slope until they meet; an upright one is a gable.
pub static ROOF: C = op("roof", "Roof", F::Solid, T::Make, "RF")
    .words("hip gable ridge valley eaves pitched pitch slope attic shed lean 3d solid")
    .low();
/// Ground between heights over an outline, or water in it.
pub static SITE: C = op("site", "Site", F::Solid, T::Make, "SITE")
    .words(
        "ground terrain earth soil land plot slope topography contour garden landscape water pond pool lake 3d solid",
    )
    .low();
/// A flat pane by its corners in the model.
pub static PANEL: C = op("panel", "Panel", F::Solid, T::Make, "PNL")
    .words("pane glass glazing sheet plate slope roof facet corners flat 3d solid");
/// Carries an outline along a path.
pub static SWEEP: C = op("sweep", "Sweep", F::Solid, T::Make, "SW")
    .words("path follow along profile handrail rail gutter frame moulding skirting pipe extrude 3d solid")
    .low();
/// Hollows a part out to a wall, open at either end or closed.
pub static SHELL: C = op("shell", "Shell", F::Solid, T::Make, "SH")
    .keys(&[Key::canvas("h").only(IN_3D)])
    .words("hollow empty thickness box tank 3d");
/// Rounds or cuts off the edges round one end of a part.
pub static RIM: C = op("rim", "Rim", F::Solid, T::Make, "RI")
    .keys(&[Key::canvas("r").only(IN_3D)])
    .words("fillet chamfer bevel edges corner round solid 3d");
/// Takes a part out of the project; its figure stays.
pub static DELETE_SOLID: C =
    op("delete_solid", "Delete solid", F::Solid, T::Change, "DS").words("remove erase demolish take away part 3d");
pub static UNION: C = op("union", "Union", F::Solid, T::Make, "UN")
    .keys(&[Key::canvas("n").only(IN_3D)])
    .words("join merge add together boolean 3d");
pub static SUBTRACT: C = op("subtract", "Subtract", F::Solid, T::Make, "SU")
    .keys(&[Key::canvas("s").only(IN_3D)])
    .words("cut opening hole window door wall remove boolean void 3d");
pub static INTERSECT: C = op("intersect", "Intersect", F::Solid, T::Make, "IN")
    .keys(&[Key::canvas("i").only(IN_3D)])
    .words("common overlap boolean 3d");
/// Cuts a part in two along a line of its figure, each half a part of its own.
pub static SPLIT: C = op("split", "Split", F::Solid, T::Make, "SP").words("divide halve cut slice 3d").low();
/// Says what a part is called, what it is and what is known of it. By hand it is beside a part that is picked in 3D.
pub static DESCRIBE: C = C::new("describe", "Describe", F::Solid, T::Change, L::Instant)
    .alias("DE")
    .needs(Needs::WRITE)
    .words("property data wall material role tag fire rating bim name rename colour paint");

pub static MOVE: C = on_selection("move", "Move", "M").keys(&[Key::canvas("m")]).words("shift displace drag");
pub static COPY: C = on_selection("copy", "Copy", "C").keys(&[Key::canvas("c")]).words("duplicate repeat again clone");
pub static ROTATE: C = on_selection("rotate", "Rotate", "RO").keys(&[Key::canvas("q")]).words("turn spin angle");
/// Scales the selection; the pad's sheet scale is a value of the sheet, not this command.
pub static SCALE: C =
    on_selection("scale", "Scale", "SC").keys(&[Key::canvas_shift("s")]).words("resize enlarge shrink bigger smaller");
pub static ALIGN: C = on_selection("align", "Align", "AL").keys(&[Key::canvas_shift("q")]).words("match line up fit");

pub static SETBACK: C = op("setback", "Setback", F::Building, T::Make, "SB");
pub static ENVELOPE: C = op("envelope", "Envelope", F::Building, T::Make, "ENV");
pub static FLOORS: C = op("floors", "Floors", F::Building, T::Make, "FL");
/// The building's named lines, which its plans share (V228).
pub static GRID: C = C::new("grid", "Grid", F::Building, T::Make, L::Tool)
    .alias("GR")
    .needs(Needs::WRITE)
    .words("axis axes column lines raster structure bay")
    .on_a_plan("is laid on a floor plan");
/// Names a height, on which the parts of a building stand (G2).
pub static LEVEL: C = C::new("level", "Level", F::Building, T::Make, L::Instant)
    .alias("LV")
    .needs(Needs::WRITE)
    .words("storey floor height datum ground");
/// A line type of one's own, kept by a name (V403). By hand it is made in the window of the Line key.
pub static LINE_TYPE: C = C::new("line_type", "Line type", F::Document, T::Make, L::Instant)
    .alias("LTY")
    .needs(Needs::WRITE)
    .words("dash dashed dotted pattern stroke fence");
/// What the parts of the project can be made of, each by a name (V291). By hand it opens the window of the materials.
pub static MATERIAL: C = C::new("material", "Materials", F::Building, T::Make, L::Instant)
    .alias("MAT")
    .keys(&[Key::primary("5")])
    .needs(Needs::WRITE)
    .words("oak steel concrete brick glass stone colour color part library texture finish render");

/// An arrow to a thing, with words about it.
pub static LEADER: C = op("leader", "Leader", F::Document, T::Draw, "LE")
    .keys(&[Key::canvas_shift("t")])
    .words("note callout label arrow tag");
/// The height of a point, by a mark that stands level with it.
pub static LEVEL_MARK: C = op("level_mark", "Level mark", F::Document, T::Draw, "LM")
    .keys(&[Key::canvas_shift("d")])
    .words("elevation height spot datum");

pub static AREA: C = look("area", "Area", L::Operator, "AA")
    .keys(&[Key::canvas_shift("n")])
    .words("measure size square metres perimeter region room surface");
/// Reads a length, an angle, whole lines or a solid, and keeps nothing.
pub static MEASURE: C = look("measure", "Measure", L::Operator, "ME")
    .keys(&[Key::canvas_shift("u")])
    .needs(Needs::SCALE)
    .words("distance length angle volume weight much long far big tape");
pub static CHECK: C = look("check", "Check", L::Instant, "CHK");
pub static COMPARE: C = look("compare", "Compare", L::Operator, "CMP");
pub static OPTION: C = C::new("option", "Option", F::Document, T::File, L::Instant).alias("OPT");

pub static ROWS: &[&C] = &[
    &PREVIOUS,
    &LOCK_AXIS,
    &HORIZONTAL,
    &VERTICAL,
    &REFERENCE,
    &ORBIT,
    &LOOK_DRAWING,
    &LOOK_PAPER,
    &LOOK_WHITE,
    &LOOK_SEE_THROUGH,
    &LOOK_LINES,
    &LOOK_ELEMENT,
    &VIEW,
    &WORK_PLANE,
    &MOVE_DRAWING,
    &POLYLINE,
    &RECTANGLE,
    &POLYGON,
    &CONSTRUCTION_LINE,
    &ARC,
    &CIRCLE,
    &ELLIPSE,
    &SPIRAL,
    &SMOOTH_CURVE,
    &OFFSET,
    &MOVE_EDGE,
    &TRIM,
    &EXTEND,
    &FILLET,
    &CHAMFER,
    &BREAK,
    &EQUAL_PARTS,
    &JOIN,
    &COMBINE,
    &CUT_PAPER,
    &SCISSORS,
    &SCREEN_PRINT,
    &LASER,
    &NEON,
    &LEDS,
    &TYPEWRITER,
    &STRETCH,
    &BOUNDARY,
    &NEW_FIGURE,
    &NEW_SHEET,
    &IMPORT_DXF,
    &TITLE_BLOCK,
    &SHEET,
    &PRINT_LOOK,
    &LAYER,
    &LAYER_ALONE,
    &LAYER_FADE,
    &HIDE_LAYER,
    &LOCK_LAYER,
    &WORK_ON_LAYER,
    &PUT_ON_LAYER,
    &SHOW_LAYERS,
    &HIDE,
    &LOCK,
    &HIDE_OTHERS,
    &LOCK_OTHERS,
    &SWAP_HIDDEN,
    &SWAP_LOCKED,
    &SHOW_SOME,
    &UNLOCK_SOME,
    &SHOW_ALL,
    &UNLOCK_ALL,
    &HIDDEN,
    &LAYERS,
    &RESTYLE,
    &PROPERTIES,
    &SELECT_ALL,
    &CHOOSE,
    &SAME_LAYER,
    &SAME_TYPE,
    &SAME_MATERIAL,
    &ORTHO,
    &POLAR,
    &OSNAP,
    &LINE_WEIGHTS,
    &AT_POINTER,
    &POINTS,
    &ASSIST,
    &PLACE_VIEW,
    &LAY_OUT,
    &PART_LIST,
    &MAKE_BLOCK,
    &PLACE_BLOCK,
    &TAKE_APART,
    &RESTORE,
    &NAMED_VALUE,
    &BLOCK_TYPE,
    &COPY_TYPE,
    &RECIPE,
    &KEEP_RECIPE,
    &MIRROR,
    &ARRAY,
    &EXTRUDE,
    &REVOLVE,
    &BAR,
    &BOX,
    &CYLINDER,
    &CONE,
    &SPHERE,
    &RING,
    &HELIX,
    &TYPES,
    &STAIR,
    &LOFT,
    &ROOF,
    &SITE,
    &PANEL,
    &SWEEP,
    &SHELL,
    &UNION,
    &SUBTRACT,
    &INTERSECT,
    &SPLIT,
    &RIM,
    &DELETE_SOLID,
    &DESCRIBE,
    &MOVE,
    &COPY,
    &ROTATE,
    &SCALE,
    &ALIGN,
    &SETBACK,
    &ENVELOPE,
    &FLOORS,
    &GRID,
    &LEVEL,
    &MATERIAL,
    &LINE_TYPE,
    &LEADER,
    &LEVEL_MARK,
    &AREA,
    &MEASURE,
    &SECTION,
    &ELEVATION,
    &FLOOR_PLAN,
    &CHECK,
    &COMPARE,
    &OPTION,
];
