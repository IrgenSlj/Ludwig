//! Rectangle and regular polygon commands over the same constructors for typed and pointer input.

use crate::CONTROLS;
use crate::Command;
use crate::fields;
use crate::mark;
use crate::refs::{Ref, TOL};
use crate::tool::{add, picked, target};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::{model, paint};
use ludwig_math::tol::EXTENT;
use ludwig_ops::table::ludwig;
use ludwig_plane::build::{PolygonRadius, rectangle, rectangle_from_side, regular_polygon};
use ludwig_plane::curve::Refusal;
use ludwig_plane::path::{Path, Refused};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Draft, Event, Outcome, Status, Tool};

pub(crate) const RECTANGLE_COMMAND: Command = Command::new(
    "A closed rectangle, straight or turned.",
    Entry::tool(&ludwig::RECTANGLE, rectangle_tool, Call::new(rectangle_call, r#"{"corners":[[0,0],[4000,3000]]}"#))
        .controls(CONTROLS),
    &[
        fields::CORNERS,
        (
            "side_height",
            r##"{"type":"array","items":{"$ref":"#/$defs/ref"},"minItems":3,"maxItems":3,"description":"Two ends of a side, then a point that sets the height and the side it lies on."}"##,
        ),
    ],
);

pub(crate) const POLYGON_COMMAND: Command = Command::new(
    "A closed regular shape of equal sides.",
    Entry::tool(&ludwig::POLYGON, polygon_tool, Call::new(polygon_call, r#"{"sides":6,"vertex":[[0,0],[500,0]]}"#))
        .controls(CONTROLS),
    &[
        ("sides", r#"{"type":"integer","minimum":3,"maximum":65535}"#),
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
    let count = field_count(args)?;
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    if count == 1 && args.get("corners").is_some() {
        return call(Shape::Corners, fields, "corners", cx);
    }
    if count == 1 && args.get("side_height").is_some() {
        return call(Shape::SideHeight, fields, "side_height", cx);
    }
    Err("choose corners (two references) or side_height (three references)".into())
}

pub(crate) fn polygon_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let count = field_count(args)?;
    if count != 2 {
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

fn field_count(args: &Value) -> Result<usize, String> {
    match args {
        Value::Obj(keys) => Ok(keys.len()),
        _ => Err("expected an object".into()),
    }
}

fn call(shape: Shape, fields: Fields, key: &str, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let refs: Vec<Ref> = fields.req(key).map_err(|e| e.to_string())?;
    if refs.len() != shape.witnesses() {
        return Err(Error::new(format!("expected {} references", shape.witnesses())).in_field(key).to_string());
    }
    let curves = crate::call::curves(cx);
    let points = refs
        .iter()
        .enumerate()
        .map(|(i, r)| {
            curves.resolve(r, TOL).ok_or_else(|| Error::new("reference does not resolve").in_element(i).in_field(key))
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
    over: Option<Point2>,
}

impl Shapes {
    fn boxed(shape: Shape) -> Box<dyn Tool> {
        Box::new(Self { shape, refs: Vec::new(), count_valid: true, over: None })
    }
}

pub(crate) fn rectangle_tool() -> Box<dyn Tool> {
    Shapes::boxed(Shape::Corners)
}

pub(crate) fn polygon_tool() -> Box<dyn Tool> {
    Shapes::boxed(Shape::Polygon { sides: DEFAULT_SIDES, radius: PolygonRadius::Inscribed })
}

impl Shapes {
    fn again(&mut self, cx: &mut Cx) -> Outcome {
        self.over.map_or_else(Outcome::clear, |at| self.go(at, false, cx))
    }

    fn go(&mut self, p: Point2, pick: bool, cx: &mut Cx) -> Outcome {
        let (curves, hit) = target(p, cx, None, &[]);
        let (at, reference) = picked(p, &curves, hit.as_ref());
        let Ok(mut points) = crate::refs::points(&curves, &self.refs, TOL) else { return self.abort() };
        let mut draft = Draft::default();
        let marked = hit.map(|s| mark::mark(&s, cx.units_per_px));
        let needed = self.shape.witnesses();
        points.push(at);
        let pen = cx.style.pen;
        let scale = cx.nib();
        if points.len() == needed {
            if !self.count_valid {
                return if pick {
                    Outcome::refusal("enter a polygon side count between 3 and 65535")
                } else {
                    draft.parts.extend(marked);
                    Outcome::draft(draft)
                };
            }
            match self.shape.build(&points) {
                Ok(path) if pick => {
                    self.refs.clear();
                    return Outcome::commit(vec![add(cx, pen, scale, path)]);
                }
                Ok(path) => draft.parts.push(paint::path(&model::Path::new(path, scale), pen, model::Place::IDENTITY)),
                Err(r) if pick => return Outcome::refusal(refusal(r.why)),
                Err(_) => {}
            }
        } else {
            if let [a, b] = points.as_slice() {
                match crate::refs::segment(*a, *b, TOL) {
                    Ok(path) => {
                        draft.parts.push(paint::path(&model::Path::new(path, scale), pen, model::Place::IDENTITY))
                    }
                    Err(r) if pick => return Outcome::refusal(refusal(r.why)),
                    Err(_) => {
                        draft.parts.extend(marked);
                        return Outcome::draft(draft);
                    }
                }
            }
            if pick {
                if !(at.x.abs() <= EXTENT && at.y.abs() <= EXTENT) {
                    return Outcome::refusal(refusal(Refusal::OutOfSpace));
                }
                self.refs.push(reference);
            }
        }
        draft.parts.extend(marked);
        Outcome::draft(draft)
    }
}

impl Tool for Shapes {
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
            Act::Measure(height) if let Shape::SideHeight = self.shape => {
                let points = crate::refs::points(&crate::call::curves(cx), &self.refs, TOL);
                let Ok(&[a, b]) = points.as_deref() else { return Outcome::default() };
                match self.shape.build(&[a, b, raised(a, b, *height, cx.aim.at())]) {
                    Ok(path) => {
                        self.refs.clear();
                        Outcome::commit(vec![add(cx, cx.style.pen, cx.nib(), path)])
                    }
                    Err(r) => Outcome::refusal(refusal(r.why)),
                }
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
                self.again(cx)
            }
            Act::Text { text, .. } if let Shape::Polygon { sides, .. } = &mut self.shape => {
                let count = text.parse::<u16>().ok().filter(|n| *n >= 3);
                self.count_valid = count.is_some();
                if let Some(count) = count {
                    *sides = count;
                }
                self.again(cx)
            }
            _ => Outcome::default(),
        }
    }

    fn finish(&mut self, _cx: &mut Cx) -> Outcome {
        self.abort()
    }

    fn abort(&mut self) -> Outcome {
        self.refs.clear();
        self.over = None;
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        !self.refs.is_empty()
    }

    fn status(&self) -> Status {
        let alternate =
            matches!(self.shape, Shape::SideHeight | Shape::Polygon { radius: PolygonRadius::Circumscribed, .. });
        Status { choice: Some([usize::from(alternate), 2]), ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let (wants, on) = match self.shape {
            Shape::Corners => ("Pick opposite corners", 0),
            Shape::SideHeight => ("Pick a side, then its height", 1),
            Shape::Polygon { radius: PolygonRadius::Inscribed, .. } => ("Pick the centre, then a vertex", 0),
            Shape::Polygon { .. } => ("Pick the centre, then a side midpoint", 1),
        };
        let step = match (self.shape, self.refs.len()) {
            (Shape::Corners, 1) => Step::Corner,
            (Shape::SideHeight, 2) => Step::Own("Height"),
            (Shape::Polygon { .. }, 1) => Step::Length("Radius"),
            _ => Step::default(),
        };
        let talk = Talk::new(wants).step(step);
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

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
