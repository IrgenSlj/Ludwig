//! Ellipse, by three points and by call (F3): the centre or one end of an axis, an axis's end, then how far the curve
//! goes to the side of that axis.

use crate::CONTROLS;
use crate::Command;
use crate::fields;
use crate::refs::{Ref, TOL};
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, kept, shown};
use crate::there;
use crate::tool::{SAME, add};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_ops::table::ludwig;
use ludwig_plane::build;
use ludwig_plane::curve::Refusal;
use ludwig_plane::path::Path;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome, Status, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "An ellipse by its middle and axes.",
    Entry::tool(
        &ludwig::ELLIPSE,
        tool,
        Call::new(
            |args, cx| there::redrawn(args, cx, call),
            r#"{"center":[0,0],"axis_ends":[[800,0]],"half_width":500}"#,
        ),
    )
    .controls(CONTROLS),
    &[
        fields::CENTER,
        fields::ITEM,
        (
            "axis_ends",
            r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":1,"maxItems":2,"description":"One end of an axis of the ellipse with its center, or both ends without it."}"##,
        ),
        (
            "half_width",
            r#"{"type":"number","exclusiveMinimum":0,"description":"How far the ellipse goes to either side of that axis."}"#,
        ),
    ],
);

/// The ellipse whose first axis goes from `a`, its centre or, with `ends`, its one end, to `b`.
fn made(ends: bool, a: Point2, b: Point2, half: f64) -> Result<Path, Refusal> {
    build::ellipse(if ends { a.midpoint(b) } else { a }, b, half, TOL).map_err(|r| r.why)
}

/// Ellipse: `{"center": ref, "axis_ends": [ref], "half_width": number}`, or both ends of an axis and no centre.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let path = read(args, cx).map_err(|e| e.to_string())?;
    Ok(vec![add(cx, cx.style.pen, cx.nib(), path)])
}

fn read(args: &Value, cx: &Cx) -> Result<Path, Error> {
    let fields = Fields::of(args)?;
    let curves = crate::refs::curves(cx);
    let resolve = |r: &Ref| crate::refs::place(cx, &curves, r).ok_or_else(|| Error::new("reference does not resolve"));
    let ends: Vec<Ref> = fields.req("axis_ends")?;
    let end = |i: usize| resolve(&ends[i]).map_err(|e| e.in_element(i).in_field("axis_ends"));
    let (a, b) = match (fields.opt::<Ref>("center")?, ends.len()) {
        (Some(center), 1) => (resolve(&center).map_err(|e| e.in_field("center"))?, end(0)?),
        (None, 2) => (end(0)?, end(1)?),
        _ => return Err(Error::new("give the center and one end of an axis, or both ends and no center")),
    };
    made(ends.len() == 2, a, b, fields.req("half_width")?).map_err(|why| Error::new(refusal(why)))
}

fn refusal(why: Refusal) -> &'static str {
    match why {
        Refusal::OutOfSpace => "the ellipse leaves model space",
        _ => "both axes need a length above resolution",
    }
}

#[derive(Default)]
struct EllipseTool {
    /// The first two picks are the ends of an axis, not the centre and one end.
    ends: bool,
    refs: Vec<Ref>,
}

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(EllipseTool::default())
}

impl EllipseTool {
    fn keep(&mut self, path: Result<Path, Refusal>, cx: &mut Cx) -> Outcome {
        match path {
            Ok(path) => {
                self.refs.clear();
                kept(cx, path)
            }
            Err(why) => Outcome::refusal(refusal(why)),
        }
    }
}

impl Steps for EllipseTool {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(None)
    }

    fn step(&mut self, Found { at, of, curves, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let Ok(points) = crate::refs::points(&curves, &self.refs, TOL) else {
            self.forget();
            return Outcome::clear();
        };
        // Before the third point the other axis is not known: the first alone shows, as a line.
        let path = match points[..] {
            [a, b] => {
                let axis = b - a;
                let path = made(self.ends, a, b, axis.cross(at - a) / axis.length());
                if take && (path.is_ok() || cx.aim.exact) {
                    return self.keep(path, cx);
                }
                path.ok()
            }
            [a] => line(a, at),
            _ => None,
        };
        if take && points.len() < 2 {
            if points.iter().all(|a| a.distance(at) > TOL.mm()) {
                self.refs.push(of);
            } else if cx.aim.exact {
                return Outcome::refusal(SAME);
            }
        }
        shown(mark, path.map(|path| drawn(cx, path)))
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Cycle => {
                self.ends = !self.ends;
                self.forget();
                Heard::Again
            }
            Act::Measure(half) => match crate::refs::points(&crate::refs::curves(cx), &self.refs, TOL).as_deref() {
                Ok(&[a, b]) => Heard::Done(self.keep(made(self.ends, a, b, *half), cx)),
                _ => Heard::Not,
            },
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
        Status { choice: Some([usize::from(self.ends), 2]), ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let wants = match (self.ends, self.refs.len()) {
            (true, 0) => "Pick both ends of an axis, then how wide it is",
            (false, 0) => "Pick the centre, the end of an axis, then how wide it is",
            (true, 1) => "Pick the axis’ other end, or type its length",
            (false, 1) => "Pick the end of an axis, or type half its length",
            _ => "Pick how wide it is, or type half its width",
        };
        let fields = &["center", "axis_ends", "half_width"];
        let step = match self.refs.len() {
            0 => Step::First(if self.ends { "Axis" } else { "Half axis" }),
            2 => Step::Own("Half width"),
            _ => Step::default(),
        };
        Talk::new(wants).step(step).way(fields, "Way", usize::from(self.ends), &["Centre first", "Axis first"])
    }
}

fn line(a: Point2, b: Point2) -> Option<Path> {
    Path::new(a, &[ludwig_plane::path::Span::Line { to: b }], TOL).ok()
}
