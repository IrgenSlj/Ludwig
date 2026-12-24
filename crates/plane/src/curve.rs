//! Curves of the plane: segments, circular arcs, circles and free curves ([`Free`]) in model millimetres.
//!
//! A curve is checked when it is made, against the tolerance the caller gives: it lies in model space and is longer
//! than the tolerance. After that every query is total. A segment or arc runs over `t` in `[0, 1]`, the fraction of
//! its length, and returns its stored ends exactly at 0 and 1, so neighbours that share an end keep sharing it bit
//! for bit. A circle's `t` is its angle from +x, counter-clockwise, in turns.
//!
//! The nearest point is unique except from the centre of an arc or circle, where every point is equally near: there
//! `nearest` answers `None` and the caller decides (a snap offers the centre itself).

use ludwig_math::area::{self, arc_sweep};
pub use ludwig_math::curve::Refusal;
pub use ludwig_math::free::{Free, Way};
use ludwig_math::interval::Box2;
use ludwig_math::num::{atan2, cos, sin};
use ludwig_math::tol::Tol;
pub(crate) use ludwig_math::tol::in_plane as in_space;
use ludwig_math::vec::{Dir2, Point2, Vec2};
use std::f64::consts::TAU;

/// A straight segment from `a` to `b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seg {
    a: Point2,
    b: Point2,
}

/// A circular arc about `center` from `start` to `end`, counter-clockwise or clockwise. Its radius is
/// `|start − center|`; `end` lies on that circle within the tolerance it was made with and is kept as given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc {
    center: Point2,
    start: Point2,
    end: Point2,
    ccw: bool,
    radius: f64,
    /// Signed sweep in radians: in `(0, 2π)` counter-clockwise, in `(−2π, 0)` clockwise.
    sweep: f64,
}

/// A full circle, run counter-clockwise from +x.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    center: Point2,
    radius: f64,
}

/// Any curve of the plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Seg(Seg),
    Arc(Arc),
    Circle(Circle),
    Free(Free),
}

fn box_in_space(b: Box2) -> bool {
    in_space(b.min) && in_space(b.max)
}

/// Both pieces of a split must be longer than the tolerance.
fn pieces_long(a: Point2, m: Point2, b: Point2, tol: Tol) -> Result<(), Refusal> {
    if a.distance(m) <= tol.mm() || m.distance(b) <= tol.mm() { Err(Refusal::Degenerate) } else { Ok(()) }
}

fn point_box(p: Point2) -> Box2 {
    Box2 { min: p, max: p }
}

/// Turns `u` by `angle` radians counter-clockwise.
fn rotate(u: Vec2, angle: f64) -> Vec2 {
    let (s, c) = (sin(angle), cos(angle));
    Vec2::new(u.x * c - u.y * s, u.x * s + u.y * c)
}

/// The quarter-turn of `radial` in the sense of travel.
fn travel(radial: Vec2, ccw: bool) -> Dir2 {
    let d = Dir2::new(radial.perp()).expect("a radius is longer than its tolerance");
    if ccw { d } else { -d }
}

impl Seg {
    /// A segment as it was stored, unchecked: for one read back from its exact bytes (`region`).
    pub(crate) fn stored(a: Point2, b: Point2) -> Seg {
        Seg { a, b }
    }

    pub fn new(a: Point2, b: Point2, tol: Tol) -> Result<Seg, Refusal> {
        if !in_space(a) || !in_space(b) {
            return Err(Refusal::OutOfSpace);
        }
        if a.distance(b) <= tol.mm() {
            return Err(Refusal::Degenerate);
        }
        Ok(Seg { a, b })
    }

    pub fn a(&self) -> Point2 {
        self.a
    }

    pub fn b(&self) -> Point2 {
        self.b
    }

    /// The point at the fraction `t` of the length; `t` is clamped to `[0, 1]`.
    pub fn at(&self, t: f64) -> Point2 {
        if t <= 0.0 {
            self.a
        } else if t >= 1.0 {
            self.b
        } else {
            self.a + (self.b - self.a) * t
        }
    }

