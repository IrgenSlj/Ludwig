//! Directions from angles in degrees, computed with `+ − × ÷ √` only, so every target gives the same bits.
//!
//! Multiples of 30° and 45° are exact table values (cos 90° is 0, not 6e-17). Other angles fold into 0–45° and use
//! a Taylor series, accurate to about 1e-16 there.

use crate::P2;

const PI: f64 = std::f64::consts::PI;

fn sin_cos_small(x: f64) -> (f64, f64) {
    // |x| ≤ π/4: terms to x^17 leave an error below 2e-17.
    let x2 = x * x;
    let (mut s, mut c, mut ts, mut tc) = (x, 1.0, x, 1.0);
    for k in 1..=8 {
        let k = k as f64;
        ts *= -x2 / ((2.0 * k) * (2.0 * k + 1.0));
        tc *= -x2 / ((2.0 * k - 1.0) * (2.0 * k));
        s += ts;
        c += tc;
    }
    (s, c)
}

/// The unit vector at `deg` degrees counter-clockwise from +x.
pub fn direction(deg: f64) -> P2 {
    let d = deg.rem_euclid(360.0);
    let h = std::f64::consts::FRAC_1_SQRT_2;
    let r3 = 3f64.sqrt() / 2.0;
    let exact = [
        (0.0, 1.0, 0.0),
        (30.0, r3, 0.5),
        (45.0, h, h),
        (60.0, 0.5, r3),
        (90.0, 0.0, 1.0),
        (120.0, -0.5, r3),
        (135.0, -h, h),
        (150.0, -r3, 0.5),
        (180.0, -1.0, 0.0),
        (210.0, -r3, -0.5),
        (225.0, -h, -h),
        (240.0, -0.5, -r3),
        (270.0, 0.0, -1.0),
        (300.0, 0.5, -r3),
        (315.0, h, -h),
        (330.0, r3, -0.5),
    ];
    if let Some(&(_, c, s)) = exact.iter().find(|e| e.0 == d) {
        return P2::new(c, s);
    }
    // Fold into a quarter turn, then into 0–45° by swapping sine and cosine.
    let quarter = (d / 90.0).floor();
    let r = d - quarter * 90.0;
    let (s, c) = if r <= 45.0 {
        sin_cos_small(r * PI / 180.0)
    } else {
        let (s, c) = sin_cos_small((90.0 - r) * PI / 180.0);
        (c, s)
    };
    match quarter as i32 {
        0 => P2::new(c, s),
        1 => P2::new(-s, c),
        2 => P2::new(-c, -s),
        _ => P2::new(s, -c),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_and_close() {
        assert_eq!(direction(90.0), P2::new(0.0, 1.0));
        assert_eq!(direction(-45.0), direction(315.0));
        for deg in [1.0, 10.0, 22.5, 37.0, 44.9, 45.1, 89.0, 100.0, 200.0, 359.0] {
            let p = direction(deg);
            let (s, c) = (deg * PI / 180.0).sin_cos();
            assert!((p.x - c).abs() < 1e-15 && (p.y - s).abs() < 1e-15, "{deg}: {p:?}");
            assert!((p.dot(p) - 1.0).abs() < 1e-15);
        }
    }
}
