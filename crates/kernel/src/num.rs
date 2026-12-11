//! Deterministic scalar arithmetic.
//!
//! Basic operations and `sqrt` are correctly rounded by IEEE 754, so they
//! give the same bits everywhere. Platform math libraries do not: their
//! `sin`, `cos` and `atan2` may differ in the last place between operating
//! systems and wasm. The kernel calls the functions here instead, which are
//! one pure-Rust implementation on every target.

use std::f64::consts::FRAC_1_SQRT_2;

/// Sine, bit-identical on every target.
pub fn sin(x: f64) -> f64 {
    libm::sin(x)
}

/// Cosine, bit-identical on every target.
pub fn cos(x: f64) -> f64 {
    libm::cos(x)
}

/// Four-quadrant arctangent, bit-identical on every target.
pub fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}

/// Arcsine, bit-identical on every target.
pub fn asin(x: f64) -> f64 {
    libm::asin(x)
}

/// Arccosine, bit-identical on every target.
pub fn acos(x: f64) -> f64 {
    libm::acos(x)
}

/// An angle in radians brought into `[0, 2π)`.
pub fn normalize_angle(a: f64) -> f64 {
    let r = a.rem_euclid(std::f64::consts::TAU);
    if r == std::f64::consts::TAU { 0.0 } else { r }
}

/// Fused multiply-add `a * b + c` with one rounding.
pub fn fma(a: f64, b: f64, c: f64) -> f64 {
    libm::fma(a, b, c)
}

/// Sine and cosine of an angle in degrees.
///
/// The angle is reduced to `[-45°, 45°]` exactly before conversion, so
/// multiples of 90° give exact 0 and ±1, and 30°, 45° and 60° give the
/// correctly rounded values. Rotations by right angles are therefore exact,
/// which matters in buildings, where most of them are.
pub fn sin_cos_degrees(degrees: f64) -> (f64, f64) {
    if !degrees.is_finite() {
        return (f64::NAN, f64::NAN);
    }
    // `%` is exact; so is subtracting a multiple of 90 from |r| < 360.
    let r = degrees % 360.0;
    let quarters = (r / 90.0).round();
    let rest = r - quarters * 90.0;
    let half_sqrt3 = 0.5 * 3f64.sqrt();
    let (s, c) = match rest {
        0.0 => (0.0, 1.0),
        30.0 => (0.5, half_sqrt3),
        -30.0 => (-0.5, half_sqrt3),
        45.0 => (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
        -45.0 => (-FRAC_1_SQRT_2, FRAC_1_SQRT_2),
        _ => {
            let x = rest.to_radians();
            (sin(x), cos(x))
        }
    };
    match quarters.rem_euclid(4.0) as u8 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

/// `a + b` as the rounded sum and its exact rounding error.
pub fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let s = a + b;
    let bb = s - a;
    (s, (a - (s - bb)) + (b - bb))
}

/// `a * b` as the rounded product and its exact rounding error.
pub fn two_product(a: f64, b: f64) -> (f64, f64) {
    let p = a * b;
    (p, fma(a, b, -p))
}

/// Compensated summation: the error of each addition is accumulated
/// separately, so long sums of mixed magnitude keep their accuracy.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sum {
    sum: f64,
    carry: f64,
}

impl Sum {
    /// Add one term.
    pub fn add(&mut self, x: f64) {
        let (s, e) = two_sum(self.sum, x);
        self.sum = s;
        self.carry += e;
    }

    /// The compensated total.
    pub fn value(self) -> f64 {
        self.sum + self.carry
    }
}

/// Real roots of a polynomial, ascending.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Roots {
    None,
    One(f64),
    Two(f64, f64),
}

/// Real roots of `a x² + b x + c = 0`. A double root is reported once.
///
/// The discriminant is evaluated with one rounding per product, and the
/// roots by the form that never subtracts nearly equal numbers. All zero
/// coefficients (every `x` is a root) report `Roots::None`.
pub fn quadratic(a: f64, b: f64, c: f64) -> Roots {
    if a == 0.0 {
        return if b == 0.0 { Roots::None } else { Roots::One(-c / b) };
    }
    let (bb, bb_err) = two_product(b, b);
    let (ac4, ac4_err) = two_product(4.0 * a, c);
    let disc = (bb - ac4) + (bb_err - ac4_err);
    if disc < 0.0 {
        return Roots::None;
    }
    if disc == 0.0 {
        return Roots::One(-b / (2.0 * a));
    }
    let q = -0.5 * (b + disc.sqrt().copysign(b));
    let (x1, x2) = (q / a, c / q);
    if x1 < x2 { Roots::Two(x1, x2) } else { Roots::Two(x2, x1) }
}

