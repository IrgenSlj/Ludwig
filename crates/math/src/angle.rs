//! Directions and turns without trigonometry, and the one way to read or make an angle in degrees.
//!
//! A direction is a [`Dir2`]; a turn is a `Dir2` too, `(cos a, sin a)`, applied by multiplication. The 15°
//! directions come in closed form and whole degrees from an exact table of 0°–14°, so the drawing grid (every 15°,
//! every whole degree, finer circles by bisection) needs no transcendental function and turns by right angles are
//! exact. Other angles ([`direction`] of a fraction, [`degrees`], [`between`]) go through [`crate::num`], one
//! pure-Rust implementation on every target.

use crate::num::{atan2, cos, sin};
use crate::vec::{Dir2, Vec2};

// cos and sin of 15°, 30° and 45° in closed form.
const C15: f64 = 0.965_925_826_289_068_3; // (√6 + √2) / 4
const S15: f64 = 0.258_819_045_102_520_8; // (√6 − √2) / 4
const C30: f64 = 0.866_025_403_784_438_6; // √3 / 2
const C45: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// cos and sin of 0°, 1°, … 14°, each the nearest f64 to the exact value (computed to 60 digits).
const DEGREES: [Dir2; 15] = [
    Dir2::unit(1.0, 0.0),
    Dir2::unit(0.999_847_695_156_391_3, 0.017_452_406_437_283_51),
    Dir2::unit(0.999_390_827_019_095_8, 0.034_899_496_702_500_97),
    Dir2::unit(0.998_629_534_754_573_8, 0.052_335_956_242_943_835),
    Dir2::unit(0.997_564_050_259_824_2, 0.069_756_473_744_125_3),
    Dir2::unit(0.996_194_698_091_745_5, 0.087_155_742_747_658_18),
    Dir2::unit(0.994_521_895_368_273_3, 0.104_528_463_267_653_47),
    Dir2::unit(0.992_546_151_641_322, 0.121_869_343_405_147_48),
    Dir2::unit(0.990_268_068_741_570_4, 0.139_173_100_960_065_44),
    Dir2::unit(0.987_688_340_595_137_8, 0.156_434_465_040_230_87),
    Dir2::unit(0.984_807_753_012_208, 0.173_648_177_666_930_36),
    Dir2::unit(0.981_627_183_447_664, 0.190_808_995_376_544_8),
    Dir2::unit(0.978_147_600_733_805_7, 0.207_911_690_817_759_34),
    Dir2::unit(0.974_370_064_785_235_2, 0.224_951_054_343_865),
    Dir2::unit(0.970_295_726_275_996_5, 0.241_921_895_599_667_73),
];

/// cos 2°: a turn this close to a 15° step settles on it.
pub const COS_2: f64 = DEGREES[2].x();
/// cos 3°: the most a gap along a round edge may turn before points are put in.
pub const COS_3: f64 = DEGREES[3].x();
/// cos 8°: a turn this close to level or plumb settles on it.
pub const COS_8: f64 = DEGREES[8].x();

const PI: f64 = std::f64::consts::PI;

/// 0°, 15°, 30° and 45° in closed form.
const STEPS: [Dir2; 4] = [Dir2::X, Dir2::unit(C15, S15), Dir2::unit(C30, 0.5), Dir2::unit(C45, C45)];

/// The 24 unit directions 15° apart, counter-clockwise from +x.
pub fn directions_15() -> [Dir2; 24] {
    std::array::from_fn(|i| degree(15 * i as i32))
}

/// `v` turned by the turn `by`.
pub fn rotate(v: Vec2, by: Dir2) -> Vec2 {
    Vec2::new(v.x * by.x() - v.y * by.y(), v.x * by.y() + v.y * by.x())
}

/// Direction `d` turned by the turn `by`. The product of two unit turns is unit to rounding, so it is not
/// normalised again: turning by a right angle stays exact.
pub fn turn(d: Dir2, by: Dir2) -> Dir2 {
    let v = rotate(d.vec(), by);
    Dir2::unit(v.x, v.y)
}

