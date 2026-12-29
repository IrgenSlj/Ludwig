//! Box, Cylinder, Cone, Sphere and Ring in two or three picks and by call (V320, V336): one piece of code for all five. Each
//! makes a usual solid, extruded or revolved, so everything that works on a solid works on it; `book::simple` knows it again
//! by its sizes, and the same call with `part` changes them.

use crate::extrude::{self, IN_3D, NO_FIGURE, figure, on_figure, pulled, raised};
use crate::refs::{self, Ref, TOL};
use crate::steps::{Found, Heard, Steps, Takes, drawn, hand, numbers, shown};
use crate::{Command, combine, fields};
use ludwig_book::Point3;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{self, Body, Definition, How, ItemId, Part, SheetId, SheetKind};
use ludwig_book::simple::{self, Turned};
use ludwig_book::spans;
use ludwig_math::tol::EXTENT;
use ludwig_ops::spec::CommandSpec;
use ludwig_ops::table::ludwig;
use ludwig_plane::build::rectangle;
use ludwig_plane::curve::Circle;
use ludwig_plane::path::Path;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Field};
use ludwig_sketchbook::tool::talk::{Number, Step, Talk, Where};
use ludwig_sketchbook::tool::{Act, Cx, Edge, InSpace, Outcome, Tool};

