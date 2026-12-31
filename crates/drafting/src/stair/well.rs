//! The opening a stair needs in the floor it leads to (6.12, V402): over every step from which a head would else come too near to
//! the floor's underside. It is a solid of its own that is taken out of the floor, drawn in the stair's group on its figure, so it goes
//! with the stair wherever that goes, and with it when it is deleted. Round it is the piece of the turn, beside a flight that comes back
//! one rectangle, and round a quarter turn an L.

use super::{HEAD, Ring, corners};
use crate::combine::live;
use crate::extrude::{closed, seen_on, stood};
use crate::refs::TOL;
use crate::solids::shift::locked;
use ludwig_book::about::Role;
use ludwig_book::edit::Edit;
use ludwig_book::extent;
use ludwig_book::frame::Frame;
use ludwig_book::model::{Book, GroupId, Part};
use ludwig_book::part::By;
use ludwig_book::places::PartPlace;
use ludwig_math::angle;
use ludwig_math::vec::{Dir2, Point2, Vec2};
use ludwig_plane::curve::Circle;
use ludwig_plane::nest::Outline;
use ludwig_plane::path::{Path, Span};
use ludwig_sketchbook::tool::Cx;

/// How far it goes past both faces of the floor, so that nothing of it is left where the floor gets thicker by a little.
pub(super) const PAST: f64 = 100.0;
/// How far the top of what carries a floor may lie from the level: what is laid on it.
const LAID_ON: f64 = 300.0;

/// A step as it lies on the figure, and its top over the model's zero.
pub(crate) struct Step {
    pub outline: Path,
    pub top: f64,
    /// One of a landing or of the winders.
    pub corner: bool,
}

/// The floors at a height that a stair would come up through, each with its underside and its top.
pub(super) struct Floors<'a> {
    pub cut: Vec<(&'a Part, [f64; 2])>,
    /// Those that stay whole: they lie on a locked layer, or are one solid in several places, where a cut would show in all.
    pub kept: Vec<&'a Part>,
}

impl<'a> Floors<'a> {
    pub(super) fn over(cx: &Cx<'a>, frame: Frame, level: f64, steps: &[Step]) -> Self {
        let (mut cut, mut kept) = (Vec::new(), Vec::new());
        for part in live(cx) {
            let hit = part.def.places.iter().find_map(|p| {
                let [under, top] =
                    extent::heights(cx.book, part, p.pose).filter(|_| part.role(p) == Some(Role::Slab))?;
                let there = under < level - TOL.mm() && (top - level).abs() <= LAID_ON;
                (there && low(steps, under).iter().any(|s| lies_in(cx.book, part, p, frame, s))).then_some([under, top])
            });
            match hit {
                Some(ends) if part.def.places.len() == 1 && !locked(cx, part) => cut.push((part, ends)),
                Some(_) => kept.push(part),
                None => {}
            }
        }
        Self { cut, kept }
    }

    /// From the lowest underside to the highest top.
    pub(super) fn ends(&self) -> Option<[f64; 2]> {
        self.cut.iter().map(|(_, ends)| *ends).reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
    }
}

/// The steps with too little over a head below `under`, from the first of them up.
fn low(steps: &[Step], under: f64) -> &[Step] {
    let first = steps.iter().position(|s| under - s.top < HEAD as f64 - TOL.mm()).unwrap_or(steps.len());
    &steps[first..]
}

/// Whether the middle of the step is under what the floor is made of, and not under a hole that is there already.
fn lies_in(book: &Book, floor: &Part, place: &PartPlace, frame: Frame, step: &Step) -> bool {
    let inside = || {
        let corners: Vec<Point2> = step.outline.curves().iter().map(|c| c.at(0.0)).collect();
        let sum = corners.iter().fold(Vec2::ZERO, |all, p| all + (*p - Point2::ORIGIN));
        let at = stood(frame, Point2::ORIGIN + sum * (1.0 / corners.len() as f64), 0.0);
        let (origin, u, v, _) = place.pose.axes()?;
        let at = seen_on(Frame::Plane { origin, u, v }, at)?;
        let sheet = book.sheet(&floor.def.of)?;
        let holds = |id| Some(Outline::of(closed(sheet.item(id)?)?.curves(), TOL)?.holds(at));
        Some(holds(&floor.def.outline)? && !floor.def.holes.iter().any(|h| holds(h) == Some(true)))
    };
    inside().unwrap_or(false)
}

/// The outline of the opening in a floor whose underside is at `under`; `None` where every step has room over it.
pub(super) fn outline(steps: &[Step], under: f64) -> Option<Path> {
    let low = low(steps, under);
    let (first, last) = (low.first()?, low.last()?);
    let round = first.outline.curves().len() > 2 && first.outline.spans().any(|s| matches!(s, Span::Arc { .. }));
    if round {
        return sector(&first.outline, &last.outline, low.len());
    }
    let ring = match steps.iter().rposition(|s| s.corner) {
        // One flight alone is left under it, or there is but one.
        None => strip(&first.outline, &last.outline)?,
        Some(at) if steps.len() - low.len() > at => strip(&first.outline, &last.outline)?,
        Some(at) => turned(low, &steps[0].outline, &steps[at + 1].outline)?,
    };
    path(ring)
}

fn path((from, spans): Ring) -> Option<Path> {
    Path::new(from, &spans, TOL).ok()
}

