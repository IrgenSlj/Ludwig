//! Floor plan by hand and by call (X12): the parts cut level, at a height over the drawing in hand, and seen from above
//! as a figure of its own. The host's engine cuts it, in the same step and after every change of the parts, as it does a
//! section; the outlines that were drawn stay as they are (decision "A floor plan is cut from the solids").

use crate::Command;
use crate::fields;
use crate::section_line::{Kind, gone_to, make, ready};
use crate::steps::{Found, Heard, Steps, Takes, hand};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{self, Fields, Value};
use ludwig_book::model::Sheet;
use ludwig_book::placed::{Seen, seen_as};
use ludwig_book::section::{self, Shows};
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "Cuts the solids at a height: a plan that follows them.",
    Entry::tool(&ludwig::FLOOR_PLAN, tool, Call::new(call, r#"{"level":1000,"name":"Ground floor"}"#)),
    &[fields::LEVEL, fields::NAME],
);

/// How high over its floor a plan is cut until someone says otherwise, in mm: through the doors and most windows.
const USUAL: f64 = 1000.0;
static FLOOR_PLAN: Kind = Kind {
    name: "Floor plan",
    shows: Shows::new(Seen::Plan),
    not_a_figure: "a floor plan is cut over a plan, a sheet drawn in model mm: open the one the parts are drawn on",
    no_part: "the book has no part to cut yet: Extrude makes one",
    no_plane: "the height is a number of mm over the plan",
};

/// A plan that is drawn, or Top: a cut over a cut, or level over a section, is none that was meant.
fn is_drawn(sheet: &Sheet) -> bool {
    section::cuts(&sheet.head).is_none() && seen_as(sheet) == Some(Seen::Plan)
}

/// The plane that high over the drawing in hand.
fn plane(cx: &Cx, height: f64) -> Result<Frame, &'static str> {
    let on = ready(cx, &FLOOR_PLAN)?;
    if !cx.book.sheet(cx.sheet).is_some_and(is_drawn) {
        return Err(FLOOR_PLAN.not_a_figure);
    }
    section::level(on, height).ok_or(FLOOR_PLAN.no_plane)
}

/// The same for a hand, which asks for it from a page, a section or an elevation too (V398): there over the plan that the first part
/// is drawn on. A plan in hand says itself what the height is over, so a cut one is refused.
fn plane_by_hand(cx: &mut Cx, height: f64) -> Result<Frame, &'static str> {
    let book = cx.book;
    let plan = |id| book.sheet(id).filter(|s| is_drawn(s));
    if book.sheet(cx.sheet).and_then(seen_as) == Some(Seen::Plan) {
        return plane(cx, height);
    }
    let parts = book.parts.iter().filter(|p| !p.meta.deleted);
    let Some(on) = parts.map(|p| &p.def.of).find(|of| plan(of).is_some()) else { return plane(cx, height) };
    let here = std::mem::replace(&mut cx.sheet, on);
    let cut = plane(cx, height);
    cx.sheet = here;
    cut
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
    hand(FloorPlan(Some(USUAL)))
}

impl FloorPlan {
    fn done(&self, height: Option<f64>, cx: &mut Cx) -> Outcome {
        let frame = match height.ok_or(FLOOR_PLAN.no_plane).and_then(|height| plane_by_hand(cx, height)) {
            Ok(frame) => frame,
            Err(why) => return Outcome::refusal(why),
        };
        make(cx, &FLOOR_PLAN, frame, None).map_or_else(|_| Outcome::refusal(FLOOR_PLAN.no_plane), gone_to)
    }
}

impl Steps for FloorPlan {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Side
    }

    fn step(&mut self, _found: Found, take: bool, cx: &mut Cx) -> Outcome {
        if take { self.done(self.0, cx) } else { Outcome::default() }
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Text { text, .. } => {
                self.0 = json::from_str::<f64>(text).ok().filter(|n| n.is_finite());
                Heard::Done(Outcome::default())
            }
            Act::Measure(height) => Heard::Done(self.done(Some(*height), cx)),
            _ => Heard::Not,
        }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let talk = Talk::new("Click to cut the solids at this height").step(Step::Own("Height"));
        talk.number(&["level"], "Height", Number::length(self.0))
    }
}
