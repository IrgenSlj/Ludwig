//! The exact predicates against an independent oracle: each determinant
//! evaluated in big integers, with every coordinate read as its exact value
//! scaled by 2¹⁰⁷⁴. Inputs are random, nearly degenerate (built on a line,
//! plane, circle or sphere, then nudged by ulps), exactly degenerate, and
//! scaled down towards the bottom of the predicate domain.

use ludwig_kernel::predicates::{
    Containment, HUGE, Orientation, TINY, domain, in_circle, in_sphere, orient2d, orient3d,
};
use ludwig_kernel::vec::{Point2, Point3};
use num_bigint::{BigInt, Sign};
use proptest::prelude::*;

/// `x · 2¹⁰⁷⁴` exactly, after the predicates' domain mapping.
fn big(x: f64) -> BigInt {
    let x = domain(x);
    if x == 0.0 {
        return BigInt::from(0);
    }
    let bits = x.to_bits();
    let biased = ((bits >> 52) & 0x7ff) as i64;
    let frac = bits & ((1u64 << 52) - 1);
    let (mantissa, exp) = if biased == 0 { (frac, -1074) } else { (frac | (1 << 52), biased - 1075) };
    let v = BigInt::from(mantissa) << usize::try_from(exp + 1074).unwrap();
    if x < 0.0 { -v } else { v }
}

fn sign(v: &BigInt) -> Orientation {
    match v.sign() {
        Sign::Minus => Orientation::Negative,
        Sign::NoSign => Orientation::Zero,
        Sign::Plus => Orientation::Positive,
    }
}

