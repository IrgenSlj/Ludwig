//! Where solids stand: the place picked of one that stands in several, its outline as the figure in hand sees it, and a place
//! carried by a motion in that figure's plane.

use crate::extrude;
use crate::refs::TOL;
use ludwig_book::extent;
use ludwig_book::frame::Frame;
use ludwig_book::json::Fields;
use ludwig_book::model::Part;
use ludwig_book::outline;
use ludwig_book::paint::SELECT;
use ludwig_book::part::How;
use ludwig_book::places::{PartPlace, PlaceId};
use ludwig_plane::path::Path;
use ludwig_plane::place::Motion;
use ludwig_sketchbook::tool::{Cx, GUIDE, Piece3};
use ludwig_sketchbook::{Point2, Vec2, Vec3};

/// A solid that a command takes, at one of its places or, without one, at all of them.
pub(crate) type Taken<'a> = (&'a Part, Option<PlaceId>);

/// The place picked, where the solid stands in others too.
pub(crate) fn one_of(part: &Part, place: Option<PlaceId>) -> Option<PlaceId> {
    place.filter(|id| part.def.places.len() > 1 && part.def.places.find(*id).is_some())
}

/// The `place` that a call names of the one solid it names.
pub(crate) fn placed(f: &Fields, parts: &[&Part]) -> Result<Option<PlaceId>, String> {
    let Some(place) = f.opt("place").map_err(|e| e.to_string())? else { return Ok(None) };
    let [part] = parts else { return Err("`place` is of one solid: name that one alone".into()) };
    if part.def.places.find(place).is_none() {
        return Err(no_place(part, place));
    }
    Ok(one_of(part, Some(place)))
}

pub(crate) fn no_place(part: &Part, place: PlaceId) -> String {
    let all: Vec<String> = part.def.places.iter().map(|p| p.id.0.to_string()).collect();
    format!("{} has no place {}; its places: {}", part.def.name, place.0, all.join(", "))
}

/// The places that are taken.
pub(super) fn places<'a>((part, only): Taken<'a>) -> impl Iterator<Item = &'a PartPlace> {
    part.def.places.iter().filter(move |p| only.is_none_or(|id| id == p.id))
}

/// The outlines of a solid where it stands, as they are seen on the figure in hand: of those places that lie level with it.
pub(crate) fn outlines(cx: &Cx, (part, only): Taken) -> Vec<Path> {
    let seen = || {
        let (_, figure) = extrude::figure(cx).ok()?;
        let path = extrude::closed(cx.book.sheet(&part.def.of)?.item(&part.def.outline)?)?;
        Some(places((part, only)).filter_map(|p| level(&p.frame, &figure)?.path(&path, TOL).ok()).collect())
    };
    seen().unwrap_or_default()
}

/// The motion in `figure`'s plane that lays what is drawn on it where `at` has it; `None` where the two are not level.
fn level(at: &Frame, figure: &Frame) -> Option<Motion> {
    let (Frame::Plane { origin, u, v }, Frame::Plane { origin: zero, u: x, v: y }) = (*at, *figure) else {
        return None;
    };
    if u.cross(v).dot(x.cross(y)) < 1.0 - LEVEL {
        return None;
    }
    let by = origin - zero;
    Motion::similar(u.dot(x), u.dot(y), Vec2::new(by.dot(x), by.dot(y))).ok()
}

/// How far from 1 the cosine between two planes may be that are level with one another.
const LEVEL: f64 = 1e-12;

/// `at` carried by a motion in `figure`'s plane, as high over that plane as it was.
pub(crate) fn carried(at: &Frame, figure: &Frame, by: &Motion) -> Option<Frame> {
    let (Frame::Plane { origin, u, v }, Frame::Plane { origin: zero, u: x, v: y }) = (*at, *figure) else {
        return None;
    };
    let (a, b, to) = by.as_similar()?;
    let step = x * to.x + y * to.y;
    if (a, b) == (1.0, 0.0) {
        return Some(Frame::Plane { origin: origin + step, u, v });
    }
    let turned = |w: Vec3| {
        let (c, s) = (w.dot(x), w.dot(y));
        w + x * (a * c - b * s - c) + y * (b * c + a * s - s)
    };
    Some(Frame::Plane { origin: zero + turned(origin - zero) + step, u: turned(u), v: turned(v) })
}