    pub fn tangent(&self, _t: f64) -> Dir2 {
        Dir2::new(self.b - self.a).expect("a segment is longer than its tolerance")
    }

    pub fn length(&self) -> f64 {
        self.a.distance(self.b)
    }

    pub fn bbox(&self) -> Box2 {
        point_box(self.a).with(self.b)
    }

    pub fn reversed(&self) -> Seg {
        Seg { a: self.b, b: self.a }
    }

    /// The parameter and point nearest to `p`: the foot of the perpendicular, clamped to the ends.
    pub fn nearest(&self, p: Point2) -> Option<(f64, Point2)> {
        let ab = self.b - self.a;
        let t = ((p - self.a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
        Some((t, self.at(t)))
    }

    /// The two pieces either side of `t`; they share the point at `t` exactly. Refused when a piece would be no longer
    /// than the tolerance.
    pub fn split(&self, t: f64, tol: Tol) -> Result<(Seg, Seg), Refusal> {
        let m = self.at(t);
        pieces_long(self.a, m, self.b, tol)?;
        Ok((Seg { a: self.a, b: m }, Seg { a: m, b: self.b }))
    }
}

impl Arc {
    pub fn new(center: Point2, start: Point2, end: Point2, ccw: bool, tol: Tol) -> Result<Arc, Refusal> {
        if !in_space(center) || !in_space(start) || !in_space(end) {
            return Err(Refusal::OutOfSpace);
        }
        let arc = Arc::through(center, start, end, ccw);
        if arc.radius <= tol.mm() || start.distance(end) <= tol.mm() {
            return Err(Refusal::Degenerate);
        }
        if (end.distance(center) - arc.radius).abs() > tol.mm() {
            return Err(Refusal::OffCircle);
        }
        if !box_in_space(arc.bbox()) {
            return Err(Refusal::OutOfSpace);
        }
        Ok(arc)
    }

    /// An arc as it was stored, radius and sweep included, unchecked: for one read back from its exact bytes
    /// (`region`), since a reversed or cut arc keeps a radius its new start may not give to the bit.
    pub(crate) fn stored(center: Point2, start: Point2, end: Point2, ccw: bool, radius: f64, sweep: f64) -> Arc {
        Arc { center, start, end, ccw, radius, sweep }
    }

    /// The arc with its radius and sweep worked out from its points, unchecked: for pieces between points already
    /// known to lie on the circle within tolerance.
    pub(crate) fn through(center: Point2, start: Point2, end: Point2, ccw: bool) -> Arc {
        let radius = start.distance(center);
        Arc { center, start, end, ccw, radius, sweep: arc_sweep(start, end, center, ccw) }
    }

    pub fn center(&self) -> Point2 {
        self.center
    }

    pub fn start(&self) -> Point2 {
        self.start
    }

    pub fn end(&self) -> Point2 {
        self.end
    }

    pub fn ccw(&self) -> bool {
        self.ccw
    }

    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// Signed sweep in radians: positive counter-clockwise.
    pub fn sweep(&self) -> f64 {
        self.sweep
    }

    /// From the centre to the point at `t`: the start's radius turned through `t` of the sweep.
    fn radial(&self, t: f64) -> Vec2 {
        if t >= 1.0 { self.end - self.center } else { rotate(self.start - self.center, t.max(0.0) * self.sweep) }
    }

    /// The point at the fraction `t` of the length; `t` is clamped to `[0, 1]`.
    pub fn at(&self, t: f64) -> Point2 {
        if t <= 0.0 {
            self.start
        } else if t >= 1.0 {
            self.end
        } else {
            self.center + self.radial(t)
        }
    }

    /// The direction of travel at `t`.
    pub fn tangent(&self, t: f64) -> Dir2 {
        travel(self.radial(t), self.ccw)
    }

    pub fn length(&self) -> f64 {
        self.radius * self.sweep.abs()
    }

    /// The ends, and each quadrant point (the circle's extreme in x or y) that lies inside the sweep.
    pub fn bbox(&self) -> Box2 {
        // Measured counter-clockwise from the end where a counter-clockwise run starts.
        let (from, sweep) = if self.ccw { (self.start, self.sweep) } else { (self.end, -self.sweep) };
        let u = from - self.center;
        let mut b = point_box(self.start).with(self.end);
        for axis in [Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0), Vec2::new(-1.0, 0.0), Vec2::new(0.0, -1.0)] {
            let turn = atan2(u.cross(axis), u.dot(axis));
            if (if turn < 0.0 { turn + TAU } else { turn }) <= sweep {
                b = b.with(self.center + axis * self.radius);
            }
        }
        b
    }

    /// The same arc run from its end to its start.
    pub fn reversed(&self) -> Arc {
        Arc::through(self.center, self.end, self.start, !self.ccw)
    }

    /// The parameter and point nearest to `p`: its projection onto the circle when that lies inside the sweep, else
    /// the nearer end (the start on a tie). `None` from the centre.
    pub fn nearest(&self, p: Point2) -> Option<(f64, Point2)> {
        let v = Dir2::new(p - self.center)?.vec();
        let u = self.start - self.center;
        // The turn from the start's radius to `p`'s, in the sense of travel, in [0, 2π).
        let turn = atan2(u.cross(v), u.dot(v)) * if self.ccw { 1.0 } else { -1.0 };
        let turn = if turn < 0.0 { turn + TAU } else { turn.abs() }; // abs: never −0
        let t = if turn <= self.sweep.abs() {
            turn / self.sweep.abs()
        } else if p.distance(self.end) < p.distance(self.start) {
            1.0
        } else {
            0.0
        };
        Some((t, self.at(t)))
    }

    /// The two pieces either side of `t`; they share the point at `t` exactly. Refused when a piece would be no longer
    /// than the tolerance.
    pub fn split(&self, t: f64, tol: Tol) -> Result<(Arc, Arc), Refusal> {
        let m = self.at(t);
        pieces_long(self.start, m, self.end, tol)?;
        Ok((Arc::through(self.center, self.start, m, self.ccw), Arc::through(self.center, m, self.end, self.ccw)))
    }
}

impl Circle {
    /// A circle as it was stored, unchecked: for one read back from its exact bytes (`region`).
    pub(crate) fn stored(center: Point2, radius: f64) -> Circle {
        Circle { center, radius }
    }

