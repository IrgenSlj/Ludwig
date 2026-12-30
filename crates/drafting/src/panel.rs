//! Panel by its corners in the model and a thickness (1.5): a pane of a glazed roof, a sheet that slopes. It is a usual solid
//! that goes up from its outline by a depth; the outline lies on the sheet of outlines that no drawing shows, and the solid
//! stands where the corners are. Corners that lie in no plane are told, with how far off the farthest is.

use crate::extrude::{self, IN_3D, NO_FIGURE, figure, on_figure, stood};
use crate::refs::TOL;
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, shown};
use crate::{Command, fields, simple};
use ludwig_book::Point3;
use ludwig_book::edit::Edit;
use ludwig_book::family::mm;
use ludwig_book::frame::Frame;
use ludwig_book::json::{self, Fields, Value};
use ludwig_book::model::{self, Body, Definition, How};
use ludwig_math::flat::{Unflat, flat};
use ludwig_ops::table::ludwig;
use ludwig_plane::path::{Path, Span};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Field};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, InSpace, Outcome, Tool};

const XYZ: Field = (
    "xyz",
    r#"{"type":"array","items":{"type":"array","items":{"type":"number","minimum":-10000000,"maximum":10000000},"minItems":3,"maxItems":3},"minItems":3,"description":"Its corners in the model in order, [x,y,z] in mm, all in one plane."}"#,
);

pub(crate) const COMMAND: Command = Command::new(
    "A flat pane by its corners in the model.",
    Entry::tool(
        &ludwig::PANEL,
        tool,
        Call::new(call, r#"{"xyz":[[0,0,3000],[4000,0,3000],[4000,2500,4500],[0,2500,4500]],"thick":24}"#),
    ),
    &[XYZ, fields::THICK, fields::MIRRORED, fields::NAME],
);

const CROSSED: &str = "its outline crosses or touches itself: give the corners in the order they follow round it";
const THICK: &str = "say how thick it is, above zero";

fn told(why: Unflat) -> String {
    match why {
        Unflat::Line => {
            "a panel wants three corners that are not on one line, in the order they follow round it".into()
        }
        Unflat::Bent { corner, off } => {
            let off = mm((off * 100.0).round() / 100.0);
            format!("the corners do not lie in one plane: corner {} is {off} mm off it", corner + 1)
        }
    }
}

/// The solid with these corners, and its outline. `back`, it is thick to the side from where they go round to the right.
fn made(
    cx: &mut Cx,
    corners: &[Point3],
    thick: f64,
    back: bool,
    name: Option<String>,
) -> Result<(Vec<Edit>, String), String> {
    if !(thick > TOL.mm() && thick.is_finite()) {
        return Err(THICK.into());
    }
    let mut round = corners.to_vec();
    if back {
        round[1..].reverse();
    }
    let plane = flat(corners, TOL).and_then(|_| flat(&round, TOL)).map_err(told)?;
    let stands = Frame::Plane { origin: plane.origin, u: plane.x().vec(), v: plane.y().vec() };
    stands.check()?;
    let at: Vec<Point2> = round.iter().map(|p| plane.to_uv(*p)).collect();
    let spans: Vec<Span> = at.iter().cycle().skip(1).take(at.len()).map(|&to| Span::Line { to }).collect();
    let path = Path::new(at[0], &spans, TOL).map_err(|_| CROSSED)?;
    if crosses(&at) {
        return Err(CROSSED.into());
    }
    let on = figure(cx)?;
    let (mut edits, sheet, _) = simple::shapes(cx);
    let nib = cx.nib();
    let (line, outline) = simple::keeps(cx, &sheet, Body::Path(model::Path::new(path, nib)));
    edits.push(line);
    let mut def = extrude::part(cx, on, outline, vec![], How::Depth(thick));
    let called = name.unwrap_or_else(|| format!("Panel {}", cx.book.parts.len() + 1));
    def = Definition { name: called.clone(), of: sheet, places: vec![stands].into(), ..def };
    edits.extend(extrude::edit(cx, def));
    Ok((edits, called))
}

/// Whether two sides that do not follow each other meet.
fn crosses(at: &[Point2]) -> bool {
    let n = at.len();
    let side = |i: usize| [at[i], at[(i + 1) % n]];
    let beside = |[a, b]: [Point2; 2], p: Point2| (b - a).cross(p - a) / a.distance(b);
    let meet = |i: usize, k: usize| {
        let (one, two) = (side(i), side(k));
        let apart = |line, [p, q]: [Point2; 2]| {
            let (p, q) = (beside(line, p), beside(line, q));
            p.min(q) > TOL.mm() || p.max(q) < -TOL.mm()
        };
        !apart(one, two) && !apart(two, one)
    };
    (0..n).any(|i| (i + 2..n).any(|k| (k + 1) % n != i && meet(i, k)))
}

/// `{"xyz": [[x, y, z], ...], "thick": mm}`: the part, its corners in the model, thick to the side from where they go round to
/// the left, or `"mirrored"` to the other.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = || {
        let f = Fields::of(args)?;
        Ok::<_, json::Error>((
            f.req::<Vec<Point3>>("xyz")?,
            f.opt::<f64>("thick")?,
            f.or("mirrored", false)?,
            f.opt::<String>("name")?,
        ))
    };
    let (corners, thick, back, name) = read().map_err(|e| e.to_string())?;
    figure(cx)?;
    Ok(made(cx, &corners, thick.ok_or(THICK)?, back, name)?.0)
}

