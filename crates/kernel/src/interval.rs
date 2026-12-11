//! Outward-rounded intervals and axis-aligned boxes.
//!
//! An [`Interval`] encloses the exact real result of its operations: after
//! each rounded operation the bounds are pushed one ulp outward. That is
//! wider than directed rounding but needs no control of the rounding mode,
//! which Rust does not offer, and it is the same on every target. Intervals
//! bound curve and surface pieces for culling and for certifying that two
//! things cannot meet.

use crate::tol::Tol;
use crate::vec::{Point2, Point3};

/// A closed interval `[lo, hi]` that contains the true value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub lo: f64,
    pub hi: f64,
}

impl Interval {
    /// The interval of one exactly known value.
    pub fn point(x: f64) -> Interval {
        Interval { lo: x, hi: x }
    }

    /// `[a, b]` in either order; `None` if either bound is NaN.
    pub fn new(a: f64, b: f64) -> Option<Interval> {
        (!a.is_nan() && !b.is_nan()).then(|| Interval { lo: a.min(b), hi: a.max(b) })
    }

    fn outward(lo: f64, hi: f64) -> Interval {
        Interval { lo: lo.next_down(), hi: hi.next_up() }
    }

    pub fn width(self) -> f64 {
        self.hi - self.lo
    }

    pub fn contains(self, x: f64) -> bool {
        self.lo <= x && x <= self.hi
    }

    /// Whether the interval certainly excludes zero.
    pub fn excludes_zero(self) -> bool {
        self.lo > 0.0 || self.hi < 0.0
    }

    pub fn hull(self, o: Interval) -> Interval {
        Interval { lo: self.lo.min(o.lo), hi: self.hi.max(o.hi) }
    }

    pub fn intersects(self, o: Interval) -> bool {
        self.lo <= o.hi && o.lo <= self.hi
    }

    /// The square, which unlike `x · x` never dips below zero.
    pub fn square(self) -> Interval {
        let (a, b) = (self.lo.abs(), self.hi.abs());
        let hi = a.max(b);
        let lo = if self.contains(0.0) { 0.0 } else { a.min(b) };
        let r = Interval::outward(lo * lo, hi * hi);
        Interval { lo: r.lo.max(0.0), hi: r.hi }
    }

    /// Square root of the non-negative part; `None` if entirely negative.
    pub fn sqrt(self) -> Option<Interval> {
        (self.hi >= 0.0).then(|| {
            let r = Interval::outward(self.lo.max(0.0).sqrt(), self.hi.sqrt());
            Interval { lo: r.lo.max(0.0), hi: r.hi }
        })
    }
}

impl std::ops::Add for Interval {
    type Output = Interval;
    fn add(self, o: Interval) -> Interval {
        Interval::outward(self.lo + o.lo, self.hi + o.hi)
    }
}

impl std::ops::Sub for Interval {
    type Output = Interval;
    fn sub(self, o: Interval) -> Interval {
        Interval::outward(self.lo - o.hi, self.hi - o.lo)
    }
}

impl std::ops::Mul for Interval {
    type Output = Interval;
    fn mul(self, o: Interval) -> Interval {
        let p = [self.lo * o.lo, self.lo * o.hi, self.hi * o.lo, self.hi * o.hi];
        let lo = p.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = p.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        Interval::outward(lo, hi)
    }
}

/// An axis-aligned box in the plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box2 {
    pub min: Point2,
    pub max: Point2,
}

impl Box2 {
    /// The smallest box around the points; `None` for none.
    pub fn around(points: impl IntoIterator<Item = Point2>) -> Option<Box2> {
        let mut it = points.into_iter();
        let first = it.next()?;
        Some(it.fold(Box2 { min: first, max: first }, |b, p| b.with(p)))
    }

    pub fn with(self, p: Point2) -> Box2 {
        Box2 {
            min: Point2::new(self.min.x.min(p.x), self.min.y.min(p.y)),
            max: Point2::new(self.max.x.max(p.x), self.max.y.max(p.y)),
        }
    }

