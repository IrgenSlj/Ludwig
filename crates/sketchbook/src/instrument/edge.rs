//! Edges: what a stroke is held to, in an instrument's own mm.
//!
//! A stroke is held when it starts near an edge, and stays held until it ends (see [`Held`]). Each point is then
//! moved onto the edge: the foot on a straight edge, kept within its ends; the point along its ray from the centre
//! on a round edge or a template hole, which goes on round corners without a jump. A ray (the protractor's centre
//! mark, the quick rule) takes its direction once the pen has gone a few px, settled to a whole step.

use super::{Kind, Place};
use crate::V2;
use crate::angle;
use crate::model::{Guide, Hole};
use crate::v2::Within;

/// An edge of an instrument, in its own mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edge {
    /// A straight edge from `a` to `b`.
    Line { a: V2, b: V2 },
    /// A round edge of radius `r` about `c`: the half facing `half` (a unit vector), or all of it when `half` is
    /// zero.
    Arc { c: V2, r: f64, half: V2 },
    /// A template hole that is not round, `size` across its own x and y, about `c`.
    Hole { hole: Hole, c: V2, size: V2 },
    /// Rays from a centre mark at whole degrees of the instrument.
    Rays { c: V2 },
}

impl Edge {
    /// The point of the edge a point is moved onto. Rays are taken at the centre mark here; [`Held`] steers them.
    pub fn project(&self, l: V2) -> V2 {
        match *self {
            Edge::Line { a, b } => {
                let d = b.minus(a);
                let t = (l.minus(a).dot(d) / d.dot(d)).within(0.0, 1.0);
                a.plus(d.scale(t))
            }
            Edge::Arc { c, r, half } => {
                let Some(u) = angle::unit(l.minus(c)) else { return c.plus(arc_end(half, V2::new(1.0, 0.0)).scale(r)) };
                let u = if half == V2::default() || u.dot(half) >= 0.0 { u } else { arc_end(half, u) };
                c.plus(u.scale(r))
            }
            Edge::Hole { hole, c, size } => {
                let d = l.minus(c);
                let (hx, hy) = (size.x / 2.0, size.y / 2.0);
                let reach = match hole {
                    Hole::Square => (d.x.abs() / hx).max(d.y.abs() / hy),
                    Hole::Ellipse => ((d.x / hx).powi(2) + (d.y / hy).powi(2)).sqrt(),
                };
                if reach > 0.0 { c.plus(d.scale(1.0 / reach)) } else { c.plus(V2::new(hx, 0.0)) }
            }
            Edge::Rays { c } => c,
        }
    }

    /// How far a point is from the edge, in instrument mm.
    pub fn dist(&self, l: V2) -> f64 {
        l.dist(self.project(l))
    }

    /// The centre of a round edge, for filling gaps along it.
    pub fn round(&self) -> Option<V2> {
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
                Guide::Template { hole, centre: place.sheet(c), axis: place.dir, size: size.scale(place.k) }
            }
            Edge::Rays { c } => Guide::Ruler { a: place.sheet(c), b: place.sheet(c.plus(V2::new(1.0, 0.0))) },
        }
    }

    /// The edge as a polyline in instrument mm, to show it held.
    pub fn path(&self) -> Vec<V2> {
        match *self {
            Edge::Line { a, b } => vec![a, b],
            Edge::Arc { c, r, half } => {
                let dirs = angle::circle(2);
                if half == V2::default() {
                    return dirs.iter().chain(dirs.first()).map(|d| c.plus(d.scale(r))).collect();
                }
                // The half from its clockwise end.
                let start = half.perp().scale(-1.0);
                dirs[..=dirs.len() / 2].iter().map(|d| c.plus(angle::rotate(*d, start).scale(r))).collect()
            }
            Edge::Hole { .. } => {
                let mut out: Vec<V2> =
                    angle::circle(2).into_iter().map(|d| self.project(self.centre().plus(d))).collect();
                out.push(out[0]);
                out
            }
            Edge::Rays { c } => vec![c],
        }
    }

    fn centre(&self) -> V2 {
        match *self {
            Edge::Line { a, .. } => a,
            Edge::Arc { c, .. } | Edge::Hole { c, .. } | Edge::Rays { c } => c,
        }
    }
}

/// The end of a half circle facing `half` nearer to the direction `u`.
fn arc_end(half: V2, u: V2) -> V2 {
    let side = half.perp();
    if u.dot(side) >= 0.0 { side } else { side.scale(-1.0) }
}

/// Screen px the pen goes from a ray's centre before the ray takes its direction.
pub const RAY_LOCK_PX: f64 = 8.0;

/// A stroke held to the desk, from its start to its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Held {
    /// An edge (by its index in the form) of the instrument of this kind on the desk.
    Edge { kind: Kind, edge: usize },
    /// A ray from `from` (sheet units). It settles to whole degrees of `frame` (a unit vector: the instrument's
    /// axis) when `fine`, else to 15° steps of the sheet with level and plumb held wider; `dir` once it has one.
    Ray { from: V2, frame: V2, fine: bool, dir: Option<V2> },
}

