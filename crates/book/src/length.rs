//! The whole of what a figure draws by its profile alone: a part that is long along its depth and leans or lies, such as a
//! bar, seen square to the figure as one closed line round it. And a part that stands elsewhere than it is drawn, with its
//! paths at each such place (V224). Both are made from the solid, as its outline is drawn, so they are in no sheet and never
//! out of date.
//!
//! Every page carries this, so it is plain loops: with iterators it was 1.7 KB more, packed.

use crate::frame::{AXIS_TOL, Frame};
use crate::model::{Anchor, Body, Book, How, Item, Path, Place, Sheet};
use crate::{Point2, Vec2, Vec3};
use ludwig_math::tol::{RESOLUTION, Tol};
use ludwig_math::vec::Dir2;
use ludwig_plane::curve::Curve;
use ludwig_plane::path::{self, Span};

/// How many points stand for a curve where it closes an end; an arc's widest places are exact.
const ROUND: u32 = 24;
/// How many times as long as its profile is wide a part is, at least, to be drawn by its profile.
const LONG: f64 = 2.0;

/// The items for each place of each such part drawn on `figure`. One that lies and is split along its length is left out.
pub fn items(book: &Book, figure: &Sheet) -> Vec<Item> {
    let mut out = Vec::new();
    let Anchor::View { frame: Frame::Plane { origin, u, v }, .. } = figure.head.anchor else { return out };
    for part in book.parts.iter() {
        if part.meta.deleted || part.def.of.0 != figure.head.meta.id {
            continue;
        }
        for place in part.def.places.iter() {
            let Some((at, right, up, through)) = place.pose.axes() else { continue };
            if part.hidden(book, place) {
                continue;
            }
            let mirrored = place.pose.mirrored;
            if through.cross(u.cross(v)).length() <= AXIS_TOL {
                let by = at - origin;
                let right = if mirrored { -right } else { right };
                let by = Place { a: right.dot(u), b: right.dot(v), t: Vec2::new(by.dot(u), by.dot(v)) };
                if through.dot(u.cross(v)) < 0.0 || (!mirrored && lies(&by)) {
                    continue;
                }
                for path in part.def.paths() {
                    let Some(item) = figure.item(path) else { continue };
                    let nonce = [by.a, by.b, by.t.x, by.t.y].into_iter().fold(NONCE, told);
                    let id = format!("stands/{}/{}/{}", part.meta.id, place.id.0, path.0);
                    let onto = crate::placed::Onto { place: by, mirrored };
                    let mut copy = made(item, id, nonce ^ u32::from(mirrored), onto.of(&item.place));
                    if mirrored {
                        copy.body = onto.turned(&item.body).into_owned();
                    }
                    out.push(copy);
                }
                continue;
            }
            let How::Depth(depth) = part.def.how else { continue };
            if !part.def.halves.is_empty() {
                continue;
            }
            let Some(item) = figure.item(&part.def.outline) else { continue };
            let Body::Path(drawn) = &item.body else { continue };
            let onto = |way: Vec3| Vec2::new(way.dot(u), way.dot(v));
            let seen = Seen { at: onto(at - origin), right: onto(right), up: onto(up), far: onto(through * depth) };
            let Some((line, nonce)) = seen.round(&drawn.path, depth) else { continue };
            let item = Item { body: Body::Path(Path::new(line, drawn.scale)), ..item.clone() };
            out.push(made(&item, format!("length/{}/{}", part.meta.id, place.id.0), nonce, Place::IDENTITY));
        }
    }
    out
}

/// Whether a part so placed is where it is drawn.
fn lies(by: &Place) -> bool {
    (by.a - 1.0).abs() <= AXIS_TOL && by.b.abs() <= AXIS_TOL && by.t.length() <= RESOLUTION
}

/// An item like `item`, in no sheet.
fn made(item: &Item, id: String, nonce: u32, place: Place) -> Item {
    let mut item = Item { place, ..item.clone() };
    item.meta.id = id;
    item.meta.nonce ^= nonce;
    (item.tied, item.light, item.burn, item.veil) = (None, None, None, None);
    item
}

const NONCE: u32 = 0x811c_9dc5;

/// The nonce that goes on from this one with another number.
fn told(nonce: u32, n: f64) -> u32 {
    let bits = n.to_bits();
    let high = (nonce ^ (bits >> 32) as u32).wrapping_mul(0x0100_0193);
    (high ^ bits as u32).wrapping_mul(0x0100_0193)
}

/// How a figure sees a part: where the profile's zero lies, its two axes, and its other end from the first.
struct Seen {
    at: Vec2,
    right: Vec2,
    up: Vec2,
    far: Vec2,
}

impl Seen {
    /// The line round it, and a number that is another when that is.
    fn round(&self, profile: &path::Path, depth: f64) -> Option<(path::Path, u32)> {
        // The way across the profile that is seen square to its length, where it is as wide as it shows.
        let across = self.far.perp();
        let widest = Dir2::new(Vec2::new(self.right.dot(across), self.up.dot(across)))?.vec();
        let mut points = Vec::new();
        for curve in profile.curves() {
            let steps = if matches!(curve, Curve::Seg(_)) { 1 } else { ROUND };
            for i in 0..=steps {
                points.push(curve.at(f64::from(i) / f64::from(steps)));
            }
            if let Curve::Arc(a) = curve {
                for r in [a.radius(), -a.radius()] {
                    let p = a.center() + widest * r;
                    if a.nearest(p).is_some_and(|(_, q)| q.distance(p) <= RESOLUTION) {
                        points.push(p);
                    }
                }
            }
        }
        let (mut least, mut most) = (*points.first()?, *points.first()?);
        for i in 0..points.len() {
            let p = points[i];
            least = Point2::new(least.x.min(p.x), least.y.min(p.y));
            most = Point2::new(most.x.max(p.x), most.y.max(p.y));
            points[i] = Point2::ORIGIN + self.at + self.right * p.x + self.up * p.y;
            points.push(points[i] + self.far);
        }
        if depth.abs() < LONG * (most.x - least.x).max(most.y - least.y) {
            return None;
        }
        line(&points)
    }
}

/// The tightest line round `points`, counter-clockwise, without those that lie on a side of it: from one corner to the point
/// that has none to its right, until it is back.
fn line(points: &[Point2]) -> Option<(path::Path, u32)> {
    let mut start = *points.first()?;
    for p in points {
        if p.x < start.x || p.x == start.x && p.y < start.y {
            start = *p;
        }
    }
    let (mut at, mut spans, mut nonce) = (start, Vec::new(), NONCE);
    while spans.len() < points.len() {
        let mut to = at;
        for &p in points {
            let (way, other) = (to - at, p - at);
            let (long, off) = (other.length(), way.cross(other));
            if long <= RESOLUTION {
                continue;
            }
            // As good as on the line, the farther one is the corner.
            let level = RESOLUTION * long.max(way.length());
            if to == at || off < -level || off <= level && long > way.length() {
                to = p;
            }
        }
        if to.distance(start) <= RESOLUTION {
            to = start;
        }
        spans.push(Span::Line { to });
        for n in [to.x, to.y] {
            nonce = told(nonce, n);
        }
        if to == start {
            return Some((path::Path::new(start, &spans, Tol::RESOLUTION).ok()?, nonce));
        }
        at = to;
    }
    None
}