    pub fn new(center: Point2, radius: f64, tol: Tol) -> Result<Circle, Refusal> {
        if !radius.is_finite() || !in_space(center) {
            return Err(Refusal::OutOfSpace);
        }
        if radius <= tol.mm() {
            return Err(Refusal::Degenerate);
        }
        let circle = Circle { center, radius };
        if !box_in_space(circle.bbox()) {
            return Err(Refusal::OutOfSpace);
        }
        Ok(circle)
    }

    pub fn center(&self) -> Point2 {
        self.center
    }

    pub fn radius(&self) -> f64 {
        self.radius
    }

    fn radial(&self, t: f64) -> Vec2 {
        rotate(Vec2::new(self.radius, 0.0), t * TAU)
    }

    /// The point at the angle `t` turns, counter-clockwise from +x.
    pub fn at(&self, t: f64) -> Point2 {
        self.center + self.radial(t)
    }

    /// The direction of travel at `t`, always counter-clockwise.
    pub fn tangent(&self, t: f64) -> Dir2 {
        travel(self.radial(t), true)
    }

    pub fn length(&self) -> f64 {
        TAU * self.radius
    }

    pub fn bbox(&self) -> Box2 {
        let r = Vec2::new(self.radius, self.radius);
        Box2 { min: self.center - r, max: self.center + r }
    }

    /// A circle has no ends to swap; it keeps running counter-clockwise.
    pub fn reversed(&self) -> Circle {
        *self
    }

