//! Angles without trigonometry: directions are unit vectors, turns are unit vectors applied by multiplication.
//!
//! The 15° directions come in closed form, whole degrees from an exact literal table of 0°–14°, and finer circles
//! by bisecting with normalised sums. Readings in degrees use an own arctangent built from + − × ÷ and √ only, so
//! every target (native, wasm) reads the same angle for the same vector.

use crate::V2;

// cos and sin of 15°, 30° and 45° in closed form.
const C15: f64 = 0.965_925_826_289_068_3; // (√6 + √2) / 4
const S15: f64 = 0.258_819_045_102_520_8; // (√6 − √2) / 4
const C30: f64 = 0.866_025_403_784_438_6; // √3 / 2
const C45: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// cos and sin of 0°, 1°, … 14°, each the nearest f64 to the exact value (computed to 60 digits).
const DEGREES: [V2; 15] = [
    V2::new(1.0, 0.0),
    V2::new(0.999_847_695_156_391_3, 0.017_452_406_437_283_51),
    V2::new(0.999_390_827_019_095_8, 0.034_899_496_702_500_97),
    V2::new(0.998_629_534_754_573_8, 0.052_335_956_242_943_835),
    V2::new(0.997_564_050_259_824_2, 0.069_756_473_744_125_3),
    V2::new(0.996_194_698_091_745_5, 0.087_155_742_747_658_18),
    V2::new(0.994_521_895_368_273_3, 0.104_528_463_267_653_47),
    V2::new(0.992_546_151_641_322, 0.121_869_343_405_147_48),
    V2::new(0.990_268_068_741_570_4, 0.139_173_100_960_065_44),
    V2::new(0.987_688_340_595_137_8, 0.156_434_465_040_230_87),
    V2::new(0.984_807_753_012_208, 0.173_648_177_666_930_36),
    V2::new(0.981_627_183_447_664, 0.190_808_995_376_544_8),
    V2::new(0.978_147_600_733_805_7, 0.207_911_690_817_759_34),
    V2::new(0.974_370_064_785_235_2, 0.224_951_054_343_865),
    V2::new(0.970_295_726_275_996_5, 0.241_921_895_599_667_73),
];

/// cos 2°: a turn this close to a 15° step settles on it.
pub const COS_2: f64 = DEGREES[2].x;
/// cos 3°: the most a gap along a round edge may turn before points are put in.
pub const COS_3: f64 = DEGREES[3].x;
/// cos 8°: a turn this close to level or plumb settles on it.
pub const COS_8: f64 = DEGREES[8].x;

const PI: f64 = std::f64::consts::PI;

/// The 24 unit directions 15° apart, counter-clockwise from +x.
pub fn directions_15() -> [V2; 24] {
    let quarter = [
        V2::new(1.0, 0.0),
        V2::new(C15, S15),
        V2::new(C30, 0.5),
        V2::new(C45, C45),
        V2::new(0.5, C30),
        V2::new(S15, C15),
    ];
    let mut out = [V2::default(); 24];
    for (q, chunk) in out.chunks_mut(6).enumerate() {
        for (slot, d) in chunk.iter_mut().zip(quarter) {
            *slot = (0..q).fold(d, |v, _| v.perp());
        }
    }
    out
}

/// `v` turned by the turn `by` (a unit vector: by `(cos a, sin a)` turns through `a`).
pub fn rotate(v: V2, by: V2) -> V2 {
    V2::new(v.x * by.x - v.y * by.y, v.x * by.y + v.y * by.x)
}

/// The turn that takes direction `from` to direction `to` (both unit).
pub fn turn_between(from: V2, to: V2) -> V2 {
    V2::new(from.dot(to), from.cross(to))
}

/// The unit direction at a whole number of degrees, counter-clockwise from +x.
pub fn degree(deg: i32) -> V2 {
    let d = deg.rem_euclid(360) as usize;
    rotate(directions_15()[d / 15], DEGREES[d % 15])
}

