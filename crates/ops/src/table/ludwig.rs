//! Commands only Ludwig hosts: views, exact construction, solids, transforms, site and building, analysis.

use crate::modes::Mode;
use crate::spec::{CommandSpec as C, Family as F, Key, Life as L, Needs, Tone as T};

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

/// A reading of the model.
const fn look(id: &'static str, name: &'static str, life: L, alias: &'static str) -> C {
    C::new(id, name, F::Check, T::Look, life).alias(alias)
}

/// In 2D these letters are the drawing tools'.
const IN_3D: &[Mode] = &[Mode::Solid];

pub static ORBIT: C = C::new("orbit", "Orbit", F::View, T::Look, L::Tool).alias("O").keys(&[Key::canvas("o")]);
/// Keeps a view of the solids by its name, or switches what the section, elevation or floor plan in hand shows. By hand it is
/// in the list of views, and no key.
pub static VIEW: C = C::new("view", "View", F::View, T::Look, L::Instant).alias("V").needs(Needs::WRITE);
pub static WORK_PLANE: C =
    C::new("work_plane", "Work plane", F::View, T::Look, L::Operator).alias("WP").keys(&[Key::canvas("w")]);

pub static POLYLINE: C = draw("polyline", "Polyline", "PL").keys(&[Key::canvas_shift("l")]);
pub static RECTANGLE: C = draw("rectangle", "Rectangle", "REC").pair(&["template"]).keys(&[Key::canvas("r")]);
pub static POLYGON: C = draw("polygon", "Polygon", "POL").keys(&[Key::canvas_shift("r")]);
/// A line without end, or from a point on, to snap to and measure from; it never prints.
pub static CONSTRUCTION_LINE: C = draw("construction_line", "Construction line", "XL").keys(&[Key::canvas_shift("x")]);
pub static ARC: C = draw("arc", "Arc", "A").pair(&["compass"]).keys(&[Key::canvas("a")]);
pub static CIRCLE: C = draw("circle", "Circle", "C").pair(&["compass"]).keys(&[Key::canvas("c")]);
pub static ELLIPSE: C = draw("ellipse", "Ellipse", "ELL").keys(&[Key::canvas_shift("c")]);
/// A curve through every point picked, with one direction and one curvature at each.
pub static SMOOTH_CURVE: C = draw("smooth_curve", "Smooth curve", "SPL").keys(&[Key::canvas_shift("a")]);
pub static OFFSET: C = op("offset", "Offset", F::Sketch, T::Draw, "OF").keys(&[Key::canvas("o")]);
pub static TRIM: C = op("trim", "Trim", F::Sketch, T::Draw, "TR").keys(&[Key::canvas("k")]);
pub static EXTEND: C = op("extend", "Extend", F::Sketch, T::Draw, "EXT").keys(&[Key::canvas_shift("k")]);
pub static FILLET: C = op("fillet", "Fillet", F::Sketch, T::Draw, "F").keys(&[Key::canvas("i")]);
pub static CHAMFER: C = op("chamfer", "Chamfer", F::Sketch, T::Draw, "CHA").keys(&[Key::canvas_shift("i")]);
/// Cuts a path in two at a point, or takes out what lies between two.
pub static BREAK: C = op("break", "Break", F::Sketch, T::Draw, "BR").keys(&[Key::canvas("g")]);
/// Gives a path a corner at every even part of its length, to snap to.
pub static EQUAL_PARTS: C = op("equal_parts", "Equal parts", F::Sketch, T::Draw, "DIV").keys(&[Key::canvas_shift("g")]);
/// Makes one path of the selected lines whose ends meet.
pub static JOIN: C = on_selection("join", "Join", "J").keys(&[Key::canvas("j")]);
/// Makes one of closed paths, takes the others out of the first, or keeps what they share.
pub static COMBINE: C = op("combine", "Combine", F::Sketch, T::Draw, "CB").keys(&[Key::canvas_shift("j")]);
/// A piece out of a drawer of papers, cut or torn to a closed line.
pub static CUT_PAPER: C = draw("cut_paper", "Cut paper", "PAP").keys(&[Key::canvas_shift("k")]);
/// Parts the paper under a line, or cuts a window out of it.
pub static SCISSORS: C = op("scissors", "Scissors", F::Sketch, T::Draw, "SCI").keys(&[Key::canvas("k")]);
/// Ink through a screen: a closed shape is the stencil, and the squeegee is pulled across it.
pub static SCREEN_PRINT: C = draw("screen_print", "Screen print", "SCP");
/// A laser's three jobs on a line, a label or an area: cut, score, engrave.
pub static LASER: C = draw("laser", "Laser", "LAS");
/// A glass tube of light along a line, drawn or there already.
pub static NEON: C = draw("neon", "Neon", "NEO");
/// Lamps along a line: a strip, or one by one.
pub static LEDS: C = draw("leds", "LEDs", "LED");
/// A label on a typewriter's type: a cell to each letter, struck unevenly.
pub static TYPEWRITER: C = C { family: F::Note, ..draw("typewriter", "Typewriter", "TYP").keys(&[Key::canvas("t")]) };
/// Moves straight edges of a path along their normals; the edges beside them follow.
pub static MOVE_EDGE: C = op("move_edge", "Move edge", F::Sketch, T::Draw, "EDG").keys(&[Key::canvas_shift("o")]);
/// Moves every corner and end in a window; the lines to the others follow.
pub static STRETCH: C = op("stretch", "Stretch", F::Sketch, T::Draw, "ST").keys(&[Key::canvas("s")]);
/// Keeps the loops of the region under a point as closed paths.
pub static BOUNDARY: C = op("boundary", "Boundary", F::Sketch, T::Draw, "BO").keys(&[Key::canvas("n")]);
/// Makes a figure: a sheet drawn in model mm, on the plan. By hand it is a key of the sheets.
pub static NEW_FIGURE: C =
    C::new("new_figure", "New figure", F::Sheet, T::Make, L::Instant).alias("NF").needs(Needs::WRITE);
