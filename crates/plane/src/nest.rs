//! What lies inside a closed outline: the one answer for polygons, arcs and free curves.
//!
//! The inner outline is cut where it meets the outer one. Between two meetings it keeps to one side, so one point
//! tells the side of the whole run; where the two run together neither side is asked. An outline whose runs all lie
//! inside is inside, also when it shares corners or edges with the outer one.

use crate::curve::{Curve, Seg};
use crate::hit::{Hit, hits, order_by_parameter};
use ludwig_math::area::{self, loop_winding};
use ludwig_math::interval::Box2;
use ludwig_math::tol::Tol;
use ludwig_math::vec::Point2;

/// A closed outline, ready to be asked what lies in it.
#[derive(Clone, Debug)]
pub struct Outline {
    curves: Vec<(Curve, Box2)>,
    whole: Box2,
    corners: Vec<Point2>,
    spans: Vec<area::Span>,
}

/// How an outline lies to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lies {
    /// Some of it is outside.
    Out,
    /// All of it is inside; `touching` when the two share a point or an edge.
    In { touching: bool },
    /// The two run together all the way round.
    Same,
}

impl Outline {
    /// An outline of no curve yet, at its first corner.
    fn new(at: Point2) -> Outline {
        Outline { curves: Vec::new(), whole: Box2 { min: at, max: at }, corners: Vec::new(), spans: Vec::new() }
    }

    fn add(&mut self, c: Curve, from: Point2) {
        let (b, w) = (c.bbox(), &mut self.whole);
        w.min = Point2::new(w.min.x.min(b.min.x), w.min.y.min(b.min.y));
        w.max = Point2::new(w.max.x.max(b.max.x), w.max.y.max(b.max.y));
        self.curves.push((c, b));
        self.corners.push(from);
        self.spans.push(span(&c));
    }

    /// Adds the straight line to the start, where there is a gap; none for an outline of nothing.
    fn close(mut self, end: Point2, tol: Tol) -> Option<Outline> {
        let start = *self.corners.first()?;
        if let Ok(seg) = Seg::new(end, start, tol) {
            self.add(Curve::Seg(seg), end);
        }
        Some(self)
    }

    /// The outline of curves end to end, closed by a straight line when the last does not end at the first's start.
    /// None for no curves, and for a circle, which has no ends: a path keeps one as arcs.
    pub fn of(curves: &[Curve], tol: Tol) -> Option<Outline> {
        let mut at = curves.first()?.ends()?.0;
        let mut out = Outline::new(at);
        for c in curves {
            let (from, to) = c.ends()?;
            out.add(*c, from);
            at = to;
        }
        out.close(at, tol)
    }

    /// The outline through points, closed. Points nearer to the one before than the tolerance are left out.
    pub fn through(points: &[Point2], tol: Tol) -> Option<Outline> {
        let mut at = *points.first()?;
        let mut out = Outline::new(at);
        for &p in points {
            if let Ok(seg) = Seg::new(at, p, tol) {
                out.add(Curve::Seg(seg), at);
                at = p;
            }
        }
        out.close(at, tol)
    }

    /// Whether the outline winds round `p`, which must lie farther than rounding from it.
    pub fn holds(&self, p: Point2) -> bool {
        let w = &self.whole;
        let near = p.x >= w.min.x && p.x <= w.max.x && p.y >= w.min.y && p.y <= w.max.y;
        near && loop_winding(&self.corners, &self.spans, p) != 0
    }

    /// How this outline lies to `outer`.
    pub fn lies(&self, outer: &Outline, tol: Tol) -> Lies {
        let (a, b, gap) = (&self.whole, &outer.whole, tol.mm());
        if a.min.x < b.min.x - gap || a.min.y < b.min.y - gap || a.max.x > b.max.x + gap || a.max.y > b.max.y + gap {
            return Lies::Out;
        }
        let (mut touching, mut inside) = (false, false);
        // Whether the run being followed was found inside: it goes on from curve to curve up to the next meeting.
        let mut known = false;
        let mut met: Vec<[f64; 2]> = Vec::new();
        for (c, b) in &self.curves {
            met.clear();
            for (o, ob) in &outer.curves {
                if near(b, ob, tol) {
                    for h in hits(c, o, tol) {
                        met.push(match h {
                            Hit::Cross { t1, .. } | Hit::Touch { t1, .. } => [t1, t1],
                            Hit::Overlap { t1, .. } => t1,
                        });
                    }
                }
            }
            order_by_parameter(&mut met, |m| m[0]);
            let last = met.len();
            touching |= last > 0;
            met.push([1.0; 2]); // the curve's end, which is no meeting
            let mut from = 0.0;
            for (i, &[to, on]) in met.iter().enumerate() {
                let mid = c.at(0.5 * (from + to));
                // A piece no longer than the tolerance is the meeting itself.
                if !known && to > from && mid.distance(c.at(from)) > tol.mm() {
                    if !outer.holds(mid) {
                        return Lies::Out;
                    }
                    (known, inside) = (true, true);
                }
                if i < last {
                    (known, from) = (false, on.max(from));
                }
            }
        }
        if inside { Lies::In { touching } } else { Lies::Same }
    }
}

/// Whether the outline at `i` lies in no other of them. Of several that are the same the first stands.
pub fn outermost(outlines: &[&Outline], i: usize, tol: Tol) -> bool {
    outlines.iter().enumerate().all(|(j, o)| {
        i == j
            || match outlines[i].lies(o, tol) {
                Lies::Out => true,
                Lies::In { .. } => false,
                Lies::Same => i < j,
            }
    })
}

fn near(a: &Box2, b: &Box2, tol: Tol) -> bool {
    let gap = tol.mm();
    a.min.x <= b.max.x + gap && b.min.x <= a.max.x + gap && a.min.y <= b.max.y + gap && b.min.y <= a.max.y + gap
}

/// A curve's span for the winding, from where the curve starts.
pub(crate) fn span(c: &Curve) -> area::Span {
    match c {
        Curve::Arc(a) => area::Span::Arc { center: a.center(), ccw: a.ccw() },
        Curve::Free(f) => area::Span::Free { way: f.way() },
        _ => area::Span::Line,
    }
}
