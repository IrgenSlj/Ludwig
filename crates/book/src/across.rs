//! A line of one drawing as it stands in the views that every project has (2.36, V413, V436). The line is drawn once, on its own drawing;
//! each view that goes with the solids shows it from its own side, and a pick of it there is a pick of the line. What stands there is an
//! item like any other, so a page, a dimension and a file read it, but it follows: [`crate::edit`] brings it up after every change, no file
//! has it, and no hand changes it there.
//!
//! The planes lie along each other or square to each other, so nothing is guessed. Seen face on, a line is itself, moved or turned over.
//! Seen along its plane it is straight, from its least place to its greatest, and where all of it lies as deep it says how deep. What is
//! drawn on a plane that leans is not there.

use crate::card::joined;
use crate::frame::{Frame, tidy, whole};
use crate::hit::Shape;
use crate::model::{Anchor, Body, Book, Item, ItemId, Path, Place, Sheet, SheetId, View};
use crate::outline::path_points;
use crate::placed::{self, DEEPEST};
use crate::refused::EditError;
use crate::section;
use crate::{Point2, Vec2, Vec3};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_plane::curve::Curve;
use ludwig_plane::guide::{Guide, meets};
use ludwig_plane::parts::{Spot, cut};
use ludwig_plane::path::{self, Span};
use ludwig_plane::place::Motion;

/// What the id of a line that follows begins with, before the number of its piece, its drawing and its own id there.
const LINE: &str = "line/";
const TOL: Tol = Tol::RESOLUTION;

/// The line that the item `id` of a view stands for: its drawing, and its id there.
pub fn line_of<'a>(sheet: &Sheet, id: &'a str) -> Option<(&'a str, &'a str)> {
    named(id).filter(|_| sheet.head.stands.is_some())
}

/// Whether an item of a view stands for a line of another drawing.
pub fn is_line(sheet: &Sheet, item: &Item) -> bool {
    line_of(sheet, &item.meta.id).is_some()
}

/// The drawing and the line that an id names, if it is of a line that follows.
pub(crate) fn named(id: &str) -> Option<(&str, &str)> {
    let (_, rest) = id.strip_prefix(LINE)?.split_once('/')?;
    rest.split_once('/')
}

/// An item that is there and that was drawn on this sheet, for what is made from it or changes it.
pub(crate) fn drawn<'a>(book: &Book, sheet: &'a Sheet, id: &ItemId) -> Result<&'a Item, EditError> {
    if let Some((of, _)) = line_of(sheet, &id.0) {
        let of = book.sheet(&SheetId(of.into())).map_or(of, |s| &s.head.name);
        return Err(EditError::Elsewhere(of.into()));
    }
    sheet.item(id).filter(|i| !i.meta.deleted).ok_or_else(|| EditError::NoItem(id.clone()))
}

/// What was drawn on a sheet and is saved with it: all but what stands for a line of another.
pub fn saved(sheet: &Sheet) -> impl Iterator<Item = &Item> {
    sheet.items.iter().filter(|i| !is_line(sheet, i))
}

/// Whether the lines of a drawing are of the model, as its solids are. Those of a sheet that is put away are not, nor those of one filled
/// from the solids, unless every project has it: what is drawn on that lies in the model too.
pub fn of_model(sheet: &Sheet) -> bool {
    !sheet.head.hidden && in_model(sheet)
}

/// The same, put away or not.
pub fn in_model(sheet: &Sheet) -> bool {
    let drawn = sheet.head.shows.is_none() || sheet.head.stands.is_some();
    drawn && placed::listed(sheet) && placed::is_figure(sheet) && placed::seen_as(sheet).is_some()
}

/// What of such a drawing is a line of its own: no outline of a solid, as the solid stands for it, and nothing that follows.
pub(crate) fn lines<'a>(book: &'a Book, sheet: &'a Sheet) -> impl Iterator<Item = &'a Item> {
    loose(book, sheet).filter(|i| matches!(i.body, Body::Stroke(_) | Body::Line(_) | Body::Path(_) | Body::View(_)))
}

