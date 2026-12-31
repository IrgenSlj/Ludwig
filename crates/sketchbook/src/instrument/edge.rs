//! Edges: what a stroke is held to, in an instrument's own mm.
//!
//! A stroke is held when it starts near an edge, and stays held until it ends (see [`Held`]). At a corner it goes on
//! along the next edge once the pen follows that one ([`TURN_PX`]). Each point is then
//! moved onto the edge: the foot on a straight edge, kept within its ends; the point along its ray from the centre
//! on a round edge or a template hole, which goes on round corners without a jump. A ray (the protractor's centre
//! mark, the quick rule) takes its direction once the pen has gone a few px, settled to a whole step.

use super::{Kind, Place};
use crate::{Dir2, Point2, Vec2};
use ludwig_book::model::{Guide, Hole};
use ludwig_book::within::Within;
use ludwig_math::angle;

/// An edge of an instrument, in its own mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edge {
    /// A straight edge from `a` to `b`, with material to its left.
    Line { a: Point2, b: Point2 },
    /// A round edge of radius `r` about `c`, with material outside it when inset.
    Arc { c: Point2, r: f64, sector: Option<Sector>, inset: bool },
    /// A template hole that is not round, `size` across its own x and y, about `c`.
    Hole { hole: Hole, c: Point2, size: Vec2 },
    /// Rays from a centre mark at whole degrees of the instrument.
    Rays { c: Point2 },
}

/// A quarter or half arc starting at `start` and going counter-clockwise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sector {
    pub start: Dir2,
    pub quarter: bool,
}

impl Sector {
    fn end(self) -> Dir2 {
        if self.quarter { self.start.perp() } else { -self.start }
    }

    fn project(self, u: Dir2) -> Dir2 {
        let end = self.end();
        if self.start.cross(u) >= 0.0 && u.cross(end) >= 0.0 {
            u
        } else if self.start.dot(u) >= end.dot(u) {
            self.start
        } else {
            end
        }
    }
}

impl Edge {
    pub fn inset(self) -> bool {
        matches!(self, Self::Hole { .. } | Self::Arc { inset: true, .. })
    }

    /// The point of the edge a point is moved onto. Rays are taken at the centre mark here; [`Held`] steers them.
    pub fn project(&self, l: Point2) -> Point2 {
        match *self {
            Edge::Line { a, b } => {
                let d = b - a;
                let t = ((l - a).dot(d) / d.dot(d)).within(0.0, 1.0);
                a + d * t
            }
            Edge::Arc { c, r, sector, .. } => match (Dir2::new(l - c), sector) {
                (Some(u), Some(sector)) => c + sector.project(u) * r,
                (None, Some(sector)) => c + sector.start * r,
                (Some(u), None) => c + u * r,
                (None, None) => c + Dir2::X * r,
            },
            Edge::Hole { hole, c, size } => {
                let d = l - c;
                let (hx, hy) = (size.x / 2.0, size.y / 2.0);
                let reach = match hole {
                    Hole::Square => (d.x.abs() / hx).max(d.y.abs() / hy),
                    Hole::Ellipse => ((d.x / hx).powi(2) + (d.y / hy).powi(2)).sqrt(),
                };
                if reach > 0.0 { c + d * (1.0 / reach) } else { c + Vec2::new(hx, 0.0) }
            }
            Edge::Rays { c } => c,
        }
    }

    /// Where the edge ends, in a corner with another one; nothing for one that goes all the way round.
    pub fn ends(&self) -> Option<[Point2; 2]> {
        match *self {
            Edge::Line { a, b } => Some([a, b]),
            Edge::Arc { c, r, sector: Some(s), .. } => Some([c + s.start * r, c + s.end() * r]),
            _ => None,
        }
    }

    /// How far a point is from the edge, in instrument mm.
    pub fn distance(&self, l: Point2) -> f64 {
        l.distance(self.project(l))
    }

    /// The centre of a round edge, for filling gaps along it.
    pub fn round(&self) -> Option<Point2> {
        match *self {
            Edge::Arc { c, .. } | Edge::Hole { c, .. } => Some(c),
            Edge::Line { .. } | Edge::Rays { .. } => None,
        }
    }