/// The four corners of a tread, from the right end of its front edge round.
fn four(tread: &Path) -> Option<[Point2; 4]> {
    let all: Vec<Point2> = tread.curves().iter().map(|c| c.at(0.0)).collect();
    all.try_into().ok()
}

/// From the front of the one to the back of the other, in one flight.
fn strip(first: &Path, last: &Path) -> Option<Ring> {
    let ([a, .., d], [_, b, c, _]) = (four(first)?, four(last)?);
    Some(corners([a, b, c, d]))
}

/// What the low steps with a corner among them lie in: one rectangle where the stair comes back, an L where it turns by a quarter.
fn turned(low: &[Step], lower: &Path, upper: &Path) -> Option<Ring> {
    let ([a, b, _, d], [from, to, ..]) = (four(lower)?, four(upper)?);
    let (way, on) = (Dir2::new(b - a)?.vec(), Dir2::new(to - from)?.vec());
    let side = way.perp();
    let middle = a + (d - a) * 0.5;
    let bounds = |of: &mut dyn Iterator<Item = &Step>| {
        let mut all = [[f64::INFINITY, f64::NEG_INFINITY]; 2];
        for p in of.flat_map(|s| s.outline.curves()).map(|c| c.at(0.0) - middle) {
            for (reach, at) in all.iter_mut().zip([p.dot(way), p.dot(side)]) {
                *reach = [reach[0].min(at), reach[1].max(at)];
            }
        }
        all
    };
    let at = |[x, y]: [f64; 2]| middle + way * x + side * y;
    let [x, y] = bounds(&mut low.iter());
    let whole = [[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]];
    let first = low.iter().position(|s| s.corner)?;
    if on.dot(way) < -0.5 || first == 0 {
        return Some(corners(whole.map(at)));
    }
    // The lower flight lies along one side of it, and the upper one goes on from the corner.
    let [_, across] = bounds(&mut low[..first].iter());
    let [turn, _] = bounds(&mut low[first..].iter());
    let ring = if on.dot(side) > 0.0 {
        [[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [turn[0], y[1]], [turn[0], across[1]], [x[0], across[1]]]
    } else {
        [[x[0], across[0]], [turn[0], across[0]], [turn[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]]
    };
    Some(corners(ring.map(at)))
}

/// The piece of the turn from the front of the one to the back of the other; the whole round where that much of it is low.
fn sector(first: &Path, last: &Path, count: usize) -> Option<Path> {
    let arc = |of: &Path| {
        of.spans().find_map(|s| if let Span::Arc { center, to, ccw } = s { Some((center, to, ccw)) } else { None })
    };
    let ((center, end, ccw), (_, to, _)) = (arc(first)?, arc(last)?);
    let out = first.curves()[0].at(1.0);
    let step = angle::between(Dir2::new(out - center)?, Dir2::new(end - center)?).to_degrees();
    if step.abs() * count as f64 >= 360.0 - 1e-6 {
        return Path::from_circle(Circle::new(center, center.distance(out), TOL).ok()?, TOL).ok();
    }
    let eye = first.start();
    let mut spans = vec![Span::Line { to: out }, Span::Arc { center, to, ccw }];
    if first.curves().len() > 3 {
        let near = last.curves()[2].at(1.0);
        spans.extend([Span::Line { to: near }, Span::Arc { center, to: eye, ccw: !ccw }]);
    } else {
        spans.push(Span::Line { to: center });
    }
    path((eye, spans))
}

fn tied(book: &Book, part: &Part) -> Option<GroupId> {
    book.sheet(&part.def.of)?.item(&part.def.outline)?.tied.clone()
}

/// Whether the two are drawn in one group on one figure, as a stair and its opening are.
fn beside(book: &Book, one: &Part, other: &Part) -> bool {
    one.def.of == other.def.of && tied(book, one).is_some_and(|group| tied(book, other) == Some(group))
}

fn is(part: &Part, role: Role) -> bool {
    part.def.places.iter().all(|p| part.role(p) == Some(role))
}

/// The stair whose opening `tool` is.
pub(crate) fn stair_of<'a>(cx: &Cx<'a>, tool: &Part) -> Option<&'a Part> {
    let stair = |p: &&Part| is(p, Role::Stair) && beside(cx.book, p, tool);
    if is(tool, Role::Opening) { live(cx).find(stair) } else { None }
}

/// The opening of this stair, once its steps lie anew and its floor's underside goes up `by`: drawn as they need it now.
pub(crate) fn again(cx: &Cx, stair: &Part, steps: &[Step], by: f64) -> Option<Edit> {
    let tool = live(cx).find(|p| is(p, Role::Opening) && beside(cx.book, p, stair))?;
    let cut = |p: &&Part| p.def.with.iter().any(|w| w.by == By::Cut && w.part.0 == tool.meta.id);
    let under = live(cx).filter(cut).filter_map(|p| Some(extent::heights(cx.book, p, p.def.places.first()?.pose)?[0]));
    let path = outline(steps, under.reduce(f64::min)? + by)?;
    let was = closed(cx.book.sheet(&tool.def.of)?.item(&tool.def.outline)?)?;
    (path != was).then(|| Edit::Reshape { sheet: tool.def.of.clone(), id: tool.def.outline.clone(), path })
}