const TOP: Field =
    ("top", r#"{"type":"number","minimum":0,"description":"The radius of its top: a point when left out."}"#);
const TUBE: Field = (
    "tube",
    r#"{"type":"number","exclusiveMinimum":0,"description":"The radius of the ring's own round; `radius` goes to the middle of that."}"#,
);

pub(crate) const BOX_COMMAND: Command = Command::new(
    "A box by two corners and a height.",
    Entry::tool(
        &ludwig::BOX,
        || tool(Shape::Box),
        Call::new(|args, cx| call(Shape::Box, args, cx), r#"{"corners":[[0,0],[600,400]],"height":900}"#),
    ),
    &[fields::CORNERS, fields::HEIGHT, fields::LEVEL, fields::NAME],
);
pub(crate) const CYLINDER_COMMAND: Command = Command::new(
    "A cylinder by its radius and height.",
    Entry::tool(
        &ludwig::CYLINDER,
        || tool(Shape::Cylinder),
        Call::new(|args, cx| call(Shape::Cylinder, args, cx), r#"{"center":[0,0],"radius":200,"height":2700}"#),
    ),
    &[fields::CENTER, fields::RADIUS, fields::HEIGHT, fields::LEVEL, fields::NAME, fields::PART],
);
pub(crate) const CONE_COMMAND: Command = Command::new(
    "A cone, up to a point or cut off.",
    Entry::tool(
        &ludwig::CONE,
        || tool(Shape::Cone),
        Call::new(|args, cx| call(Shape::Cone, args, cx), r#"{"center":[0,0],"radius":300,"height":900}"#),
    ),
    &[fields::CENTER, fields::RADIUS, fields::HEIGHT, TOP, fields::LEVEL, fields::NAME, fields::PART],
);
pub(crate) const SPHERE_COMMAND: Command = Command::new(
    "A ball by its radius.",
    Entry::tool(
        &ludwig::SPHERE,
        || tool(Shape::Sphere),
        Call::new(|args, cx| call(Shape::Sphere, args, cx), r#"{"center":[0,0],"radius":300}"#),
    ),
    &[fields::CENTER, fields::RADIUS, fields::LEVEL, fields::NAME, fields::PART],
);
pub(crate) const RING_COMMAND: Command = Command::new(
    "A ring that is round all along.",
    Entry::tool(
        &ludwig::RING,
        || tool(Shape::Ring),
        Call::new(|args, cx| call(Shape::Ring, args, cx), r#"{"center":[0,0],"radius":500,"tube":50}"#),
    ),
    &[fields::CENTER, fields::RADIUS, TUBE, fields::LEVEL, fields::NAME, fields::PART],
);

const FLAT: &str = "pick two corners that give the box a length and a width";
const SOUND: &str = "a height and a radius are numbers above zero";
const OUTSIDE: &str = "it leaves model space";

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Box,
    Cylinder,
    Cone,
    Sphere,
    Ring,
}

/// A size of a shape: its field, what a person calls it, and its place among the sizes.
type Size = (&'static [&'static str], &'static str, usize);

const RADIUS: Size = (&["radius"], "Radius", 0);
const TALL: Size = (&["height"], "Height", 1);

impl Shape {
    /// Its command's row: the id and the name are said there alone.
    fn row(self) -> &'static CommandSpec {
        match self {
            Self::Box => &ludwig::BOX,
            Self::Cylinder => &ludwig::CYLINDER,
            Self::Cone => &ludwig::CONE,
            Self::Sphere => &ludwig::SPHERE,
            Self::Ring => &ludwig::RING,
        }
    }

    fn sizes(self) -> &'static [Size] {
        match self {
            Self::Box => &[TALL],
            Self::Cylinder => &[RADIUS, TALL],
            Self::Cone => &[RADIUS, TALL, (&["top"], "Top radius", 2)],
            Self::Sphere => &[RADIUS],
            Self::Ring => &[RADIUS, (&["tube"], "Tube radius", 1)],
        }
    }
}

/// Where a shape stands on the figure, and how wide.
#[derive(Clone, Copy)]
enum Foot {
    Corners(Point2, Point2),
    Round(Point2, f64),
}

/// A shape with all its sizes: `second` is its height or a ring's own radius, `top` a cone's up there.
struct Solid {
    shape: Shape,
    foot: Foot,
    level: f64,
    second: f64,
    top: f64,
}

impl Solid {
    /// What is turned to make it; a box and a cylinder are not.
    fn turned(&self) -> Option<Turned> {
        let Foot::Round(_, radius) = self.foot else { return None };
        match self.shape {
            Shape::Box | Shape::Cylinder => None,
            Shape::Cone => Some(Turned::Cone { radius, top: self.top, height: self.second }),
            Shape::Sphere => Some(Turned::Sphere { radius }),
            Shape::Ring => Some(Turned::Ring { radius, tube: self.second }),
        }
    }

    /// What it covers of the figure at its widest, and a ring's hole.
    fn covers(&self) -> Result<Vec<Path>, &'static str> {
        let round =
            |at, radius| Circle::new(at, radius, TOL).ok().and_then(|c| Path::from_circle(c, TOL).ok()).ok_or(SOUND);
        match self.foot {
            Foot::Corners(a, b) => Ok(vec![rectangle(a, b, TOL).map_err(|_| FLAT)?]),
            Foot::Round(at, radius) if self.shape == Shape::Ring => {
                let hole = round(at, radius - self.second);
                Ok([round(at, radius + self.second)?].into_iter().chain(hole).collect())
            }
            Foot::Round(at, radius) => Ok(vec![round(at, radius.max(self.top))?]),
        }
    }

    /// The solid under its name, and the lines it is made of.
    fn make(&self, cx: &mut Cx, name: Option<String>) -> Result<(Vec<Edit>, String), &'static str> {
        let (_, frame) = figure(cx)?;
        let (mut edits, mut def) = match (self.turned(), self.foot) {
            (Some(shape), Foot::Round(at, _)) => {
                let stands = simple::stands(frame, at, self.level).ok_or(OUTSIDE)?;
                stands.check()?;
                turned(cx, shape, stands)?
            }
            _ => {
                if !(self.second > TOL.mm() && self.second <= EXTENT) {
                    return Err(SOUND);
                }
                let path = self.covers()?.swap_remove(0);
                let (line, def) = raised(cx, cx.ink(), path, self.level, self.second)?;
                (vec![line], def)
            }
        };
        def.name = name.unwrap_or_else(|| format!("{} {}", self.shape.row().name, cx.book.parts.len() + 1));
        let called = def.name.clone();
        edits.extend(extrude::edit(cx, def));
        Ok((edits, called))
    }

    /// Its edges in the model: the rounds it has, and what stands on their quarters.
    fn edges(&self, figure: Frame) -> Vec<Edge> {
        let Frame::Plane { origin, u, v } = figure else { return Vec::new() };
        let up = u.cross(v);
        let at = |p: Point2, high: f64| -> Point3 { origin + u * p.x + v * p.y + up * (self.level + high) };
        let ring = |points: Vec<Point3>| -> Vec<Edge> { points.windows(2).map(|p| [p[0], p[1]]).collect() };
        let (centre, radius) = match self.foot {
            Foot::Corners(a, b) => {
                let foot = [a, Point2::new(b.x, a.y), b, Point2::new(a.x, b.y), a];
                let [low, high] = [0.0, self.second].map(|h| foot.map(|p| at(p, h)));
                let stands = low.iter().zip(&high).take(4).map(|(a, b)| [*a, *b]);
                return [ring(low.to_vec()), ring(high.to_vec()), stands.collect()].concat();
            }
            Foot::Round(centre, radius) => (centre, radius),
        };
        // Its section beside the axis, by how far from that and how high; and the places in it that go round as an edge.
        let (section, rounds) = match self.turned() {
            Some(Turned::Cone { top, height, .. }) => (vec![[radius, 0.0], [top, height]], vec![0, 1]),
            Some(shape) => {
                let Some((half, side)) = shape.half() else { return Vec::new() };
                let curves = &half.curves()[..half.curves().len() - usize::from(side.is_some())];
                let along = curves.iter().flat_map(|c| (0..=8).map(|k| c.at(f64::from(k) / 8.0)));
                (along.map(|p| [p.x, p.y]).collect(), if side.is_some() { vec![4] } else { vec![0, 4, 8, 13] })
            }
            None => (vec![[radius, 0.0], [radius, self.second]], vec![0, 1]),
        };
        let place = |turn: f64, [far, high]: [f64; 2]| {
            let p = Circle::new(centre, far, TOL).map_or(centre, |c| c.at(turn));
            at(p, high)
        };
        let quarters = (0..4).flat_map(|k| ring(section.iter().map(|p| place(f64::from(k) / 4.0, *p)).collect()));
        let round = |i: usize| ring((0..=32).map(|k| place(f64::from(k) / 32.0, section[i])).collect());
        quarters.chain(rounds.into_iter().flat_map(round)).filter(|e| e[0] != e[1]).collect()
    }
}

/// The sheet of the outlines that no drawing shows, with the edit that makes it where there is none, and the axis on it.
pub(crate) fn shapes(cx: &mut Cx) -> (Vec<Edit>, SheetId, Option<ItemId>) {
    if let Some((sheet, axis)) = simple::halves(cx.book) {
        return (Vec::new(), sheet.id(), axis);
    }
    let sheet = SheetId(format!("sheet-{}", cx.ids.item(None).0));
    let anchor = simple::halves_anchor(&sheet);
    let made = Edit::AddSheet { id: sheet.clone(), name: "Shapes".into(), kind: SheetKind::Paper, anchor };
    (vec![made], sheet, None)
}

/// An outline for that sheet, in the pen and on the layer in hand.
pub(crate) fn keeps(cx: &mut Cx, sheet: &SheetId, body: Body) -> (Edit, ItemId) {
    let id = cx.ids.item(cx.book.sheet(sheet));
    let layer = cx.layer.clone();
    (Edit::Add { sheet: sheet.clone(), id: id.clone(), pen: cx.style.pen, layer, body }, id)
}

/// The edits that keep a shape's half, and the solid it is turned to where it stands.
fn turned(cx: &mut Cx, shape: Turned, stands: Frame) -> Result<(Vec<Edit>, Definition), &'static str> {
    let (mut edits, sheet, axis) = shapes(cx);
    let (half, how) = half_of(cx, shape, &sheet, axis, &mut edits)?;
    let def =
        Definition { of: sheet, places: vec![stands].into(), ..extrude::part(cx, figure(cx)?, half, vec![], how) };
    Ok((edits, def))
}

