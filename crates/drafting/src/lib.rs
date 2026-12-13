//! Ludwig's 2D drafting tools in the sketchbook's session: exact lines and polylines whose picks snap to the
//! sheet's paths and keep their constructions.
//!
//! The tools are plugged into the session's catalogue ([`ENTRIES`]); the sketchbook never names them. Each pick is a
//! [`refs::Ref`], and a program builds the same items from a typed list of them with no picks ([`refs::lines`],
//! [`refs::polyline`]), or calls the row with the list as JSON ([`call`]).

pub mod call;
pub mod mark;
pub mod refs;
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

/// The drafting tools as catalogue entries: line in place of the pad's, polyline beside it.
pub static ENTRIES: [Entry; 2] = [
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
];
