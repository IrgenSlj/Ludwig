//! Curve against curve: the points where two curves cross or touch, and the spans where they run together.
//!
//! The carriers (a segment's line, an arc's or circle's circle) are decided by K0's closed forms: they cross, touch
//! or miss. A hit is kept when it lies on both curves within the tolerance, so an end that lands on the other curve
//! counts. A hit within the tolerance of an end is that end, exactly, so curves that share an end keep sharing it.
//!
//! Curves on one carrier (two segments within the tolerance of one line, or two arcs of one circle) are handled
//! apart: the ends that lie on the other curve split the first, and a piece whose middle lies on the second is an
//! overlap. Isolated ends are touches.
//!
//! A free curve has no closed form with another: [`free`] searches it.

mod free;

pub use free::free_near_segment;

use crate::curve::{Arc, Curve};
use ludwig_math::curve::{Circle2, Line2};
use ludwig_math::free::Free;
use ludwig_math::intersect::{Hits2, LineLine2, circle_circle_2d, line_circle_2d, line_line_2d};
use ludwig_math::tol::Tol;
use ludwig_math::vec::Point2;

/// Where two curves meet. `t1` is the first curve's parameter, `t2` the second's (see [`crate::curve`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    /// They meet at one point and their tangents differ there.
    Cross { at: Point2, t1: f64, t2: f64 },
    /// They meet at one point on one tangent line within the tolerance: a double point, not a crossing.
    Touch { at: Point2, t1: f64, t2: f64 },
    /// They run together from `at[0]` to `at[1]`. `t1` ascends; `t2` holds the second curve's parameters at the same
    /// two points, so it descends when the curves run opposite ways. On a circle a span may pass `t` = 1 (or 0 going
    /// backwards) and go on past it.
    Overlap { at: [Point2; 2], t1: [f64; 2], t2: [f64; 2] },
}

impl Hit {
    /// The first curve's parameter where the hit begins.
    pub fn t1(&self) -> f64 {
        match *self {
            Hit::Cross { t1, .. } | Hit::Touch { t1, .. } => t1,
            Hit::Overlap { t1, .. } => t1[0],
        }
    }
}

/// Whether any point of an arc is within `aperture` of a finite segment.
/// The closest pair occurs at an endpoint, a crossing, or an arc point whose
/// tangent is parallel to the segment.
pub fn arc_near_segment(arc: &Arc, a: Point2, b: Point2, aperture: f64, tol: Tol) -> bool {
    let near_arc = |p: Point2| arc.nearest(p).map_or(arc.radius(), |(_, q)| p.distance(q)) <= aperture;
    if near_arc(a) || near_arc(b) {
        return true;
    }
    let Some(line) = Line2::through(a, b) else { return false };
    let length = a.distance(b);
    let near_segment = |p: Point2| p.distance(line.at(line.param(p).max(0.0).min(length))) <= aperture;
    if near_segment(arc.start()) || near_segment(arc.end()) {
        return true;
    }
    let curve = Curve::Arc(*arc);
    let on_span = |p| curve.point_on(p, tol).is_some();
    let normal = line.dir.perp().vec() * arc.radius();
    if [arc.center() + normal, arc.center() - normal].into_iter().any(|p| on_span(p) && near_segment(p)) {
        return true;
    }
    let between = |p| on_span(p) && (0.0..=length).contains(&line.param(p));
    match line_circle_2d(&line, &Circle2 { center: arc.center(), radius: arc.radius() }, tol) {
        Hits2::None | Hits2::Coincident => false,
        Hits2::Tangent(p) => between(p) && near_segment(p),
        Hits2::Two(p, q) => between(p) || between(q),
    }
}

// A pair of these curves produces only a handful of points or intervals, including endpoints brought in
// by tolerance. Keep the order of equal parameters without linking a general stable sort for each record.
pub(crate) fn order_by_parameter<T>(items: &mut [T], parameter: impl Fn(&T) -> f64) {
    for i in 1..items.len() {
        let mut j = i;
        while j > 0 && parameter(&items[j]).total_cmp(&parameter(&items[j - 1])).is_lt() {
            items.swap(j, j - 1);
            j -= 1;
        }
    }
}