    /// What a stroke held to this edge records, placed on the sheet.
    pub fn guide(&self, place: &Place) -> Guide {
        match *self {
            Edge::Line { a, b } => Guide::Ruler { a: place.sheet(a), b: place.sheet(b) },
            Edge::Arc { c, r, .. } => Guide::Compass { centre: place.sheet(c), radius: r * place.k },
            Edge::Hole { hole, c, size } => {
                Guide::Template { hole, centre: place.sheet(c), axis: place.dir.vec(), size: size * place.k }
            }
            Edge::Rays { c } => Guide::Ruler { a: place.sheet(c), b: place.sheet(c + Dir2::X.vec()) },
        }
    }

    /// The edge as a polyline in instrument mm, to show it held.
    pub fn path(&self) -> Vec<Point2> {
        match *self {
            Edge::Line { a, b } => vec![a, b],
            Edge::Arc { c, r, sector, .. } => {
                let dirs = angle::circle(2);
                let Some(sector) = sector else {
                    return dirs.iter().chain(dirs.first()).map(|d| c + *d * r).collect();
                };
                let n = if sector.quarter { dirs.len() / 4 } else { dirs.len() / 2 };
                dirs[..=n].iter().map(|d| c + angle::turn(*d, sector.start) * r).collect()
            }
            Edge::Hole { .. } => {
                let mut out: Vec<Point2> =
                    angle::circle(2).into_iter().map(|d| self.project(self.centre() + d.vec())).collect();
                out.push(out[0]);
                out
            }
            Edge::Rays { c } => vec![c],
        }
    }

    fn centre(&self) -> Point2 {
        match *self {
            Edge::Line { a, .. } => a,
            Edge::Arc { c, .. } | Edge::Hole { c, .. } | Edge::Rays { c } => c,
        }
    }
}

/// Screen px the pen goes from a ray's centre before the ray takes its direction.
pub const RAY_LOCK_PX: f64 = 8.0;

/// How far along the next edge the pen goes, in screen px, before the line follows it round the corner: with a mouse
/// or a pen, and with a finger.
pub const TURN_PX: [f64; 2] = [10.0, 14.0];

/// A stroke held to the desk, from its start to its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Held {
    /// An edge (by its index in the form) of the instrument of this kind on the desk.
    Edge { kind: Kind, edge: usize },
    /// A ray from `from` (sheet units). It settles to whole degrees of `frame` (the instrument's axis) when `fine`,
    /// else to 15° steps of the sheet with level and plumb held wider; `dir` once it has one.
    Ray { from: Point2, frame: Dir2, fine: bool, dir: Option<Dir2> },
}

impl Held {
    /// A ray's point for the pen at `p`, settling its direction once the pen is `RAY_LOCK_PX` away.
    pub fn ray(&mut self, p: Point2, units_per_px: f64) -> Point2 {
        let Held::Ray { from, frame, fine, dir } = self else { return p };
        let d = p - *from;
        if dir.is_none() {
            if d.length() < RAY_LOCK_PX * units_per_px {
                return *from;
            }
            let Some(u) = Dir2::new(d) else { return *from };
            *dir = Some(if *fine {
                let local = angle::degrees(angle::turn_between(*frame, u).vec());
                angle::turn(angle::degree(local.round() as i32), *frame)
            } else {
                angle::nearest_15(u)
            });
        }
        let Some(u) = *dir else { return *from };
        *from + u * d.dot(u.vec()).max(0.0)
    }

    /// What a stroke held to a ray records.
    pub fn ray_guide(&self) -> Option<Guide> {
        match *self {
            Held::Ray { from, dir: Some(u), .. } => Some(Guide::Ruler { a: from, b: from + u.vec() }),
            _ => None,
        }
    }
}