/// A root of `f` in `[lo, hi]`, where `f(lo)` and `f(hi)` differ in sign,
/// to within `x_tol`. Regula falsi with the Illinois correction, falling
/// back to bisection when a step makes too little progress, so it converges
/// superlinearly on smooth functions and never worse than bisection.
/// `None` when the bracket is invalid.
pub fn bracketed_root(f: impl Fn(f64) -> f64, mut lo: f64, mut hi: f64, x_tol: f64) -> Option<f64> {
    let (mut flo, mut fhi) = (f(lo), f(hi));
    if lo.is_nan() || hi.is_nan() || lo > hi || flo.is_nan() || fhi.is_nan() {
        return None;
    }
    if flo == 0.0 {
        return Some(lo);
    }
    if fhi == 0.0 {
        return Some(hi);
    }
    if flo.signum() == fhi.signum() {
        return None;
    }
    let mut side = 0i8;
    for _ in 0..200 {
        let width = hi - lo;
        if width <= x_tol {
            break;
        }
        let mut x = (lo * fhi - hi * flo) / (fhi - flo);
        // Keep at least an eighth of the bracket on each side of the step.
        let guard = 0.125 * width;
        if !(x > lo + guard && x < hi - guard) {
            x = lo + 0.5 * width;
        }
        let fx = f(x);
        if fx == 0.0 {
            return Some(x);
        }
        if fx.signum() == flo.signum() {
            lo = x;
            flo = fx;
            if side == -1 {
                fhi *= 0.5;
            }
            side = -1;
        } else {
            hi = x;
            fhi = fx;
            if side == 1 {
                flo *= 0.5;
            }
            side = 1;
        }
    }
    Some(lo + 0.5 * (hi - lo))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn right_angles_are_exact() {
        for k in -8i32..=8 {
            let (s, c) = sin_cos_degrees(90.0 * k as f64);
            let expect = [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)][k.rem_euclid(4) as usize];
            assert!(s == expect.0 && c == expect.1, "{k}: {s} {c}");
        }
    }

    #[test]
    fn common_angles_are_correctly_rounded() {
        assert_eq!(sin_cos_degrees(30.0).0, 0.5);
        assert_eq!(sin_cos_degrees(60.0).1, 0.5);
        assert_eq!(sin_cos_degrees(150.0).0, 0.5);
        assert_eq!(sin_cos_degrees(-120.0).1, -0.5);
        assert_eq!(sin_cos_degrees(45.0), (FRAC_1_SQRT_2, FRAC_1_SQRT_2));
        assert_eq!(sin_cos_degrees(225.0), (-FRAC_1_SQRT_2, -FRAC_1_SQRT_2));
        assert_eq!(sin_cos_degrees(360.0 + 30.0).0, 0.5);
    }

    #[test]
    fn error_free_transformations_are_exact() {
        let (s, e) = two_sum(1.0, 1e-17);
        assert_eq!((s, e), (1.0, 1e-17));
        let a = 1.0 + f64::EPSILON;
        let (p, e) = two_product(a, a);
        assert_eq!(p, 1.0 + 2.0 * f64::EPSILON);
        assert_eq!(e, f64::EPSILON * f64::EPSILON);
    }

    #[test]
    fn compensated_sum_keeps_small_terms() {
        let mut s = Sum::default();
        for x in [1e16, 1.0, -1e16, 1.0] {
            s.add(x);
        }
        assert_eq!(s.value(), 2.0);
    }

    #[test]
    fn quadratic_cases() {
        assert_eq!(quadratic(1.0, -3.0, 2.0), Roots::Two(1.0, 2.0));
        assert_eq!(quadratic(1.0, -2.0, 1.0), Roots::One(1.0));
        assert_eq!(quadratic(1.0, 0.0, 1.0), Roots::None);
        assert_eq!(quadratic(0.0, 2.0, -4.0), Roots::One(2.0));
        assert_eq!(quadratic(0.0, 0.0, 0.0), Roots::None);
        // Cancellation-prone: roots 1e-8 and 1e8.
        let Roots::Two(small, big) = quadratic(1.0, -(1e8 + 1e-8), 1.0) else { panic!() };
        assert!((small - 1e-8).abs() <= 1e-24 && (big - 1e8).abs() <= 1e-8);
    }

    #[test]
    fn bracketed_root_finds_fixed_point_of_cosine() {
        let x = bracketed_root(|x| cos(x) - x, 0.0, 1.0, 1e-15).unwrap();
        assert!((cos(x) - x).abs() < 1e-14);
        assert_eq!(bracketed_root(|x| x * x + 1.0, -1.0, 1.0, 1e-12), None);
        assert_eq!(bracketed_root(|x| x, 1.0, -1.0, 1e-12), None);
        let r = bracketed_root(|x| (x - 0.3).powi(3), 0.0, 1.0, 1e-12).unwrap();
        assert!((r - 0.3).abs() < 1e-9);
    }
}
