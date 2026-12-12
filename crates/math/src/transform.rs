//! Orthonormal frames and rigid motions.
//!
//! Building geometry is placed by rigid motions, sometimes with a mirror
//! (handed doors, stairs). Scaling and shear never reach the kernel: they
//! would make stored tolerances and measures lie. A [`Transform`] is
//! therefore a rotation or reflection matrix plus a translation.

use crate::angle::direction;
use crate::vec::{Dir3, Point2, Point3, Vec3};

/// A right-handed orthonormal frame: an origin and three unit axes with
/// `z = x × y`. It gives planes and circles their parameter space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub origin: Point3,
    x: Dir3,
    y: Dir3,
    z: Dir3,
}

impl Frame {
    /// The world frame.
    pub const WORLD: Frame = Frame { origin: Point3::ORIGIN, x: Dir3::X, y: Dir3::Y, z: Dir3::Z };

    /// A frame with the given normal (`z`) and `x` as close to `x_hint` as
    /// orthogonality allows. Without a usable hint, `x` is chosen
    /// deterministically from the normal.
    pub fn new(origin: Point3, normal: Dir3, x_hint: Option<Dir3>) -> Frame {
        let z = normal;
        let x = x_hint
            .and_then(|h| Dir3::new(h.vec() - z.vec() * h.dot(z)))
            // A hint within ~1e-7 rad of the normal leaves a projection so
            // short that rounding tilts it; the fallback is then better.
            .filter(|x| x.dot(z).abs() < 1e-9)
            .unwrap_or_else(|| z.any_perpendicular());
        let y = Dir3::new(z.vec().cross(x.vec())).expect("z and x are orthonormal");
        Frame { origin, x, y, z }
    }

    pub fn x(&self) -> Dir3 {
        self.x
    }

    pub fn y(&self) -> Dir3 {
        self.y
    }

    pub fn z(&self) -> Dir3 {
        self.z
    }

    /// Local coordinates of a world point.
    pub fn to_local(&self, p: Point3) -> Point3 {
        let d = p - self.origin;
        Point3::new(d.dot(self.x.vec()), d.dot(self.y.vec()), d.dot(self.z.vec()))
    }

    /// World point of local coordinates.
    pub fn to_world(&self, local: Point3) -> Point3 {
        self.origin + self.x * local.x + self.y * local.y + self.z * local.z
    }

    /// Local in-plane coordinates of a world point (its `z` dropped).
    pub fn to_uv(&self, p: Point3) -> Point2 {
        let d = p - self.origin;
        Point2::new(d.dot(self.x.vec()), d.dot(self.y.vec()))
    }

    /// World point of in-plane coordinates.
    pub fn at_uv(&self, uv: Point2) -> Point3 {
        self.origin + self.x * uv.x + self.y * uv.y
    }
}

/// A rigid motion, possibly with a reflection: `p ↦ R p + t`, `R` orthonormal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    /// Rows of `R`.
    r: [Vec3; 3],
    t: Vec3,
}