/// Makes a figure of a DXF file's model, at true size. By hand the file is opened as a book is, or dropped on the page.
pub static IMPORT_DXF: C =
    C::new("import_dxf", "Import DXF", F::Sheet, T::Make, L::Instant).alias("DXFIN").needs(Needs::WRITE);
/// Fills in the strip at a page's bottom right. By hand it is in the sheet's settings.
pub static TITLE_BLOCK: C =
    C::new("title_block", "Title block", F::Sheet, T::Make, L::Instant).alias("TB").needs(Needs::WRITE);
/// Says how a page prints: in black, in grey or as drawn, but for the layers and kinds named. By hand it is in the
/// sheet's settings.
pub static PRINT_LOOK: C =
    C::new("print_look", "Print look", F::Sheet, T::Make, L::Instant).alias("PRL").needs(Needs::WRITE);
/// Makes, changes or removes a layer, and lays items on one. By hand it is the list of layers.
pub static LAYER: C = C::new("layer", "Layer", F::Sheet, T::Make, L::Instant).alias("LA").needs(Needs::WRITE);
/// Shows a figure, a sheet drawn in model mm, on the page at 1:N.
pub static PLACE_VIEW: C = op("place_view", "Place view", F::Sheet, T::Draw, "PV");
/// Lays the page's views out, or all sections, elevations and floor plans, at the largest scale at which they fit. By hand it
/// is a key in the sheet's settings.
pub static LAY_OUT: C =
    C::new("lay_out", "Lay out views", F::Sheet, T::Make, L::Instant).alias("LOV").needs(Needs::WRITE);
