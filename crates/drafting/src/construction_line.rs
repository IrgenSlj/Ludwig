//! Construction line (F1): a point and a direction make a line without end, or one from the point on, to snap to and to measure
//! from. It is on no page, view or print.

use crate::CONTROLS;
use crate::Command;
use crate::call::curves;
use crate::fields;
use crate::refs::{Ref, TOL};
use crate::tool::{picked, target};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{Body, Construction, Place};
use ludwig_book::paint;
use ludwig_math::angle;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "A line without end, to snap to and measure from; it never prints.",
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
    let find =
        |key: &str, at: Ref| sheet.resolve(&at, TOL).ok_or(format!("{key} does not resolve on the sheet's curves"));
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
    hover: Option<Point2>,
}

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(Liner::default())
}

impl Liner {
    fn choose(&mut self, at: Point2, keep: bool, cx: &mut Cx) -> Outcome {
        let (curves, hit) = target(at, cx, self.from, &[]);
        let (at, _) = picked(at, &curves, hit.as_ref());
        let line = self.from.map(|from| Construction::through(from, at, !self.one_way));
        match line {
            None if keep => self.from = Some(at),
            Some(None) if keep => return Outcome::refusal(NO_LINE),
            Some(Some(line)) if keep => {
                self.from = None;
                return Outcome::commit(vec![add(cx, line)]);
            }
            _ => {}
        }
        let mut parts: Vec<_> =
            line.flatten().iter().map(|c| paint::construction(c, cx.style.pen, &Place::IDENTITY)).collect();
        parts.extend(hit.map(|s| crate::mark::mark(&s, cx.units_per_px)));
        Outcome::draft(Draft { parts, hidden: Vec::new() })
    }
}

impl Tool for Liner {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::End { p, .. } => self.choose(p.at, true, cx),
            Event::Move { p } | Event::Hover { p } => {
                self.hover = Some(p.at);
                self.choose(p.at, false, cx)
            }
            Event::Cancel => self.abort(),
            _ => Outcome::default(),
        }
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        match act {
            Act::Cycle => {
                self.one_way = !self.one_way;
                self.hover.map_or_else(Outcome::default, |at| self.choose(at, false, cx))
            }
            Act::Measure(degrees) if let Some(from) = self.from => {
                let to = angle::direction(*degrees).map(|along| from + along.vec());
                match to.and_then(|to| Construction::through(from, to, !self.one_way)) {
                    Some(line) => {
                        self.from = None;
                        Outcome::commit(vec![add(cx, line)])
                    }
                    None => Outcome::refusal(NO_LINE),
                }
            }
            _ => Outcome::default(),
        }
    }

    fn status(&self) -> Status {
        Status { choice: Some([usize::from(self.one_way), 2]), ..Status::default() }
    }

    fn finish(&mut self, _cx: &mut Cx) -> Outcome {
        self.abort()
    }

    fn abort(&mut self) -> Outcome {
        (self.from, self.hover) = (None, None);
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        self.from.is_some()
    }

    fn talk(&self, _at: &Where) -> Talk {
        let wants = match self.one_way {
            true => "Pick where it starts, then its direction · Tab for both ways",
            false => "Pick a point, then the direction · Tab for one way",
        };
        let step = if self.busy() { Step::Own("Angle") } else { Step::default() };
        Talk::new(wants).step(step).is(&["one_way"], "One way", self.one_way)
    }

    fn latching(&self) -> bool {
        false
    }

    /// The tool snaps on its own; the pad's aids would move the point first.
    fn aided(&self) -> bool {
        false
    }
}
