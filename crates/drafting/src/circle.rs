//! Circle constructions shared by the call and pointer tool.
use crate::CONTROLS;
use crate::Command;
use crate::fields;
use crate::mark;
use crate::refs::{Ref, TOL};
use crate::tool::{SAME, add, picked, target};
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model;
use ludwig_book::paint;
use ludwig_ops::table::ludwig;
use ludwig_plane::build::{circle_diameter, circle_through};
use ludwig_plane::curve::{Circle, Refusal};
use ludwig_plane::path::Path;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "A circle by its middle and radius, by points on it, or touching curves.",
    Entry::tool(&ludwig::CIRCLE, tool, Call::new(call, r#"{"center":[0,0],"radius":500}"#)).controls(CONTROLS),
    &[
        fields::CENTER,
        fields::RADIUS,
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
    let Value::Obj(keys) = args else { unreachable!("Fields requires an object") };
    let curves = crate::call::curves(cx);
    let resolve = |r: &Ref| curves.resolve(r, TOL).ok_or_else(|| Error::new("reference does not resolve"));
    let path = match keys.as_slice() {
        [_, _] if args.get("tangent").is_some() && args.get("radius").is_some() => {
            return crate::tangent_circle::read(fields, &curves);
        }
        [(key, _)] if key == "tangent" => return crate::tangent_circle::read(fields, &curves),
        [(key, _)] if key == "diameter" || key == "through" => {
            let refs: Vec<Ref> = fields.req(key)?;
            let mode = if key == "diameter" { Mode::Diameter } else { Mode::ThreePoints };
            if refs.len() != mode.count() {
                return Err(Error::new(format!("expected {} references", mode.count())).in_field(key));
            }
            let points = refs.iter().enumerate().map(|(i, r)| resolve(r).map_err(|e| e.in_element(i).in_field(key)));
            mode.path(&points.collect::<Result<Vec<_>, _>>()?)
        }
        [(a, _), (b, _)] if a == "center" && b == "radius" || a == "radius" && b == "center" => {
            let center = resolve(&fields.req("center")?).map_err(|e| e.in_field("center"))?;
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
    over: Option<Point2>,
    tangent: crate::tangent_circle::Pointer,
}

pub(crate) fn tool() -> Box<dyn Tool> {
    Box::<CircleTool>::default()
}

impl CircleTool {
    fn keep(&mut self, path: Result<Path, Refusal>, cx: &mut Cx) -> Outcome {
        match path {
            Ok(path) => {
                self.refs.clear();
                Outcome::commit(vec![add(cx, cx.style.pen, cx.nib(), path)])
            }
            Err(why) => Outcome::refusal(refusal(why)),
        }
    }
}

impl CircleTool {
    fn again(&mut self, cx: &mut Cx) -> Outcome {
        self.over.map_or_else(Outcome::clear, |at| self.go(at, false, cx))
    }

    fn go(&mut self, p: Point2, pick: bool, cx: &mut Cx) -> Outcome {
        if matches!(self.mode, Mode::TangentRadius) {
            return self.tangent.point(p, pick, cx);
        }
        if matches!(self.mode, Mode::ThreeTangents) {
            return self.tangent.three(p, pick, cx);
        }
        let (curves, hit) = target(p, cx, None, &[]);
        let (at, reference) = picked(p, &curves, hit.as_ref());
        let points = crate::refs::points(&curves, &self.refs, TOL).unwrap_or_default();
        let mut draft = Draft::default();
        if pick && points.len() + 1 < self.mode.count() {
            if points.iter().all(|p| p.distance(at) > TOL.mm()) {
                self.refs.push(reference);
            } else if cx.aim.exact {
                return Outcome::refusal(SAME);
            }
        }
        if points.len() + 1 == self.mode.count() {
            let mut points = points;
            points.push(at);
            let path = self.mode.path(&points);
            if pick && (path.is_ok() || cx.aim.exact) {
                return self.keep(path, cx);
            }
            if let Ok(path) = path {
                let body = ludwig_book::model::Path::new(path, cx.nib());
                draft.parts.push(paint::path(&body, cx.style.pen, model::Place::IDENTITY));
            }
        }
        draft.parts.extend(hit.iter().map(|s| mark::mark(s, cx.units_per_px)));
        Outcome::draft(draft)
    }
}

impl Tool for CircleTool {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        let (p, pick) = match *ev {
            Event::End { p, .. } => (p.at, true),
            Event::Move { p } | Event::Hover { p } => (p.at, false),
            Event::Cancel => return Outcome::clear(),
            _ => return Outcome::default(),
        };
        self.over = Some(p);
        self.go(p, pick, cx)
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        match act {
            Act::Cycle => {
                self.mode = self.mode.next();
                self.tangent = crate::tangent_circle::Pointer::default();
                self.refs.clear();
                self.again(cx)
            }
            Act::Text { text, .. } if matches!(self.mode, Mode::TangentRadius) => self.tangent.radius(text, cx),
            Act::Measure(radius) if let (Mode::Center, [center]) = (self.mode, &self.refs[..]) => {
                let center = crate::call::curves(cx).resolve(center, TOL).ok_or(Refusal::Degenerate);
                self.keep(center.and_then(|c| Circle::new(c, *radius, TOL)).and_then(circle_path), cx)
            }
            _ => Outcome::default(),
        }
    }

    fn finish(&mut self, _cx: &mut Cx) -> Outcome {
        self.abort()
    }

    fn abort(&mut self) -> Outcome {
        self.refs.clear();
        self.tangent.clear();
        self.over = None;
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        !self.refs.is_empty() || self.tangent.busy()
    }

    fn status(&self) -> Status {
        Status { choice: Some([self.mode.index(), 5]), ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let wants = [
            "Pick a centre, then a point on the circle",
            "Pick both ends of a diameter",
            "Pick three points on the circle",
            "Pick both edges on the desired sides. Move or type the radius, then tap to place.",
            "Pick three edges on the desired sides near the contacts.",
        ][self.mode.index()];
        let ways = &["Centre and radius", "Diameter", "Three points", "Two tangents and radius", "All three tangents"];
        let step = match self.mode {
            Mode::Center if !self.refs.is_empty() => Step::Own("Radius"),
            Mode::Diameter if !self.refs.is_empty() => Step::Length("Diameter"),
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

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