/// Lists the parts of a role on the page, with their size, count and properties; the list follows the model.
pub static PART_LIST: C = op("part_list", "List of parts", F::Sheet, T::Draw, "PT");
/// Cuts the parts along a line of a figure, and shows what lies beyond the cut: a figure of its own, which follows them and a
/// page can show.
pub static SECTION: C = op("section", "Section", F::Sheet, T::Draw, "SEC");
/// Shows the parts as seen from a line of a figure: a figure of its own, which follows them and a page can show.
pub static ELEVATION: C = op("elevation", "Elevation", F::Sheet, T::Draw, "EL");
/// Cuts the parts level at a height over the plan, as seen from above: a figure of its own, which follows them and a page can
/// show. The drawn outlines stay.
pub static FLOOR_PLAN: C = op("floor_plan", "Floor plan", F::Sheet, T::Draw, "FP");
/// Makes a block of the selected items: a figure of its own, and a copy of it where they lay.
pub static MAKE_BLOCK: C = on_selection("make_block", "Make block", "BL").keys(&[Key::canvas_shift("b")]);
/// Places a copy of a block, which follows it.
pub static PLACE_BLOCK: C = op("place_block", "Place block", F::Sketch, T::Draw, "PB").keys(&[Key::canvas("b")]);
/// Turns a copy into items of the sheet's own.
pub static TAKE_APART: C = op("take_apart", "Take apart", F::Change, T::Change, "TA");
/// Names a length of the open block, so a copy can have another; what goes along is worked out from the drawing.
pub static NAMED_VALUE: C = op("named_value", "Named value", F::Change, T::Change, "NV");
/// Makes or changes a type of the open block, a named set of its values. By hand it is in the sheet's settings.
pub static BLOCK_TYPE: C =
    C::new("block_type", "Block type", F::Change, T::Change, L::Instant).alias("BT").needs(Needs::WRITE);
/// Gives copies a type, or values of their own. By hand it is beside a copy that is picked.
pub static COPY_TYPE: C =
    C::new("copy_type", "Copy type", F::Change, T::Change, L::Instant).alias("CT").needs(Needs::WRITE);
pub static MIRROR: C = on_selection("mirror", "Mirror", "MI").keys(&[Key::canvas("y")]);
pub static ARRAY: C = on_selection("array", "Array", "AR").keys(&[Key::canvas_shift("y")]);

pub static EXTRUDE: C = op("extrude", "Extrude", F::Solid, T::Make, "E").keys(&[Key::canvas("e")]);
pub static REVOLVE: C = op("revolve", "Revolve", F::Solid, T::Make, "REV").keys(&[Key::canvas_shift("e")]);
pub static LOFT: C = op("loft", "Loft", F::Solid, T::Make, "LO");
pub static SWEEP: C = op("sweep", "Sweep", F::Solid, T::Make, "SW");
/// Hollows a part out to a wall, open at either end or closed.
pub static SHELL: C = op("shell", "Shell", F::Solid, T::Make, "SH").keys(&[Key::canvas("h").only(IN_3D)]);
/// Rounds or cuts off the edges round one end of a part.
pub static RIM: C = op("rim", "Rim", F::Solid, T::Make, "RI").keys(&[Key::canvas("r").only(IN_3D)]);
pub static UNION: C = op("union", "Union", F::Solid, T::Make, "UN").keys(&[Key::canvas("n").only(IN_3D)]);
pub static SUBTRACT: C = op("subtract", "Subtract", F::Solid, T::Make, "SU").keys(&[Key::canvas("s").only(IN_3D)]);
pub static INTERSECT: C = op("intersect", "Intersect", F::Solid, T::Make, "IN").keys(&[Key::canvas("i").only(IN_3D)]);
/// Cuts a part in two along a line of its figure, each half a part of its own.
pub static SPLIT: C = op("split", "Split", F::Solid, T::Make, "SP");
/// Says what a part is called, what it is and what is known of it. By hand it is beside a part that is picked in 3D.
pub static DESCRIBE: C =
    C::new("describe", "Describe", F::Solid, T::Change, L::Instant).alias("DE").needs(Needs::WRITE);

