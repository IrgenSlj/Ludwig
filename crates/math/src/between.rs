//! The flat faces between two outlines that lie level, one over the other, and turn one way all round: the outside of the least body that
//! holds both. A side beside one of the other outline makes a face with it; any other goes to the corner that the other turns there. So
//! no face is twisted, however many corners the two have.

use crate::tol::Tol;
use crate::vec::{Point2, Vec2};

/// One face between: from where to where it goes along each outline, by the numbers of their corners, both counter-clockwise. Along
/// one of the two it may stay at a corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facet {
    pub foot: [usize; 2],
    pub top: [usize; 2],
}

/// The number of the side between two corners next to each other in an outline of `n`, whichever way it is gone; `None` where one stays.
pub fn side([a, b]: [usize; 2], n: usize) -> Option<usize> {
    if a == b { None } else { Some(if (a + 1) % n == b { a } else { b }) }
}

/// An outline gone counter-clockwise: the numbers of its corners in that order, and the way from each to the next.
struct Round {
    order: Vec<usize>,
    ways: Vec<Vec2>,
}

/// `None` when a corner of it is inward or straight, or it goes round more than once.
fn round(all: &[Point2], tol: Tol) -> Option<Round> {
    let n = all.len();
    let next = |i: usize| all[(i + 1) % n] - all[i];
    let ccw = (1..n).map(|i| (all[i] - all[0]).cross(next(i))).sum::<f64>() > 0.0;
    let order: Vec<usize> = if ccw { (0..n).collect() } else { (0..n).rev().collect() };
    let ways: Vec<Vec2> = (0..n).map(|k| all[order[(k + 1) % n]] - all[order[k]]).collect();
    let after = |k: usize| ways[(k + 1) % n];
    let left = (0..n).all(|k| ways[k].cross(after(k)) > tol.mm() * ways[k].length());
    let up = |v: Vec2| v.y > 0.0 || (v.y == 0.0 && v.x > 0.0);
    let once = (0..n).filter(|k| !up(ways[*k]) && up(after(*k))).count() == 1;
    (n > 2 && left && once).then_some(Round { order, ways })
}

/// The faces, once round, from the first corner of the foot. `None` when a corner of either outline is inward or straight.
pub fn facets(foot: &[Point2], top: &[Point2], tol: Tol) -> Option<Vec<Facet>> {
    let (low, high) = (round(foot, tol)?, round(top, tol)?);
    let (n, m) = (low.ways.len(), high.ways.len());
    let beside = |a: Vec2, b: Vec2| a.cross(b).abs() <= tol.mm() * a.length().max(b.length()) && a.dot(b) > 0.0;
    // Where the top turns past the way of the foot's first side, or runs beside it.
    let first = low.ways[0];
    let start = (0..m).find(|j| beside(first, high.ways[*j])).or_else(|| {
        (0..m).find(|j| first.cross(high.ways[(*j + m - 1) % m]) <= 0.0 && first.cross(high.ways[*j]) > 0.0)
    })?;
    let (mut i, mut j, mut all) = (0, 0, Vec::with_capacity(n + m));
    while i < n || j < m {
        let (a, b) = (low.ways[i % n], high.ways[(start + j) % m]);
        let both = i < n && j < m && beside(a, b);
        let (along, over) = if both {
            (1, 1)
        } else if j == m || (i < n && a.cross(b) > 0.0) {
            (1, 0)
        } else {
            (0, 1)
        };
        let (from, to) = (|k: usize| low.order[k % n], |k: usize| high.order[(start + k) % m]);
        all.push(Facet { foot: [from(i), from(i + along)], top: [to(j), to(j + over)] });
        (i, j) = (i + along, j + over);
    }
    Some(all)
}
