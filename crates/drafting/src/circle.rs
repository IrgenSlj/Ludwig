//! Circle constructions shared by the call and pointer tool.
use crate::CONTROLS;
use crate::Command;
use crate::fields;
use crate::refs::{Ref, TOL};
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, kept, shown};
use crate::there;
use crate::tool::{SAME, add};
use ludwig_book::json::{Error, Fields, Value};
use ludwig_ops::table::ludwig;
use ludwig_plane::build::{circle_diameter, circle_through};
use ludwig_plane::curve::{Circle, Refusal};
use ludwig_plane::path::Path;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome, Status, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "A circle by its radius, points on it or curves it touches.",
    Entry::tool(
        &ludwig::CIRCLE,
        tool,
        Call::new(|args, cx| there::redrawn(args, cx, call), r#"{"center":[0,0],"radius":500}"#),
    )
    .controls(CONTROLS),
    &[
        fields::CENTER,
        fields::RADIUS,
        fields::ITEM,
        (
            "diameter",
            r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"maxItems":2,"description":"The diameter's two ends."}"##,
        ),
        fields::THROUGH,
        (
            "tangent",
            r##"{"type":"array","items":{"$ref":"#/$defs/pick"},"minItems":2,"maxItems":3,"description":"Curves it touches: two with a radius, or three."}"##,
        ),
    ],
);

#[derive(Clone, Copy, Default)]
enum Mode {
    #[default]
    Center,
    Diameter,
    ThreePoints,
    TangentRadius,
    ThreeTangents,
}

impl Mode {
    fn index(self) -> usize {
        match self {
            Self::Center => 0,
            Self::Diameter => 1,
            Self::ThreePoints => 2,
            Self::TangentRadius => 3,
            Self::ThreeTangents => 4,
        }
    }

    fn next(self) -> Self {
        match self {
            Self::Center => Self::Diameter,
            Self::Diameter => Self::ThreePoints,
            Self::ThreePoints => Self::TangentRadius,
            Self::TangentRadius => Self::ThreeTangents,
            Self::ThreeTangents => Self::Center,
        }
    }

    fn path(self, points: &[Point2]) -> Result<Path, Refusal> {
        let circle = match (self, points) {
            (Self::Center, [a, b]) => Circle::new(*a, a.distance(*b), TOL),
            (Self::Diameter, [a, b]) => circle_diameter(*a, *b, TOL),
            (Self::ThreePoints, [a, b, c]) => circle_through([*a, *b, *c], TOL),
            _ => Err(Refusal::Degenerate),
        }?;
        circle_path(circle)
    }
}

fn circle_path(circle: Circle) -> Result<Path, Refusal> {
    Path::from_circle(circle, TOL).map_err(|r| r.why)
}

/// Propose one circle. Arguments are `{"center": ref, "radius": number}`,
/// `{"diameter": [ref, ref]}`, `{"through": [ref, ref, ref]}` or
/// `{"tangent": [pick, pick], "radius": number}`, or `{"tangent": [pick, pick, pick]}`.
pub fn call(args: &Value, cx: &mut Cx) -> Result<Vec<ludwig_book::edit::Edit>, String> {
    let path = read(args, cx).map_err(|e| e.to_string())?;
    Ok(vec![add(cx, cx.style.pen, cx.nib(), path)])
}

fn read(args: &Value, cx: &Cx) -> Result<Path, Error> {
    let fields = Fields::of(args)?;
    let curves = crate::refs::curves(cx);
    let resolve = |r: &Ref| crate::refs::place(cx, &curves, r).ok_or_else(|| Error::new("reference does not resolve"));
    let path = match *there::shape(args).as_slice() {
        [_, _] if args.get("tangent").is_some() && args.get("radius").is_some() => {
            return crate::tangent_circle::read(fields, &curves);
        }
        ["tangent"] => return crate::tangent_circle::read(fields, &curves),
        [key @ ("diameter" | "through")] => {
            let refs: Vec<Ref> = fields.req(key)?;
            let mode = if key == "diameter" { Mode::Diameter } else { Mode::ThreePoints };
            if refs.len() != mode.count() {
                return Err(Error::new(format!("expected {} references", mode.count())).in_field(key));
            }
            let points = refs.iter().enumerate().map(|(i, r)| resolve(r).map_err(|e| e.in_element(i).in_field(key)));
            mode.path(&points.collect::<Result<Vec<_>, _>>()?)
        }
        ["center", "radius"] | ["radius", "center"] | ["radius"] => {
            let center = match fields.opt("center")? {
                Some(at) => resolve(&at).map_err(|e| e.in_field("center"))?,
                // Another radius for one that is there.
                None => match there::path(&fields, cx).map_err(Error::new)?.and_then(|(_, path)| path.circle()) {
                    Some(was) => was.center(),
                    None => return Err(Error::new("say its `center`, or the `item` of a circle that is there")),
                },
            };
            Circle::new(center, fields.req("radius")?, TOL).and_then(circle_path)
        }
        _ => return Err(Error::new("choose center and radius, diameter, through, or tangent picks")),
    };
    path.map_err(|why| Error::new(refusal(why)))
}