    pub fn contains(self, p: Point2, tol: Tol) -> bool {
        let t = tol.mm();
        p.x >= self.min.x - t && p.x <= self.max.x + t && p.y >= self.min.y - t && p.y <= self.max.y + t
    }
}

/// An axis-aligned box in space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box3 {
    pub min: Point3,
    pub max: Point3,
}

impl Box3 {
    /// The smallest box around the points; `None` for none.
    pub fn around(points: impl IntoIterator<Item = Point3>) -> Option<Box3> {
        let mut it = points.into_iter();
        let first = it.next()?;
        Some(it.fold(Box3 { min: first, max: first }, |b, p| b.with(p)))
    }

    pub fn with(self, p: Point3) -> Box3 {
        Box3 {
            min: Point3::new(self.min.x.min(p.x), self.min.y.min(p.y), self.min.z.min(p.z)),
            max: Point3::new(self.max.x.max(p.x), self.max.y.max(p.y), self.max.z.max(p.z)),
        }
    }

    pub fn union(self, o: Box3) -> Box3 {
        self.with(o.min).with(o.max)
    }

    /// The box grown by `mm` on every side.
    pub fn expand(self, mm: f64) -> Box3 {
        let d = crate::vec::Vec3::new(mm, mm, mm);
        Box3 { min: self.min - d, max: self.max + d }
    }

    pub fn contains(self, p: Point3, tol: Tol) -> bool {
        let b = self.expand(tol.mm());
        p.x >= b.min.x && p.x <= b.max.x && p.y >= b.min.y && p.y <= b.max.y && p.z >= b.min.z && p.z <= b.max.z
    }

    /// Whether the boxes may touch, each widened by the joined tolerance.
    pub fn intersects(self, o: Box3, tol: Tol) -> bool {
        let t = tol.mm();
        self.min.x <= o.max.x + t
            && o.min.x <= self.max.x + t
            && self.min.y <= o.max.y + t
            && o.min.y <= self.max.y + t
            && self.min.z <= o.max.z + t
            && o.min.z <= self.max.z + t
    }

    pub fn size(self) -> crate::vec::Vec3 {
        self.max - self.min
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::num::{two_product, two_sum};

    #[test]
    fn arithmetic_encloses_the_exact_result() {
        let (a, b) = (Interval::point(0.1), Interval::point(0.2));
        let (s, e) = two_sum(0.1, 0.2);
        let sum = a + b;
        assert!(sum.contains(s) && sum.width() > 0.0);
        // The exact sum s + e lies strictly between the neighbours of s.
        assert!(e.abs() < s - sum.lo && e.abs() < sum.hi - s);
        let (p, _) = two_product(0.1, 3.0);
        assert!((a * Interval::point(3.0)).contains(p));
    }

    #[test]
    fn square_and_sqrt() {
        let x = Interval::new(-2.0, 1.0).unwrap();
        assert_eq!(x.square().lo, 0.0);
        assert!(x.square().contains(4.0));
        assert!((x * x).lo < 0.0, "x · x loses the dependency; square keeps it");
        assert!(Interval::new(-3.0, -1.0).unwrap().sqrt().is_none());
        assert!(Interval::point(2.0).sqrt().unwrap().contains(2f64.sqrt()));
        assert!(!Interval::new(-1.0, 1.0).unwrap().excludes_zero());
    }

    #[test]
    fn boxes() {
        let b = Box3::around([Point3::new(0.0, 0.0, 0.0), Point3::new(1200.0, 1600.0, 90.0)]).unwrap();
        assert_eq!(b.size(), crate::vec::Vec3::new(1200.0, 1600.0, 90.0));
        assert!(b.contains(Point3::new(1200.0000005, 0.0, 0.0), Tol::RESOLUTION));
        assert!(!b.contains(Point3::new(1200.00001, 0.0, 0.0), Tol::RESOLUTION));
        let far = Box3::around([Point3::new(1200.000001, 0.0, 0.0)]).unwrap();
        assert!(b.intersects(far, Tol::RESOLUTION.join(Tol::RESOLUTION)));
        assert!(Box2::around([]).is_none());
    }
}