/// The turn that takes direction `from` to direction `to`.
pub fn turn_between(from: Dir2, to: Dir2) -> Dir2 {
    Dir2::unit(from.dot(to), from.cross(to))
}

/// The unit direction at a whole number of degrees, counter-clockwise from +x.
///
/// Every angle folds into 0°–45° by quarter turns and the mirror about 45°, which are exact, so a direction and
/// its mirror images are the same numbers with signs and places swapped.
pub fn degree(deg: i32) -> Dir2 {
    let a = deg.rem_euclid(360) as usize;
    let (quarters, r) = (a / 90, a % 90);
    let octant = |k: usize| turn(STEPS[k / 15], DEGREES[k % 15]);
    let d = if r <= 45 {
        octant(r)
    } else {
        let m = octant(90 - r);
        Dir2::unit(m.y(), m.x())
    };
    (0..quarters).fold(d, |v, _| v.perp())
}

/// The direction at `deg` degrees counter-clockwise from +x; `None` if `deg` is not finite.
///
/// Whole degrees come from [`degree`], so right angles are exact and 15° steps are the closed forms. Other angles
/// are reduced to [−45°, 45°] by whole quarter turns, which is exact, and then use the shared sine and cosine.
pub fn direction(deg: f64) -> Option<Dir2> {
    if !deg.is_finite() {
        return None;
    }
    let r = rem_turn(deg);
    if r.fract() == 0.0 {
        return Some(degree(r as i32));
    }
    let quarters = (r / 90.0).round();
    let x = (r - quarters * 90.0).to_radians();
    let (s, c) = (sin(x), cos(x));
    Some(match (quarters as i64).rem_euclid(4) {
        0 => Dir2::unit(c, s),
        1 => Dir2::unit(-s, c),
        2 => Dir2::unit(-c, -s),
        _ => Dir2::unit(s, -c),
    })
}

/// `deg % 360.0`: the same value, exact, from integer remainders. A float remainder would link a wide division into
/// every wasm module that turns a pattern.
fn rem_turn(deg: f64) -> f64 {
    let whole = deg.trunc();
    let w = if whole.abs() < 9.0e18 {
        whole as i64 % 360
    } else {
        // Every float this large is m·2^e with whole m and e: the remainders of the two factors, multiplied.
        let bits = deg.to_bits();
        let e = ((bits >> 52) & 0x7ff) - 1075;
        let m = (bits & ((1 << 52) - 1)) | (1 << 52);
        let r = (0..e).fold(m % 360, |r, _| r * 2 % 360) as i64;
        if deg < 0.0 { -r } else { r }
    };
    // A whole number under 360 and the fraction, of the same sign: the sum is exact.
    w as f64 + (deg - whole)
}

/// The unit direction halfway between `u` and `v`, turning counter-clockwise from `u` to `v`.
pub fn bisect(u: Dir2, v: Dir2) -> Dir2 {
    match Dir2::new(u.vec() + v.vec()) {
        Some(h) if u.cross(v) < 0.0 => -h,
        Some(h) => h,
        None => u.perp(), // opposite: a quarter turn
    }
}

/// `24 · 2^halvings` unit directions evenly round the circle from +x, counter-clockwise.
pub fn circle(halvings: u32) -> Vec<Dir2> {
    let mut dirs = directions_15().to_vec();
    for _ in 0..halvings {
        let n = dirs.len();
        dirs = (0..n).flat_map(|i| [dirs[i], bisect(dirs[i], dirs[(i + 1) % n])]).collect();
    }
    dirs
}

/// The direction of `v` in degrees, counter-clockwise from +x, in [0, 360); 0 for the zero vector.
pub fn degrees(v: Vec2) -> f64 {
    let d = atan2(v.y, v.x) * (180.0 / PI);
    if d < 0.0 { d + 360.0 } else { d }
}

