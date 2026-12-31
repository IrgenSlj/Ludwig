//! Construction line (F1): a point and a direction make a line without end, or one from the point on, to snap to and to measure
//! from. It is on no page, view or print.

use crate::CONTROLS;
use crate::Command;
use crate::fields;
use crate::refs::Ref;
use crate::refs::curves;
use crate::steps::{Found, Heard, Steps, Takes, hand, shown};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{Body, Construction, Place};
use ludwig_book::paint;
use ludwig_math::angle;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome, Status, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "An endless line to snap to; never prints.",
    Entry::tool(&ludwig::CONSTRUCTION_LINE, tool, Call::new(call, r#"{"from":[0,3000],"degrees":0}"#))
        .controls(CONTROLS),
    &[
        fields::FROM,
        fields::TO,
        fields::DEGREES,
        ("one_way", r#"{"type":"boolean","description":"From its point on, not both ways."}"#),
    ],
);

const NO_LINE: &str = "a construction line needs two points apart";

fn add(cx: &mut Cx, line: Construction) -> Edit {
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    let body = Body::Construction(line);
    Edit::Add { sheet: cx.sheet.clone(), id, pen: cx.style.pen, layer: cx.layer.clone(), body }
}

/// `{"from": ref, "to": ref | "degrees": number, "one_way": bool}`: through `from`, to `to` or at `degrees` from x.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let f = Fields::of(args).map_err(|e| e.to_string())?;
    let sheet = curves(cx);
    let find = |key: &str, at: Ref| {
        crate::refs::place(cx, &sheet, &at).ok_or(format!("{key} does not resolve on the sheet's curves"))
    };
    let from = find("from", f.req("from").map_err(|e| e.to_string())?)?;
    let to = f.opt::<Ref>("to").map_err(|e| e.to_string())?;
    let degrees = f.opt::<f64>("degrees").map_err(|e| e.to_string())?;
    let one_way = f.or("one_way", false).map_err(|e| e.to_string())?;
    let to = match (to, degrees) {
        (Some(to), None) => find("to", to)?,
        (None, Some(deg)) => from + angle::direction(deg).ok_or("degrees must be finite")?.vec(),
        _ => return Err("give to, or degrees".into()),
    };
    Ok(vec![add(cx, Construction::through(from, to, !one_way).ok_or(NO_LINE)?)])
}

/// Two picks; Tab changes between both ways and from the first pick on.
#[derive(Default)]
struct Liner {
    from: Option<Point2>,
    one_way: bool,
}

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(Liner::default())
}

impl Liner {
    fn keep(&mut self, line: Option<Construction>, cx: &mut Cx) -> Outcome {
        let Some(line) = line else { return Outcome::refusal(NO_LINE) };
        self.from = None;
        Outcome::commit(vec![add(cx, line)])
    }
}

impl Steps for Liner {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(self.from)
    }

    fn step(&mut self, found: Found, take: bool, cx: &mut Cx) -> Outcome {
        let line = self.from.map(|from| Construction::through(from, found.at, !self.one_way));
        match line {
            Some(line) if take => return self.keep(line, cx),
            None if take => self.from = Some(found.at),
            _ => {}
        }
        let line = line.flatten().map(|c| paint::construction(&c, cx.style.pen, &Place::IDENTITY));
        shown(found.mark, line)
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Cycle => {
                self.one_way = !self.one_way;
                Heard::Again
            }
            Act::Measure(degrees) if let Some(from) = self.from => {
                let to = angle::direction(*degrees).map(|along| from + along.vec());
                let line = to.and_then(|to| Construction::through(from, to, !self.one_way));
                Heard::Done(self.keep(line, cx))
            }
            _ => Heard::Not,
        }
    }

    fn forget(&mut self) {
        self.from = None;
    }

    fn begun(&self) -> bool {
        self.from.is_some()
    }

    fn status(&self) -> Status {
        Status { choice: Some([usize::from(self.one_way), 2]), ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let wants = match (self.one_way, self.begun()) {
            (true, false) => "Pick where it starts, then its direction · Tab for both ways",
            (false, false) => "Pick a point, then the direction · Tab for one way",
            (true, true) => "Pick its direction, or type the angle · Tab for both ways",
            (false, true) => "Pick its direction, or type the angle · Tab for one way",
        };
        let step = if self.begun() { Step::Bare("Angle") } else { Step::default() };
        Talk::new(wants).step(step).is(&["one_way"], "One way", self.one_way)
    }
}