/// The same with its hatches and texts: they lie in the model where they are drawn, and stand in no other view.
pub(crate) fn loose<'a>(book: &'a Book, sheet: &'a Sheet) -> impl Iterator<Item = &'a Item> {
    let parts = book.parts.iter().filter(|p| !p.meta.deleted && p.def.of.0 == sheet.head.meta.id);
    let mut made: Vec<&str> = parts.flat_map(|p| p.def.drawn().map(|line| line.0.as_str())).collect();
    sort_by(&mut made, |a, b| a.cmp(b));
    sheet.live().filter(move |i| {
        let lies = matches!(
            i.body,
            Body::Stroke(_) | Body::Line(_) | Body::Path(_) | Body::View(_) | Body::Hatch(_) | Body::Note(_)
        );
        lies && made.binary_search(&i.meta.id.as_str()).is_err() && !section::is_cut(sheet, i) && !is_line(sheet, i)
    })
}

/// A view that shows the lines of the others.
pub(crate) struct Onto<'a> {
    sheet: &'a str,
    zero: Axes,
    cut: Option<Cut>,
}

/// How deep a section cuts, over the zero of its view, and whether it shows what lies beyond.
#[derive(Clone, Copy)]
struct Cut {
    deep: f64,
    beyond: bool,
}

impl<'a> Onto<'a> {
    /// `None` for a sheet that shows none.
    pub fn of(sheet: &'a Sheet) -> Option<Self> {
        sheet.head.stands.filter(|_| !sheet.head.meta.deleted)?;
        let deep = match &sheet.head.anchor {
            Anchor::View { frame, .. } => section::off(sheet, frame),
            _ => return None,
        };
        let shows = section::cuts(&sheet.head);
        Some(Self {
            sheet: &sheet.head.meta.id,
            zero: Axes::of(&section::zero(sheet)?)?,
            cut: shows.map(|shows| Cut { deep, beyond: shows.beyond }),
        })
    }

    /// `item` of `from` as it stands here, in as many pieces as the cut leaves of it.
    pub fn stand(&self, book: &Book, from: &Sheet, item: &Item) -> Vec<Item> {
        if from.head.meta.id == self.sheet {
            return Vec::new();
        }
        let Some(own) = section::plane_of(from, item).and_then(|plane| Axes::of(&plane)) else { return Vec::new() };
        let id = |n: usize| format!("{LINE}{n}/{}", joined(&[&from.head.meta.id, &item.meta.id], "/"));
        match own.seen_from(&self.zero) {
            Some(Lies::FaceOn { to, deep }) if self.shows([deep; 2]) => {
                let Some((body, place)) = to.body(item) else { return Vec::new() };
                vec![follower(item, id(0), body, place, Some(tidy(deep)))]
            }
            Some(Lies::EdgeOn { to, edge, off }) => {
                let at = |s: f64| Point2::new(edge.x * s - edge.y * off, edge.y * s + edge.x * off);
                let Some((like, scale)) = look(book, item, 1.0, 0) else { return Vec::new() };
                let straight = |run: &Run| {
                    let [from, till] = run.along.map(at);
                    path::Path::new(from, &[Span::Line { to: till }], TOL).ok()
                };
                let runs = self.runs(book, item, &to);
                let drawn = runs.iter().filter_map(|run| Some((straight(run)?, run.deep)));
                let made = drawn.enumerate().map(|(n, (path, [least, most]))| {
                    let high = (most - least <= TOL.mm()).then(|| tidy(least));
                    let mut made = follower(item, id(n), Body::Path(Path::new(path, scale)), Place::IDENTITY, high);
                    made.draw_with(like.pen());
                    made.on = item.on.clone().or_else(|| like.on.clone());
                    made
                });
                made.collect()
            }
            _ => Vec::new(),
        }
    }