impl Transform {
    pub const IDENTITY: Transform =
        Transform { r: [Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)], t: Vec3::ZERO };

    pub fn translation(t: Vec3) -> Transform {
        Transform { t, ..Transform::IDENTITY }
    }

    /// Rotation by `degrees` counter-clockwise about `axis` through `pivot`.
    /// Exact for right angles about a coordinate axis.
    pub fn rotation(pivot: Point3, axis: Dir3, degrees: f64) -> Transform {
        let (s, c) = direction(degrees).map_or((f64::NAN, f64::NAN), |d| (d.y(), d.x()));
        let k = axis.vec();
        let v = 1.0 - c;
        let r = [
            Vec3::new(c + k.x * k.x * v, k.x * k.y * v - k.z * s, k.x * k.z * v + k.y * s),
            Vec3::new(k.y * k.x * v + k.z * s, c + k.y * k.y * v, k.y * k.z * v - k.x * s),
            Vec3::new(k.z * k.x * v - k.y * s, k.z * k.y * v + k.x * s, c + k.z * k.z * v),
        ];
        Transform::about(pivot, r)
    }

    /// Reflection in the plane through `pivot` with normal `n`.
    pub fn mirror(pivot: Point3, n: Dir3) -> Transform {
        let k = n.vec();
        let row = |a: f64, i: usize| {
            let e = [(i == 0) as u8 as f64, (i == 1) as u8 as f64, (i == 2) as u8 as f64];
            Vec3::new(e[0] - 2.0 * a * k.x, e[1] - 2.0 * a * k.y, e[2] - 2.0 * a * k.z)
        };
        Transform::about(pivot, [row(k.x, 0), row(k.y, 1), row(k.z, 2)])
    }

    /// The motion taking the world frame to `frame`.
    pub fn from_frame(frame: &Frame) -> Transform {
        let (x, y, z) = (frame.x().vec(), frame.y().vec(), frame.z().vec());
        Transform {
            r: [Vec3::new(x.x, y.x, z.x), Vec3::new(x.y, y.y, z.y), Vec3::new(x.z, y.z, z.z)],
            t: frame.origin.to_vec(),
        }
    }

    fn about(pivot: Point3, r: [Vec3; 3]) -> Transform {
        let p = pivot.to_vec();
        let rp = Vec3::new(r[0].dot(p), r[1].dot(p), r[2].dot(p));
        Transform { r, t: p - rp }
    }

    fn rotate(&self, v: Vec3) -> Vec3 {
        Vec3::new(self.r[0].dot(v), self.r[1].dot(v), self.r[2].dot(v))
    }

    pub fn apply_point(&self, p: Point3) -> Point3 {
        Point3::ORIGIN + (self.rotate(p.to_vec()) + self.t)
    }

    pub fn apply_vec(&self, v: Vec3) -> Vec3 {
        self.rotate(v)
    }

    pub fn apply_dir(&self, d: Dir3) -> Dir3 {
        Dir3::new(self.rotate(d.vec())).expect("an orthonormal map keeps unit length")
    }

    /// `self` followed by `next`.
    pub fn then(&self, next: &Transform) -> Transform {
        let cols = |v: Vec3| next.rotate(v);
        let c0 = cols(Vec3::new(self.r[0].x, self.r[1].x, self.r[2].x));
        let c1 = cols(Vec3::new(self.r[0].y, self.r[1].y, self.r[2].y));
        let c2 = cols(Vec3::new(self.r[0].z, self.r[1].z, self.r[2].z));
        Transform {
            r: [Vec3::new(c0.x, c1.x, c2.x), Vec3::new(c0.y, c1.y, c2.y), Vec3::new(c0.z, c1.z, c2.z)],
            t: next.rotate(self.t) + next.t,
        }
    }

    /// The inverse motion: `Rᵀ` and `-Rᵀ t`.
    pub fn inverse(&self) -> Transform {
        let r = &self.r;
        let rt =
            [Vec3::new(r[0].x, r[1].x, r[2].x), Vec3::new(r[0].y, r[1].y, r[2].y), Vec3::new(r[0].z, r[1].z, r[2].z)];
        let inv = Transform { r: rt, t: Vec3::ZERO };
        Transform { r: rt, t: -inv.rotate(self.t) }
    }

    /// Whether the motion mirrors (determinant −1), which flips face senses.
    pub fn is_reflection(&self) -> bool {
        self.r[0].dot(self.r[1].cross(self.r[2])) < 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quarter_turns_are_exact() {
        let q = Transform::rotation(Point3::ORIGIN, Dir3::Z, 90.0);
        assert_eq!(q.apply_point(Point3::new(1200.0, 0.0, 45.0)), Point3::new(0.0, 1200.0, 45.0));
        let full = q.then(&q).then(&q).then(&q);
        assert_eq!(full, Transform::IDENTITY);
    }

    #[test]
    fn rotation_about_a_pivot() {
        let r = Transform::rotation(Point3::new(600.0, 325.0, 0.0), Dir3::Z, 180.0);
        assert_eq!(r.apply_point(Point3::new(0.0, 1450.0, 0.0)), Point3::new(1200.0, -800.0, 0.0));
    }

    #[test]
    fn mirror_flips_and_is_its_own_inverse() {
        let m = Transform::mirror(Point3::new(600.0, 0.0, 0.0), Dir3::X);
        assert!(m.is_reflection());
        assert_eq!(m.apply_point(Point3::new(0.0, 5.0, 7.0)), Point3::new(1200.0, 5.0, 7.0));
        assert_eq!(m.then(&m), Transform::IDENTITY);
    }

    #[test]
    fn frame_round_trip() {
        let n = Dir3::new(Vec3::new(1.0, 2.0, 2.0)).unwrap();
        let f = Frame::new(Point3::new(10.0, 20.0, 30.0), n, Some(Dir3::X));
        let p = Point3::new(-3.0, 7.0, 11.0);
        assert!(f.to_world(f.to_local(p)).distance(p) < 1e-12);
        let t = Transform::from_frame(&f);
        assert!(t.apply_point(Point3::new(1.0, 2.0, 3.0)).distance(f.to_world(Point3::new(1.0, 2.0, 3.0))) < 1e-12);
        assert!(!t.is_reflection());
    }
}