/// Every hit of `a` with `b`, by ascending `t1`.
pub fn hits(a: &Curve, b: &Curve, tol: Tol) -> Vec<Hit> {
    let (ba, bb) = (a.bbox(), b.bbox());
    let gap = tol.mm();
    if ba.min.x > bb.max.x + gap || bb.min.x > ba.max.x + gap || ba.min.y > bb.max.y + gap || bb.min.y > ba.max.y + gap
    {
        return Vec::new();
    }
    let mut out = match (carrier(a), carrier(b)) {
        (Carrier::Free(_), _) | (_, Carrier::Free(_)) => return free::hits(a, b, tol),
        (Carrier::Line(l1), Carrier::Line(l2)) => {
            if collinear(a, b, &l1, &l2, tol) {
                together(a, b, tol)
            } else {
                match line_line_2d(&l1, &l2, tol) {
                    LineLine2::Point { at, .. } => meet(a, b, Kind::Cross, &[at], tol),
                    _ => meet(a, b, Kind::Touch, &[], tol),
                }
            }
        }
        (Carrier::Line(l), Carrier::Circle(c)) | (Carrier::Circle(c), Carrier::Line(l)) => {
            decided(a, b, line_circle_2d(&l, &c, tol), tol)
        }
        (Carrier::Circle(c1), Carrier::Circle(c2)) => match circle_circle_2d(&c1, &c2, tol) {
            Hits2::Coincident => together(a, b, tol),
            h => decided(a, b, h, tol),
        },
    };
    order_by_parameter(&mut out, Hit::t1);
    out
}

/// Every hit of an unbounded line with a curve, by ascending `t1`: here the distance along the line from its origin
/// (`Line2::param`), negative behind it. `t2` is the curve's parameter, and a hit within the tolerance of one of the
/// curve's ends that lies on the line is that end. A line along a segment overlaps all of it.
pub fn line_hits(line: &Line2, c: &Curve, tol: Tol) -> Vec<Hit> {
    let near = |p: &Point2| line.signed_distance(*p).abs() <= tol.mm();
    let on_line: Vec<Point2> = c.ends().into_iter().flat_map(|(p, q)| [p, q]).filter(near).collect();
    let (kind, found) = match carrier(c) {
        // Both ends of a segment on the line: so is every point between.
        Carrier::Line(_) if on_line.len() == 2 => {
            let (p, q) = (on_line[0], on_line[1]);
            let (s, e) = (line.param(p), line.param(q));
            return vec![if s <= e {
                Hit::Overlap { at: [p, q], t1: [s, e], t2: [0.0, 1.0] }
            } else {
                Hit::Overlap { at: [q, p], t1: [e, s], t2: [1.0, 0.0] }
            }];
        }
        Carrier::Line(l) => match line_line_2d(line, &l, tol) {
            LineLine2::Point { at, .. } => (Kind::Cross, vec![at]),
            _ => (Kind::Touch, Vec::new()),
        },
        Carrier::Circle(k) => match line_circle_2d(line, &k, tol) {
            Hits2::Two(p, q) => (Kind::Cross, vec![p, q]),
            Hits2::Tangent(p) => (Kind::Touch, vec![p]),
            Hits2::None | Hits2::Coincident => (Kind::Cross, Vec::new()),
        },
        Carrier::Free(f) => return free::line_hits(line, f, tol),
    };
    let mut points = Vec::new();
    for p in found.into_iter().filter(|&p| on(c, p, tol)) {
        let end = on_line.iter().find(|e| e.distance(p) <= tol.mm());
        push_new(&mut points, end.copied().unwrap_or(p), tol);
    }
    for &e in &on_line {
        push_new(&mut points, e, tol);
    }
    let mut out: Vec<Hit> = points.into_iter().map(|at| point(kind, at, line.param(at), param(c, at))).collect();
    order_by_parameter(&mut out, Hit::t1);
    out
}