    /// The stretches that the piece `n` of an item here is seen as, each with how deep it lies, where that hangs on the place.
    fn deep(&self, book: &Book, from: &Sheet, item: &Item, n: usize) -> Option<Vec<Deep>> {
        let own = section::plane_of(from, item).and_then(|plane| Axes::of(&plane))?;
        let Lies::EdgeOn { to, edge, off } = own.seen_from(&self.zero)? else { return None };
        let runs = self.runs(book, item, &to).into_iter().map(|run| run.along);
        let whole = runs.filter(|along| along[1] - along[0] > TOL.mm()).nth(n)?;
        let at = |s: f64| Point2::new(edge.x * s - edge.y * off, edge.y * s + edge.x * off);
        let mut lines = Vec::new();
        chains(&Shape::of(book, item), &to, &mut |a, b| lines.extend(self.beyond([a, b])));
        let deep = |[a, b]: [Point2; 2]| {
            let [a, b] = if a.x <= b.x { [a, b] } else { [b, a] };
            let inside = whole[0] - TOL.mm() <= a.x && b.x <= whole[1] + TOL.mm();
            let along = [a.x, b.x].map(|s| (s - whole[0]) / (whole[1] - whole[0]));
            inside.then(|| Deep { ends: [at(a.x), at(b.x)], deep: [a.y, b.y], along })
        };
        Some(lines.into_iter().filter_map(deep).collect())
    }

    /// Whether something all of which lies between these depths is seen whole.
    fn shows(&self, [least, most]: [f64; 2]) -> bool {
        self.cut.is_none_or(|cut| most <= cut.deep + TOL.mm() && (cut.beyond || least >= cut.deep - TOL.mm()))
    }

    /// The stretches of an item along the edge of its plane that are seen, from the least on, those that meet as one.
    fn runs(&self, book: &Book, item: &Item, to: &Place2) -> Vec<Run> {
        let mut all = Vec::new();
        match &item.body {
            Body::Path(p) => self.path(&p.path, &to.after(&item.place), &mut all),
            _ => self.shape(&Shape::of(book, item), to, &mut all),
        }
        sort_by(&mut all, |a, b| a.along[0].total_cmp(&b.along[0]));
        let mut runs: Vec<Run> = Vec::new();
        for run in all {
            match runs.last_mut().filter(|last| run.along[0] <= last.along[1] + TOL.mm()) {
                Some(last) => {
                    last.along[1] = last.along[1].max(run.along[1]);
                    last.deep = [last.deep[0].min(run.deep[0]), last.deep[1].max(run.deep[1])];
                }
                None => runs.push(run),
            }
        }
        runs
    }

    /// What has a line in a shape: no text, no picture, and of an area its rim, as 3D has it.
    fn shape(&self, shape: &Shape, to: &Place2, out: &mut Vec<Run>) {
        match shape {
            Shape::Path { path, place, .. } => self.path(&path.path, &to.after(place), out),
            Shape::Seen(all) | Shape::Framed(_, all) => all.iter().for_each(|(_, shape)| self.shape(shape, to, out)),
            _ => chains(shape, to, &mut |a, b| out.extend(self.beyond([a, b]).map(Run::of))),
        }
    }

    /// What is seen from one point to another, each as far along as `x` and as deep as `y`.
    fn beyond(&self, [a, b]: [Point2; 2]) -> Option<[Point2; 2]> {
        let run = Run::of([a, b]);
        if self.shows(run.deep) {
            return Some([a, b]);
        }
        let cut = self.cut.filter(|cut| cut.beyond && run.deep[0] <= cut.deep)?;
        let at = |far: Point2, near: Point2| {
            let x = far.lerp(near, (cut.deep - far.y) / (near.y - far.y)).x;
            Point2::new(x, cut.deep)
        };
        Some(if a.y <= b.y { [a, at(a, b)] } else { [at(b, a), b] })
    }

    fn path(&self, path: &path::Path, to: &Place2, out: &mut Vec<Run>) {
        let Some(path) = to.motion().and_then(|motion| motion.path(path, TOL).ok()) else { return };
        let circle = path.circle().map(Curve::Circle);
        let curves = circle.as_ref().map_or(path.curves(), std::slice::from_ref);
        if let Some(line) = self.cut.filter(|cut| cut.beyond).map(|cut| cut.deep) {
            let level = Guide { through: Point2::new(0.0, line), deg: 0 };
            let spots = curves
                .iter()
                .enumerate()
                .flat_map(|(span, curve)| meets(&level, curve, TOL).into_iter().map(move |(t, _)| Spot { span, t }));
            if let Ok(made) = cut(&path, &spots.collect::<Vec<_>>(), TOL) {
                let beyond = made
                    .pieces
                    .iter()
                    .filter(|piece| self.shows(Run::round(&piece.curve).deep) || piece.curve.at(0.5).y <= line);
                return out.extend(beyond.map(|piece| Run::round(&piece.curve)));
            }
        }
        out.extend(curves.iter().map(Run::round).filter(|run| self.shows(run.deep)));
    }
}