/// The signed angle in radians turning from direction `a` to direction `b`, in (−π, π].
pub fn between(a: Dir2, b: Dir2) -> f64 {
    atan2(a.cross(b), a.dot(b))
}

/// Unit directions strictly between `from` and `to`, turning counter-clockwise from `from` (clockwise when not
/// `ccw`), so that no step turns more than 3°. A whole turn is the most it fills.
pub fn steps(from: Dir2, to: Dir2, ccw: bool) -> Vec<Dir2> {
    let (a, b) = if ccw { (from, to) } else { (to, from) };
    let mut out = Vec::new();
    split(a, b, &mut out, 0);
    if !ccw {
        out.reverse();
    }
    out
}

/// Fills the counter-clockwise turn from `u` to `w`.
fn split(u: Dir2, w: Dir2, out: &mut Vec<Dir2>, depth: u32) {
    if (u.dot(w) >= COS_3 && u.cross(w) >= 0.0) || depth > 8 {
        return;
    }
    let m = bisect(u, w);
    split(u, m, out, depth + 1);
    out.push(m);
    split(m, w, out, depth + 1);
}

/// A direction settled on a detent: level or plumb within 8°, else a 15° step within 2°, else as it is.
pub fn detent(dir: Dir2) -> Dir2 {
    let dirs = directions_15();
    let axes = [dirs[0], dirs[6], dirs[12], dirs[18]];
    if let Some(&a) = axes.iter().find(|a| dir.dot(**a) >= COS_8) {
        return a;
    }
    dirs.iter().copied().find(|d| dir.dot(*d) >= COS_2).unwrap_or(dir)
}