/// `v` scaled to unit length, or `None` for a zero or non-finite vector.
pub fn unit(v: V2) -> Option<V2> {
    let n = v.len();
    (n > 0.0 && n.is_finite()).then(|| v.scale(1.0 / n))
}

/// The unit direction halfway between unit `u` and `v` turning counter-clockwise from `u` to `v`.
pub fn bisect(u: V2, v: V2) -> V2 {
    let half = match unit(u.plus(v)) {
        Some(h) => h,
        None => return u.perp(), // opposite: a quarter turn
    };
    if u.cross(v) < 0.0 { half.scale(-1.0) } else { half }
}

/// `24 · 2^halvings` unit directions evenly round the circle from +x, counter-clockwise.
pub fn circle(halvings: u32) -> Vec<V2> {
    let mut dirs = directions_15().to_vec();
    for _ in 0..halvings {
        let n = dirs.len();
        dirs = (0..n).flat_map(|i| [dirs[i], bisect(dirs[i], dirs[(i + 1) % n])]).collect();
    }
    dirs
}

/// The angle of `(x, y)` from +x in radians, in (−π, π]; 0 for the zero vector. Built from + − × ÷ and √ only.
pub fn atan2(y: f64, x: f64) -> f64 {
    if x == 0.0 && y == 0.0 {
        return 0.0;
    }
    let (ax, ay) = (x.abs(), y.abs());
    let mut a = if ay > ax { PI / 2.0 - atan01(ax / ay) } else { atan01(ay / ax) };
    if x < 0.0 {
        a = PI - a;
    }
    if y < 0.0 { -a } else { a }
}

/// atan t for t in [0, 1]: two half-angle reductions to |t| ≤ tan(π/16), then the series.
fn atan01(t: f64) -> f64 {
    let half = |t: f64| t / (1.0 + (1.0 + t * t).sqrt());
    let r = half(half(t));
    let z = r * r;
    // Σ (−z)ⁿ / (2n + 1) by Horner; 13 terms reach below 1e-17 for |r| ≤ 0.2.
    let mut s = 0.0;
    for n in (0..13).rev() {
        s = 1.0 / f64::from(2 * n + 1) - z * s;
    }
    4.0 * r * s
}

/// The direction of `v` in degrees, counter-clockwise from +x, in [0, 360).
pub fn degrees(v: V2) -> f64 {
    let d = atan2(v.y, v.x) * (180.0 / PI);
    if d < 0.0 { d + 360.0 } else { d }
}

/// The signed angle in radians turning from direction `a` to direction `b`, in (−π, π].
pub fn between(a: V2, b: V2) -> f64 {
    atan2(a.cross(b), a.dot(b))
}

/// Unit directions strictly between `from` and `to`, turning counter-clockwise from `from` (clockwise when not
/// `ccw`), so that no step turns more than 3°. A whole turn is the most it fills.
pub fn steps(from: V2, to: V2, ccw: bool) -> Vec<V2> {
    let (a, b) = if ccw { (from, to) } else { (to, from) };
    let mut out = Vec::new();
    split(a, b, &mut out, 0);
    if !ccw {
        out.reverse();
    }
    out
}

/// Fills the counter-clockwise turn from `u` to `w`.
fn split(u: V2, w: V2, out: &mut Vec<V2>, depth: u32) {
    if (u.dot(w) >= COS_3 && u.cross(w) >= 0.0) || depth > 8 {
        return;
    }
    let m = bisect(u, w);
    split(u, m, out, depth + 1);
    out.push(m);
    split(m, w, out, depth + 1);
}

/// A direction settled on a detent: level or plumb within 8°, else a 15° step within 2°, else as it is.
pub fn detent(dir: V2) -> V2 {
    let dirs = directions_15();
    let axes = [dirs[0], dirs[6], dirs[12], dirs[18]];
    if let Some(&a) = axes.iter().find(|a| dir.dot(**a) >= COS_8) {
        return a;
    }
    dirs.iter().copied().find(|d| dir.dot(*d) >= COS_2).unwrap_or(dir)
}