/// A straight stretch of a line that goes away from the eye, as its view shows it.
pub(crate) struct Deep {
    pub ends: [Point2; 2],
    /// How deep each end lies, over the zero of the view.
    pub deep: [f64; 2],
    /// Where on the item each end is, from 0 to 1.
    pub along: [f64; 2],
}

/// What a line that goes away from the eye is made of in its view: an item that stands for a line of another drawing there.
pub(crate) fn deep(book: &Book, sheet: &Sheet, item: &Item) -> Vec<Deep> {
    let found = || {
        let (n, _) = item.meta.id.strip_prefix(LINE)?.split_once('/')?;
        let (of, id) = line_of(sheet, &item.meta.id)?;
        let from = book.sheet(&SheetId(of.into()))?;
        Onto::of(sheet)?.deep(book, from, from.item(&ItemId(id.into()))?, n.parse().ok()?)
    };
    found().unwrap_or_default()
}

/// Every stretch of the lines of a shape, each after `to`, a bent one in short straight ones.
fn chains(shape: &Shape, to: &Place2, met: &mut dyn FnMut(Point2, Point2)) {
    let mut chain = |points: &mut dyn Iterator<Item = Point2>| {
        let mut last = None;
        for now in points.map(|p| to.point(p)) {
            if let Some(last) = last.replace(now) {
                met(last, now);
            }
        }
    };
    match shape {
        Shape::Line(nodes) => chain(&mut nodes.iter().map(|n| n.at)),
        Shape::Stretches(all) => all.iter().for_each(|kept| chain(&mut kept.nodes.iter().map(|n| n.at))),
        Shape::Area(rings) | Shape::Edge(rings) => {
            rings.iter().for_each(|ring| chain(&mut ring.iter().chain(ring.first()).copied()));
        }
        Shape::Path { path, place, .. } => {
            chain(&mut path_points(path).into_iter().map(|p| place.apply(p)));
        }
        Shape::Seen(all) | Shape::Framed(_, all) => all.iter().for_each(|(_, shape)| chains(shape, to, met)),
        Shape::Quad(_) => {}
    }
}

/// A stretch along the edge of a plane, and how deep it lies, both from the least to the greatest.
struct Run {
    along: [f64; 2],
    deep: [f64; 2],
}

impl Run {
    fn of([a, b]: [Point2; 2]) -> Self {
        Self { along: [a.x.min(b.x), a.x.max(b.x)], deep: [a.y.min(b.y), a.y.max(b.y)] }
    }

    fn round(curve: &Curve) -> Self {
        let b = curve.bbox();
        Self::of([b.min, b.max])
    }
}

/// A plane by where its 0,0 is and its three ways: to the right, up, and towards who looks at it.
struct Axes {
    at: Vec3,
    ways: [Vec3; 3],
}

/// How a plane lies to who looks at a view.
enum Lies {
    /// Along the view: where each of its points is on the view, and how deep all of them are.
    FaceOn { to: Place2, deep: f64 },
    /// Square to it: each of its points by how far it is along the edge that is seen and how deep; the way of that edge on the view, and how
    /// far to the left of 0,0 it passes.
    EdgeOn { to: Place2, edge: Vec2, off: f64 },
}

impl Axes {
    fn of(frame: &Frame) -> Option<Self> {
        let Frame::Plane { origin, u, v } = *frame else { return None };
        Some(Self { at: origin.to_vec(), ways: [u, v, u.cross(v)] })
    }

