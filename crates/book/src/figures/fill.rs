//! An area in triangles, as 3D paints one.

use crate::Point2;

/// What lies in an odd number of these rings, in triangles. Between two heights with no corner between them it is a row of pieces, each with
/// two sides; a piece goes on up while both its sides do.
pub(super) fn filled(rings: &[Vec<Point2>]) -> Vec<[Point2; 3]> {
    let mut sides = Vec::new();
    for ring in rings {
        for (i, a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            if a.y != b.y {
                sides.push(if a.y < b.y { [*a, b] } else { [b, *a] });
            }
        }
    }
    let mut heights: Vec<f64> = sides.iter().flatten().map(|p| p.y).collect();
    ludwig_math::sorted::sort_by(&mut heights, f64::total_cmp);
    heights.dedup();
    let x = |side: usize, y: f64| {
        let [a, b] = sides[side];
        if y == b.y { b.x } else { a.x + (b.x - a.x) * ((y - a.y) / (b.y - a.y)) }
    };
    let mut out = Vec::new();
    let mut close = |[left, right]: [usize; 2], from: f64, to: f64| {
        let [a, b, c, d] =
            [(left, from), (right, from), (right, to), (left, to)].map(|(side, y)| Point2::new(x(side, y), y));
        out.extend([[a, b, c], [a, c, d]]);
    };
    // The pieces that go on, and from where.
    let mut open: Vec<([usize; 2], f64)> = Vec::new();
    for pair in heights.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let over = (0..sides.len()).filter(|&i| sides[i][0].y <= from && sides[i][1].y >= to);
        let mut met: Vec<(f64, usize)> = over.map(|i| (x(i, (from + to) / 2.0), i)).collect();
        ludwig_math::sorted::sort_by(&mut met, |a, b| a.0.total_cmp(&b.0));
        let now: Vec<[usize; 2]> = met.chunks_exact(2).map(|two| [two[0].1, two[1].1]).collect();
        open.retain(|(sides, since)| {
            let on = now.contains(sides);
            if !on {
                close(*sides, *since, from);
            }
            on
        });
        for sides in now {
            if open.iter().all(|(known, _)| *known != sides) {
                open.push((sides, from));
            }
        }
    }
    if let Some(top) = heights.last() {
        open.into_iter().for_each(|(sides, since)| close(sides, since, *top));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(points: &[[f64; 2]]) -> Vec<Point2> {
        points.iter().map(|[x, y]| Point2::new(*x, *y)).collect()
    }

    fn area(of: &[[Point2; 3]]) -> f64 {
        of.iter().map(|[a, b, c]| (*b - *a).cross(*c - *a).abs() / 2.0).sum()
    }

    #[test]
    fn a_ring_is_filled_and_one_in_it_is_a_hole() {
        let square = ring(&[[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]]);
        assert_eq!(filled(std::slice::from_ref(&square)).len(), 2, "no more triangles than it takes");
        let hole = ring(&[[1.0, 1.0], [1.0, 3.0], [3.0, 3.0], [3.0, 1.0]]);
        assert_eq!(area(&filled(&[square, hole])), 12.0);
        // An L with a slanted side.
        let bent = ring(&[[0.0, 0.0], [5.0, 0.0], [4.0, 1.0], [1.0, 1.0], [1.0, 3.0], [0.0, 3.0]]);
        assert!((area(&filled(&[bent])) - 6.5).abs() < 1e-12);
        assert!(filled(&[]).is_empty());
    }
}
