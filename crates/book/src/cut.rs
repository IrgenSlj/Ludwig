//! Cutting marks by a convex region: what the circle eraser sweeps and the window eraser frames.
//!
//! A region is a convex function of position, negative inside ([`Convex::depth`]); a mark that only touches its edge
//! is not cut. Along a straight segment it
//! stays convex, so a segment meets the region in one interval of its parameter: a golden-section search finds the
//! deepest point and bisection the two edges, with plain arithmetic only, so a cut is the same on every platform.
//! A stroke keeps its runs of samples outside the region, each run ending on the region's edge with a sample
//! interpolated there; a line keeps its runs of vertices the same way, and a stroke kept in stretches
//! ([`Stroke::kept`]) stays one item with what is left of them. Items the region cannot cut (fills, notes)
//! go when the region holds them whole. Positions are tested where the item is placed on the sheet; the pieces keep
//! the item's own coordinates, since a placement keeps the parameter along a segment.

use crate::bends::{Course, Joined};
use crate::dash::lerp;
use crate::hit::{Bounds, point_segment};
use crate::media::{self, Lays};
use crate::model::{Body, Item, Line, Sample, Stroke};
use crate::outline::{self, Node};
use crate::within::Within;
use crate::{Point2, Vec2};

/// A convex region of the sheet.
pub trait Convex {
    /// Negative inside, zero on the edge, positive outside; convex in position.
    fn depth(&self, p: Point2) -> f64;
    /// A box holding the region.
    fn bounds(&self) -> Bounds;
}

/// The eraser's circle swept along a move: every point within `r` of the segment `a`–`b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Capsule {
    pub a: Point2,
    pub b: Point2,
    pub r: f64,
}

impl Convex for Capsule {
    fn depth(&self, p: Point2) -> f64 {
        point_segment(p, self.a, self.b) - self.r
    }

    fn bounds(&self) -> Bounds {
        let g = Vec2::new(self.r, self.r);
        let b = Bounds::of([self.a, self.b]).unwrap_or(Bounds { min: self.a, max: self.a });
        Bounds { min: b.min - g, max: b.max + g }
    }
}

/// A box with sides along the sheet's axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect(pub Bounds);

impl Convex for Rect {
    fn depth(&self, p: Point2) -> f64 {
        let Bounds { min, max } = self.0;
        (min.x - p.x).max(p.x - max.x).max(min.y - p.y).max(p.y - max.y)
    }

    fn bounds(&self) -> Bounds {
        self.0
    }
}

/// A convex ring of the sheet, its corners counter-clockwise.
#[derive(Clone, Copy, Debug)]
pub struct Ring<'a>(pub &'a [Point2]);

impl Convex for Ring<'_> {
    fn depth(&self, p: Point2) -> f64 {
        let edges = (0..self.0.len()).map(|i| (self.0[i], self.0[(i + 1) % self.0.len()]));
        let off = edges.map(|(a, b)| (p - a).cross(b - a) / a.distance(b));
        off.fold(f64::NEG_INFINITY, f64::max)
    }

    fn bounds(&self) -> Bounds {
        Bounds::of(self.0.iter().copied()).unwrap_or(Bounds { min: Point2::ORIGIN, max: Point2::ORIGIN })
    }
}

/// What of the segment `a`–`b` lies in the region.
pub fn inside(region: &dyn Convex, [a, b]: [Point2; 2]) -> Option<[Point2; 2]> {
    let at = |t: f64| if t == 1.0 { b } else { a + (b - a) * t };
    span(region, a, b).map(|(from, to)| [at(from), at(to)])
}

/// The point of a convex ring, its inside with it, nearest to `p`.
pub fn nearest(ring: &[Point2], p: Point2) -> Point2 {
    if Ring(ring).depth(p) <= 0.0 {
        return p;
    }
    let mut best = (f64::INFINITY, p);
    for (i, &a) in ring.iter().enumerate() {
        let d = ring[(i + 1) % ring.len()] - a;
        let on = a + d * ((p - a).dot(d) / d.dot(d)).within(0.0, 1.0);
        if on.distance(p) < best.0 {
            best = (on.distance(p), on);
        }
    }
    best.1
}

/// What a cut leaves of an item.
#[derive(Clone, Debug, PartialEq)]
pub enum Left {
    /// The region missed it.
    Whole,
    /// The bodies left, each to be its own item with the old one's pen and placement; empty when nothing is left.
    Pieces(Vec<Body>),
}

/// Steps of the searches along a segment: the golden section narrows by 0.618 a step, bisection by half, so the
/// edge is found to within 1e-12 of the segment's length.
const STEPS: usize = 60;