/// A new half on the sheet of them, with the axis where a ring is the first to want it; and how it is turned.
fn half_of(
    cx: &mut Cx,
    shape: Turned,
    sheet: &SheetId,
    axis: Option<ItemId>,
    edits: &mut Vec<Edit>,
) -> Result<(ItemId, How), &'static str> {
    shape.fault().map_or(Ok(()), Err)?;
    let (path, side) = shape.half().ok_or(OUTSIDE)?;
    let nib = cx.nib();
    let mut keep = |body| {
        let (edit, id) = keeps(cx, sheet, body);
        edits.push(edit);
        id
    };
    let axis = axis.or_else(|| side.is_none().then(|| keep(Body::Construction(simple::axis()))));
    let half = keep(Body::Path(model::Path::new(path, nib)));
    let how = simple::round(&half, side, axis).ok_or(OUTSIDE)?;
    Ok((half, how))
}

/// The edits that give a solid other sizes: its own lines are drawn anew, and it stays where it stands.
fn changed(cx: &mut Cx, part: &Part, shape: Shape, sizes: [Option<f64>; 3]) -> Result<Vec<Edit>, String> {
    let other = || format!("{} is no {}", part.def.name, shape.row().id);
    let was = simple::simple(cx.book, part).filter(|was| was.command() == shape.row().id).ok_or_else(other)?;
    let (outline, of) = (&part.def.outline, &part.def.of);
    let on = cx.book.sheet(of).ok_or_else(other)?;
    let mut def = part.def.clone();
    let mut edits = Vec::new();
    match (was, on.item(outline).map(|i| (&i.body, i.place.scale()))) {
        (simple::Simple::Cylinder { radius }, Some((Body::Path(drawn), scale))) => {
            if let Some(height) = sizes[1] {
                def.how = How::Depth(height);
            }
            let to = sizes[0].unwrap_or(radius);
            if to != radius {
                let at = drawn.path.circle().ok_or_else(other)?.center();
                let path = Circle::new(at, to / scale, TOL).map_err(|_| SOUND)?;
                let path = Path::from_circle(path, TOL).map_err(|_| SOUND)?;
                edits.push(Edit::Reshape { sheet: of.clone(), id: outline.clone(), path });
            }
        }
        (simple::Simple::Turned(old), Some((Body::Path(drawn), _))) => {
            let new = match old {
                Turned::Cone { radius, top, height } => Turned::Cone {
                    radius: sizes[0].unwrap_or(radius),
                    height: sizes[1].unwrap_or(height),
                    top: sizes[2].unwrap_or(top),
                },
                Turned::Sphere { radius } => Turned::Sphere { radius: sizes[0].unwrap_or(radius) },
                Turned::Ring { radius, tube } => {
                    Turned::Ring { radius: sizes[0].unwrap_or(radius), tube: sizes[1].unwrap_or(tube) }
                }
            };
            new.fault().map_or(Ok(()), Err)?;
            let axis = simple::halves(cx.book).and_then(|(_, axis)| axis);
            let shared =
                combine::live(cx).any(|p| p.meta.id != part.meta.id && p.def.of == *of && p.def.outline == *outline);
            if new != old && shared {
                // A copy that is a solid of its own has the same half: that one keeps its sizes.
                (def.outline, def.how) = half_of(cx, new, of, axis, &mut edits)?;
            } else if new != old {
                let (path, _) = new.half().ok_or(OUTSIDE)?;
                let kept = simple::kept(drawn.count(), spans::count(&path));
                edits.push(Edit::RebuildPath { sheet: of.clone(), id: outline.clone(), path, kept, moved: Vec::new() });
            }
        }
        _ => return Err(other()),
    }
    if def != part.def {
        edits.push(Edit::SetPart { id: part.id(), def });
    }
    if edits.is_empty() { Err("nothing of it changes: say its new sizes".into()) } else { Ok(edits) }
}