fn det3(m: [[&BigInt; 3]; 3]) -> BigInt {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

fn b2(p: Point2) -> [BigInt; 2] {
    [big(p.x), big(p.y)]
}

fn b3(p: Point3) -> [BigInt; 3] {
    [big(p.x), big(p.y), big(p.z)]
}

fn exact_orient2d(a: Point2, b: Point2, c: Point2) -> Orientation {
    let ([ax, ay], [bx, by], [cx, cy]) = (b2(a), b2(b), b2(c));
    sign(&((&bx - &ax) * (&cy - &ay) - (&by - &ay) * (&cx - &ax)))
}

/// Positive when `d` lies on the side `(b − a) × (c − a)` points to.
fn exact_orient3d(a: Point3, b: Point3, c: Point3, d: Point3) -> Orientation {
    let a = b3(a);
    let rel = |p: Point3| {
        let p = b3(p);
        [&p[0] - &a[0], &p[1] - &a[1], &p[2] - &a[2]]
    };
    let (u, v, w) = (rel(b), rel(c), rel(d));
    sign(&det3([[&u[0], &u[1], &u[2]], [&v[0], &v[1], &v[2]], [&w[0], &w[1], &w[2]]]))
}

fn containment(lifted: Orientation, turn: Orientation) -> Option<Containment> {
    match (lifted, turn) {
        (_, Orientation::Zero) => None,
        (Orientation::Zero, _) => Some(Containment::On),
        (l, t) if l == t => Some(Containment::Inside),
        _ => Some(Containment::Outside),
    }
}

/// The lifted determinant relative to `d` is positive inside a
/// counter-clockwise circle; its product with the turn of `a, b, c`
/// decides for either winding.
fn exact_in_circle(a: Point2, b: Point2, c: Point2, d: Point2) -> Option<Containment> {
    let d2 = b2(d);
    let row = |p: Point2| {
        let p = b2(p);
        let (x, y) = (&p[0] - &d2[0], &p[1] - &d2[1]);
        let l = &x * &x + &y * &y;
        [x, y, l]
    };
    let (ra, rb, rc) = (row(a), row(b), row(c));
    let lifted = det3([[&ra[0], &ra[1], &ra[2]], [&rb[0], &rb[1], &rb[2]], [&rc[0], &rc[1], &rc[2]]]);
    containment(sign(&lifted), exact_orient2d(a, b, c))
}

/// With rows `p − e` lifted by `|p − e|²`, the 4×4 determinant is negative
/// inside the sphere when `orient3d(a, b, c, d)` (this crate's convention)
/// is positive, so the oracle compares it with the flipped turn.
fn exact_in_sphere(a: Point3, b: Point3, c: Point3, d: Point3, e: Point3) -> Option<Containment> {
    let e3 = b3(e);
    let row = |p: Point3| {
        let p = b3(p);
        let (x, y, z) = (&p[0] - &e3[0], &p[1] - &e3[1], &p[2] - &e3[2]);
        let l = &x * &x + &y * &y + &z * &z;
        [x, y, z, l]
    };
    let m = [row(a), row(b), row(c), row(d)];
    let minor = |skip: usize, col: usize| {
        let rows: Vec<&[BigInt; 4]> = (0..4).filter(|&r| r != skip).map(|r| &m[r]).collect();
        let cols: Vec<usize> = (0..4).filter(|&k| k != col).collect();
        det3([0, 1, 2].map(|i| [0, 1, 2].map(|j| &rows[i][cols[j]])))
    };
    // Expand along the lift column.
    let mut det = BigInt::from(0);
    for (r, row) in m.iter().enumerate() {
        let term = &row[3] * minor(r, 3);
        if (r + 3) % 2 == 0 { det += term } else { det -= term }
    }
    containment(sign(&det), exact_orient3d(a, b, c, d).flip())
}

fn check2(a: Point2, b: Point2, c: Point2, d: Point2) {
    assert_eq!(orient2d(a, b, c), exact_orient2d(a, b, c), "orient2d {a:?} {b:?} {c:?}");
    assert_eq!(in_circle(a, b, c, d), exact_in_circle(a, b, c, d), "in_circle {a:?} {b:?} {c:?} {d:?}");
}

fn check3(a: Point3, b: Point3, c: Point3, d: Point3, e: Point3) {
    assert_eq!(orient3d(a, b, c, d), exact_orient3d(a, b, c, d), "orient3d {a:?} {b:?} {c:?} {d:?}");
    assert_eq!(in_sphere(a, b, c, d, e), exact_in_sphere(a, b, c, d, e), "in_sphere {a:?} {b:?} {c:?} {d:?} {e:?}");
}

/// `x` moved by `k` ulps.
fn nudge(mut x: f64, k: i32) -> f64 {
    for _ in 0..k.abs() {
        x = if k > 0 { x.next_up() } else { x.next_down() };
    }
    x
}

fn p2(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

#[test]
fn oracle_conventions() {
    // The oracle itself, on cases whose answers are known by inspection.
    let (a, b, c) = (p2(1.0, 0.0), p2(0.0, 1.0), p2(-1.0, 0.0));
    assert_eq!(exact_orient2d(a, b, c), Orientation::Positive);
    assert_eq!(exact_in_circle(a, b, c, p2(0.0, 0.0)), Some(Containment::Inside));
    assert_eq!(exact_in_circle(c, b, a, p2(0.0, 0.0)), Some(Containment::Inside));
    assert_eq!(exact_in_circle(a, b, c, p2(0.0, -1.0)), Some(Containment::On));
    let (a, b, c, d) = (p3(1.0, 0.0, 0.0), p3(0.0, 1.0, 0.0), p3(-1.0, 0.0, 0.0), p3(0.0, 0.0, 1.0));
    assert_eq!(exact_orient3d(Point3::ORIGIN, a, b, d), Orientation::Positive);
    assert_eq!(exact_in_sphere(a, b, c, d, Point3::ORIGIN), Some(Containment::Inside));
    assert_eq!(exact_in_sphere(b, a, c, d, Point3::ORIGIN), Some(Containment::Inside));
    assert_eq!(exact_in_sphere(a, b, c, d, p3(0.0, 0.0, -1.0)), Some(Containment::On));
    assert_eq!(exact_in_sphere(a, b, c, d, p3(0.0, 0.0, 3.0)), Some(Containment::Outside));
}

#[test]
fn exactly_degenerate_sets_far_from_the_origin() {
    // Pythagorean points are exactly cocircular and cospherical; offsets and
    // power-of-two scales keep every coordinate exact (tiny scales only at
    // the origin, where no offset absorbs them).
    let offsets = [(0.0, 0.0, 0.0), (6_000_000.5, -3_000_000.25, 125_000.0), (-9_999_000.0, 9_999_000.0, -0.5)];
    for (i, &(ox, oy, oz)) in offsets.iter().enumerate() {
        let scales: &[i32] = if i == 0 { &[-90, -20, 0, 6] } else { &[-20, 0, 6] };
        for &k in scales {
            let s = libm::ldexp(1.0, k);
            let q2 = |x: f64, y: f64| p2(ox + x * s, oy + y * s);
            let (a, b, c, d) = (q2(5.0, 0.0), q2(3.0, 4.0), q2(-4.0, 3.0), q2(0.0, -5.0));
            assert_eq!(in_circle(a, b, c, d), Some(Containment::On));
            check2(a, b, c, d);
            for k in [-2, -1, 1, 2] {
                check2(a, b, c, p2(nudge(d.x, k), d.y));
                check2(a, b, p2(c.x, nudge(c.y, k)), d);
            }
            let q3 = |x: f64, y: f64, z: f64| p3(ox + x * s, oy + y * s, oz + z * s);
            let (a, b, c, d, e) =
                (q3(2.0, 3.0, 6.0), q3(6.0, 2.0, -3.0), q3(-3.0, 6.0, 2.0), q3(7.0, 0.0, 0.0), q3(0.0, -7.0, 0.0));
            assert_eq!(in_sphere(a, b, c, d, e), Some(Containment::On));
            check3(a, b, c, d, e);
            for k in [-1, 1] {
                check3(a, b, c, d, p3(e.x, nudge(e.y, k), e.z));
                check3(a, b, c, p3(nudge(d.x, k), d.y, d.z), e);
            }
        }
    }
}

#[test]
fn domain_bounds() {
    assert_eq!(TINY, libm::ldexp(1.0, -100));
    assert_eq!(HUGE, libm::ldexp(1.0, 100));
    assert_eq!(domain(TINY), TINY);
    assert_eq!(domain(-TINY.next_down()), 0.0);
    // Points 2⁻⁶⁰⁰ from the origin turn clearly, but the products underflow;
    // read through the domain they are the origin, so the answer is exact
    // for the mapped input and consistent across predicates.
    let t = libm::ldexp(1.0, -600);
    let (a, b, c) = (p2(t, 0.0), p2(0.0, t), p2(0.0, 0.0));
    assert_eq!(orient2d(a, b, c), Orientation::Zero);
    check2(a, b, c, p2(t, t));
}

fn coord() -> impl Strategy<Value = f64> {
    prop_oneof![
        (-1e7f64..1e7),
        (-1000i32..1000).prop_map(f64::from),
        ((-1e5f64..1e5), -95i32..20).prop_map(|(x, k)| libm::ldexp(x, k)),
    ]
}

fn pt2() -> impl Strategy<Value = Point2> {
    (coord(), coord()).prop_map(|(x, y)| p2(x, y))
}

fn pt3() -> impl Strategy<Value = Point3> {
    (coord(), coord(), coord()).prop_map(|(x, y, z)| p3(x, y, z))
}

proptest! {
    #[test]
    fn random_inputs(a in pt2(), b in pt2(), c in pt2(), d in pt2(),
                     e in pt3(), f in pt3(), g in pt3(), h in pt3(), i in pt3()) {
        check2(a, b, c, d);
        check3(e, f, g, h, i);
    }

    /// A point rounded onto the line through `a` and `b`, then nudged.
    #[test]
    fn nearly_collinear(a in pt2(), b in pt2(), t in -2.0f64..3.0, k in -3i32..=3, j in -3i32..=3) {
        let c = a.lerp(b, t);
        check2(a, b, p2(nudge(c.x, k), nudge(c.y, j)), a);
    }

    /// A point rounded onto the plane through `a`, `b`, `c`, then nudged.
    #[test]
    fn nearly_coplanar(a in pt3(), b in pt3(), c in pt3(), s in -2.0f64..3.0, t in -2.0f64..3.0, k in -3i32..=3) {
        let d = a + (b - a) * s + (c - a) * t;
        check3(a, b, c, p3(d.x, nudge(d.y, k), d.z), a);
    }

    /// Points rounded onto one circle and one sphere, the last nudged.
    #[test]
    fn nearly_cocircular(cx in coord(), cy in coord(), cz in coord(), r in 1e-3f64..1e6,
                         th in proptest::array::uniform5(0.0f64..std::f64::consts::TAU),
                         ph in proptest::array::uniform5(-1.5f64..1.5), k in -2i32..=2) {
        let on2 = |t: f64| p2(cx + r * libm::cos(t), cy + r * libm::sin(t));
        let d = on2(th[3]);
        check2(on2(th[0]), on2(th[1]), on2(th[2]), p2(nudge(d.x, k), d.y));
        let on3 = |t: f64, p: f64| {
            p3(cx + r * libm::cos(p) * libm::cos(t), cy + r * libm::cos(p) * libm::sin(t), cz + r * libm::sin(p))
        };
        let e = on3(th[4], ph[4]);
        check3(on3(th[0], ph[0]), on3(th[1], ph[1]), on3(th[2], ph[2]), on3(th[3], ph[3]),
               p3(e.x, e.y, nudge(e.z, k)));
    }

    /// Clusters scaled across the bottom of the domain, where products would underflow.
    #[test]
    fn tiny_clusters(a in pt3(), b in pt3(), c in pt3(), d in pt3(), e in pt3(), k in -330i32..-60) {
        let s = |p: Point3| p3(libm::ldexp(p.x, k), libm::ldexp(p.y, k), libm::ldexp(p.z, k));
        let (a, b, c, d, e) = (s(a), s(b), s(c), s(d), s(e));
        check3(a, b, c, d, e);
        check2(p2(a.x, a.y), p2(b.x, b.y), p2(c.x, c.y), p2(d.x, d.y));
    }
}
