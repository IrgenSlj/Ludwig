//! Draw a building part with the last sizes kept in this project. The tool and
//! the call keep the profile, solid and change of size in the same undo step.
use crate::refs::{Ref, TOL};
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, numbers, shown};
use crate::{Command, extrude, fields, refs};
use ludwig_book::about::About;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::Book;
use ludwig_book::types::{PartType, Size, TypeDef};
use ludwig_material::catalogue::Material;
use ludwig_math::vec::Dir2;
use ludwig_ops::table::ludwig;
use ludwig_plane::build::{rectangle, rectangle_from_side};
use ludwig_plane::path::Path;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, InSpace, Outcome, Status, Tool};
use ludwig_sketchbook::{Point2, Vec2};

pub(crate) const COMMAND: Command = Command::new(
    "Draws a wall or another part by the sizes of its type.",
    Entry::tool(&ludwig::TYPES, tool, Call::new(call, r#"{"base":[0,0],"target":[4000,0]}"#)),
    &[
        fields::BASE,
        fields::TARGET,
        fields::LEVEL,
        (
            "element",
            r#"{"enum":["wall","slab","beam","column","roof","finish"],"description":"Wall by default. Give the centre of a column, the centre line of a wall or beam, or opposite corners of a panel."}"#,
        ),
        (
            "sizes_mm",
            r#"{"type":"array","minItems":1,"maxItems":2,"items":{"type":"number","exclusiveMinimum":0},"description":"Wall thickness and height, beam width and height, column width and depth, or panel thickness. Omit to use the size kept for the next part."}"#,
        ),
    ],
);

const WAYS: [&str; 6] = ["Wall", "Slab", "Beam", "Column", "Roof", "Finish"];
const HEIGHT: f64 = 2700.;
const FIRST: [Size; 6] = [
    Size::Wall { thickness: 200., height: HEIGHT },
    Size::Slab { thickness: 200. },
    Size::Beam { width: 200., height: 400. },
    Size::Column { width: 300., depth: 300. },
    Size::Roof { thickness: 200. },
    Size::Finish { thickness: 15. },
];
const BAD: &str = "Give positive sizes for this type";
const POINTS: &str = "Pick two points that give the part a length and a width";

#[derive(Default)]
struct Building {
    way: usize,
    sizes: Option<Vec<Option<f64>>>,
    from: Option<(Point2, f64)>,
}

impl Building {
    fn kept<'a>(&self, book: &'a Book) -> Option<&'a PartType> {
        book.part_types.iter().find(|t| !t.meta.deleted && t.def.size.role() == FIRST[self.way].role())
    }

    fn values(&self, book: &Book) -> Vec<Option<f64>> {
        if let Some(sizes) = &self.sizes {
            return sizes.clone();
        }
        match self.kept(book).map_or(FIRST[self.way], |t| t.def.size) {
            Size::Wall { thickness, height } => vec![Some(thickness), Some(height)],
            Size::Beam { width, height } => vec![Some(width), Some(height)],
            Size::Column { width, depth } => vec![Some(width), Some(depth)],
            Size::Slab { thickness } | Size::Roof { thickness } | Size::Finish { thickness } => vec![Some(thickness)],
        }
    }

    fn size(&self, book: &Book) -> Result<Size, &'static str> {
        let values = self.values(book);
        if !values.iter().all(|n| n.is_some_and(|x| x > TOL.mm() && x <= ludwig_math::tol::EXTENT)) {
            return Err(BAD);
        }
        Ok(match (FIRST[self.way], values.as_slice()) {
            (Size::Wall { .. }, &[Some(thickness), Some(height)]) => Size::Wall { thickness, height },
            (Size::Beam { .. }, &[Some(width), Some(height)]) => Size::Beam { width, height },
            (Size::Column { .. }, &[Some(width), Some(depth)]) => Size::Column { width, depth },
            (Size::Slab { .. }, &[Some(thickness)]) => Size::Slab { thickness },
            (Size::Roof { .. }, &[Some(thickness)]) => Size::Roof { thickness },
            (Size::Finish { .. }, &[Some(thickness)]) => Size::Finish { thickness },
            _ => return Err(BAD),
        })
    }

    fn make(&self, cx: &mut Cx, shape: Shape) -> Result<Vec<Edit>, &'static str> {
        let Shape { path, level, foot, depth, size, .. } = shape;
        let mut edits = Vec::new();
        let (id, kind) = match self.kept(cx.book) {
            Some(t) => {
                let mut def = TypeDef { size, ..t.def.clone() };
                if let Some(id) = &def.layer {
                    match cx.book.layer(id).filter(|l| !l.meta.deleted) {
                        None => def.layer = cx.layer.clone(),
                        Some(layer) if layer.closed(cx.drawn_on().without).is_some() => {
                            return Err("Show and unlock the layer of this type before drawing");
                        }
                        _ => {}
                    }
                }
                if def != t.def {
                    edits.push(Edit::SetType { id: t.id(), def: def.clone() });
                }
                (t.id(), def)
            }
            None => {
                let material = if matches!(size, Size::Finish { .. }) { Material::Plaster } else { Material::Concrete };
                let def = TypeDef {
                    name: WAYS[self.way].into(),
                    size,
                    layer: cx.layer.clone(),
                    material: Some(material.into()),
                };
                let id = cx.ids.part_type(cx.book);
                edits.push(Edit::AddType { id: id.clone(), def: def.clone() });
                (id, def)
            }
        };
        let mut ink = cx.ink();
        ink.layer = kind.layer.clone();
        let (line, mut def, lift) = extrude::raised(cx, ink, path, [level, foot], depth)?;
        def.name = kind.name;
        def.about = About {
            role: Some(size.role()),
            part_type: Some(id),
            material: kind.material,
            layer: kind.layer,
            ..def.about
        };
        edits.push(line);
        edits.extend(extrude::edit(cx, def));
        edits.extend(lift);
        Ok(edits)
    }
}