/// A circular carrier against a finite boundary. `None` signals coincident carriers.
pub(crate) fn circle_hits(circle: &Circle2, boundary: &Curve, tol: Tol) -> Option<Vec<Point2>> {
    let h = match carrier(boundary) {
        Carrier::Line(line) => line_circle_2d(&line, circle, tol),
        Carrier::Circle(other) => circle_circle_2d(circle, &other, tol),
        Carrier::Free(f) => return free::circle_hits(circle, f, tol),
    };
    let mut points = Vec::new();
    match h {
        Hits2::None => return Some(points),
        Hits2::Coincident => return None,
        Hits2::Tangent(p) => points.extend([p].into_iter().filter(|&p| on(boundary, p, tol))),
        Hits2::Two(p, q) => points.extend([p, q].into_iter().filter(|&p| on(boundary, p, tol))),
    }
    for p in boundary.ends().into_iter().flat_map(|(a, b)| [a, b]) {
        if (p.distance(circle.center) - circle.radius).abs() <= tol.mm() {
            push_new(&mut points, p, tol);
        }
    }
    Some(points)
}

/// Where the whole lines and circles of two curves cross; none for a free curve.
pub(crate) fn crossings(a: &Curve, b: &Curve, tol: Tol) -> Vec<Point2> {
    let found = match (carrier(a), carrier(b)) {
        (Carrier::Line(a), Carrier::Line(b)) => match line_line_2d(&a, &b, tol) {
            LineLine2::Point { at, .. } => return vec![at],
            _ => Hits2::None,
        },
        (Carrier::Line(l), Carrier::Circle(c)) | (Carrier::Circle(c), Carrier::Line(l)) => line_circle_2d(&l, &c, tol),
        (Carrier::Circle(a), Carrier::Circle(b)) => circle_circle_2d(&a, &b, tol),
        _ => Hits2::None,
    };
    match found {
        Hits2::Two(p, q) => vec![p, q],
        Hits2::Tangent(p) => vec![p],
        Hits2::None | Hits2::Coincident => Vec::new(),
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Cross,
    Touch,
}

enum Carrier<'a> {
    Line(Line2),
    Circle(Circle2),
    Free(&'a Free),
}

fn carrier(c: &Curve) -> Carrier<'_> {
    match c {
        // A segment is longer than any tolerance, so its line exists.
        Curve::Seg(s) => Carrier::Line(Line2::through(s.a(), s.b()).expect("a segment has length")),
        Curve::Arc(s) => Carrier::Circle(Circle2 { center: s.center(), radius: s.radius() }),
        Curve::Circle(s) => Carrier::Circle(Circle2 { center: s.center(), radius: s.radius() }),
        Curve::Free(f) => Carrier::Free(f),
    }
}

/// Two segments are on one line when either lies within the tolerance of the other's line: along a segment the
/// distance to a line changes linearly, so its two ends decide.
fn collinear(a: &Curve, b: &Curve, l1: &Line2, l2: &Line2, tol: Tol) -> bool {
    let near = |c: &Curve, l: &Line2| {
        c.ends().is_some_and(|(p, q)| l.signed_distance(p).abs() <= tol.mm() && l.signed_distance(q).abs() <= tol.mm())
    };
    near(b, l1) || near(a, l2)
}

fn decided(a: &Curve, b: &Curve, h: Hits2, tol: Tol) -> Vec<Hit> {
    match h {
        Hits2::Two(p, q) => meet(a, b, Kind::Cross, &[p, q], tol),
        Hits2::Tangent(p) => meet(a, b, Kind::Touch, &[p], tol),
        // Carriers that miss by more than the tolerance leave no end within it either.
        Hits2::None | Hits2::Coincident => Vec::new(),
    }
}

pub(crate) fn on(c: &Curve, p: Point2, tol: Tol) -> bool {
    c.point_on(p, tol).is_some()
}

/// The parameter of a point on the curve; exactly 0 or 1 at a stored end.
fn param(c: &Curve, p: Point2) -> f64 {
    match c.ends() {
        Some((s, _)) if p == s => 0.0,
        Some((_, e)) if p == e => 1.0,
        _ => c.nearest(p).map_or(0.0, |(t, _)| t),
    }
}

