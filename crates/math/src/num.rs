//! Deterministic scalar arithmetic.
//!
//! Basic operations and `sqrt` are correctly rounded by IEEE 754, so they
//! give the same bits everywhere. Platform math libraries do not: their
//! `sin`, `cos` and `atan2` may differ in the last place between operating
//! systems and wasm. The kernel calls the functions here instead, which are
//! one pure-Rust implementation on every target.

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

/// A root of `f` in `[lo, hi]`, where `f(lo)` and `f(hi)` differ in sign, to within `x_tol`, or between two neighbouring
/// numbers where those lie farther apart. Regula falsi with the Illinois correction. A step that lands close to one end goes
/// twice as far, so that the root comes to lie between the two; after a step that kept more than half the bracket comes a
/// bisection. So it converges superlinearly on smooth functions and takes at most twice the steps of a bisection.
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
    let (mut side, mut slow) = (0i8, false);
    for _ in 0..200 {
        let width = hi - lo;
        let mid = lo + 0.5 * width;
        if width <= x_tol || mid <= lo || mid >= hi {
            break;
        }
        let mut x = (lo * fhi - hi * flo) / (fhi - flo);
        let guard = 0.125 * width;
        if slow || x.is_nan() {
            x = mid;
        } else if x <= lo + guard {
            x = (lo + 2.0 * (x - lo)).max(lo.next_up());
        } else if x >= hi - guard {
            x = (hi - 2.0 * (hi - x)).min(hi.next_down());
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
        slow = hi - lo > 0.5 * width;
    }
    Some(lo + 0.5 * (hi - lo))
}

/// The most below `size`, in hundredths, that `works`, for a size that does not; `None` where a thousandth of it does not
/// either, as then something else is wrong. The answer itself was tried.
pub fn most(size: f64, mut works: impl FnMut(f64) -> bool) -> Option<f64> {
    let mut over = (size * 100.0).ceil();
    if !(over > 1.0 && over < 1e12) {
        return None;
    }
    let mut most = (over / 1000.0).floor().max(1.0);
    if !works(most / 100.0) {
        return None;
    }
    while over - most > 1.0 {
        let middle = ((over + most) / 2.0).floor();
        if works(middle / 100.0) { most = middle } else { over = middle }
    }
    Some(most / 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Past 0.5 neighbouring numbers lie 1.1e-16 apart: a bracket never gets as narrow as 1e-16, and it was asked 200 times.
    #[test]
    fn a_root_is_found_in_few_steps_however_fine_it_is_asked_for() {
        for k in 1..100 {
            let asks = std::cell::Cell::new(0);
            let at = 0.5 + 0.0049 * f64::from(k);
            let off = |x: f64| {
                asks.set(asks.get() + 1);
                sin(x) - sin(at) + 1e-17
            };
            let x = bracketed_root(off, 0.25, 1.0, 1e-16).unwrap();
            assert!((x - at).abs() < 1e-15 && asks.get() < 30, "{x} for {at}, {} asks", asks.get());
        }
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

    #[test]
    fn the_most_that_works_was_tried_and_a_hundredth_more_does_not() {
        for limit in [0.02, 0.5, 39.999, 40.0, 123.456, 9999.99] {
            let found = most(limit * 7.0 + 1.0, |x| x <= limit).unwrap();
            assert!(found <= limit && found + 0.0101 > limit, "{limit}: {found}");
        }
        assert_eq!(most(10.0, |_| false), None);
        // Works only far below a thousandth of what was asked.
        assert_eq!(most(10_000.0, |x| x <= 0.02), None);
        for odd in [0.0, -3.0, 0.005, f64::NAN, f64::INFINITY] {
            assert_eq!(most(odd, |_| true), None, "{odd}");
        }
    }
}