impl Held {
    /// A ray's point for the pen at `p`, settling its direction once the pen is `RAY_LOCK_PX` away.
    pub fn ray(&mut self, p: V2, units_per_px: f64) -> V2 {
        let Held::Ray { from, frame, fine, dir } = self else { return p };
        let d = p.minus(*from);
        if dir.is_none() {
            if d.len() < RAY_LOCK_PX * units_per_px {
                return *from;
            }
            let Some(u) = angle::unit(d) else { return *from };
            *dir = Some(if *fine {
                let local = angle::degrees(angle::rotate(u, V2::new(frame.x, -frame.y)));
                angle::rotate(angle::degree(local.round() as i32), *frame)
            } else {
                angle::nearest_15(u)
            });
        }
        let u = dir.unwrap_or_default();
        from.plus(u.scale(d.dot(u).max(0.0)))
    }

    /// What a stroke held to a ray records.
    pub fn ray_guide(&self) -> Option<Guide> {
        match *self {
            Held::Ray { from, dir: Some(u), .. } => Some(Guide::Ruler { a: from, b: from.plus(u) }),
            _ => None,
        }
    }
}

/// Points to put between `a` and `b` on a round edge about `c` (sheet units, through `place`), the short way round,
/// so no step turns more than 3°: the pointer can sweep further than that between two events.
pub fn fill(edge: &Edge, place: &Place, a: V2, b: V2) -> Vec<V2> {
    let Some(c) = edge.round() else { return Vec::new() };
    let (la, lb) = (place.local(a).minus(c), place.local(b).minus(c));
    let (Some(u), Some(w)) = (angle::unit(la), angle::unit(lb)) else { return Vec::new() };
    let dirs = angle::steps(u, w, u.cross(w) >= 0.0);
    dirs.into_iter().map(|d| place.sheet(edge.project(c.plus(d)))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn straight_edges_keep_within_their_ends() {
        let e = Edge::Line { a: V2::new(0.0, 0.0), b: V2::new(10.0, 0.0) };
        assert_eq!(e.project(V2::new(4.0, 3.0)), V2::new(4.0, 0.0));
        assert_eq!(e.project(V2::new(14.0, 3.0)), V2::new(10.0, 0.0));
        assert_eq!(e.dist(V2::new(4.0, -2.0)), 2.0);
    }

    #[test]
    fn round_edges_and_holes_go_round_without_a_jump() {
        let half = Edge::Arc { c: V2::default(), r: 5.0, half: V2::new(0.0, 1.0) };
        assert!(half.project(V2::new(0.0, 1.0)).dist(V2::new(0.0, 5.0)) < 1e-12);
        assert!(half.project(V2::new(1.0, -3.0)).dist(V2::new(5.0, 0.0)) < 1e-12, "below: the nearer end");
        let sq = Edge::Hole { hole: Hole::Square, c: V2::default(), size: V2::new(4.0, 4.0) };
        assert_eq!(sq.project(V2::new(1.0, 0.5)), V2::new(2.0, 1.0));
        let el = Edge::Hole { hole: Hole::Ellipse, c: V2::default(), size: V2::new(6.0, 2.0) };
        let p = el.project(V2::new(1.0, 1.0));
        assert!(((p.x / 3.0).powi(2) + p.y.powi(2) - 1.0).abs() < 1e-12);
        let path = half.path();
        assert_eq!(path.len(), 49);
        assert!(path[0].dist(V2::new(5.0, 0.0)) < 1e-12 && path[48].dist(V2::new(-5.0, 0.0)) < 1e-12);
    }

    #[test]
    fn rays_wait_then_settle_to_whole_degrees() {
        let frame = angle::degree(30);
        let mut h = Held::Ray { from: V2::default(), frame, fine: true, dir: None };
        assert_eq!(h.ray(V2::new(3.0, 3.0), 1.0), V2::default(), "inside the lock");
        let p = h.ray(angle::degree(30 + 37).scale(20.0).plus(V2::new(0.1, 0.0)), 1.0);
        let got = angle::degrees(p);
        assert!((got - 67.0).abs() < 1e-9, "{got}");
        let mut q = Held::Ray { from: V2::default(), frame: V2::new(1.0, 0.0), fine: false, dir: None };
        assert_eq!(q.ray(V2::new(20.0, 2.0), 1.0), V2::new(20.0, 0.0), "level held");
    }

    #[test]
    fn gaps_on_a_round_edge_fill_in_small_steps() {
        let e = Edge::Arc { c: V2::default(), r: 10.0, half: V2::default() };
        let place = Place { at: V2::default(), dir: V2::new(1.0, 0.0), k: 1.0 };
        let pts = fill(&e, &place, V2::new(10.0, 0.0), V2::new(0.0, 10.0));
        assert_eq!(pts.len(), 31, "90° in 32 steps of under 3°");
        assert!(pts.iter().all(|p| (p.len() - 10.0).abs() < 1e-12));
        let back = fill(&e, &place, V2::new(0.0, 10.0), V2::new(10.0, 0.0));
        assert_eq!(back.len(), 31, "back the short way, not round the long way");
        assert!(back.iter().all(|p| p.x >= 0.0 && p.y >= 0.0));
    }
}