/// Adds `p` unless a point within the tolerance is already there.
fn push_new(points: &mut Vec<Point2>, p: Point2, tol: Tol) {
    if !points.iter().any(|q| q.distance(p) <= tol.mm()) {
        points.push(p);
    }
}

/// Every end of `a`, then of `b`.
fn all_ends(a: &Curve, b: &Curve) -> impl Iterator<Item = Point2> {
    [a.ends(), b.ends()].into_iter().flatten().flat_map(|(p, q)| [p, q])
}

/// The hits of curves on different carriers: the closed form's points that lie on both curves, each moved onto an end
/// within the tolerance that lies on both too, then those ends that are left.
fn meet(a: &Curve, b: &Curve, kind: Kind, found: &[Point2], tol: Tol) -> Vec<Hit> {
    let shared: Vec<Point2> = all_ends(a, b).filter(|&e| on(a, e, tol) && on(b, e, tol)).collect();
    let mut points = Vec::new();
    for &p in found {
        if on(a, p, tol) && on(b, p, tol) {
            let end = shared.iter().find(|e| e.distance(p) <= tol.mm());
            push_new(&mut points, end.copied().unwrap_or(p), tol);
        }
    }
    for &e in &shared {
        push_new(&mut points, e, tol);
    }
    points.into_iter().map(|at| point(kind, at, param(a, at), param(b, at))).collect()
}

fn point(kind: Kind, at: Point2, t1: f64, t2: f64) -> Hit {
    match kind {
        Kind::Cross => Hit::Cross { at, t1, t2 },
        Kind::Touch => Hit::Touch { at, t1, t2 },
    }
}

/// Curves on one carrier.
fn together(a: &Curve, b: &Curve, tol: Tol) -> Vec<Hit> {
    let mut points = Vec::new();
    for e in all_ends(a, b).filter(|&e| on(a, e, tol) && on(b, e, tol)) {
        push_new(&mut points, e, tol);
    }
    let mut cuts: Vec<(f64, Point2)> = points.iter().map(|&p| (param(a, p), p)).collect();
    order_by_parameter(&mut cuts, |p| p.0);
    let closed = a.ends().is_none();
    if closed && cuts.is_empty() {
        // Two circles of one carrier: the whole of each.
        let p = a.at(0.0);
        let s = param(b, p);
        return vec![Hit::Overlap { at: [p, p], t1: [0.0, 1.0], t2: [s, s + 1.0] }];
    }
    // The pieces between neighbouring cuts, and on a circle the piece across t = 1.
    let mut pieces: Vec<((f64, Point2), (f64, Point2))> = cuts.windows(2).map(|w| (w[0], w[1])).collect();
    if closed && let (Some(&first), Some(&last)) = (cuts.first(), cuts.last()) {
        pieces.push((last, (first.0 + 1.0, first.1)));
    }
    let mut out = Vec::new();
    let mut covered = vec![false; cuts.len()];
    for ((s, p), (e, q)) in pieces {
        if on(b, a.at(0.5 * (s + e)), tol) {
            out.push(Hit::Overlap { at: [p, q], t1: [s, e], t2: along(a, b, param(b, p), param(b, q)) });
            for (i, c) in cuts.iter().enumerate() {
                covered[i] |= c.1 == p || c.1 == q;
            }
        }
    }
    for (i, &(t, p)) in cuts.iter().enumerate() {
        if !covered[i] {
            out.push(Hit::Touch { at: p, t1: t, t2: param(b, p) });
        }
    }
    out
}

/// The second curve's span, continuous when it is a circle crossed at `t` = 0: a circle runs counter-clockwise, so
/// it runs with the first curve when that one does.
fn along(a: &Curve, b: &Curve, s: f64, e: f64) -> [f64; 2] {
    if !matches!(b, Curve::Circle(_)) {
        return [s, e];
    }
    let with = match a {
        Curve::Arc(arc) => arc.ccw(),
        Curve::Free(f) => f.sweep() > 0.0,
        _ => true,
    };
    if with && e < s {
        [s, e + 1.0]
    } else if !with && e > s {
        [s, e - 1.0]
    } else {
        [s, e]
    }
}
