//! Exact arc commands and their pointer constructions.

use crate::CONTROLS;
use crate::Command;
use crate::fields;
use crate::refs::{Ref, TOL};
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, kept, shown};
use crate::tool::{SAME, add};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_math::angle;
use ludwig_ops::table::ludwig;
use ludwig_plane::build::{Side, arc_radius, arc_through};
use ludwig_plane::curve::{Arc, Refusal};
use ludwig_plane::path::{Path, Span};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome, Status, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "Part of a circle.",
    Entry::tool(&ludwig::ARC, tool, Call::new(call, r#"{"through":[[0,0],[500,500],[1000,0]]}"#)).controls(CONTROLS),
    &[
        fields::THROUGH,
        fields::CENTER,
        fields::START,
        ("end", r##"{"$ref":"#/$defs/ref"}"##),
        fields::CCW,
        fields::RADIUS,
        fields::SIDE,
    ],
);

fn path(arc: Arc) -> Result<Path, Refusal> {
    let span = Span::Arc { center: arc.center(), to: arc.end(), ccw: arc.ccw() };
    Path::new(arc.start(), &[span], TOL).map_err(|r| r.why)
}

pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let path = read(args, cx).map_err(|e| e.to_string())?;
    Ok(vec![add(cx, cx.style.pen, cx.nib(), path)])
}

fn read(args: &Value, cx: &Cx) -> Result<Path, Error> {
    let fields = Fields::of(args)?;
    let Value::Obj(keys) = args else { unreachable!("Fields requires an object") };
    let curves = crate::refs::curves(cx);
    let resolve = |r: Ref| crate::refs::place(cx, &curves, &r).ok_or_else(|| Error::new("reference does not resolve"));
    let point = |key| resolve(fields.req(key)?).map_err(|e| e.in_field(key));
    let has = |key| args.get(key).is_some();
    let arc = match keys.len() {
        1 if has("through") => {
            let refs: Vec<Ref> = fields.req("through")?;
            let [a, b, c]: [Ref; 3] =
                refs.try_into().map_err(|_| Error::new("expected three references").in_field("through"))?;
            let witness = |i, r| resolve(r).map_err(|e| e.in_element(i).in_field("through"));
            arc_through(witness(0, a)?, witness(1, b)?, witness(2, c)?, TOL)
        }
        4 if has("center") => Arc::new(point("center")?, point("start")?, point("end")?, fields.req("ccw")?, TOL),
        4 if has("radius") => {
            let side = match fields.req::<String>("side")?.as_str() {
                "left" => Side::Left,
                "right" => Side::Right,
                _ => return Err(Error::new("expected left or right").in_field("side")),
            };
            let radius: f64 = fields.req("radius")?;
            let (start, end) = (point("start")?, point("end")?);
            if radius < start.distance(end) * 0.5 {
                return Err(Error::new("radius is smaller than half the chord").in_field("radius"));
            }
            arc_radius(start, end, radius, side, TOL)
        }
        _ => return Err(Error::new("choose through, start/end/center/ccw or start/end/radius/side")),
    };
    arc.and_then(path).map_err(|why| Error::new(refusal(why)))
}

fn refusal(why: Refusal) -> &'static str {
    match why {
        Refusal::OutOfSpace => "the arc leaves model space",
        Refusal::Degenerate => "the arc needs distinct points and a resolvable radius",
        Refusal::OffCircle => "the arc does not meet its points within model resolution",
    }
}

/// The arc from `a` to `b` that bows out by `height`, to the left of the chord where that is positive. At half the chord it
/// is a semicircle, and no more; the radius comes from the right triangle to the circle's centre.
fn bow(a: Point2, b: Point2, height: f64) -> Result<Arc, Refusal> {
    let half = a.distance(b) * 0.5;
    let sagitta = height.abs().min(half);
    if sagitta <= TOL.mm() {
        return Err(Refusal::Degenerate);
    }
    let radius = (half * (half / sagitta) + sagitta) * 0.5;
    arc_radius(a, b, radius, if height > 0.0 { Side::Left } else { Side::Right }, TOL)
}

#[derive(Default)]
struct ArcTool {
    mode: usize,
    refs: Vec<Ref>,
}

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(ArcTool::default())
}