fn call(shape: Shape, args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |e: ludwig_book::json::Error| e.to_string();
    let f = Fields::of(args).map_err(read)?;
    let mut sizes = [None; 3];
    for (field, _, at) in shape.sizes() {
        sizes[*at] = f.opt::<f64>(field[0]).map_err(read)?;
    }
    if sizes.iter().flatten().any(|n| !n.is_finite() || *n < 0.0) {
        return Err(SOUND.into());
    }
    let (name, level) = (f.opt("name").map_err(read)?, f.opt("level").map_err(read)?);
    let centre: Option<Ref> = f.opt("center").map_err(read)?;
    let corners: Option<Vec<Ref>> = f.opt("corners").map_err(read)?;
    if let Some(id) = f.opt::<String>("part").map_err(read)? {
        if name.is_some() || level.is_some() || centre.is_some() {
            return Err("with `part` its sizes change: `describe` names it, `move` says where it stands".into());
        }
        let part = combine::part(cx, &id)?;
        return changed(cx, part, shape, sizes);
    }
    figure(cx)?;
    let points = refs::curves(cx);
    let place = |r: Ref| points.resolve(&r, TOL).ok_or("the point cannot be found");
    let missing = |field: &str| format!("say its `{field}`");
    let foot = if shape == Shape::Box {
        let corners = corners.and_then(|all| <[Ref; 2]>::try_from(all).ok()).ok_or_else(|| missing("corners"))?;
        let [a, b] = corners.map(place);
        Foot::Corners(a?, b?)
    } else {
        Foot::Round(place(centre.ok_or_else(|| missing("center"))?)?, sizes[0].ok_or_else(|| missing("radius"))?)
    };
    let second = shape.sizes().iter().find(|size| size.2 == 1);
    let second = second.map_or(Ok(0.0), |(field, ..)| sizes[1].ok_or_else(|| missing(field[0])))?;
    let solid = Solid { shape, foot, level: level.unwrap_or(0.0), second, top: sizes[2].unwrap_or(0.0) };
    Ok(solid.make(cx, name)?.0)
}