fn tool() -> Box<dyn Tool> {
    hand(Panel { thick: 20.0, under: false, corners: Vec::new() })
}

/// Its corners are picked one after the other, in a 3D view on what stands there; the first one again, or Enter, ends it.
struct Panel {
    /// As typed; it stays for the next one.
    thick: f64,
    /// It is thick to its lower side.
    under: bool,
    corners: Vec<Point3>,
}

impl Panel {
    fn make(&mut self, cx: &mut Cx) -> Outcome {
        // By hand it is thick upwards, or towards who looks along the ground.
        let looks = flat(&self.corners, TOL).map(|plane| plane.z().vec());
        // The first of the three that is more than rounding tells.
        let up = looks.is_ok_and(|z| [z.z, -z.y, z.x].into_iter().find(|d| d.abs() > 1e-9).is_some_and(|d| d > 0.0));
        match made(cx, &self.corners, self.thick, up == self.under, None) {
            Ok((edits, name)) => {
                self.corners.clear();
                Outcome::commit(edits).saying(format!("{name} is made: {IN_3D}"))
            }
            Err(why) => Outcome::refusal(why),
        }
    }

    fn show(&self, next: Option<Point3>, flat_at: &[Point2], cx: &Cx) -> Outcome {
        let all: Vec<Point3> = self.corners.iter().copied().chain(next).collect();
        let edges = all.windows(2).map(|w| [w[0], w[1]]).filter(|[a, b]| a != b).collect();
        let spans: Vec<Span> = flat_at.iter().skip(1).map(|&to| Span::Line { to }).collect();
        let path = flat_at.first().and_then(|a| Path::new(*a, &spans, TOL).ok());
        shown(None, path.map(|path| drawn(cx, path))).in_space(InSpace {
            edges,
            picks: self.corners.clone(),
            ..InSpace::default()
        })
    }
}

impl Steps for Panel {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(None)
    }

    fn step(&mut self, Found { at, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let Ok((_, frame)) = figure(cx) else { return Outcome::refusal(NO_FIGURE) };
        let here = stood(frame, at, cx.high.unwrap_or_default());
        if take {
            if self.corners.len() > 2 && self.corners[0].distance(here) <= TOL.mm() {
                return self.make(cx);
            }
            if self.corners.iter().any(|p| p.distance(here) <= TOL.mm()) {
                return Outcome::refusal("that corner is picked already");
            }
            self.corners.push(here);
            if let Err(why @ Unflat::Bent { .. }) = flat(&self.corners, TOL) {
                self.corners.pop();
                return Outcome::refusal(told(why));
            }
        }
        let on = |p: &Point3| extrude::seen_on(frame, *p);
        let flat_at: Vec<Point2> = self.corners.iter().filter_map(on).chain((!take).then_some(at)).collect();
        self.show((!take).then_some(here), &flat_at, cx)
    }

    fn heard(&mut self, act: &Act, _cx: &mut Cx) -> Heard {
        match act {
            Act::Text { text, .. } => {
                self.thick = if text.is_empty() { 20.0 } else { json::from_str(text).unwrap_or(f64::NAN) };
            }
            Act::Cycle => self.under = !self.under,
            _ => return Heard::Not,
        }
        Heard::Again
    }

    fn enter(&mut self, cx: &mut Cx) -> Option<Outcome> {
        (self.corners.len() > 2).then(|| self.make(cx))
    }

    fn back(&mut self) {
        self.corners.pop();
    }

    fn forget(&mut self) {
        self.corners.clear();
    }

    fn begun(&self) -> bool {
        !self.corners.is_empty()
    }

    fn aims(&self) -> bool {
        true
    }

    fn talk(&self, at: &Where) -> Talk {
        let wants = match self.corners.len() {
            _ if !on_figure(at) => NO_FIGURE,
            0 => "Pick its first corner: in 3D on what stands there",
            1 | 2 => "Pick the next corner · Backspace takes one back · Esc cancels",
            _ => "Pick the next corner, or the first again · Enter makes it · Esc cancels",
        };
        let thick = Number::length(Some(self.thick).filter(|n| n.is_finite()));
        let step = if self.begun() { Step::Corner } else { Step::default() };
        Talk::new(wants).step(step).number(&["thick"], "Thickness", thick).is(&["mirrored"], "Downwards", self.under)
    }
}