/// The interval of `t` in 0..=1 where `a + t·(b − a)` lies in the region, if any.
pub fn span(region: &dyn Convex, a: Point2, b: Point2) -> Option<(f64, f64)> {
    let at = |t: f64| region.depth(a + (b - a) * t);
    let (fa, fb) = (at(0.0), at(1.0));
    if fa < 0.0 && fb < 0.0 {
        return Some((0.0, 1.0));
    }
    // The deepest point: one of the ends, or found by the golden section.
    let mut deep = if fa <= fb { 0.0 } else { 1.0 };
    if fa >= 0.0 && fb >= 0.0 {
        let k = 0.618_033_988_749_894_9;
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..STEPS {
            let (m1, m2) = (hi - k * (hi - lo), lo + k * (hi - lo));
            if at(m1) <= at(m2) { hi = m2 } else { lo = m1 }
        }
        deep = 0.5 * (lo + hi);
        if at(deep) >= 0.0 {
            return None;
        }
    }
    // Bisection between a point inside and one outside.
    let edge = |mut inside: f64, mut outside: f64| {
        for _ in 0..STEPS {
            let m = 0.5 * (inside + outside);
            if at(m) < 0.0 { inside = m } else { outside = m }
        }
        inside
    };
    let t0 = if fa < 0.0 { 0.0 } else { edge(deep, 0.0) };
    let t1 = if fb < 0.0 { 1.0 } else { edge(deep, 1.0) };
    Some((t0, t1))
}

/// Cuts a run of points by the region: the runs outside it, each at least two points. `at` places a point on the
/// sheet; `mix` interpolates between two points. `None` when the region misses every segment.
fn runs<T: Clone>(
    pts: &[T],
    region: &dyn Convex,
    at: impl Fn(&T) -> Point2,
    mix: impl Fn(&T, &T, f64) -> T,
) -> Option<Vec<Vec<T>>> {
    let first = pts.first()?;
    if pts.len() == 1 {
        return (region.depth(at(first)) < 0.0).then(Vec::new);
    }
    let mut out = Vec::new();
    let mut run = Vec::new();
    let mut cut = false;
    if region.depth(at(first)) >= 0.0 {
        run.push(first.clone());
    }
    for w in pts.windows(2) {
        let (p, q) = (&w[0], &w[1]);
        match span(region, at(p), at(q)) {
            None => run.push(q.clone()),
            Some((t0, t1)) => {
                cut = true;
                if t0 > 0.0 {
                    run.push(mix(p, q, t0));
                }
                if run.len() >= 2 {
                    out.push(std::mem::take(&mut run));
                }
                run.clear();
                if t1 < 1.0 {
                    run.push(mix(p, q, t1));
                    run.push(q.clone());
                }
            }
        }
    }
    if run.len() >= 2 {
        out.push(run);
    }
    cut.then_some(out)
}

fn mix_sample(a: &Sample, b: &Sample, t: f64) -> Sample {
    let l = |x: f64, y: f64| x + (y - x) * t;
    Sample {
        at: a.at + (b.at - a.at) * t,
        pressure: l(a.pressure, b.pressure),
        tilt_deg: l(a.tilt_deg, b.tilt_deg),
        t_ms: l(a.t_ms, b.t_ms),
        toward_deg: if t < 0.5 { a.toward_deg } else { b.toward_deg },
    }
}

