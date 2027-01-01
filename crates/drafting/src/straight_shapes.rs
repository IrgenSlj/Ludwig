//! Rectangle and regular polygon commands over the same constructors for typed and pointer input.

use crate::CONTROLS;
use crate::Command;
use crate::fields;
use crate::refs::{Ref, TOL};
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, kept, shown};
use crate::there;
use crate::tool::add;
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_math::tol::EXTENT;
use ludwig_ops::table::ludwig;
use ludwig_plane::build::{PolygonRadius, rectangle, rectangle_from_side, regular_polygon, resized, sides};
use ludwig_plane::curve::Refusal;
use ludwig_plane::path::{Path, Refused};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Outcome, Status, Tool};

pub(crate) const RECTANGLE_COMMAND: Command = Command::new(
    "A closed rectangle, straight or turned.",
    Entry::tool(
        &ludwig::RECTANGLE,
        rectangle_tool,
        Call::new(|args, cx| there::redrawn(args, cx, rectangle_call), r#"{"corners":[[0,0],[4000,3000]]}"#),
    )
    .controls(CONTROLS),
    &[
        fields::CORNERS,
        fields::ITEM,
        fields::WIDE,
        fields::LONG,
        (
            "side_height",
            r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":3,"maxItems":3,"description":"Two ends of a side, then a point on the opposite one."}"##,
        ),
    ],
);

pub(crate) const POLYGON_COMMAND: Command = Command::new(
    "A closed regular shape of equal sides.",
    Entry::tool(
        &ludwig::POLYGON,
        polygon_tool,
        Call::new(|args, cx| there::redrawn(args, cx, polygon_call), r#"{"sides":6,"vertex":[[0,0],[500,0]]}"#),
    )
    .controls(CONTROLS),
    &[
        ("sides", r#"{"type":"integer","minimum":3,"maximum":65535}"#),
        fields::ITEM,
        (
            "vertex",
            r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"maxItems":2,"description":"The centre, then a vertex."}"##,
        ),
        (
            "side_midpoint",
            r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":2,"maxItems":2,"description":"The centre, then a side's midpoint."}"##,
        ),
    ],
);

const DEFAULT_SIDES: u16 = 6;

#[derive(Clone, Copy)]
enum Shape {
    Corners,
    SideHeight,
    Polygon { sides: u16, radius: PolygonRadius },
}

impl Shape {
    fn witnesses(self) -> usize {
        if matches!(self, Self::SideHeight) { 3 } else { 2 }
    }

    fn build(self, points: &[Point2]) -> Result<Path, Refused> {
        match (self, points) {
            (Self::Corners, [a, b]) => rectangle(*a, *b, TOL),
            (Self::SideHeight, [a, b, near]) => rectangle_from_side(*a, *b, *near, TOL),
            (Self::Polygon { sides, radius }, [centre, witness]) => {
                regular_polygon(*centre, *witness, sides, radius, TOL)
            }
            _ => unreachable!("checked witness count"),
        }
    }
}

pub(crate) fn rectangle_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let shape = there::shape(args);
    let (count, sized) = (shape.len(), !shape.is_empty() && shape.iter().all(|f| ["wide", "long"].contains(f)));
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    if sized && let Some((id, was)) = there::path(&fields, cx)? {
        let old = sides(was, TOL).ok_or_else(|| format!("`{id}` is no rectangle"))?;
        let size = |field, was| fields.opt::<f64>(field).map_err(|e| e.to_string()).map(|to| to.unwrap_or(was));
        let to = [size("wide", old[0])?, size("long", old[1])?];
        let path = resized(was, to, TOL).expect("it has its sides").map_err(|r| refusal(r.why))?;
        return Ok(vec![add(cx, cx.style.pen, cx.nib(), path)]);
    }
    if count == 1 && args.get("corners").is_some() {
        return call(Shape::Corners, fields, "corners", cx);
    }
    if count == 1 && args.get("side_height").is_some() {
        return call(Shape::SideHeight, fields, "side_height", cx);
    }
    Err("choose corners (two references) or side_height (three references)".into())
}

pub(crate) fn polygon_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    if there::shape(args).len() != 2 {
        return Err("supply sides and either a vertex or a side midpoint".into());
    }
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let sides: u32 = fields.req("sides").map_err(|e| e.to_string())?;
    let sides = u16::try_from(sides).ok().filter(|n| *n >= 3).ok_or("sides must be between 3 and 65535")?;
    let (key, radius) = if args.get("vertex").is_some() {
        ("vertex", PolygonRadius::Inscribed)
    } else if args.get("side_midpoint").is_some() {
        ("side_midpoint", PolygonRadius::Circumscribed)
    } else {
        return Err("choose vertex or side_midpoint".into());
    };
    call(Shape::Polygon { sides, radius }, fields, key, cx)
}