/// A motion in the plane of the figure in hand, and how far square to it.
#[derive(Clone, Copy)]
pub(crate) struct Carry {
    pub motion: Motion,
    pub rise: f64,
}

impl Carry {
    pub(super) fn of(&self, at: &Frame, figure: &Frame) -> Option<Frame> {
        let (Frame::Plane { origin, u, v }, Frame::Plane { u: x, v: y, .. }) =
            (carried(at, figure, &self.motion)?, *figure)
        else {
            return None;
        };
        Some(Frame::Plane { origin: origin + x.cross(y) * self.rise, u, v })
    }
}

/// The edges of a solid in the model, where it stands or, with `by`, where that takes it: its outline at both ends, and up from
/// each corner of it. One that is turned about an axis shows its outline.
pub(crate) fn edges(cx: &Cx, (part, only): Taken, by: Option<&Carry>) -> Vec<Piece3> {
    let shown = || {
        let (_, figure) = extrude::figure(cx).ok()?;
        let path = extrude::closed(cx.book.sheet(&part.def.of)?.item(&part.def.outline)?)?;
        let ring = outline::points(&path);
        let ends = if let How::Depth(depth) = part.def.how { vec![0.0, depth] } else { vec![0.0] };
        let mut all = Vec::new();
        for place in places((part, only)) {
            let Frame::Plane { origin, u, v } = by.map_or(Some(place.frame), |by| by.of(&place.frame, &figure))? else {
                return None;
            };
            let at = |p: Point2, high: f64| origin + u * p.x + v * p.y + u.cross(v) * high;
            let edge = |ends| Piece3 { ends, colour: SELECT };
            for &end in &ends {
                all.extend(ring.windows(2).map(|side| edge([at(side[0], end), at(side[1], end)])));
            }
            if let [low, high] = ends[..] {
                all.extend(path.spans().map(|side| edge([at(side.to(), low), at(side.to(), high)])));
            }
        }
        Some(all)
    };
    shown().unwrap_or_default()
}

/// A line in the model between two places of the figure in hand, each so high over it.
pub(crate) fn line(cx: &Cx, ends: [(Point2, f64); 2]) -> Option<Piece3> {
    let (_, Frame::Plane { origin, u, v }) = extrude::figure(cx).ok()? else { return None };
    Some(Piece3 { ends: ends.map(|(p, high)| origin + u * p.x + v * p.y + u.cross(v) * high), colour: GUIDE })
}

/// `at` as it lies to `was`, but to `now`.
pub(super) fn along_with(at: &Frame, was: &Frame, now: &Frame) -> Option<Frame> {
    let (Frame::Plane { origin, u, v }, Frame::Plane { origin: zero, u: x, v: y }) = (*at, *was) else {
        return None;
    };
    let Frame::Plane { origin: onto, u: to_x, v: to_y } = *now else { return None };
    let turned = |w: Vec3| to_x * w.dot(x) + to_y * w.dot(y) + to_x.cross(to_y) * w.dot(x.cross(y));
    Some(Frame::Plane { origin: onto + turned(origin - zero), u: turned(u), v: turned(v) })
}

/// The middle of the solids as they are seen on the figure in hand; `None` where the drawing does not give it.
pub(super) fn middle(cx: &Cx, taken: &[Taken], figure: &Frame) -> Option<Point2> {
    let Frame::Plane { origin, u, v } = *figure else { return None };
    let mid = |way: Vec3| {
        let [mut low, mut high] = [f64::INFINITY, f64::NEG_INFINITY];
        for (part, place) in taken.iter().flat_map(|of| places(*of).map(move |at| (of.0, at))) {
            let [least, most] = extent::along(cx.book, part, &place.frame, way)?;
            [low, high] = [low.min(least), high.max(most)];
        }
        let mid = (low + high) / 2.0 - origin.to_vec().dot(way);
        mid.is_finite().then_some(mid)
    };
    Some(Point2::new(mid(u)?, mid(v)?))
}