fn refusal(why: Refusal) -> &'static str {
    match why {
        Refusal::OutOfSpace => "the circle leaves model space",
        Refusal::Degenerate => "the circle needs a positive radius above resolution or distinct noncollinear points",
        Refusal::OffCircle => "the circle does not meet its points within model resolution",
    }
}

impl Mode {
    fn count(self) -> usize {
        if matches!(self, Self::ThreePoints) { 3 } else { 2 }
    }
}

#[derive(Default)]
struct CircleTool {
    mode: Mode,
    refs: Vec<Ref>,
    tangent: crate::tangent_circle::Pointer,
}

pub(crate) fn tool() -> Box<dyn Tool> {
    hand(CircleTool::default())
}

impl CircleTool {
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

impl Steps for CircleTool {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        if matches!(self.mode, Mode::TangentRadius | Mode::ThreeTangents) { Takes::Side } else { Takes::Place(None) }
    }

    fn step(&mut self, Found { at, of, curves, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        match self.mode {
            Mode::TangentRadius => return self.tangent.point(at, take, cx),
            Mode::ThreeTangents => return self.tangent.three(at, take, cx),
            _ => {}
        }
        let mut points = crate::refs::points(&curves, &self.refs, TOL).unwrap_or_default();
        if points.len() + 1 < self.mode.count() {
            if take && points.iter().all(|p| p.distance(at) > TOL.mm()) {
                self.refs.push(of);
            } else if take && cx.aim.exact {
                return Outcome::refusal(SAME);
            }
            return shown(mark, None);
        }
        points.push(at);
        let path = self.mode.path(&points);
        if take && (path.is_ok() || cx.aim.exact) {
            return self.keep(path, cx);
        }
        shown(mark, path.ok().map(|path| drawn(cx, path)))
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Cycle => {
                self.mode = self.mode.next();
                self.tangent = crate::tangent_circle::Pointer::default();
                self.forget();
                Heard::Again
            }
            Act::Text { text, .. } if matches!(self.mode, Mode::TangentRadius) => {
                self.tangent.radius(text);
                Heard::Again
            }
            Act::Measure(radius) if let (Mode::Center, [center]) = (self.mode, &self.refs[..]) => {
                let center = crate::refs::curves(cx).resolve(center, TOL).ok_or(Refusal::Degenerate);
                Heard::Done(self.keep(center.and_then(|c| Circle::new(c, *radius, TOL)).and_then(circle_path), cx))
            }
            _ => Heard::Not,
        }
    }

    fn back(&mut self) {
        if self.refs.pop().is_none() {
            self.tangent.back();
        }
    }

    fn forget(&mut self) {
        self.refs.clear();
        self.tangent.clear();
    }

    fn begun(&self) -> bool {
        !self.refs.is_empty() || self.tangent.busy()
    }

    fn status(&self) -> Status {
        Status { choice: Some([self.mode.index(), 5]), ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let wants = match (self.mode, self.refs.len()) {
            (Mode::Center, 0) => "Pick a centre, then a point on the circle",
            (Mode::Center, _) => "Pick a point on the circle, or type the radius",
            (Mode::Diameter, 0) => "Pick both ends of a diameter",
            (Mode::Diameter, _) => "Pick the other end, or type the diameter",
            (Mode::TangentRadius, _) => {
                "Pick both edges on the desired sides. Move or type the radius, then tap to place."
            }
            (Mode::ThreeTangents, _) => "Pick three edges on the desired sides near the contacts.",
            (_, 0) => "Pick three points on the circle",
            (_, 1) => "Pick the second point on the circle",
            _ => "Pick the third point on the circle",
        };
        let ways = &["Centre and radius", "Diameter", "Three points", "Two tangents and radius", "All three tangents"];
        let step = match self.mode {
            Mode::Center if !self.refs.is_empty() => Step::Own("Radius"),
            Mode::Center => Step::First("Radius"),
            Mode::Diameter if !self.refs.is_empty() => Step::Length("Diameter"),
            Mode::Diameter => Step::First("Diameter"),
            _ => Step::default(),
        };
        let talk = Talk::new(wants).step(step);
        let talk = talk.way(&["center", "radius", "diameter", "through", "tangent"], "Way", self.mode.index(), ways);
        match self.mode {
            Mode::TangentRadius => {
                talk.number(&["radius"], "Radius", Number::length(self.tangent.typed()).or_pointer())
            }
            _ => talk,
        }
    }
}
