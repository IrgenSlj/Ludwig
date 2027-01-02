//! Ludwig's 2D drafting tools in the sketchbook's session. Precise drawing and transform operators resolve
//! picks against the sheet's paths.
//!
//! The tools are plugged into the session's catalogue ([`ENTRIES`]); the sketchbook never names them. Each pick is a
//! [`refs::Ref`], and a program builds the same items from a typed list of them with no picks ([`refs::lines`],
//! [`refs::polyline`]), or calls the row with the list as JSON ([`call`]).

#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

mod arc;
mod arguments;
mod array;
mod at_once;
mod away;
mod bar;
mod block;
mod building;
pub mod call;
mod circle;
mod combine;
mod construction_line;
mod corner;
mod cut;
mod delete_solid;
mod describe;
mod dimension;
mod ellipse;
mod extrude;
mod family;
mod fields;
mod figure;
mod finish;
mod floor_plan;
mod grid;
mod height;
mod hidden;
mod import;
mod join;
mod kept_view;
mod label;
mod lamp;
mod laser;
mod lay_out;
mod layers;
mod length;
mod levels;
mod line_types;
mod loft;
mod look;
pub mod mark;
mod materials;
mod measure;
mod move_edge;
mod offset;
mod operator;
mod panel;
mod paper;
mod part;
mod part_list;
mod place_view;
mod pointed;
mod press;
mod print_look;
mod recipe;
pub mod refs;
mod region;
mod restore;
mod restyle;
mod revolve;
mod roof;
mod section;
mod section_line;
mod selection;
mod shapes;
mod sheet;
mod simple;
mod site;
mod sizes;
mod solids;
mod spiral;
mod split;
mod stair;
mod steps;
mod straight_shapes;
mod stretch;
mod sweep;
mod take_apart;
mod tangent_circle;
mod there;
mod title_block;
pub mod tool;
mod touch;
pub mod transform;
mod work_plane;
mod written;

pub use arguments::ARGUMENTS;
use ludwig_sketchbook::tool::catalogue::{Control, Entry, Field};
pub use region::{Analysis, analysis};

/// What the tools read of the style: the pen's.
const CONTROLS: &[Control] = &[Control::Size, Control::Opacity, Control::Dash, Control::Colour];

/// What the section hatch reads of the style: the pen's, and its outline.
const HATCH_CONTROLS: &[Control] =
    &[Control::Material, Control::Size, Control::Opacity, Control::Colour, Control::Outline];

/// One command, said once in its own module: what the page offers, and the fields a program's call of it takes.
#[derive(Clone, Copy)]
struct Command {
    /// What it does, in one line, for who looks for a command.
    does: &'static str,
    entry: Entry,
    fields: &'static [Field],
}

impl Command {
    const fn new(does: &'static str, entry: Entry, fields: &'static [Field]) -> Self {
        Self { does, entry, fields }
    }
}

/// Every command, in the order they are offered. Only the lists made from it are kept in a module.
static COMMANDS: [Command; 98] = [
    tool::LINE_COMMAND,
    tool::POLYLINE_COMMAND,
    construction_line::COMMAND,
    circle::COMMAND,
    arc::COMMAND,
    ellipse::COMMAND,
    spiral::COMMAND,
    tool::SMOOTH_CURVE_COMMAND,
    straight_shapes::RECTANGLE_COMMAND,
    straight_shapes::POLYGON_COMMAND,
    cut::TRIM_COMMAND,
    cut::EXTEND_COMMAND,
    part::BREAK_COMMAND,
    join::COMMAND,
    part::EQUAL_PARTS_COMMAND,
    shapes::COMMAND,
    paper::CUT_PAPER_COMMAND,
    paper::SCISSORS_COMMAND,
    press::COMMAND,
    laser::COMMAND,
    lamp::NEON_COMMAND,
    lamp::LEDS_COMMAND,
    label::TYPEWRITER_COMMAND,
    corner::FILLET_COMMAND,
    corner::CHAMFER_COMMAND,
    offset::COMMAND,
    move_edge::COMMAND,
    stretch::COMMAND,
    region::BOUNDARY_COMMAND,
    region::AREA_COMMAND,
    measure::COMMAND,
    operator::MOVE_COMMAND,
    operator::COPY_COMMAND,
    operator::ROTATE_COMMAND,
    operator::MIRROR_COMMAND,
    operator::SCALE_COMMAND,
    operator::ALIGN_COMMAND,
    array::COMMAND,
    section::COMMAND,
    dimension::COMMAND,
    pointed::LEADER_COMMAND,
    pointed::LEVEL_MARK_COMMAND,
    label::TEXT_COMMAND,
    figure::COMMAND,
    figure::SHEET,
    import::COMMAND,
    title_block::COMMAND,
    sheet::COMMAND,
    print_look::COMMAND,
    layers::COMMAND,
    hidden::COMMAND,
    restyle::COMMAND,
    kept_view::COMMAND,
    place_view::COMMAND,
    lay_out::COMMAND,
    part_list::COMMAND,
    block::MAKE_BLOCK_COMMAND,
    block::PLACE_BLOCK_COMMAND,
    take_apart::COMMAND,
    family::NAMED_VALUE_COMMAND,
    family::BLOCK_TYPE_COMMAND,
    family::COPY_TYPE_COMMAND,
    recipe::COMMAND,
    recipe::KEEP_COMMAND,
    section_line::SECTION_COMMAND,
    section_line::ELEVATION_COMMAND,
    floor_plan::COMMAND,
    extrude::COMMAND,
    revolve::COMMAND,
    bar::COMMAND,
    simple::BOX_COMMAND,
    simple::CYLINDER_COMMAND,
    simple::CONE_COMMAND,
    simple::SPHERE_COMMAND,
    simple::RING_COMMAND,
    simple::HELIX_COMMAND,
    work_plane::COMMAND,
    work_plane::MOVE_COMMAND,
    combine::UNION_COMMAND,
    combine::SUBTRACT_COMMAND,
    combine::INTERSECT_COMMAND,
    split::COMMAND,
    finish::SHELL_COMMAND,
    finish::RIM_COMMAND,
    delete_solid::COMMAND,
    levels::COMMAND,
    line_types::COMMAND,
    materials::COMMAND,
    grid::COMMAND,
    describe::COMMAND,
    restore::COMMAND,
    building::COMMAND,
    stair::COMMAND,
    loft::COMMAND,
    roof::COMMAND,
    site::COMMAND,
    panel::COMMAND,
    sweep::COMMAND,
];

/// Drafting catalogue entries for precise drawing and transforms.
pub static ENTRIES: [Entry; COMMANDS.len()] = {
    let mut entries = [COMMANDS[0].entry; COMMANDS.len()];
    let mut i = 0;
    while i < entries.len() {
        entries[i] = COMMANDS[i].entry;
        i += 1;
    }
    entries
};

/// The kinds of things that [`restore`] builds again. One more is one more line here.
pub(crate) static RESTORES: &[restore::Again] = &[grid::restore::again, block::restore::again, grid::guess::again];