fn tool(shape: Shape) -> Box<dyn Tool> {
    hand(Simple { shape, sizes: [None; 3], from: None, foot: None })
}

/// The hand's: a corner or the middle, then how wide, then how high or how thick. What was typed before needs no pick.
struct Simple {
    shape: Shape,
    /// As typed; they stay for the next one.
    sizes: [Option<f64>; 3],
    /// The first place, and how high it is.
    from: Option<(Point2, f64)>,
    /// How wide it is, and where that was picked.
    foot: Option<(Foot, Point2)>,
}

impl Simple {
    /// The solid with the pointer there, as far as that and what was typed say.
    fn at(&self, at: Point2, cx: &Cx) -> Option<Solid> {
        let (from, level) = self.from?;
        let (foot, picked) = self.foot.unwrap_or_else(|| (self.foot_at(from, at), at));
        let second = self.sizes[1].or_else(|| match foot {
            _ if self.foot.is_none() => None,
            Foot::Round(middle, radius) if self.shape == Shape::Ring => {
                pulled((at.distance(middle) - radius).abs(), cx.units_per_px)
            }
            _ => pulled(at.distance(picked), cx.units_per_px),
        });
        Some(Solid { shape: self.shape, foot, level, second: second.unwrap_or(0.0), top: self.sizes[2].unwrap_or(0.0) })
    }

    fn foot_at(&self, from: Point2, at: Point2) -> Foot {
        match self.shape {
            Shape::Box => Foot::Corners(from, at),
            _ => Foot::Round(from, self.sizes[0].unwrap_or(at.distance(from))),
        }
    }

    /// Whether nothing is open but the pick that makes it.
    fn whole(&self) -> bool {
        self.foot.is_some() && (self.shape == Shape::Sphere || self.sizes[1].is_some())
    }

    fn make(&mut self, solid: &Solid, cx: &mut Cx) -> Outcome {
        match solid.make(cx, None) {
            Ok((edits, name)) => {
                self.forget();
                Outcome::commit(edits).saying(format!("{name} is made: {IN_3D}"))
            }
            Err(why) => Outcome::refusal(why),
        }
    }
}