pub static MOVE: C = on_selection("move", "Move", "M").keys(&[Key::canvas("m")]);
pub static COPY: C = on_selection("copy", "Copy", "CO").keys(&[Key::canvas_shift("m")]);
pub static ROTATE: C = on_selection("rotate", "Rotate", "RO").keys(&[Key::canvas("q")]);
/// Scales the selection; the pad's sheet scale is a value of the sheet, not this command.
pub static SCALE: C = on_selection("scale", "Scale", "SC").keys(&[Key::canvas_shift("s")]);
pub static ALIGN: C = on_selection("align", "Align", "AL").keys(&[Key::canvas_shift("q")]);

pub static SITE: C = op("site", "Site", F::Building, T::Make, "SITE");
pub static SETBACK: C = op("setback", "Setback", F::Building, T::Make, "SB");
pub static ENVELOPE: C = op("envelope", "Envelope", F::Building, T::Make, "ENV");
pub static FLOORS: C = op("floors", "Floors", F::Building, T::Make, "FL");
pub static GRID: C = op("grid", "Grid", F::Building, T::Make, "GR");
/// Names a height, on which the parts of a building stand (G2).
pub static LEVEL: C = C::new("level", "Level", F::Building, T::Make, L::Instant).alias("LV").needs(Needs::WRITE);

/// An arrow to a thing, with words about it.
pub static LEADER: C = op("leader", "Leader", F::Document, T::Draw, "LE").keys(&[Key::canvas_shift("t")]);
/// The height of a point, by a mark that stands level with it.
pub static LEVEL_MARK: C = op("level_mark", "Level mark", F::Document, T::Draw, "LM").keys(&[Key::canvas_shift("d")]);

pub static AREA: C = look("area", "Area", L::Operator, "AA").keys(&[Key::canvas_shift("n")]);
/// A reading that keeps nothing; the pad lays a plain dimension instead (G4).
pub static MEASURE: C = look("measure", "Measure", L::Tool, "ME").needs(Needs::SCALE);
pub static CHECK: C = look("check", "Check", L::Instant, "CHK");
pub static COMPARE: C = look("compare", "Compare", L::Operator, "CMP");
pub static OPTION: C = C::new("option", "Option", F::Document, T::File, L::Instant).alias("OPT");
/// Opens Ludwig Pad over the current view, to trace on it (P3, P4).
pub static PAD: C = C::new("pad", "Sketch pad", F::Document, T::File, L::Instant).alias("PAD");

pub static ROWS: &[&C] = &[
    &ORBIT,
    &VIEW,
    &WORK_PLANE,
    &POLYLINE,
    &RECTANGLE,
    &POLYGON,
    &CONSTRUCTION_LINE,
    &ARC,
    &CIRCLE,
    &ELLIPSE,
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
    &IMPORT_DXF,
    &TITLE_BLOCK,
    &PRINT_LOOK,
    &LAYER,
    &PLACE_VIEW,
    &LAY_OUT,
    &PART_LIST,
    &MAKE_BLOCK,
    &PLACE_BLOCK,
    &TAKE_APART,
    &NAMED_VALUE,
    &BLOCK_TYPE,
    &COPY_TYPE,
    &MIRROR,
    &ARRAY,
    &EXTRUDE,
    &REVOLVE,
    &LOFT,
    &SWEEP,
    &SHELL,
    &UNION,
    &SUBTRACT,
    &INTERSECT,
    &SPLIT,
    &RIM,
    &DESCRIBE,
    &MOVE,
    &COPY,
    &ROTATE,
    &SCALE,
    &ALIGN,
    &SITE,
    &SETBACK,
    &ENVELOPE,
    &FLOORS,
    &GRID,
    &LEVEL,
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
    &PAD,
];
