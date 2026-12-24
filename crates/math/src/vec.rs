//! Affine points, vectors and unit directions in 2D and 3D.
//!
//! Points and vectors are separate types: a point minus a point is a vector,
//! a point plus a vector is a point, and points cannot be added or scaled.
//! The type system then rejects the classic slip of mixing positions with
//! displacements. A direction is a vector known to have unit length.

use std::ops::{Add, AddAssign, Mul, Neg, Sub};

/// The least exponent a length is scaled by. The numbers under it are scaled as if they had it: their own power of two
/// has no finite inverse, and a length that is not a number passes every test of being long enough.
const LEAST: i32 = -1021;

/// The greatest components whose squares neither overflow nor lose a digit that counts. Between these the plain root has
/// the bits of the scaled one, since scaling by a power of two is exact, and takes a small part of its time.
const PLAIN: std::ops::RangeInclusive<f64> = 1e-140..=1e140;

macro_rules! scalar_ops {
    ($V:ident { $($f:ident),+ }) => {
        impl Add for $V {
            type Output = $V;
            fn add(self, o: $V) -> $V { $V { $($f: self.$f + o.$f),+ } }
        }
        impl Sub for $V {
            type Output = $V;
            fn sub(self, o: $V) -> $V { $V { $($f: self.$f - o.$f),+ } }
        }
        impl Neg for $V {
            type Output = $V;
            fn neg(self) -> $V { $V { $($f: -self.$f),+ } }
        }
        impl Mul<f64> for $V {
            type Output = $V;
            fn mul(self, k: f64) -> $V { $V { $($f: self.$f * k),+ } }
        }
        impl AddAssign for $V {
            fn add_assign(&mut self, o: $V) { $(self.$f += o.$f;)+ }
        }
    };
}

macro_rules! affine_ops {
    ($P:ident, $V:ident { $($f:ident),+ }) => {
        impl Sub for $P {
            type Output = $V;
            fn sub(self, o: $P) -> $V { $V { $($f: self.$f - o.$f),+ } }
        }
        impl Add<$V> for $P {
            type Output = $P;
            fn add(self, v: $V) -> $P { $P { $($f: self.$f + v.$f),+ } }
        }
        impl Sub<$V> for $P {
            type Output = $P;
            fn sub(self, v: $V) -> $P { $P { $($f: self.$f - v.$f),+ } }
        }
    };
}

/// A position in the plane, in mm.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point2 {
    pub x: f64,
    pub y: f64,
}

/// A displacement in the plane, in mm.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

/// A position in space, in mm.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// A displacement in space, in mm.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

scalar_ops!(Vec2 { x, y });
scalar_ops!(Vec3 { x, y, z });
affine_ops!(Point2, Vec2 { x, y });
affine_ops!(Point3, Vec3 { x, y, z });