impl ArcTool {
    fn construct(&self, a: Point2, b: Point2, at: Point2) -> Result<Arc, Refusal> {
        match self.mode {
            0 => arc_through(a, b, at, TOL),
            1 | 2 => {
                let ray = at - b;
                let length = ray.length();
                if length <= TOL.mm() {
                    return Err(Refusal::Degenerate);
                }
                let radius = a.distance(b);
                // Keep a valid snapped endpoint exactly. Otherwise the cursor determines the end direction.
                let end = if (length - radius).abs() <= TOL.mm() { at } else { b + ray * (radius / length) };
                Arc::new(b, a, end, self.mode == 1, TOL)
            }
            _ => bow(a, b, over(a, b, at)),
        }
    }

    /// The arc by a number typed for its last step: the direction it ends in from its centre, or how high it bows to
    /// the side the pointer is on.
    fn measured(&self, n: f64, cx: &Cx) -> Option<Result<Arc, Refusal>> {
        let curves = crate::refs::curves(cx);
        let [a, b] = crate::refs::points(&curves, &self.refs, TOL).ok()?.try_into().ok()?;
        Some(match self.mode {
            0 => return None,
            1 | 2 => {
                let end = angle::direction(n).map(|to| b + to.vec() * a.distance(b));
                end.ok_or(Refusal::Degenerate).and_then(|end| Arc::new(b, a, end, self.mode == 1, TOL))
            }
            _ => bow(a, b, if cx.aim.at().is_some_and(|at| over(a, b, at) < 0.0) { -n } else { n }),
        })
    }

    fn keep(&mut self, arc: Result<Path, Refusal>, cx: &mut Cx) -> Outcome {
        match arc {
            Ok(arc) => {
                self.refs.clear();
                kept(cx, arc)
            }
            Err(why) => Outcome::refusal(refusal(why)),
        }
    }
}

/// How far `at` is over the chord, to its left.
fn over(a: Point2, b: Point2, at: Point2) -> f64 {
    (b - a).cross(at - a) / a.distance(b)
}

impl Steps for ArcTool {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(None)
    }

    fn step(&mut self, found: Found, take: bool, cx: &mut Cx) -> Outcome {
        let Found { at, of, curves, mut mark, .. } = found;
        let Ok(points) = crate::refs::points(&curves, &self.refs, TOL) else {
            self.forget();
            return Outcome::clear();
        };
        let mut made = None;
        if let [a, b] = points.as_slice() {
            let arc = self.construct(*a, *b, at).and_then(path);
            if take && (arc.is_ok() || cx.aim.exact) {
                return self.keep(arc, cx);
            }
            if let Ok(arc) = arc {
                // Ended in that direction, not at what is marked.
                if matches!(self.mode, 1 | 2) && arc.end() != at {
                    mark = None;
                }
                made = Some(drawn(cx, arc));
            }
        } else if take && points.first().is_none_or(|a| a.distance(at) > TOL.mm()) {
            self.refs.push(of);
        } else if take && cx.aim.exact {
            return Outcome::refusal(SAME);
        }
        shown(mark, made)
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Cycle => {
                self.mode = (self.mode + 1) % 4;
                self.forget();
                Heard::Again
            }
            Act::Measure(n) => {
                self.measured(*n, cx).map_or(Heard::Not, |arc| Heard::Done(self.keep(arc.and_then(path), cx)))
            }
            _ => Heard::Not,
        }
    }

    fn back(&mut self) {
        self.refs.pop();
    }

    fn forget(&mut self) {
        self.refs.clear();
    }

    fn begun(&self) -> bool {
        !self.refs.is_empty()
    }

    fn status(&self) -> Status {
        Status { choice: Some([self.mode, 4]), ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let wants = match (self.mode, self.refs.len()) {
            (0, 0) => "Pick the start, a point on the arc, then the end",
            (0, 1) => "Pick a point on the arc",
            (0, _) => "Pick the end",
            (1 | 2, 0) => "Pick the start, centre, then end direction",
            (1 | 2, 1) => "Pick the centre, or type the radius",
            (1 | 2, _) => "Pick the end direction, or type the angle",
            (_, 0) => "Pick both ends, then the side and height of the bow",
            (_, 1) => "Pick the other end, or type how far away it is",
            _ => "Pick the side and height of the bow, or type the height",
        };
        let fields = &["through", "center", "start", "end", "ccw", "radius", "side"];
        let step = match (self.refs.len(), self.mode) {
            (2, 1 | 2) => Step::Bare("Angle"),
            (2, 3) => Step::Own("Height"),
            _ => Step::default(),
        };
        Talk::new(wants).step(step).way(
            fields,
            "Way",
            self.mode,
            &["Three points", "Counterclockwise", "Clockwise", "Bow on a chord"],
        )
    }
}