/// The nearest of the 15° directions to `dir`, with level and plumb held within 8°.
pub fn nearest_15(dir: Dir2) -> Dir2 {
    let dirs = directions_15();
    let axes = [dirs[0], dirs[6], dirs[12], dirs[18]];
    if let Some(&a) = axes.iter().find(|a| dir.dot(**a) >= COS_8) {
        return a;
    }
    dirs.iter().copied().fold(dirs[0], |b, u| if dir.dot(u) > dir.dot(b) { u } else { b })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Dir2, b: Dir2) -> f64 {
        (a.vec() - b.vec()).length()
    }

    #[test]
    fn steps_go_the_way_asked_and_never_turn_more_than_3_degrees() {
        let (x, y) = (Dir2::X, Dir2::Y);
        let ccw = steps(x, y, true);
        assert_eq!(ccw.len(), 31, "90° in 32 steps");
        let cw = steps(x, y, false);
        assert_eq!(cw.len(), 127, "270° the other way in 128 steps");
        assert!(cw[0].y() < 0.0, "clockwise from +x goes below it");
        for run in [&ccw, &cw] {
            let path: Vec<Dir2> = std::iter::once(x).chain(run.iter().copied()).chain([y]).collect();
            assert!(path.windows(2).all(|w| w[0].dot(w[1]) >= COS_3 - 1e-12));
        }
        assert!(steps(x, x, true).is_empty());
    }

    #[test]
    fn the_tables_are_unit_and_evenly_spaced() {
        let dirs = directions_15();
        for (i, d) in dirs.iter().enumerate() {
            assert!((d.vec().length() - 1.0).abs() < 1e-15, "{i}");
            assert!((d.dot(dirs[(i + 1) % 24]) - C15).abs() < 1e-15, "{i}");
        }
        for (k, d) in DEGREES.iter().enumerate() {
            assert!((d.vec().length() - 1.0).abs() < 1e-15, "{k}°");
        }
        // 14° + 1° is the closed-form 15°.
        assert!(close(turn(DEGREES[14], DEGREES[1]), Dir2::unit(C15, S15)) < 1e-15);
        for deg in 0..360 {
            assert!((degree(deg).dot(degree(deg + 1)) - DEGREES[1].x()).abs() < 1e-14, "{deg}°");
        }
    }

    #[test]
    fn whole_degrees_are_one_answer_and_right_angles_are_exact() {
        for deg in -720..720 {
            assert_eq!(direction(f64::from(deg)), Some(degree(deg)), "{deg}°");
        }
        assert_eq!(direction(90.0), Some(Dir2::Y));
        assert_eq!(direction(-270.0), Some(Dir2::Y));
        assert_eq!(direction(1e20), Some(degree((1e20 % 360.0) as i32)));
        for deg in [1e20, -1e20, 1e300, 9.3e18, -4.4e18, 5e15 + 0.5, -720.25, 359.999, 1e-300, -0.0, 7.5] {
            assert_eq!(rem_turn(deg), deg % 360.0, "{deg}");
        }
        assert_eq!(direction(f64::NAN), None);
        for deg in [0.5, 10.25, 22.5, 37.25, 44.9, 45.1, 89.5, 100.75, 200.125, 359.5, -12.5] {
            let d = direction(deg).unwrap();
            let (s, c) = deg.to_radians().sin_cos();
            assert!((d.x() - c).abs() < 1e-15 && (d.y() - s).abs() < 1e-15, "{deg}: {d:?}");
        }
    }

    #[test]
    fn right_angles_are_exact_and_common_angles_correctly_rounded() {
        let axes = [Dir2::X, Dir2::Y, -Dir2::X, -Dir2::Y];
        for k in -8i32..=8 {
            assert_eq!(direction(f64::from(90 * k)), Some(axes[k.rem_euclid(4) as usize]), "{k}");
        }
        let at = |deg: f64| direction(deg).unwrap();
        assert_eq!(at(30.0).y(), 0.5);
        assert_eq!(at(60.0).x(), 0.5);
        assert_eq!(at(150.0).y(), 0.5);
        assert_eq!(at(-120.0).x(), -0.5);
        assert_eq!(at(45.0), Dir2::unit(C45, C45));
        assert_eq!(at(225.0), Dir2::unit(-C45, -C45));
        assert_eq!(at(390.0).y(), 0.5);
    }

    #[test]
    fn mirror_images_are_exact() {
        for deg in 0..360 {
            let (d, m) = (degree(deg), degree(-deg));
            assert_eq!((m.x(), m.y()), (d.x(), -d.y()), "{deg}°");
            let q = degree(deg + 90);
            assert_eq!(q, d.perp(), "{deg}° + 90°");
        }
        assert_eq!(directions_15()[1], Dir2::unit(C15, S15));
        assert_eq!(directions_15()[4], Dir2::unit(0.5, C30));
    }

    #[test]
    fn readings_give_whole_degrees_back() {
        for deg in 0..360 {
            let read = degrees(degree(deg).vec());
            let off = (read - f64::from(deg)).abs();
            assert!(off < 1e-12 || (deg == 0 && (read - 360.0).abs() < 1e-12), "{deg}° read {read}");
        }
        assert_eq!(degrees(Vec2::ZERO), 0.0);
        assert!((between(Dir2::X, -Dir2::Y) + PI / 2.0).abs() < 1e-15);
    }

    #[test]
    fn circles_bisect_evenly() {
        let c = circle(2);
        assert_eq!(c.len(), 96);
        let step = c[0].dot(c[1]);
        for i in 0..96 {
            assert!((c[i].vec().length() - 1.0).abs() < 1e-15);
            assert!((c[i].dot(c[(i + 1) % 96]) - step).abs() < 1e-14, "{i}");
        }
        assert_eq!(bisect(Dir2::X, -Dir2::X), Dir2::Y);
    }

    #[test]
    fn detents_hold_level_wider_than_the_steps() {
        let near = |deg: i32| detent(degree(deg));
        assert_eq!(near(7), Dir2::X, "7° holds level");
        assert_eq!(near(44), directions_15()[3], "44° settles on 45°");
        assert_eq!(near(40), degree(40), "40° is free");
        assert_eq!(nearest_15(degree(52)), directions_15()[3]);
        assert_eq!(nearest_15(degree(97)), directions_15()[6], "97° holds plumb");
    }
}