    /// The parameter in `[0, 1)` and point nearest to `p`: its projection onto the circle. `None` from the centre.
    pub fn nearest(&self, p: Point2) -> Option<(f64, Point2)> {
        let v = Dir2::new(p - self.center)?;
        let turns = atan2(v.y(), v.x()) / TAU;
        let t = if turns < 0.0 { turns + 1.0 } else { turns.abs() }; // abs: never −0
        let t = if t >= 1.0 { 0.0 } else { t };
        Some((t, self.at(t)))
    }

    /// The piece run counter-clockwise from `from` to `to` turns. A circle has no ends, so it is cut at two places.
    pub fn arc(&self, from: f64, to: f64, tol: Tol) -> Result<Arc, Refusal> {
        Arc::new(self.center, self.at(from), self.at(to), true, tol)
    }
}

macro_rules! each {
    ($curve:expr, $c:ident => $e:expr) => {
        match $curve {
            Curve::Seg($c) => $e,
            Curve::Arc($c) => $e,
            Curve::Circle($c) => $e,
            Curve::Free($c) => $e,
        }
    };
}

impl Curve {
    pub fn at(&self, t: f64) -> Point2 {
        each!(self, c => c.at(t))
    }

    pub fn tangent(&self, t: f64) -> Dir2 {
        each!(self, c => c.tangent(t))
    }

    pub fn length(&self) -> f64 {
        each!(self, c => c.length())
    }

    pub fn bbox(&self) -> Box2 {
        each!(self, c => c.bbox())
    }

    pub fn reversed(&self) -> Curve {
        each!(self, c => Curve::from(c.reversed()))
    }

    /// The length from the parameter `s` to `t`, below 0 when `t` comes first. All but a free curve's is an even share.
    pub fn between(&self, s: f64, t: f64) -> f64 {
        match self {
            Curve::Free(c) => c.length_to(t) - c.length_to(s),
            c => (t - s) * c.length(),
        }
    }

    /// The parameter `mm` further along the curve than `t`.
    pub fn onward(&self, t: f64, mm: f64) -> f64 {
        match self {
            Curve::Free(c) => c.along(c.length_to(t) + mm),
            c => t + mm / c.length(),
        }
    }

    /// The stored start and end; a circle has none.
    pub fn ends(&self) -> Option<(Point2, Point2)> {
        match self {
            Curve::Seg(s) => Some((s.a, s.b)),
            Curve::Arc(s) => Some((s.start, s.end)),
            Curve::Circle(_) => None,
            Curve::Free(s) => Some((s.start(), s.end())),
        }
    }

    /// How it goes on from where it starts, as a loop of the maths has it.
    pub fn way(&self) -> area::Span {
        match self {
            Curve::Arc(a) => area::Span::Arc { center: a.center, ccw: a.ccw },
            Curve::Free(f) => area::Span::Free { way: f.way() },
            _ => area::Span::Line,
        }
    }

    /// The parameter and point nearest to `p`; `None` from the centre of an arc or circle, where every point is.
    pub fn nearest(&self, p: Point2) -> Option<(f64, Point2)> {
        match self {
            Curve::Seg(c) => c.nearest(p),
            Curve::Arc(c) => c.nearest(p),
            Curve::Circle(c) => c.nearest(p),
            Curve::Free(c) => Some(c.nearest(p)),
        }
    }

    /// The parameter of `p` if it lies on the curve within the tolerance.
    pub fn point_on(&self, p: Point2, tol: Tol) -> Option<f64> {
        self.nearest(p).filter(|(_, q)| q.distance(p) <= tol.mm()).map(|(t, _)| t)
    }
}

impl From<Seg> for Curve {
    fn from(c: Seg) -> Curve {
        Curve::Seg(c)
    }
}

impl From<Arc> for Curve {
    fn from(c: Arc) -> Curve {
        Curve::Arc(c)
    }
}

impl From<Circle> for Curve {
    fn from(c: Circle) -> Curve {
        Curve::Circle(c)
    }
}

impl From<Free> for Curve {
    fn from(c: Free) -> Curve {
        Curve::Free(c)
    }
}
