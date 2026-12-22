//! Section by pick and by call (PLAN S1b): a line on a figure becomes a figure of its own, the parts cut upright along the
//! line. The line only names the plane; the host's engine cuts, in the same step and after every change of the parts
//! (decision "A section is a figure the engine fills").

use crate::block::{named, pick};
use crate::call::curves;
use crate::refs::{Ref, TOL};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{Anchor, SheetId, SheetKind};
use ludwig_book::paint::{Geom, Part};
use ludwig_book::{placed, section};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::{Cx, Draft, Event, GUIDE, Outcome, Status, Tool};

const NOT_A_FIGURE: &str = "a section is cut along a line of a figure, a sheet drawn in model mm";
const NO_PART: &str = "the book has no part to cut yet: Extrude makes one";
const NO_LINE: &str = "a section needs two points apart";
/// How long the arrows at the line's ends are, screen px.
const ARROW_PX: f64 = 18.0;

/// The plane of the figure in hand, when there is something to cut.
fn ready<'a>(cx: &Cx<'a>) -> Result<&'a Frame, &'static str> {
    let sheet = cx.book.sheet(cx.sheet).filter(|s| placed::is_figure(s)).ok_or(NOT_A_FIGURE)?;
    let Anchor::View { frame, .. } = &sheet.head.anchor else { return Err(NOT_A_FIGURE) };
    if cx.book.parts.iter().all(|p| p.meta.deleted) { Err(NO_PART) } else { Ok(frame) }
}

fn make(cx: &mut Cx, from: Point2, to: Point2, name: Option<String>) -> Result<Vec<Edit>, String> {
    let frame = section::upright(ready(cx)?, from, to).ok_or(NO_LINE)?;
    let name = named(cx, "Section", name)?;
    let id = SheetId(format!("sheet-{}", cx.ids.item(None).0));
    let anchor = section::anchor(&id, frame);
    let add = Edit::AddSheet { id: id.clone(), name, kind: SheetKind::Paper, anchor };
    // Under all others: a book opens on the topmost sheet.
    Ok(vec![add, Edit::MoveSheet { sheet: id, above: None }])
}

/// `{"from": ref, "to": ref, "name": text}`: the parts cut upright along the line, seen from its right as it runs.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let f = Fields::of(args).map_err(|e| e.to_string())?;
    let end = |key: &str| {
        let at: Ref = f.req(key).map_err(|e| e.to_string())?;
        curves(cx).resolve(&at, TOL).ok_or(format!("{key} does not resolve on the sheet's curves"))
    };
    let (from, to) = (end("from")?, end("to")?);
    let name = f.opt::<String>("name").map_err(|e| e.to_string())?;
    make(cx, from, to, name)
}

/// Two picks give the line, a third the side that is looked at.
#[derive(Default)]
struct Cutter(Vec<Point2>);

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::new(Cutter::default())
}

/// The line as it runs with `side` on its left.
fn seen([a, b]: [Point2; 2], side: Point2) -> [Point2; 2] {
    if (b - a).cross(side - a) < 0.0 { [b, a] } else { [a, b] }
}

/// The line, with an arrow at each end to the side that is looked at.
fn shown([a, b]: [Point2; 2], looked: bool, units_per_px: f64) -> Part {
    let along = b - a;
    let long = along.length();
    let mut segs = vec![[a, b]];
    if looked && long > 0.0 {
        let u = along * (ARROW_PX * units_per_px / long);
        let left = u.perp();
        for end in [a, b] {
            let tip = end + left;
            segs.extend([[end, tip], [tip, tip - (left + u) * 0.3], [tip, tip - (left - u) * 0.3]]);
        }
    }
    Part { geom: Geom::Lines { segs, width: 1.5 * units_per_px }, colour: GUIDE }
}

impl Cutter {
    fn hover(&self, at: Point2, cx: &mut Cx) -> Outcome {
        Outcome::draft(match self.0[..] {
            [a, b] => Draft { parts: vec![shown(seen([a, b], at), true, cx.units_per_px)], hidden: Vec::new() },
            _ => {
                let (at, mut draft) = pick(at, self.0.first().copied(), cx);
                draft.parts.extend(self.0.first().map(|a| shown([*a, at], false, cx.units_per_px)));
                draft
            }
        })
    }

    fn choose(&mut self, at: Point2, cx: &mut Cx) -> Outcome {
        if let [a, b] = self.0[..] {
            let [from, to] = seen([a, b], at);
            self.0.clear();
            return make(cx, from, to, None).map_or_else(|_| Outcome::refusal(NO_LINE), Outcome::done);
        }
        // What would refuse the third pick refuses the first.
        if let Err(why) = ready(cx) {
            return Outcome::refusal(why);
        }
        let (at, _) = pick(at, self.0.first().copied(), cx);
        if self.0.first().is_some_and(|a| a.distance(at) <= TOL.mm()) {
            return Outcome::refusal(NO_LINE);
        }
        self.0.push(at);
        self.hover(at, cx)
    }
}

impl Tool for Cutter {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::Hover { p } | Event::Move { p } => self.hover(p.at, cx),
            Event::End { p, .. } => self.choose(p.at, cx),
            Event::Cancel => {
                self.0.clear();
                Outcome::clear()
            }
            _ => Outcome::default(),
        }
    }

    /// How many of the three picks are made.
    fn status(&self) -> Status {
        Status { choice: (!self.0.is_empty()).then_some([self.0.len(), 3]), ..Status::default() }
    }

    fn aided(&self) -> bool {
        false
    }
}
