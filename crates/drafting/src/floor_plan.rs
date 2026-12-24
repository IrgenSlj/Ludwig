//! Floor plan by hand and by call (PLAN X12): the parts cut level, at a height over the drawing in hand, and seen from above
//! as a figure of its own. The host's engine cuts it, in the same step and after every change of the parts, as it does a
//! section; the outlines that were drawn stay as they are (decision "A floor plan is cut from the solids").

use crate::fields;
use crate::section_line::{Kind, make, ready};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{self, Fields, Value};
use ludwig_book::placed::{Seen, seen_as};
use ludwig_book::section::{self, Shows};
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Takes};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Event, Outcome, Tool};

/// The command as it is offered.
pub(crate) const ENTRY: Entry =
    Entry::tool(&ludwig::FLOOR_PLAN, tool, Call::new(call, r#"{"level":1000,"name":"Ground floor"}"#));

/// What a program writes to call `floor_plan`.
pub(crate) const TAKES: Takes = Takes { id: "floor_plan", fields: &[fields::LEVEL, fields::NAME] };

/// How high over its floor a plan is cut until someone says otherwise, in mm: through the doors and most windows.
const USUAL: f64 = 1000.0;
static FLOOR_PLAN: Kind = Kind {
    name: "Floor plan",
    shows: Shows::new(Seen::Plan),
    not_a_figure: "a floor plan is cut over a plan, a sheet drawn in model mm: open the one the parts are drawn on",
    no_part: "the book has no part to cut yet: Extrude makes one",
    no_plane: "the height is a number of mm over the plan",
};

/// The plane that high over the drawing in hand.
fn plane(cx: &Cx, height: f64) -> Result<Frame, &'static str> {
    let on = ready(cx, &FLOOR_PLAN)?;
    // A cut over a cut, or level over a section, is none that was meant.
    let sheet = cx.book.sheet(cx.sheet).filter(|s| !section::follows(s));
    if sheet.and_then(seen_as) != Some(Seen::Plan) {
        return Err(FLOOR_PLAN.not_a_figure);
    }
    section::level(on, height).ok_or(FLOOR_PLAN.no_plane)
}

/// `{"level": mm, "name": text}`: the parts cut that high over the figure's plane, 1000 when left out, and what is seen below.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let f = Fields::of(args).map_err(|e| e.to_string())?;
    let level = f.or("level", USUAL).map_err(|e| e.to_string())?;
    let name = f.opt::<String>("name").map_err(|e| e.to_string())?;
    let frame = plane(cx, level)?;
    make(cx, &FLOOR_PLAN, frame, name)
}

/// The height is there from the start: a click anywhere cuts at it, and a number typed cuts at that.
struct FloorPlan(Option<f64>);

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(FloorPlan(Some(USUAL)))
}

impl FloorPlan {
    fn done(&self, height: Option<f64>, cx: &mut Cx) -> Outcome {
        let frame = match height.ok_or(FLOOR_PLAN.no_plane).and_then(|height| plane(cx, height)) {
            Ok(frame) => frame,
            Err(why) => return Outcome::refusal(why),
        };
        make(cx, &FLOOR_PLAN, frame, None).map_or_else(|_| Outcome::refusal(FLOOR_PLAN.no_plane), Outcome::done)
    }
}

impl Tool for FloorPlan {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match ev {
            Event::End { .. } => self.done(self.0, cx),
            Event::Cancel => Outcome::clear(),
            _ => Outcome::default(),
        }
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        match act {
            Act::Text { text, .. } => {
                self.0 = json::from_str::<f64>(text).ok().filter(|n| n.is_finite());
                Outcome::default()
            }
            Act::Measure(height) => self.done(Some(*height), cx),
            _ => Outcome::default(),
        }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let talk = Talk::new("Click to cut the solids at this height").step(Step::Own("Height"));
        talk.number(&["level"], "Height", Number::length(self.0))
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