/// Points to put between `a` and `b` on a round edge about `c` (sheet units, through `place`), the short way round,
/// so no step turns more than 3°: the pointer can sweep further than that between two events.
pub fn fill(edge: &Edge, place: &Place, a: Point2, b: Point2) -> Vec<Point2> {
    let Some(c) = edge.round() else { return Vec::new() };
    let (Some(u), Some(w)) = (Dir2::new(place.local(a) - c), Dir2::new(place.local(b) - c)) else { return Vec::new() };
    let ccw = u.cross(w) >= 0.0;
    let dirs = angle::steps(u, w, ccw);
    let Edge::Hole { hole: Hole::Square, size, .. } = *edge else {
        return dirs.into_iter().map(|d| place.sheet(edge.project(c + d.vec()))).collect();
    };
    // Preserve the actual corners even when they fall between two angular steps.
    let corners = [size, Vec2::new(-size.x, size.y), -size, Vec2::new(size.x, -size.y)];
    let corners = corners.map(|v| Dir2::new(v).expect("a template hole has positive size"));
    let mut prev = u;
    let mut out = Vec::new();
    for (i, d) in dirs.iter().copied().chain([w]).enumerate() {
        let sign = if ccw { 1.0 } else { -1.0 };
        for corner in corners {
            if sign * prev.cross(corner) > 0.0 && sign * corner.cross(d) > 0.0 {
                out.push(place.sheet(edge.project(c + corner.vec())));
            }
        }
        if i < dirs.len() {
            out.push(place.sheet(edge.project(c + d.vec())));
        }
        prev = d;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn straight_edges_keep_within_their_ends() {
        let e = Edge::Line { a: Point2::new(0.0, 0.0), b: Point2::new(10.0, 0.0) };
        assert_eq!(e.project(Point2::new(4.0, 3.0)), Point2::new(4.0, 0.0));
        assert_eq!(e.project(Point2::new(14.0, 3.0)), Point2::new(10.0, 0.0));
        assert_eq!(e.distance(Point2::new(4.0, -2.0)), 2.0);
    }

    #[test]
    fn round_edges_and_holes_go_round_without_a_jump() {
        let half = Edge::Arc {
            c: Point2::default(),
            r: 5.0,
            sector: Some(Sector { start: Dir2::X, quarter: false }),
            inset: false,
        };
        assert!(half.project(Point2::new(0.0, 1.0)).distance(Point2::new(0.0, 5.0)) < 1e-12);
        assert!(half.project(Point2::new(1.0, -3.0)).distance(Point2::new(5.0, 0.0)) < 1e-12, "below: the nearer end");
        let sq = Edge::Hole { hole: Hole::Square, c: Point2::default(), size: Vec2::new(4.0, 4.0) };
        assert_eq!(sq.project(Point2::new(1.0, 0.5)), Point2::new(2.0, 1.0));
        let el = Edge::Hole { hole: Hole::Ellipse, c: Point2::default(), size: Vec2::new(6.0, 2.0) };
        let p = el.project(Point2::new(1.0, 1.0));
        assert!(((p.x / 3.0).powi(2) + p.y.powi(2) - 1.0).abs() < 1e-12);
        let path = half.path();
        assert_eq!(path.len(), 49);
        assert!(path[0].distance(Point2::new(5.0, 0.0)) < 1e-12 && path[48].distance(Point2::new(-5.0, 0.0)) < 1e-12);
    }

    #[test]
    fn rays_wait_then_settle_to_whole_degrees() {
        let frame = angle::degree(30);
        let mut h = Held::Ray { from: Point2::default(), frame, fine: true, dir: None };
        assert_eq!(h.ray(Point2::new(3.0, 3.0), 1.0), Point2::default(), "inside the lock");
        let p = h.ray(Point2::ORIGIN + angle::degree(30 + 37) * 20.0 + Vec2::new(0.1, 0.0), 1.0);
        let got = angle::degrees(p.to_vec());
        assert!((got - 67.0).abs() < 1e-9, "{got}");
        let mut q = Held::Ray { from: Point2::default(), frame: Dir2::X, fine: false, dir: None };
        assert_eq!(q.ray(Point2::new(20.0, 2.0), 1.0), Point2::new(20.0, 0.0), "level held");
    }

    #[test]
    fn gaps_on_a_round_edge_fill_in_small_steps() {
        let e = Edge::Arc { c: Point2::default(), r: 10.0, sector: None, inset: false };
        let place = Place { at: Point2::default(), dir: Dir2::X, k: 1.0 };
        let pts = fill(&e, &place, Point2::new(10.0, 0.0), Point2::new(0.0, 10.0));
        assert_eq!(pts.len(), 31, "90° in 32 steps of under 3°");
        assert!(pts.iter().all(|p| (p.distance(Point2::ORIGIN) - 10.0).abs() < 1e-12));
        let back = fill(&e, &place, Point2::new(0.0, 10.0), Point2::new(10.0, 0.0));
        assert_eq!(back.len(), 31, "back the short way, not round the long way");
        assert!(back.iter().all(|p| p.x >= 0.0 && p.y >= 0.0));
    }
}