/// The nearest of the 15° directions to `dir`, with level and plumb held within 8°.
pub fn nearest_15(dir: V2) -> V2 {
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

    #[test]
    fn steps_go_the_way_asked_and_never_turn_more_than_3_degrees() {
        let (x, y) = (V2::new(1.0, 0.0), V2::new(0.0, 1.0));
        let ccw = steps(x, y, true);
        assert_eq!(ccw.len(), 31, "90° in 32 steps");
        let cw = steps(x, y, false);
        assert_eq!(cw.len(), 127, "270° the other way in 128 steps");
        assert!(cw[0].y < 0.0, "clockwise from +x goes below it");
        for run in [&ccw, &cw] {
            let path: Vec<V2> = std::iter::once(x).chain(run.iter().copied()).chain([y]).collect();
            assert!(path.windows(2).all(|w| w[0].dot(w[1]) >= COS_3 - 1e-12));
        }
        assert!(steps(x, x, true).is_empty());
    }

    #[test]
    fn the_tables_are_unit_and_evenly_spaced() {
        let dirs = directions_15();
        for (i, d) in dirs.iter().enumerate() {
            assert!((d.len() - 1.0).abs() < 1e-15, "{i}");
            assert!((d.dot(dirs[(i + 1) % 24]) - C15).abs() < 1e-15, "{i}");
        }
        for (k, d) in DEGREES.iter().enumerate() {
            assert!((d.len() - 1.0).abs() < 1e-15, "{k}°");
        }
        // 14° + 1° is the closed-form 15°.
        let fifteen = rotate(DEGREES[14], DEGREES[1]);
        assert!(fifteen.dist(V2::new(C15, S15)) < 1e-15);
        for deg in 0..360 {
            let next = degree(deg + 1);
            assert!((degree(deg).dot(next) - DEGREES[1].x).abs() < 1e-14, "{deg}°");
        }
    }

    #[test]
    fn the_arctangent_reads_whole_degrees_back() {
        for deg in 0..360 {
            let read = degrees(degree(deg));
            let off = (read - f64::from(deg)).abs();
            assert!(off < 1e-12 || (deg == 0 && (read - 360.0).abs() < 1e-12), "{deg}° read {read}");
        }
        assert_eq!(atan2(0.0, 0.0), 0.0);
        assert!((atan2(0.0, -1.0) - PI).abs() < 1e-15);
        assert!((atan2(-1.0, 0.0) + PI / 2.0).abs() < 1e-15);
        assert!((between(V2::new(1.0, 0.0), V2::new(0.0, -1.0)) + PI / 2.0).abs() < 1e-15);
    }

    #[test]
    fn circles_bisect_evenly() {
        let c = circle(2);
        assert_eq!(c.len(), 96);
        let step = c[0].dot(c[1]);
        for i in 0..96 {
            assert!((c[i].len() - 1.0).abs() < 1e-15);
            assert!((c[i].dot(c[(i + 1) % 96]) - step).abs() < 1e-14, "{i}");
        }
        assert_eq!(bisect(V2::new(1.0, 0.0), V2::new(-1.0, 0.0)), V2::new(-0.0, 1.0));
    }

    #[test]
    fn detents_hold_level_wider_than_the_steps() {
        let near = |deg: i32| detent(degree(deg));
        assert_eq!(near(7), V2::new(1.0, 0.0), "7° holds level");
        assert_eq!(near(44), directions_15()[3], "44° settles on 45°");
        assert_eq!(near(40), degree(40), "40° is free");
        assert_eq!(nearest_15(degree(52)), directions_15()[3]);
        assert_eq!(nearest_15(degree(97)), directions_15()[6], "97° holds plumb");
    }
}
