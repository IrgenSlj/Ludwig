//! Ludwig's 2D drafting tools in the sketchbook's session. Precise drawing and transform operators resolve
//! picks against the sheet's paths.
//!
//! The tools are plugged into the session's catalogue ([`ENTRIES`]); the sketchbook never names them. Each pick is a
//! [`refs::Ref`], and a program builds the same items from a typed list of them with no picks ([`refs::lines`],
//! [`refs::polyline`]), or calls the row with the list as JSON ([`call`]).

mod arc;
mod arguments;
pub mod call;
mod circle;
mod corner;
mod cut;
pub mod mark;
mod operator;
pub mod refs;
mod region;
mod section;
mod straight_shapes;
mod tangent_circle;
pub mod tool;
pub mod transform;

pub use arguments::ARGUMENTS;
use ludwig_ops::table::{ludwig, shared};
use ludwig_sketchbook::tool::Tool;
use ludwig_sketchbook::tool::catalogue::{Call, Control, Entry, Group, Kind, Plug};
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

fn polyline() -> Box<dyn Tool> {
    Box::new(Drafter::new(Shape::Polyline))
}

/// Drafting catalogue entries for precise drawing and transforms.
pub static ENTRIES: [Entry; 18] = [
    Entry {
        id: "line",
        cmd: &shared::LINE,
        group: Group::Sketch,
        name: "Line",
        kind: Kind::Plug(Plug {
            id: "exact_line",
            make: line,
            controls: CONTROLS,
            call: Some(Call::new(call::line, r#"{"refs":[[0,0],[3000,0]]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "polyline",
        cmd: &ludwig::POLYLINE,
        group: Group::Sketch,
        name: "Polyline",
        kind: Kind::Plug(Plug {
            id: "exact_polyline",
            make: polyline,
            controls: CONTROLS,
            call: Some(Call::new(call::polyline, r#"{"refs":[[0,0],[4000,0],[4000,3000],[0,3000]],"closed":true}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "circle",
        cmd: &ludwig::CIRCLE,
        group: Group::Sketch,
        name: "Circle",
        kind: Kind::Plug(Plug {
            id: "exact_circle",
            make: circle::tool,
            controls: CONTROLS,
            call: Some(Call::new(circle::call, r#"{"center":[0,0],"radius":500}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "arc",
        cmd: &ludwig::ARC,
        group: Group::Sketch,
        name: "Arc",
        kind: Kind::Plug(Plug {
            id: "exact_arc",
            make: arc::tool,
            controls: CONTROLS,
            call: Some(Call::new(arc::call, r#"{"through":[[0,0],[500,500],[1000,0]]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "rectangle",
        cmd: &ludwig::RECTANGLE,
        group: Group::Sketch,
        name: "Rectangle",
        kind: Kind::Plug(Plug {
            id: "exact_rectangle",
            make: straight_shapes::rectangle_tool,
            controls: CONTROLS,
            call: Some(Call::new(straight_shapes::rectangle_call, r#"{"corners":[[0,0],[4000,3000]]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "polygon",
        cmd: &ludwig::POLYGON,
        group: Group::Sketch,
        name: "Polygon",
        kind: Kind::Plug(Plug {
            id: "exact_polygon",
            make: straight_shapes::polygon_tool,
            controls: CONTROLS,
            call: Some(Call::new(straight_shapes::polygon_call, r#"{"sides":6,"vertex":[[0,0],[500,0]]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "trim",
        cmd: &ludwig::TRIM,
        group: Group::Sketch,
        name: "Trim",
        kind: Kind::Plug(Plug {
            id: "exact_trim",
            make: cut::trim_tool,
            controls: &[],
            call: Some(Call::new(cut::trim_call, r#"{"pick":{"curve":{"item":"wall"},"near":[250,0]}}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "extend",
        cmd: &ludwig::EXTEND,
        group: Group::Sketch,
        name: "Extend",
        kind: Kind::Plug(Plug {
            id: "exact_extend",
            make: cut::extend_tool,
            controls: &[],
            call: Some(Call::new(
                cut::extend_call,
                r#"{"pick":{"curve":{"item":"wall"},"near":[250,0]},"boundaries":[{"item":"stop"}]}"#,
            )),
        }),
        medium: None,
    },
    Entry {
        id: "fillet",
        cmd: &ludwig::FILLET,
        group: Group::Sketch,
        name: "Fillet",
        kind: Kind::Plug(Plug {
            id: "exact_fillet",
            make: corner::fillet_tool,
            controls: &[],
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
        group: Group::Sketch,
        name: "Chamfer",
        kind: Kind::Plug(Plug {
            id: "exact_chamfer",
            make: corner::chamfer_tool,
            controls: &[],
            call: Some(Call::new(
                corner::chamfer_call,
                r#"{"picks":[{"curve":{"item":"wall"},"near":[15,0]},{"curve":{"item":"beam"},"near":[-13,20]}],"setbacks":[8,12]}"#,
            )),
        }),
        medium: None,
    },
    Entry {
        id: "boundary",
        cmd: &ludwig::BOUNDARY,
        group: Group::Sketch,
        name: "Boundary",
        kind: Kind::Plug(Plug {
            id: "exact_boundary",
            make: region::boundary_tool,
            controls: CONTROLS,
            call: Some(Call::new(region::boundary_call, r#"{"at":[50,50]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "area",
        cmd: &ludwig::AREA,
        group: Group::Sketch,
        name: "Area",
        kind: Kind::Plug(Plug {
            id: "exact_area",
            make: region::area_tool,
            controls: CONTROLS,
            call: Some(Call::read(region::area_read, r#"{"at":[50,50]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "hatch",
        cmd: &shared::HATCH,
        group: Group::Hatch,
        name: "Hatch",
        kind: Kind::Plug(Plug {
            id: "section_hatch",
            make: section::hatch_tool,
            controls: HATCH_CONTROLS,
            call: Some(Call::new(section::hatch_call, r#"{"at":[50,50],"material":"LW-CONCRETE"}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "move",
        cmd: &ludwig::MOVE,
        group: Group::Sketch,
        name: "Move",
        kind: Kind::Plug(Plug {
            id: "exact_move",
            make: operator::move_tool,
            controls: &[],
            call: Some(Call::new(call::move_items, r#"{"items":["wall"],"base":[0,0],"target":[1000,0]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "copy",
        cmd: &ludwig::COPY,
        group: Group::Sketch,
        name: "Copy",
        kind: Kind::Plug(Plug {
            id: "exact_copy",
            make: operator::copy_tool,
            controls: &[],
            call: Some(Call::new(call::copy_items, r#"{"items":["wall"],"base":[0,0],"target":[0,1000]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "rotate",
        cmd: &ludwig::ROTATE,
        group: Group::Sketch,
        name: "Rotate",
        kind: Kind::Plug(Plug {
            id: "exact_rotate",
            make: operator::rotate_tool,
            controls: &[],
            call: Some(Call::new(call::rotate_items, r#"{"items":["wall"],"base":[0,0],"degrees":90}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "mirror",
        cmd: &ludwig::MIRROR,
        group: Group::Sketch,
        name: "Mirror",
        kind: Kind::Plug(Plug {
            id: "exact_mirror",
            make: operator::mirror_tool,
            controls: &[],
            call: Some(Call::new(call::mirror_items, r#"{"items":["wall"],"base":[0,0],"target":[0,1000]}"#)),
        }),
        medium: None,
    },
    Entry {
        id: "scale",
        cmd: &ludwig::SCALE,
        group: Group::Sketch,
        name: "Scale",
        kind: Kind::Plug(Plug {
            id: "exact_scale",
            make: operator::scale_tool,
            controls: &[],
            call: Some(Call::new(call::scale_items, r#"{"items":["wall"],"base":[0,0],"factor":2}"#)),
        }),
        medium: None,
    },
];