fn call(shape: Shape, fields: Fields, key: &str, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let refs: Vec<Ref> = fields.req(key).map_err(|e| e.to_string())?;
    if refs.len() != shape.witnesses() {
        return Err(Error::new(format!("expected {} references", shape.witnesses())).in_field(key).to_string());
    }
    let curves = crate::refs::curves(cx);
    let points = refs
        .iter()
        .enumerate()
        .map(|(i, r)| {
            crate::refs::place(cx, &curves, r)
                .ok_or_else(|| Error::new("reference does not resolve").in_element(i).in_field(key))
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let path = shape.build(&points).map_err(|r| refusal(r.why))?;
    Ok(vec![add(cx, cx.style.pen, cx.nib(), path)])
}

fn refusal(why: Refusal) -> &'static str {
    match why {
        Refusal::OutOfSpace => "the shape leaves model space",
        Refusal::Degenerate => "the shape has an edge at or below model resolution",
        Refusal::OffCircle => "the shape does not resolve",
    }
}

/// `height` from `b`, square to the side from `a`, to where the pointer is, else to the side's left.
fn raised(a: Point2, b: Point2, height: f64, at: Option<Point2>) -> Point2 {
    let side = b - a;
    let up = side.perp() * (height / side.length());
    if at.is_some_and(|at| side.cross(at - a) < 0.0) { b - up } else { b + up }
}

struct Shapes {
    shape: Shape,
    refs: Vec<Ref>,
    // Invalid text holds placement until the count is completed or corrected.
    count_valid: bool,
}

impl Shapes {
    fn boxed(shape: Shape) -> Box<dyn Tool> {
        hand(Self { shape, refs: Vec::new(), count_valid: true })
    }
}

pub(crate) fn rectangle_tool() -> Box<dyn Tool> {
    Shapes::boxed(Shape::Corners)
}

pub(crate) fn polygon_tool() -> Box<dyn Tool> {
    Shapes::boxed(Shape::Polygon { sides: DEFAULT_SIDES, radius: PolygonRadius::Inscribed })
}

impl Steps for Shapes {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(None)
    }

    fn step(&mut self, Found { at, of, curves, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let Ok(mut points) = crate::refs::points(&curves, &self.refs, TOL) else {
            self.forget();
            return Outcome::clear();
        };
        points.push(at);
        let last = points.len() == self.shape.witnesses();
        let path = match points[..] {
            _ if last && !self.count_valid => {
                return if take {
                    Outcome::refusal("enter a polygon side count between 3 and 65535")
                } else {
                    shown(mark, None)
                };
            }
            _ if last => Some(self.shape.build(&points)),
            [a, b] => Some(crate::refs::segment(a, b, TOL)),
            _ => None,
        };
        let path = match path.transpose() {
            Ok(Some(path)) if take && last => {
                self.forget();
                return kept(cx, path);
            }
            Err(r) if take => return Outcome::refusal(refusal(r.why)),
            path => path.ok().flatten(),
        };
        if take {
            if !(at.x.abs() <= EXTENT && at.y.abs() <= EXTENT) {
                return Outcome::refusal(refusal(Refusal::OutOfSpace));
            }
            self.refs.push(of);
        }
        shown(mark, path.map(|path| drawn(cx, path)))
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Measure(height) if let Shape::SideHeight = self.shape => {
                let points = crate::refs::points(&crate::refs::curves(cx), &self.refs, TOL);
                let Ok(&[a, b]) = points.as_deref() else { return Heard::Not };
                Heard::Done(match self.shape.build(&[a, b, raised(a, b, *height, cx.aim.at())]) {
                    Ok(path) => {
                        self.forget();
                        kept(cx, path)
                    }
                    Err(r) => Outcome::refusal(refusal(r.why)),
                })
            }
            Act::Cycle => {
                self.shape = match self.shape {
                    Shape::Corners => Shape::SideHeight,
                    Shape::SideHeight => {
                        self.refs.truncate(1);
                        Shape::Corners
                    }
                    Shape::Polygon { sides, radius } => Shape::Polygon {
                        sides,
                        radius: match radius {
                            PolygonRadius::Inscribed => PolygonRadius::Circumscribed,
                            PolygonRadius::Circumscribed => PolygonRadius::Inscribed,
                        },
                    },
                };
                Heard::Again
            }
            Act::Text { text, .. } if let Shape::Polygon { sides, .. } = &mut self.shape => {
                let count = text.parse::<u16>().ok().filter(|n| *n >= 3);
                self.count_valid = count.is_some();
                *sides = count.unwrap_or(*sides);
                Heard::Again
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
        let alternate =
            matches!(self.shape, Shape::SideHeight | Shape::Polygon { radius: PolygonRadius::Circumscribed, .. });
        Status { choice: Some([usize::from(alternate), 2]), ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let (wants, on) = match self.shape {
            Shape::Corners => (["Pick opposite corners", "Pick the opposite corner, or type a side"], 0),
            Shape::SideHeight => {
                (["Pick a side, then its height", "Pick the side’s other end, or type how long it is"], 1)
            }
            Shape::Polygon { radius: PolygonRadius::Inscribed, .. } => {
                (["Pick the centre, then a vertex", "Pick a vertex, or type the radius"], 0)
            }
            Shape::Polygon { .. } => {
                (["Pick the centre, then a side midpoint", "Pick a side midpoint, or type the radius"], 1)
            }
        };
        let wants = wants.get(self.refs.len()).unwrap_or(&"Pick the height, or type it");
        let step = match (self.shape, self.refs.len()) {
            (Shape::Polygon { .. }, 0) => Step::First("Radius"),
            (_, 0) => Step::First("First side"),
            (Shape::Corners, 1) => Step::Corner,
            (Shape::SideHeight, 2) => Step::Own("Height"),
            (Shape::Polygon { .. }, 1) => Step::Length("Radius"),
            _ => Step::default(),
        };
        let talk = Talk::new(*wants).step(step);
        let Shape::Polygon { sides, .. } = self.shape else {
            return talk.way(&["corners", "side_height"], "Way", on, &["Opposite corners", "Side and height"]);
        };
        let sides = Number::count(self.count_valid.then_some(f64::from(sides)), 3);
        talk.way(&["vertex", "side_midpoint"], "Way", on, &["Vertex radius", "Midpoint radius"]).number(
            &["sides"],
            "Sides",
            sides,
        )
    }
}
