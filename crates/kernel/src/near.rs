//! Distances between points and straight pieces in space.

use ludwig_math::vec::{Point3, Vec3};

/// Where along `a → b` the nearest point to `p` lies, from 0 to 1.
fn along(p: Point3, a: Point3, b: Point3) -> f64 {
    let d = b - a;
    let l2 = d.length_squared();
    if l2 > 0.0 { ((p - a).dot(d) / l2).clamp(0.0, 1.0) } else { 0.0 }
}

/// Distance from a point to a segment.
pub(crate) fn point_segment(p: Point3, [a, b]: [Point3; 2]) -> f64 {
    p.distance(a.lerp(b, along(p, a, b)))
}

/// Distance between two segments. Either they pass each other between their ends, or an end is nearest.
pub(crate) fn segment_segment(s: [Point3; 2], t: [Point3; 2]) -> f64 {
    let ends =
        point_segment(s[0], t).min(point_segment(s[1], t)).min(point_segment(t[0], s)).min(point_segment(t[1], s));
    let (u, v, w): (Vec3, Vec3, Vec3) = (s[1] - s[0], t[1] - t[0], s[0] - t[0]);
    let n = u.cross(v);
    let n2 = n.length_squared();
    if n2 == 0.0 {
        return ends;
    }
    // Where the two carriers pass each other, as fractions of each segment.
    let (i, j) = (v.cross(w).dot(n) / n2, u.cross(w).dot(n) / n2);
    if (0.0..=1.0).contains(&i) && (0.0..=1.0).contains(&j) { ends.min(w.dot(n).abs() / n.length()) } else { ends }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    #[test]
    fn segments_pass_or_an_end_is_nearest() {
        let s = [p(0.0, 0.0, 0.0), p(10.0, 0.0, 0.0)];
        assert_eq!(point_segment(p(3.0, 4.0, 0.0), s), 4.0);
        assert_eq!(point_segment(p(13.0, 4.0, 0.0), s), 5.0);
        // Crossing above the middle, passing beyond an end, side by side, and end to end in line.
        assert_eq!(segment_segment(s, [p(5.0, -5.0, 2.0), p(5.0, 5.0, 2.0)]), 2.0);
        assert_eq!(segment_segment(s, [p(13.0, 4.0, 0.0), p(13.0, 9.0, 0.0)]), 5.0);
        assert_eq!(segment_segment(s, [p(2.0, 3.0, 0.0), p(20.0, 3.0, 0.0)]), 3.0);
        assert_eq!(segment_segment(s, [p(12.0, 0.0, 0.0), p(20.0, 0.0, 0.0)]), 2.0);
    }
}