struct Shape {
    path: Path,
    frame: Frame,
    /// How high over the figure's plane it is drawn, and where it goes up from: a slab hangs under its line.
    level: f64,
    foot: f64,
    depth: f64,
    size: Size,
}

impl Shape {
    fn new(cx: &Cx, size: Size, a: Point2, b: Point2, level: f64) -> Result<Self, &'static str> {
        let (_, Frame::Plane { origin, u, v }) = extrude::figure(cx)? else { return Err(extrude::NO_FIGURE) };
        let (path, depth) = match size {
            Size::Wall { thickness: width, height } | Size::Beam { width, height } => {
                let half = Dir2::new(b - a).ok_or(POINTS)?.perp().vec() * (width * 0.5);
                (rectangle_from_side(a - half, b - half, a + half, TOL), height)
            }
            Size::Column { width, depth } => {
                let half = Vec2::new(width, depth) * 0.5;
                (rectangle(a - half, a + half, TOL), HEIGHT)
            }
            Size::Slab { thickness } | Size::Roof { thickness } | Size::Finish { thickness } => {
                (rectangle(a, b, TOL), thickness)
            }
        };
        let foot = if matches!(size, Size::Slab { .. }) { level - depth } else { level };
        let frame = Frame::Plane { origin: origin + u.cross(v) * foot, u, v };
        frame.check()?;
        Ok(Self { path: path.map_err(|_| POINTS)?, frame, level, foot, depth, size })
    }

    fn preview(&self) -> InSpace {
        let mut view = InSpace::default();
        if let Frame::Plane { origin, u, v } = self.frame {
            let at = |p: Point2| origin + u * p.x + v * p.y;
            let up = u.cross(v) * self.depth;
            for c in self.path.curves() {
                let Some((a, b)) = c.ends() else { continue };
                let (a, b) = (at(a), at(b));
                view.edges.extend([[a, b], [a + up, b + up], [a, a + up]]);
            }
        }
        view
    }
}

fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = || {
        let f = Fields::of(args)?;
        let which: String = f.or("element", "wall".into())?;
        let way = WAYS
            .iter()
            .position(|name| name.eq_ignore_ascii_case(&which))
            .ok_or_else(|| Error::new("Unknown building type"))?;
        let sizes = f.opt::<Vec<f64>>("sizes_mm")?.map(|v| v.into_iter().map(Some).collect());
        let points = refs::curves(cx);
        let point = |r: Ref| points.resolve(&r, TOL).ok_or_else(|| Error::new("The point cannot be found"));
        let a = point(f.req("base")?)?;
        let b = match (FIRST[way], f.opt("target")?) {
            (Size::Column { .. }, None) => a,
            (Size::Column { .. }, _) => return Err(Error::new("A column needs only its centre")),
            (_, Some(to)) => point(to)?,
            _ => return Err(Error::new("Give a target point")),
        };
        Ok((Building { way, sizes, from: None }, a, b, f.or("level", 0.)?))
    };
    let (tool, a, b, level) = read().map_err(|why| why.to_string())?;
    let shape = Shape::new(cx, tool.size(cx.book)?, a, b, level)?;
    tool.make(cx, shape).map_err(Into::into)
}

fn tool() -> Box<dyn Tool> {
    hand(Building::default())
}

impl Steps for Building {
    fn takes(&mut self, _: &Cx) -> Takes {
        Takes::Place(self.from.map(|(p, _)| p))
    }
    fn begun(&self) -> bool {
        self.from.is_some()
    }
    fn forget(&mut self) {
        self.from = None;
    }
    fn step(&mut self, Found { at, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let Ok(size) = self.size(cx.book) else { return Outcome::refusal(BAD) };
        let now = (at, cx.high.unwrap_or_default());
        if self.from.is_none() && !matches!(size, Size::Column { .. }) {
            self.from = take.then_some(now);
            return shown(mark, None);
        }
        let (a, level) = self.from.unwrap_or(now);
        match Shape::new(cx, size, a, at, level) {
            Err(why) if take => Outcome::refusal(why),
            Err(_) => shown(mark, None),
            Ok(shape) if !take => {
                let view = shape.preview();
                shown(mark, [drawn(cx, shape.path)]).in_space(view)
            }
            Ok(shape) => match self.make(cx, shape) {
                Ok(edits) => {
                    self.forget();
                    self.sizes = None;
                    Outcome::commit(edits)
                }
                Err(why) => Outcome::refusal(why),
            },
        }
    }

    fn heard(&mut self, act: &Act, _: &mut Cx) -> Heard {
        match act {
            Act::Cycle => {
                self.way = (self.way + 1) % WAYS.len();
                self.sizes = None;
                self.forget();
            }
            Act::Text { text, .. } => self.sizes = Some(numbers(text)),
            _ => return Heard::Not,
        }
        Heard::Again
    }

    fn status(&self) -> Status {
        Status { choice: Some([self.way, WAYS.len()]), ..Status::default() }
    }
    fn talk(&self, at: &Where) -> Talk {
        let (wants, labels): (_, &[_]) = match FIRST[self.way] {
            Size::Wall { .. } => ("Pick the two ends of the wall", &["Thickness", "Height"]),
            Size::Beam { .. } => ("Pick the two ends of the beam", &["Width", "Height"]),
            Size::Column { .. } => ("Pick the centre of the column", &["Width", "Depth"]),
            _ => ("Pick opposite corners", &["Thickness"]),
        };
        let wants = if !extrude::on_figure(at) {
            extrude::NO_FIGURE
        } else if self.from.is_some() {
            "Pick the other end or corner"
        } else {
            wants
        };
        let flat = !matches!(FIRST[self.way], Size::Wall { .. } | Size::Beam { .. } | Size::Column { .. });
        let step = if flat && self.from.is_some() { Step::Corner } else { Step::default() };
        let mut talk = Talk::new(wants).step(step).way(&["element"], "Type", self.way, &WAYS);
        let values = self.values(at.book);
        for (i, label) in labels.iter().enumerate() {
            talk = talk.number(&["sizes_mm"], *label, Number::size(values.get(i).copied().flatten()).from_book());
        }
        talk
    }
}