impl Point2 {
    pub const ORIGIN: Point2 = Point2 { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Point2 {
        Point2 { x, y }
    }

    /// Distance to another point.
    pub fn distance(self, o: Point2) -> f64 {
        (o - self).length()
    }

    /// The point halfway to `o`, as the mean of the coordinates (not [`Point2::lerp`] at ½, whose last bit may differ).
    pub fn midpoint(self, o: Point2) -> Point2 {
        Point2::new((self.x + o.x) * 0.5, (self.y + o.y) * 0.5)
    }

    /// The point a fraction `t` of the way to `o`, exact at both ends.
    pub fn lerp(self, o: Point2, t: f64) -> Point2 {
        if t == 1.0 { o } else { self + (o - self) * t }
    }

    /// The vector from the origin to this point.
    pub fn to_vec(self) -> Vec2 {
        Vec2 { x: self.x, y: self.y }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

impl Vec2 {
    pub const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Vec2 {
        Vec2 { x, y }
    }

    pub fn dot(self, o: Vec2) -> f64 {
        self.x * o.x + self.y * o.y
    }

    /// The z component of the 3D cross product: positive when `o` turns
    /// counter-clockwise from `self`.
    pub fn cross(self, o: Vec2) -> f64 {
        self.x * o.y - self.y * o.x
    }

    pub fn length_squared(self) -> f64 {
        self.dot(self)
    }

    /// Length, scaled like [`Vec3::length`]; inside model space it gives the bits of `√(x² + y²)`.
    pub fn length(self) -> f64 {
        let m = self.x.abs().max(self.y.abs());
        if PLAIN.contains(&m) {
            return self.length_squared().sqrt();
        }
        if m == 0.0 || !m.is_finite() {
            return m;
        }
        let e = libm::frexp(m).1.max(LEAST);
        let s = self * libm::ldexp(1.0, -e);
        libm::ldexp(s.length_squared().sqrt(), e)
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    /// The vector turned a quarter counter-clockwise (exact).
    pub fn perp(self) -> Vec2 {
        Vec2 { x: -self.y, y: self.x }
    }
}

impl Point3 {
    pub const ORIGIN: Point3 = Point3 { x: 0.0, y: 0.0, z: 0.0 };

    pub const fn new(x: f64, y: f64, z: f64) -> Point3 {
        Point3 { x, y, z }
    }

    pub fn distance(self, o: Point3) -> f64 {
        (o - self).length()
    }

    /// The point a fraction `t` of the way to `o`, exact at both ends.
    pub fn lerp(self, o: Point3, t: f64) -> Point3 {
        if t == 1.0 { o } else { self + (o - self) * t }
    }

    /// The displacement from the origin.
    pub fn to_vec(self) -> Vec3 {
        Vec3 { x: self.x, y: self.y, z: self.z }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    /// Largest absolute coordinate.
    pub fn max_abs(self) -> f64 {
        self.x.abs().max(self.y.abs()).max(self.z.abs())
    }
}

impl Vec3 {
    pub const ZERO: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };

    pub const fn new(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3 { x, y, z }
    }

    pub fn dot(self, o: Vec3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub fn cross(self, o: Vec3) -> Vec3 {
        Vec3 { x: self.y * o.z - self.z * o.y, y: self.z * o.x - self.x * o.z, z: self.x * o.y - self.y * o.x }
    }

    pub fn length_squared(self) -> f64 {
        self.dot(self)
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    /// Length, scaled internally so that tiny and huge vectors neither
    /// underflow nor overflow.
    pub fn length(self) -> f64 {
        let m = self.x.abs().max(self.y.abs()).max(self.z.abs());
        if PLAIN.contains(&m) {
            return self.length_squared().sqrt();
        }
        if m == 0.0 || !m.is_finite() {
            return m;
        }
        // Scale by a power of two, which is exact, so only the sum rounds.
        let e = libm::frexp(m).1.max(LEAST);
        let s = self * libm::ldexp(1.0, -e);
        libm::ldexp(s.length_squared().sqrt(), e)
    }
}

/// A unit vector in the plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dir2(Vec2);

impl Dir2 {
    pub const X: Dir2 = Dir2(Vec2 { x: 1.0, y: 0.0 });
    pub const Y: Dir2 = Dir2(Vec2 { x: 0.0, y: 1.0 });

    /// The direction of `v`, or `None` if it is not finite, zero, or too small to keep its digits.
    pub fn new(v: Vec2) -> Option<Dir2> {
        let l = v.length();
        (l >= f64::MIN_POSITIVE && l.is_finite()).then(|| Dir2(Vec2::new(v.x / l, v.y / l)))
    }

    /// A direction from components already of unit length, for exact tables and turns of unit directions.
    pub(crate) const fn unit(x: f64, y: f64) -> Dir2 {
        Dir2(Vec2 { x, y })
    }

    pub fn vec(self) -> Vec2 {
        self.0
    }

    pub const fn x(self) -> f64 {
        self.0.x
    }

    pub const fn y(self) -> f64 {
        self.0.y
    }

    pub fn dot(self, o: Dir2) -> f64 {
        self.0.dot(o.0)
    }

    /// The sine of the turn from this direction to `o`: positive counter-clockwise.
    pub fn cross(self, o: Dir2) -> f64 {
        self.0.cross(o.0)
    }

    /// Turned a quarter counter-clockwise (exact).
    pub fn perp(self) -> Dir2 {
        Dir2(self.0.perp())
    }
}

/// A unit vector in space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dir3(Vec3);

impl Dir3 {
    pub const X: Dir3 = Dir3(Vec3 { x: 1.0, y: 0.0, z: 0.0 });
    pub const Y: Dir3 = Dir3(Vec3 { x: 0.0, y: 1.0, z: 0.0 });
    pub const Z: Dir3 = Dir3(Vec3 { x: 0.0, y: 0.0, z: 1.0 });

    /// The direction of `v`, or `None` if it is not finite, zero, or too small to keep its digits.
    pub fn new(v: Vec3) -> Option<Dir3> {
        let l = v.length();
        (l >= f64::MIN_POSITIVE && l.is_finite()).then(|| Dir3(Vec3::new(v.x / l, v.y / l, v.z / l)))
    }

    pub fn vec(self) -> Vec3 {
        self.0
    }

    pub fn dot(self, o: Dir3) -> f64 {
        self.0.dot(o.0)
    }

    /// A unit vector perpendicular to this one, chosen deterministically:
    /// the cross product with the coordinate axis this one is least aligned
    /// with.
    pub fn any_perpendicular(self) -> Dir3 {
        let v = self.0;
        let (ax, ay, az) = (v.x.abs(), v.y.abs(), v.z.abs());
        let axis = if ax <= ay && ax <= az {
            Vec3::new(1.0, 0.0, 0.0)
        } else if ay <= az {
            Vec3::new(0.0, 1.0, 0.0)
        } else {
            Vec3::new(0.0, 0.0, 1.0)
        };
        Dir3::new(v.cross(axis)).expect("a unit vector is never parallel to its least-aligned axis")
    }
}

impl Neg for Dir2 {
    type Output = Dir2;
    fn neg(self) -> Dir2 {
        Dir2(-self.0)
    }
}

impl Neg for Dir3 {
    type Output = Dir3;
    fn neg(self) -> Dir3 {
        Dir3(-self.0)
    }
}

impl Mul<f64> for Dir2 {
    type Output = Vec2;
    fn mul(self, k: f64) -> Vec2 {
        self.0 * k
    }
}

impl Mul<f64> for Dir3 {
    type Output = Vec3;
    fn mul(self, k: f64) -> Vec3 {
        self.0 * k
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn affine_arithmetic() {
        let a = Point3::new(1.0, 2.0, 3.0);
        let b = Point3::new(4.0, 6.0, 3.0);
        assert_eq!(b - a, Vec3::new(3.0, 4.0, 0.0));
        assert_eq!(a.distance(b), 5.0);
        assert_eq!(a + (b - a), b);
        assert_eq!(a.lerp(b, 1.0), b);
    }

    #[test]
    fn length_survives_extreme_scales() {
        for e in [-600, 600] {
            let k = libm::ldexp(1.0, e);
            assert_eq!(Vec3::new(3.0 * k, 4.0 * k, 0.0).length(), 5.0 * k);
        }
        assert_eq!(Vec3::new(1e-300, 0.0, 0.0).length(), 1e-300);
        assert!(Dir3::new(Vec3::ZERO).is_none());
        assert!(Dir3::new(Vec3::new(f64::NAN, 0.0, 0.0)).is_none());
    }

    #[test]
    fn the_smallest_vectors_have_their_length_and_no_direction() {
        for k in [f64::from_bits(1), f64::from_bits(1000), 1e-310, f64::MIN_POSITIVE / 2.0] {
            assert_eq!(Vec2::new(0.0, k).length(), k);
            assert_eq!(Vec2::new(-3.0 * k, 4.0 * k).length(), 5.0 * k);
            assert_eq!(Vec3::new(0.0, 3.0 * k, -4.0 * k).length(), 5.0 * k);
            // Too few digits are left for one of unit length.
            assert!(Dir2::new(Vec2::new(k, k)).is_none() && Dir3::new(Vec3::new(k, k, k)).is_none());
        }
    }

    #[test]
    fn perpendiculars_are_unit_and_orthogonal() {
        for v in [Vec3::new(0.0, 0.0, 1.0), Vec3::new(1.0, 1.0, 1.0), Vec3::new(-3.0, 1e-9, 2.0)] {
            let d = Dir3::new(v).unwrap();
            let p = d.any_perpendicular();
            assert!(d.dot(p).abs() < 1e-15);
            assert!((p.vec().length() - 1.0).abs() < 1e-15);
        }
        assert_eq!(Dir2::X.perp(), Dir2::Y);
    }
}
