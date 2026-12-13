//! Curves of the plane: segments, circular arcs and circles in model millimetres.
//!
//! A curve is checked when it is made, against the tolerance the caller gives: it lies in model space and is longer
//! than the tolerance. After that every query is total. A segment or arc runs over `t` in `[0, 1]`, the fraction of
//! its length, and returns its stored ends exactly at 0 and 1, so neighbours that share an end keep sharing it bit
//! for bit. A circle's `t` is its angle from +x, counter-clockwise, in turns.

use ludwig_math::area::arc_sweep;
use ludwig_math::interval::Box2;
use ludwig_math::num::{atan2, cos, sin};
use ludwig_math::tol::{EXTENT, Tol};
use ludwig_math::vec::{Dir2, Point2, Vec2};
use std::f64::consts::TAU;

/// Why a curve cannot be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A coordinate or the radius is not finite, or some point of the curve lies outside model space.
    OutOfSpace,
    /// The curve is no longer than the tolerance: a segment's or an arc's ends are the same point, or the radius is
    /// within the tolerance of zero. An arc whose ends meet is a [`Circle`].
    Degenerate,
    /// An arc's end is farther than the tolerance from the circle through its start.
    OffCircle,
}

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
}

fn in_space(p: Point2) -> bool {
    p.x.abs() <= EXTENT && p.y.abs() <= EXTENT
}

fn box_in_space(b: Box2) -> bool {
    in_space(b.min) && in_space(b.max)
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

    /// The arc with its radius and sweep worked out from its points, unchecked.
    fn through(center: Point2, start: Point2, end: Point2, ccw: bool) -> Arc {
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
}

impl Circle {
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
}

macro_rules! each {
    ($curve:expr, $c:ident => $e:expr) => {
        match $curve {
            Curve::Seg($c) => $e,
            Curve::Arc($c) => $e,
            Curve::Circle($c) => $e,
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