/// Cuts an item by the region. `crumb` is the shortest piece worth keeping, sheet units.
pub fn cut(item: &Item, region: &dyn Convex, crumb: f64) -> Left {
    let place = item.place;
    let on = |p: Point2| place.apply(p);
    let long = |pts: &[Point2]| pts.windows(2).map(|w| (on(w[1]) - on(w[0])).length()).sum::<f64>() >= crumb;
    match &item.body {
        // A stroke kept in stretches, or one round corners, whose guides count its samples: what is left of them.
        // And a stick's, whose paint mixes with what lies before and after it: it keeps its place.
        Body::Stroke(s)
            if !s.kept.is_empty() || !s.turns.is_empty() || item.rubs || media::of(item.medium).lays != Lays::Ink =>
        {
            let nodes = outline::trace(item.medium, item.size, s);
            let course = Course::new(&nodes, Joined::stroke(item.medium, item.rubs, s));
            let whole = [[0.0, nodes.len().saturating_sub(1) as f64]];
            let stretches = if s.kept.is_empty() { &whole[..] } else { &s.kept };
            let mix = |(i, a): &(f64, Node), (j, b): &(f64, Node), t: f64| (i + (j - i) * t, lerp(a, b, t));
            let mut kept = Vec::new();
            let mut hit = false;
            for &k in stretches {
                let Some(rs) = runs(&course.stretch(k), region, |(_, n)| on(n.at), mix) else {
                    kept.push(k);
                    continue;
                };
                hit = true;
                let rs = rs.into_iter().filter(|r| long(&r.iter().map(|(_, n)| n.at).collect::<Vec<_>>()));
                kept.extend(rs.map(|r| [r[0].0, r[r.len() - 1].0]));
            }
            if !hit {
                return Left::Whole;
            }
            // Water that is dry cannot be taken off in part.
            let wash = media::of(item.medium).lays == Lays::Wash;
            let some = (!kept.is_empty() && !wash).then(|| Body::Stroke(Stroke { kept, ..s.clone() }));
            Left::Pieces(some.into_iter().collect())
        }
        Body::Stroke(s) => match if s.edge_ink.is_some() || s.stabilization.is_some() {
            let nodes = outline::trace(item.medium, item.size, s);
            let positions: Vec<_> = s.samples.iter().copied().zip(nodes).collect();
            runs(
                &positions,
                region,
                |(_, node)| on(node.at),
                |(a, x), (b, y), t| (mix_sample(a, b, t), Node { at: x.at.lerp(y.at, t), ..*x }),
            )
            .map(|r| r.into_iter().map(|p| p.into_iter().map(|(s, _)| s).collect()).collect())
        } else {
            runs(&s.samples, region, |x| on(x.at), mix_sample)
        } {
            None => Left::Whole,
            Some(rs) => Left::Pieces(
                rs.into_iter()
                    .filter(|r| long(&r.iter().map(|x| x.at).collect::<Vec<_>>()))
                    .map(|mut r| {
                        // Each piece starts its own clock.
                        let t0 = r[0].t_ms;
                        r.iter_mut().for_each(|x| x.t_ms -= t0);
                        Body::Stroke(Stroke { samples: r, ..s.clone() })
                    })
                    .collect(),
            ),
        },
        Body::Line(l) => {
            let mut pts = l.vertices.clone();
            if l.closed && pts.len() > 2 {
                pts.push(pts[0]);
            }
            let Some(mut rs) = runs(&pts, region, |p| on(*p), |a, b, t| *a + (*b - *a) * t) else {
                return Left::Whole;
            };
            // A closed line cut open: the run through its first vertex is one piece.
            if l.closed && rs.len() >= 2 && rs[0][0] == pts[0] && rs[rs.len() - 1].last() == Some(&pts[0]) {
                let head = rs.remove(0);
                let tail = rs.last_mut().expect("two runs");
                tail.extend(head.into_iter().skip(1));
            }
            Left::Pieces(
                rs.into_iter()
                    .filter(|r| long(r))
                    .map(|vertices| Body::Line(Line { vertices, closed: false, scale: l.scale }))
                    .collect(),
            )
        }
        // An exact path is never cut here: its cut is the trim command's (M6).
        Body::Construction(_)
        | Body::Path(_)
        | Body::Hatch(_)
        | Body::Note(_)
        | Body::Dimension(_)
        | Body::Image(_)
        | Body::View(_) => Left::Whole,
    }
}

/// Whether the region holds the whole box.
pub fn holds(region: &dyn Convex, b: &Bounds) -> bool {
    [b.min, Point2::new(b.max.x, b.min.y), b.max, Point2::new(b.min.x, b.max.y)].iter().all(|&p| region.depth(p) <= 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(x0: f64, y0: f64, x1: f64, y1: f64) -> Rect {
        Rect(Bounds { min: Point2::new(x0, y0), max: Point2::new(x1, y1) })
    }

    #[test]
    fn a_segment_meets_a_convex_region_in_one_interval() {
        let w = win(2.0, -1.0, 4.0, 1.0);
        let (t0, t1) = span(&w, Point2::new(0.0, 0.0), Point2::new(10.0, 0.0)).unwrap();
        assert!((t0 - 0.2).abs() < 1e-9 && (t1 - 0.4).abs() < 1e-9);
        assert_eq!(span(&w, Point2::new(0.0, 2.0), Point2::new(10.0, 2.0)), None);
        // Both ends outside, the middle through a circle.
        let c = Capsule { a: Point2::new(5.0, 0.0), b: Point2::new(5.0, 0.0), r: 1.0 };
        let (t0, t1) = span(&c, Point2::new(0.0, 0.0), Point2::new(10.0, 0.0)).unwrap();
        assert!((t0 - 0.4).abs() < 1e-9 && (t1 - 0.6).abs() < 1e-9);
        assert_eq!(span(&c, Point2::new(0.0, 0.0), Point2::new(4.0, 0.0)), None, "a touch is no cut");
        assert_eq!(span(&c, Point2::new(0.0, 1.0), Point2::new(10.0, 1.0)), None, "nor a tangent");
    }

    #[test]
    fn runs_keep_what_lies_outside() {
        let pts: Vec<Point2> = (0..=10).map(|i| Point2::new(i as f64, 0.0)).collect();
        let at = |p: &Point2| *p;
        let mix = |a: &Point2, b: &Point2, t: f64| *a + (*b - *a) * t;
        let rs = runs(&pts, &win(2.5, -1.0, 6.5, 1.0), at, mix).unwrap();
        assert_eq!(rs.len(), 2);
        assert_eq!(rs[0].len(), 4, "0, 1, 2 and the edge at 2.5");
        assert!((rs[0][3].x - 2.5).abs() < 1e-9 && (rs[1][0].x - 6.5).abs() < 1e-9);
        assert_eq!(rs[1].last().unwrap().x, 10.0);
        assert_eq!(runs(&pts, &win(20.0, -1.0, 30.0, 1.0), at, mix), None, "missed");
        assert_eq!(runs(&pts, &win(-1.0, -1.0, 11.0, 1.0), at, mix), Some(Vec::new()), "all gone");
    }
}