impl Steps for Simple {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        match self.from {
            _ if self.foot.is_some() => Takes::Side,
            // A corner lies on no line from the other.
            Some((from, _)) if self.shape != Shape::Box => Takes::Place(Some(from)),
            _ => Takes::Place(None),
        }
    }

    fn step(&mut self, Found { at, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        let had = self.foot.is_some();
        if take && self.from.is_none() {
            self.from = Some((at, cx.high.unwrap_or_default()));
            if self.shape != Shape::Box && self.sizes[0].is_some() {
                self.foot = Some((self.foot_at(at, at), at));
            }
        } else if take && let (Some((from, _)), false) = (self.from, had) {
            let foot = self.foot_at(from, at);
            if matches!(foot, Foot::Round(_, r) if r <= TOL.mm())
                || matches!(foot, Foot::Corners(a, b) if rectangle(a, b, TOL).is_err())
            {
                return Outcome::refusal(if self.shape == Shape::Box { FLAT } else { SOUND });
            }
            self.foot = Some((foot, at));
        }
        let Some(solid) = self.at(at, cx) else { return shown(mark, None) };
        if take && (had || self.whole()) {
            return self.make(&solid, cx);
        }
        let paths = solid.covers().unwrap_or_default();
        let edges = figure(cx).map(|(_, frame)| solid.edges(frame)).unwrap_or_default();
        shown(mark, paths.into_iter().map(|path| drawn(cx, path)).collect::<Vec<_>>())
            .in_space(InSpace { edges, ..InSpace::default() })
    }

    fn heard(&mut self, act: &Act, cx: &mut Cx) -> Heard {
        match act {
            Act::Text { text, .. } => {
                for (n, (_, _, at)) in numbers(text).into_iter().chain([None; 3]).zip(self.shape.sizes()) {
                    self.sizes[*at] = n.filter(|n| *n > 0.0 || (*at == 2 && *n == 0.0));
                }
                Heard::Again
            }
            // A number alone is the size that the step is about.
            Act::Measure(n) => {
                let Some((from, _)) = self.from.filter(|_| self.foot.is_some() || self.shape != Shape::Box) else {
                    return Heard::Not;
                };
                let slot = usize::from(self.foot.is_some());
                let was = self.sizes[slot].replace(*n);
                let (foot, picked) = self.foot.unwrap_or_else(|| (self.foot_at(from, from), from));
                self.foot = Some((foot, picked));
                let out = if self.whole() { self.at(picked, cx).map(|solid| self.make(&solid, cx)) } else { None };
                self.sizes[slot] = was;
                out.map_or(Heard::Again, Heard::Done)
            }
            _ => Heard::Not,
        }
    }

    fn enter(&mut self, cx: &mut Cx) -> Option<Outcome> {
        let solid = self.whole().then(|| self.at(self.foot?.1, cx))??;
        Some(self.make(&solid, cx))
    }

    fn back(&mut self) {
        if self.foot.take().is_none() {
            self.from = None;
        }
    }

    fn forget(&mut self) {
        (self.from, self.foot) = (None, None);
    }

    fn begun(&self) -> bool {
        self.from.is_some()
    }

    fn locks(&self) -> bool {
        self.from.is_some() && self.foot.is_none()
    }

    fn aims(&self) -> bool {
        true
    }

    fn talk(&self, at: &Where) -> Talk {
        let (wants, step) = match (self.shape, self.from, self.foot) {
            _ if !on_figure(at) => (NO_FIGURE, Step::default()),
            (Shape::Box, None, _) => ("Pick a corner of the box", Step::default()),
            (Shape::Box, Some(_), None) => ("Pick the opposite corner · Esc cancels", Step::Corner),
            (_, None, _) => ("Pick its middle", Step::default()),
            (_, Some(_), None) => ("Type the radius, or click how wide it is · Esc cancels", Step::Own("Radius")),
            (Shape::Ring, _, Some(_)) => {
                ("Type how thick it is, as a radius, or click on its edge · Esc cancels", Step::Own("Tube radius"))
            }
            _ => ("Type the height, or click how far away it is · Esc cancels", Step::Own("Height")),
        };
        let sizes = self.shape.sizes().iter();
        sizes.fold(Talk::new(wants).step(step), |talk, (field, name, at)| {
            let zero = *at == 2;
            let number = Number::length(self.sizes[*at].or(zero.then_some(0.0)));
            talk.number(field, name, if zero { number } else { number.or_pointer() })
        })
    }
}