    /// How this plane is seen from another; `None` for one that leans.
    fn seen_from(&self, view: &Self) -> Option<Lies> {
        let [right, up, near] = view.ways.map(|way| self.ways.map(|own| whole(own.dot(way))));
        let at = view.ways.map(|way| (self.at - view.at).dot(way));
        if near[0] == 0.0 && near[1] == 0.0 {
            return Some(Lies::FaceOn { to: Place2::of(right, up, Vec2::new(at[0], at[1])), deep: at[2] });
        }
        if near[2] != 0.0 {
            return None;
        }
        // Its edge runs square to the way it faces, to the right, or up where it stands upright.
        let edge = Vec2::new(up[2], -right[2]);
        let edge = if edge.x < 0.0 || edge.x == 0.0 && edge.y < 0.0 { edge * -1.0 } else { edge };
        let along = [0, 1, 2].map(|i| whole(edge.x * right[i] + edge.y * up[i]));
        let on = Vec2::new(at[0], at[1]);
        Some(Lies::EdgeOn { to: Place2::of(along, near, Vec2::new(edge.dot(on), at[2])), edge, off: edge.cross(on) })
    }
}

/// Where a plane puts its points on another that lies along it: a place, for some after they are turned over ([`crate::turned`]).
#[derive(Clone, Copy)]
struct Place2 {
    place: Place,
    over: bool,
}

impl Place2 {
    fn of([a, c, _]: [f64; 3], [b, d, _]: [f64; 3], t: Vec2) -> Self {
        Self { place: Place { a, b, t }, over: a * d - c * b < 0.0 }
    }

    /// The same for what lies on that plane at a place of its own.
    fn after(&self, own: &Place) -> Self {
        let own = if self.over { Place { a: own.a, b: -own.b, t: Vec2::new(own.t.x, -own.t.y) } } else { *own };
        Self { place: self.place.after(&own), over: self.over }
    }

    fn point(&self, p: Point2) -> Point2 {
        self.place.apply(if self.over { Point2::new(p.x, -p.y) } else { p })
    }

    fn motion(&self) -> Option<Motion> {
        let Place { a, b, t } = self.place;
        if self.over { Motion::flipped(a, b, t) } else { Motion::similar(a, b, t) }.ok()
    }

    /// An item's body as it is seen there, and its place.
    fn body(&self, item: &Item) -> Option<(Body, Place)> {
        let place = self.after(&item.place).place;
        if !self.over {
            return Some((item.body.clone(), place));
        }
        match &item.body {
            Body::Path(p) => {
                let over = Motion::flipped(1.0, 0.0, Vec2::ZERO).ok()?.path(&p.path, TOL).ok()?;
                Some((Body::Path(Path { path: over, ..p.clone() }), place))
            }
            // A copy is turned over across its upright line, not its level one.
            Body::View(v) => {
                let body = Body::View(View { mirrored: !v.mirrored, ..v.clone() });
                Some((body, Place { a: -place.a, b: -place.b, t: place.t }))
            }
            body => Some((body.turned_over()?, place)),
        }
    }
}

/// The line whose look a straight one takes, and its scale there: the item's own, or the first that a copy shows.
fn look<'a>(book: &'a Book, item: &'a Item, k: f64, deep: usize) -> Option<(&'a Item, f64)> {
    let k = k * item.place.scale();
    match &item.body {
        Body::Path(p) => Some((item, p.scale * k)),
        Body::Line(l) => Some((item, l.scale * k)),
        Body::Stroke(s) => Some((item, s.scale * k)),
        Body::View(v) if deep < DEEPEST => {
            book.sheet(&v.of)?.live().find_map(|item| look(book, item, k / v.scale, deep + 1))
        }
        _ => None,
    }
}

/// What stands for `item`. It is known by the state of that, and of where it came to lie, so what is kept of it is found again or made anew.
fn follower(item: &Item, id: String, body: Body, place: Place, high: Option<f64>) -> Item {
    let mut made = Item { body, place, high, tied: None, veil: None, ..item.clone() };
    let mut mark = u64::from(item.meta.nonce);
    let mut add = |n: f64| mark = (mark ^ (n + 0.0).to_bits()).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
    [place.a, place.b, place.t.x, place.t.y, high.unwrap_or(f64::MAX)].into_iter().for_each(&mut add);
    if let Body::Path(p) = &made.body {
        [p.path.start(), p.path.end()].iter().for_each(|p| [p.x, p.y].into_iter().for_each(&mut add));
    }
    (made.meta.id, made.meta.nonce) = (id, (mark ^ mark >> 32) as u32);
    made
}
