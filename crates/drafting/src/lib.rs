//! Ludwig's 2D drafting tools in the sketchbook's session. Precise drawing and transform operators resolve
//! picks against the sheet's paths.
//!
//! The tools are plugged into the session's catalogue ([`ENTRIES`]); the sketchbook never names them. Each pick is a
//! [`refs::Ref`], and a program builds the same items from a typed list of them with no picks ([`refs::lines`],
//! [`refs::polyline`]), or calls the row with the list as JSON ([`call`]).

mod arc;
mod arguments;
mod array;
mod block;
pub mod call;
mod circle;
mod combine;
mod construction_line;
mod corner;
mod cut;
mod describe;
mod dimension;
mod ellipse;
mod extrude;
mod family;
mod fields;
mod figure;
mod finish;
mod floor_plan;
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
mod look;
pub mod mark;
mod move_edge;
mod offset;
mod operator;
mod paper;
mod part;
mod part_list;
mod place_view;
mod pointed;
mod press;
mod print_look;
pub mod refs;
mod region;
mod revolve;
mod section;
mod section_line;
mod shapes;
mod split;
mod straight_shapes;
mod stretch;
mod tangent_circle;
mod title_block;
pub mod tool;
pub mod transform;

pub use arguments::ARGUMENTS;
use ludwig_sketchbook::tool::catalogue::{Control, Entry};
pub use region::{Analysis, analysis};

/// What the tools read of the style: the pen's.
const CONTROLS: &[Control] = &[Control::Size, Control::Opacity, Control::Dash, Control::Colour];

/// What the section hatch reads of the style: the pen's, and its outline.
const HATCH_CONTROLS: &[Control] =
    &[Control::Material, Control::Size, Control::Opacity, Control::Colour, Control::Outline];

/// Drafting catalogue entries for precise drawing and transforms, in the order they are offered.
pub static ENTRIES: [Entry; 69] = [
    tool::LINE_ENTRY,
    tool::POLYLINE_ENTRY,
    construction_line::ENTRY,
    circle::ENTRY,
    arc::ENTRY,
    ellipse::ENTRY,
    tool::SMOOTH_CURVE_ENTRY,
    straight_shapes::RECTANGLE_ENTRY,
    straight_shapes::POLYGON_ENTRY,
    cut::TRIM_ENTRY,
    cut::EXTEND_ENTRY,
    part::BREAK_ENTRY,
    join::ENTRY,
    part::EQUAL_PARTS_ENTRY,
    shapes::ENTRY,
    paper::CUT_PAPER_ENTRY,
    paper::SCISSORS_ENTRY,
    press::ENTRY,
    laser::ENTRY,
    lamp::NEON_ENTRY,
    lamp::LEDS_ENTRY,
    label::TYPEWRITER_ENTRY,
    corner::FILLET_ENTRY,
    corner::CHAMFER_ENTRY,
    offset::ENTRY,
    move_edge::ENTRY,
    stretch::ENTRY,
    region::BOUNDARY_ENTRY,
    region::AREA_ENTRY,
    operator::MOVE_ENTRY,
    operator::COPY_ENTRY,
    operator::ROTATE_ENTRY,
    operator::MIRROR_ENTRY,
    operator::SCALE_ENTRY,
    operator::ALIGN_ENTRY,
    array::ENTRY,
    section::ENTRY,
    dimension::ENTRY,
    pointed::LEADER_ENTRY,
    pointed::LEVEL_MARK_ENTRY,
    label::TEXT_ENTRY,
    figure::ENTRY,
    import::ENTRY,
    title_block::ENTRY,
    print_look::ENTRY,
    layers::ENTRY,
    kept_view::ENTRY,
    place_view::ENTRY,
    lay_out::ENTRY,
    part_list::ENTRY,
    block::MAKE_BLOCK_ENTRY,
    block::PLACE_BLOCK_ENTRY,
    block::TAKE_APART_ENTRY,
    family::NAMED_VALUE_ENTRY,
    family::BLOCK_TYPE_ENTRY,
    family::COPY_TYPE_ENTRY,
    section_line::SECTION_ENTRY,
    section_line::ELEVATION_ENTRY,
    floor_plan::ENTRY,
    extrude::ENTRY,
    revolve::ENTRY,
    combine::UNION_ENTRY,
    combine::SUBTRACT_ENTRY,
    combine::INTERSECT_ENTRY,
    split::ENTRY,
    finish::SHELL_ENTRY,
    finish::RIM_ENTRY,
    levels::ENTRY,
    describe::ENTRY,
];
