//! Ludwig's 2D drafting tools in the sketchbook's session. Precise drawing and transform operators resolve
//! picks against the sheet's paths.
//!
//! The tools are plugged into the session's catalogue ([`ENTRIES`]); the sketchbook never names them. Each pick is a
//! [`refs::Ref`], and a program builds the same items from a typed list of them with no picks ([`refs::lines`],
//! [`refs::polyline`]), or calls the row with the list as JSON ([`call`]).

mod arc;
pub mod call;
mod circle;
pub mod mark;
mod operator;
pub mod refs;
mod tangent_circle;
pub mod tool;
pub mod transform;

use ludwig_ops::table::{ludwig, shared};
use ludwig_sketchbook::tool::Tool;
use ludwig_sketchbook::tool::catalogue::{Control, Entry, Group, Kind, Plug};
use tool::{Drafter, Shape};

/// What the tools read of the style: the pen's.
const CONTROLS: &[Control] = &[Control::Size, Control::Opacity, Control::Dash, Control::Colour];

fn line() -> Box<dyn Tool> {
    Box::new(Drafter::new(Shape::Line))
}

fn polyline() -> Box<dyn Tool> {
    Box::new(Drafter::new(Shape::Polyline))
}

/// Drafting catalogue entries for precise drawing and transforms.
pub static ENTRIES: [Entry; 9] = [
    Entry {
        id: "line",
        cmd: &shared::LINE,
        group: Group::Sketch,
        name: "Line",
        kind: Kind::Plug(Plug { id: "exact_line", make: line, controls: CONTROLS, call: Some(call::line) }),
        medium: None,
    },
    Entry {
        id: "polyline",
        cmd: &ludwig::POLYLINE,
        group: Group::Sketch,
        name: "Polyline",
        kind: Kind::Plug(Plug { id: "exact_polyline", make: polyline, controls: CONTROLS, call: Some(call::polyline) }),
        medium: None,
    },
    Entry {
        id: "circle",
        cmd: &ludwig::CIRCLE,
        group: Group::Sketch,
        name: "Circle",
        kind: Kind::Plug(Plug { id: "exact_circle", make: circle::tool, controls: CONTROLS, call: Some(circle::call) }),
        medium: None,
    },
    Entry {
        id: "arc",
        cmd: &ludwig::ARC,
        group: Group::Sketch,
        name: "Arc",
        kind: Kind::Plug(Plug { id: "exact_arc", make: arc::tool, controls: CONTROLS, call: Some(arc::call) }),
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
            call: Some(call::move_items),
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
            call: Some(call::copy_items),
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
            call: Some(call::rotate_items),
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
            call: Some(call::mirror_items),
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
            call: Some(call::scale_items),
        }),
        medium: None,
    },
];
