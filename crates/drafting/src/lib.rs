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
use ludwig_book::layer;
use ludwig_ops::table::{ludwig, shared};
use ludwig_sketchbook::tool::Tool;
use ludwig_sketchbook::tool::catalogue::{Call, Control, Entry, Kind, Plug};
pub use region::{Analysis, analysis};
use tool::{Drafter, Shape};

/// What the tools read of the style: the pen's.
const CONTROLS: &[Control] = &[Control::Size, Control::Opacity, Control::Dash, Control::Colour];

/// What the section hatch reads of the style: the pen's, and its outline.
const HATCH_CONTROLS: &[Control] =
    &[Control::Material, Control::Size, Control::Opacity, Control::Colour, Control::Outline];

fn line() -> Box<dyn Tool> {
    Box::new(Drafter::new(Shape::Line))
}

fn smooth_curve() -> Box<dyn Tool> {
    Box::new(Drafter::new(Shape::Smooth))
}

fn polyline() -> Box<dyn Tool> {
    Box::new(Drafter::new(Shape::Polyline))
}

/// Drafting catalogue entries for precise drawing and transforms.
pub static ENTRIES: [Entry; 69] = [
    Entry {
        id: "line",
        cmd: &shared::LINE,
        name: "Line",
        kind: Kind::Plug(Plug {
            id: "exact_line",
            make: line,
            controls: CONTROLS,
            makes: None,
            call: Some(Call::new(call::line, r#"{"refs":[[0,0],[3000,0]]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "polyline",
        cmd: &ludwig::POLYLINE,
        name: "Polyline",
        kind: Kind::Plug(Plug {
            id: "exact_polyline",
            make: polyline,
            controls: CONTROLS,
            makes: None,
            call: Some(Call::new(call::polyline, r#"{"refs":[[0,0],[4000,0],[4000,3000],[0,3000]],"closed":true}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "construction_line",
        cmd: &ludwig::CONSTRUCTION_LINE,
        name: "Construction line",
        kind: Kind::Plug(Plug {
            id: "exact_construction_line",
            make: construction_line::tool,
            controls: CONTROLS,
            makes: None,
            call: Some(Call::new(construction_line::call, r#"{"from":[0,3000],"degrees":0}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "circle",
        cmd: &ludwig::CIRCLE,
        name: "Circle",
        kind: Kind::Plug(Plug {
            id: "exact_circle",
            make: circle::tool,
            controls: CONTROLS,
            makes: None,
            call: Some(Call::new(circle::call, r#"{"center":[0,0],"radius":500}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "arc",
        cmd: &ludwig::ARC,
        name: "Arc",
        kind: Kind::Plug(Plug {
            id: "exact_arc",
            make: arc::tool,
            controls: CONTROLS,
            makes: None,
            call: Some(Call::new(arc::call, r#"{"through":[[0,0],[500,500],[1000,0]]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "ellipse",
        cmd: &ludwig::ELLIPSE,
        name: "Ellipse",
        kind: Kind::Plug(Plug {
            id: "exact_ellipse",
            make: ellipse::tool,
            controls: CONTROLS,
            makes: None,
            call: Some(Call::new(ellipse::call, r#"{"center":[0,0],"axis_ends":[[800,0]],"half_width":500}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "smooth_curve",
        cmd: &ludwig::SMOOTH_CURVE,
        name: "Smooth curve",
        kind: Kind::Plug(Plug {
            id: "exact_smooth_curve",
            make: smooth_curve,
            controls: CONTROLS,
            makes: None,
            call: Some(Call::new(call::smooth_curve, r#"{"refs":[[0,0],[1000,600],[2500,0],[4000,800]]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "rectangle",
        cmd: &ludwig::RECTANGLE,
        name: "Rectangle",
        kind: Kind::Plug(Plug {
            id: "exact_rectangle",
            make: straight_shapes::rectangle_tool,
            controls: CONTROLS,
            makes: None,
            call: Some(Call::new(straight_shapes::rectangle_call, r#"{"corners":[[0,0],[4000,3000]]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "polygon",
        cmd: &ludwig::POLYGON,
        name: "Polygon",
        kind: Kind::Plug(Plug {
            id: "exact_polygon",
            make: straight_shapes::polygon_tool,
            controls: CONTROLS,
            makes: None,
            call: Some(Call::new(straight_shapes::polygon_call, r#"{"sides":6,"vertex":[[0,0],[500,0]]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "trim",
        cmd: &ludwig::TRIM,
        name: "Trim",
        kind: Kind::Plug(Plug {
            id: "exact_trim",
            make: cut::trim_tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(cut::trim_call, r#"{"pick":{"curve":{"item":"wall"},"near":[250,0]}}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "extend",
        cmd: &ludwig::EXTEND,
        name: "Extend",
        kind: Kind::Plug(Plug {
            id: "exact_extend",
            make: cut::extend_tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(
                cut::extend_call,
                r#"{"pick":{"curve":{"item":"wall"},"near":[250,0]},"boundaries":[{"item":"stop"}]}"#,
            )),
        }),
        medium: None,
    },
    Entry {
        id: "break",
        cmd: &ludwig::BREAK,
        name: "Break",
        kind: Kind::Plug(Plug {
            id: "exact_break",
            make: part::break_tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(part::break_call, r#"{"item":"wall","at":{"on":"middle","curve":{"item":"wall"}}}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "join",
        cmd: &ludwig::JOIN,
        name: "Join",
        kind: Kind::Plug(Plug {
            id: "exact_join",
            make: join::tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(join::call, r#"{"items":["wall","next"]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "equal_parts",
        cmd: &ludwig::EQUAL_PARTS,
        name: "Equal parts",
        kind: Kind::Plug(Plug {
            id: "exact_equal_parts",
            make: part::parts_tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(part::parts_call, r#"{"item":"wall","count":4}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "combine",
        cmd: &ludwig::COMBINE,
        name: "Combine",
        kind: Kind::Plug(Plug {
            id: "exact_combine",
            make: shapes::tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(shapes::call, r#"{"items":["room","bay"],"how":"union"}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "cut_paper",
        cmd: &ludwig::CUT_PAPER,
        name: "Cut paper",
        kind: Kind::Plug(Plug {
            id: "cut_paper",
            make: paper::cut_tool,
            controls: &[Control::Craft],
            makes: Some(layer::Kind::Hatch),
            call: Some(Call::new(paper::cut_call, r#"{"refs":[[0,0],[4000,0],[4000,3000]],"paper":"kraft"}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "scissors",
        cmd: &ludwig::SCISSORS,
        name: "Scissors",
        kind: Kind::Plug(Plug {
            id: "scissors",
            make: paper::scissors_tool,
            controls: &[],
            makes: Some(layer::Kind::Hatch),
            call: Some(Call::new(paper::scissors_call, r#"{"refs":[[2000,-100],[2000,3100]]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "screen_print",
        cmd: &ludwig::SCREEN_PRINT,
        name: "Screen print",
        kind: Kind::Plug(Plug {
            id: "screen_print",
            make: press::tool,
            controls: &[Control::Colour, Control::Opacity],
            makes: Some(layer::Kind::Hatch),
            call: Some(Call::new(
                press::call,
                r##"{"refs":[[0,0],[1200,0],[1200,800]],"tone":[[0,0],[1200,800]],"colour":"#2f62ab"}"##,
            )),
        }),
        medium: None,
    },
    Entry {
        id: "laser",
        cmd: &ludwig::LASER,
        name: "Laser",
        kind: Kind::Plug(Plug {
            id: "laser",
            make: laser::tool,
            controls: &[Control::Size],
            makes: None,
            call: Some(Call::new(laser::call, r#"{"refs":[[0,0],[1000,600],[2500,0]],"job":"score"}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "neon",
        cmd: &ludwig::NEON,
        name: "Neon",
        kind: Kind::Plug(Plug {
            id: "neon",
            make: lamp::neon_tool,
            controls: &[Control::Glow],
            makes: None,
            call: Some(Call::new(lamp::neon_call, r#"{"refs":[[0,0],[1000,600],[2500,0]],"glow":"pink"}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "leds",
        cmd: &ludwig::LEDS,
        name: "LEDs",
        kind: Kind::Plug(Plug {
            id: "leds",
            make: lamp::leds_tool,
            controls: &[Control::Glow],
            makes: None,
            call: Some(Call::new(lamp::leds_call, r#"{"item":"wall","glow":"warm_white"}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "typewriter",
        cmd: &ludwig::TYPEWRITER,
        name: "Typewriter",
        kind: Kind::Typed(Call::new(label::typed_call, r#"{"text":"Dear all,\nthe oak is in.","start":[20,250]}"#)),
        medium: None,
    },
    Entry {
        id: "fillet",
        cmd: &ludwig::FILLET,
        name: "Fillet",
        kind: Kind::Plug(Plug {
            id: "exact_fillet",
            make: corner::fillet_tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(
                corner::fillet_call,
                r#"{"picks":[{"curve":{"item":"wall"},"near":[15,0]},{"curve":{"item":"beam"},"near":[-13,20]}],"radius":10}"#,
            )),
        }),
        medium: None,
    },
    Entry {
        id: "chamfer",
        cmd: &ludwig::CHAMFER,
        name: "Chamfer",
        kind: Kind::Plug(Plug {
            id: "exact_chamfer",
            make: corner::chamfer_tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(
                corner::chamfer_call,
                r#"{"picks":[{"curve":{"item":"wall"},"near":[15,0]},{"curve":{"item":"beam"},"near":[-13,20]}],"setbacks":[8,12]}"#,
            )),
        }),
        medium: None,
    },
    Entry {
        id: "offset",
        cmd: &ludwig::OFFSET,
        name: "Offset",
        kind: Kind::Plug(Plug {
            id: "exact_offset",
            make: offset::tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(offset::call, r#"{"item":"wall","side":"left","distance":100}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "move_edge",
        cmd: &ludwig::MOVE_EDGE,
        name: "Move edge",
        kind: Kind::Plug(Plug {
            id: "exact_move_edge",
            make: move_edge::tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(
                move_edge::call,
                r#"{"edges":[{"item":"room","span":1},{"item":"room","span":3}],"by":10}"#,
            )),
        }),
        medium: None,
    },
    Entry {
        id: "stretch",
        cmd: &ludwig::STRETCH,
        name: "Stretch",
        kind: Kind::Plug(Plug {
            id: "exact_stretch",
            make: stretch::tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(stretch::call, r#"{"corners":[[55,35],[65,65]],"base":[60,40],"target":[70,40]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "boundary",
        cmd: &ludwig::BOUNDARY,
        name: "Boundary",
        kind: Kind::Plug(Plug {
            id: "exact_boundary",
            make: region::boundary_tool,
            controls: CONTROLS,
            makes: None,
            call: Some(Call::new(region::boundary_call, r#"{"at":[50,50]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "area",
        cmd: &ludwig::AREA,
        name: "Area",
        kind: Kind::Plug(Plug {
            id: "exact_area",
            make: region::area_tool,
            controls: CONTROLS,
            makes: None,
            call: Some(Call::read(region::area_read, r#"{"at":[50,50]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "move",
        cmd: &ludwig::MOVE,
        name: "Move",
        kind: Kind::Plug(Plug {
            id: "exact_move",
            make: operator::move_tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(call::move_items, r#"{"items":["wall"],"base":[0,0],"target":[1000,0]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "copy",
        cmd: &ludwig::COPY,
        name: "Copy",
        kind: Kind::Plug(Plug {
            id: "exact_copy",
            make: operator::copy_tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(call::copy_items, r#"{"items":["wall"],"base":[0,0],"target":[0,1000]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "rotate",
        cmd: &ludwig::ROTATE,
        name: "Rotate",
        kind: Kind::Plug(Plug {
            id: "exact_rotate",
            make: operator::rotate_tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(call::rotate_items, r#"{"items":["wall"],"base":[0,0],"degrees":90}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "mirror",
        cmd: &ludwig::MIRROR,
        name: "Mirror",
        kind: Kind::Plug(Plug {
            id: "exact_mirror",
            make: operator::mirror_tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(call::mirror_items, r#"{"items":["wall"],"base":[0,0],"target":[0,1000]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "scale",
        cmd: &ludwig::SCALE,
        name: "Scale",
        kind: Kind::Plug(Plug {
            id: "exact_scale",
            make: operator::scale_tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(call::scale_items, r#"{"items":["wall"],"base":[0,0],"factor":2}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "align",
        cmd: &ludwig::ALIGN,
        name: "Align",
        kind: Kind::Plug(Plug {
            id: "exact_align",
            make: operator::align_tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(
                call::align_items,
                r#"{"items":["wall"],"points":[[0,0],[100,0]],"onto":[[0,50],[0,150]]}"#,
            )),
        }),
        medium: None,
    },
    Entry {
        id: "array",
        cmd: &ludwig::ARRAY,
        name: "Array",
        kind: Kind::Plug(Plug {
            id: "exact_array",
            make: array::tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(array::call, r#"{"items":["wall"],"columns":4,"rows":3,"spacing":[1200,900]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "hatch",
        cmd: &shared::HATCH,
        name: "Hatch",
        kind: Kind::Plug(Plug {
            id: "section_hatch",
            make: section::hatch_tool,
            controls: HATCH_CONTROLS,
            makes: Some(layer::Kind::Hatch),
            call: Some(Call::new(section::hatch_call, r#"{"at":[50,50],"material":"LW-CONCRETE"}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "dimension",
        cmd: &shared::DIMENSION,
        name: "Dimension",
        kind: Kind::Plug(Plug {
            id: "exact_dimension",
            make: dimension::tool,
            controls: CONTROLS,
            makes: Some(layer::Kind::Dimension),
            call: Some(Call::new(
                dimension::call,
                r#"{"a":{"on":"end","curve":{"item":"wall"},"t":0},"b":{"on":"end","curve":{"item":"wall"},"t":1},"line":{"on":"end","curve":{"item":"beam"},"t":0},"along":0,"text":"3000"}"#,
            )),
        }),
        medium: None,
    },
    Entry {
        id: "leader",
        cmd: &ludwig::LEADER,
        name: "Leader",
        kind: Kind::Plug(Plug {
            id: "exact_leader",
            make: pointed::leader_tool,
            controls: CONTROLS,
            makes: Some(layer::Kind::Dimension),
            call: Some(Call::new(
                pointed::leader_call,
                r#"{"a":{"on":"end","curve":{"item":"wall"},"t":0},"at":[-300,400],"text":"Oak, oiled"}"#,
            )),
        }),
        medium: None,
    },
    Entry {
        id: "level_mark",
        cmd: &ludwig::LEVEL_MARK,
        name: "Level mark",
        kind: Kind::Plug(Plug {
            id: "exact_level_mark",
            make: pointed::level_tool,
            controls: CONTROLS,
            makes: Some(layer::Kind::Dimension),
            call: Some(Call::new(
                pointed::level_call,
                r#"{"a":{"on":"end","curve":{"item":"beam"},"t":1},"at":[-300,0],"text":"+2.700"}"#,
            )),
        }),
        medium: None,
    },
    Entry {
        id: "text",
        cmd: &shared::TEXT,
        name: "Text",
        kind: Kind::Label(Call::new(label::call, r#"{"text":"Living room\n24.5 m²","middle":[105,150],"height":3.5}"#)),
        medium: None,
    },
    Entry {
        id: "new_figure",
        cmd: &ludwig::NEW_FIGURE,
        name: "New figure",
        kind: Kind::Instant(Call::new(figure::call, r#"{"name":"Frame"}"#)),
        medium: None,
    },
    Entry {
        id: "import_dxf",
        cmd: &ludwig::IMPORT_DXF,
        name: "Import DXF",
        kind: Kind::Instant(Call::new(
            import::call,
            r#"{"name":"Site","unit":"m","dxf":"0\nSECTION\n2\nENTITIES\n0\nLINE\n10\n0\n20\n0\n11\n3\n21\n0\n0\nENDSEC\n0\nEOF\n"}"#,
        )),
        medium: None,
    },
    Entry {
        id: "title_block",
        cmd: &ludwig::TITLE_BLOCK,
        name: "Title block",
        kind: Kind::Instant(Call::new(title_block::call, r#"{"project":"House","number":"A-101","revision":"B"}"#)),
        medium: None,
    },
    Entry {
        id: "print_look",
        cmd: &ludwig::PRINT_LOOK,
        name: "Print look",
        kind: Kind::Instant(Call::new(
            print_look::call,
            r##"{"look":"Fire plan","rest":"black","but":[{"kind":"structure","colour":"#c02020"}]}"##,
        )),
        medium: None,
    },
    Entry {
        id: "layer",
        cmd: &ludwig::LAYER,
        name: "Layer",
        kind: Kind::Instant(Call::new(layers::call, r#"{"layer":"Walls","kind":"wall","weight":50}"#)),
        medium: None,
    },
    Entry {
        id: "view",
        cmd: &ludwig::VIEW,
        name: "View",
        kind: Kind::Instant(Call::new(
            kept_view::call,
            r#"{"kept":"From the street","stand":{"middle":[3000,2000,1600],"turn":240,"tilt":0,"height":9000,"perspective":true}}"#,
        )),
        medium: None,
    },
    Entry {
        id: "place_view",
        cmd: &ludwig::PLACE_VIEW,
        name: "Place view",
        kind: Kind::Plug(Plug {
            id: "exact_place_view",
            make: place_view::tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(place_view::call, r#"{"figure":"plan","scale":50,"middle":[105,150]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "lay_out",
        cmd: &ludwig::LAY_OUT,
        name: "Lay out views",
        kind: Kind::Instant(Call::new(lay_out::call, r#"{"figures":["plan"],"scale":100}"#)),
        medium: None,
    },
    Entry {
        id: "part_list",
        cmd: &ludwig::PART_LIST,
        name: "List of parts",
        kind: Kind::Plug(Plug {
            id: "exact_part_list",
            make: part_list::tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(part_list::call, r#"{"role":"door","at":[20,280]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "make_block",
        cmd: &ludwig::MAKE_BLOCK,
        name: "Make block",
        kind: Kind::Plug(Plug {
            id: "exact_make_block",
            make: block::make_tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(block::make_call, r#"{"items":["frame","glass"],"base":[0,0],"name":"Window 1200"}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "place_block",
        cmd: &ludwig::PLACE_BLOCK,
        name: "Place block",
        kind: Kind::Plug(Plug {
            id: "exact_place_block",
            make: block::place_tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(
                block::place_call,
                r#"{"block":"Door 900","at":[1000,0],"degrees":90,"mirrored":true}"#,
            )),
        }),
        medium: None,
    },
    Entry {
        id: "take_apart",
        cmd: &ludwig::TAKE_APART,
        name: "Take apart",
        kind: Kind::Plug(Plug {
            id: "exact_take_apart",
            make: block::apart_tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(block::apart_call, r#"{"item":"door"}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "named_value",
        cmd: &ludwig::NAMED_VALUE,
        name: "Named value",
        kind: Kind::Plug(Plug {
            id: "exact_named_value",
            make: family::tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(
                family::value_call,
                r#"{"name":"width","across":[{"item":"frame","span":3},{"item":"frame","span":1}],"least":600,"most":1200}"#,
            )),
        }),
        medium: None,
    },
    Entry {
        id: "block_type",
        cmd: &ludwig::BLOCK_TYPE,
        name: "Block type",
        kind: Kind::Instant(Call::new(family::type_call, r#"{"type":"800","values":[{"name":"width","to":800}]}"#)),
        medium: None,
    },
    Entry {
        id: "copy_type",
        cmd: &ludwig::COPY_TYPE,
        name: "Copy type",
        kind: Kind::Instant(Call::new(family::copy_call, r#"{"items":["door"],"type":"800"}"#)),
        medium: None,
    },
    Entry {
        id: "section",
        cmd: &ludwig::SECTION,
        name: "Section",
        kind: Kind::Plug(Plug {
            id: "exact_section",
            make: section_line::tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(section_line::call, r#"{"from":[600,-100],"to":[600,1600],"name":"Section A"}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "elevation",
        cmd: &ludwig::ELEVATION,
        name: "Elevation",
        kind: Kind::Plug(Plug {
            id: "exact_elevation",
            make: section_line::elevation_tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(
                section_line::elevation_call,
                r#"{"from":[-100,-500],"to":[1300,-500],"name":"South"}"#,
            )),
        }),
        medium: None,
    },
    Entry {
        id: "floor_plan",
        cmd: &ludwig::FLOOR_PLAN,
        name: "Floor plan",
        kind: Kind::Plug(Plug {
            id: "exact_floor_plan",
            make: floor_plan::tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(floor_plan::call, r#"{"level":1000,"name":"Ground floor"}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "extrude",
        cmd: &ludwig::EXTRUDE,
        name: "Extrude",
        kind: Kind::Plug(Plug {
            id: "exact_extrude",
            make: extrude::tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(extrude::call, r#"{"outline":"room","depth":90}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "revolve",
        cmd: &ludwig::REVOLVE,
        name: "Revolve",
        kind: Kind::Plug(Plug {
            id: "exact_revolve",
            make: revolve::tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(revolve::call, r#"{"outline":"room","axis":{"item":"room"}}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "union",
        cmd: &ludwig::UNION,
        name: "Union",
        kind: Kind::Plug(Plug {
            id: "exact_union",
            make: combine::union,
            controls: &[],
            makes: None,
            call: Some(Call::new(combine::union_call, r#"{"part":"part","with":["other"]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "subtract",
        cmd: &ludwig::SUBTRACT,
        name: "Subtract",
        kind: Kind::Plug(Plug {
            id: "exact_subtract",
            make: combine::subtract,
            controls: &[],
            makes: None,
            call: Some(Call::new(combine::subtract_call, r#"{"part":"part","with":["other"]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "intersect",
        cmd: &ludwig::INTERSECT,
        name: "Intersect",
        kind: Kind::Plug(Plug {
            id: "exact_intersect",
            make: combine::intersect,
            controls: &[],
            makes: None,
            call: Some(Call::new(combine::intersect_call, r#"{"part":"part","with":["other"]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "split",
        cmd: &ludwig::SPLIT,
        name: "Split",
        kind: Kind::Plug(Plug {
            id: "exact_split",
            make: split::tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(split::call, r#"{"part":"part","by_line":"line"}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "shell",
        cmd: &ludwig::SHELL,
        name: "Shell",
        kind: Kind::Plug(Plug {
            id: "exact_shell",
            make: finish::shell_tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(finish::shell_call, r#"{"part":"part","thick":20,"open":["front"]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "rim",
        cmd: &ludwig::RIM,
        name: "Rim",
        kind: Kind::Plug(Plug {
            id: "exact_rim",
            make: finish::rim_tool,
            controls: &[],
            makes: None,
            call: Some(Call::new(finish::rim_call, r#"{"part":"part","face":"front","cut":5}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "level",
        cmd: &ludwig::LEVEL,
        name: "Level",
        kind: Kind::Instant(Call::new(levels::call, r#"{"name":"First floor","level":2800}"#)),
        medium: None,
    },
    Entry {
        id: "describe",
        cmd: &ludwig::DESCRIBE,
        name: "Describe",
        kind: Kind::Instant(Call::new(
            describe::call,
            r#"{"part":"part","role":"wall","material":"LW-CONCRETE","about":[{"name":"Fire rating","to":"EI 30"}]}"#,
        )),
        medium: None,
    },
];
