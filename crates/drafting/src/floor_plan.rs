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
use ludwig_book::model::{Anchor, Sheet};
use ludwig_book::placed::{Seen, is_outlines, seen_as};
use ludwig_book::section::{self, Shows};
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome, Tool};
use std::borrow::Cow;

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

/// The outlines of solids that lie level: in a book that was made by calls alone they are all the plan there is (2.65).
fn is_level(sheet: &Sheet) -> bool {
    is_outlines(sheet) && matches!(&sheet.head.anchor, Anchor::View { frame, .. } if frame.is_plan())
}

/// The plane that high over the drawing in hand; from a page, a section or an elevation over the plan that the first part is drawn on (V398). A
/// cut plan in hand could mean its own height or the floor's, so it is refused, and the words name the sheet to do it from.
fn plane(cx: &mut Cx, height: f64) -> Result<Frame, Cow<'static, str>> {
    let book = cx.book;
    let here = book.sheet(cx.sheet);
    let mut on = cx.sheet;
    if !here.is_some_and(|s| is_drawn(s) || is_level(s)) {
        let of = || book.parts.iter().filter(|p| !p.meta.deleted).map(|p| &p.def.of);
        let first = |fits: fn(&Sheet) -> bool| of().find(|id| book.sheet(id).is_some_and(fits));
        if of().next().is_none() {
            return Err(FLOOR_PLAN.no_part.into());
        }
        on = first(is_drawn).or_else(|| first(is_level)).ok_or(FLOOR_PLAN.not_a_figure)?;
        if here.and_then(seen_as) == Some(Seen::Plan) {
            let name = book.sheet(on).map_or("", |s| &s.head.name);
            return Err(format!("{}: {name}", FLOOR_PLAN.not_a_figure).into());
        }
    }
    let here = std::mem::replace(&mut cx.sheet, on);
    let under = ready(cx, &FLOOR_PLAN);
    cx.sheet = here;
    Ok(section::level(under?, height).ok_or(FLOOR_PLAN.no_plane)?)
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
        let frame = match height.ok_or(FLOOR_PLAN.no_plane.into()).and_then(|height| plane(cx, height)) {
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
