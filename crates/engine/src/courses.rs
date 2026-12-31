//! Which edges of a solid are pieces of one drawn curve. Arcs stand for an ellipse and for a smooth curve, so its rim is many
//! edges: a hand is to find one curve there, with no corner where two arcs meet and no centre of an arc that nobody drew.

use crate::solids::Face;
use ludwig_geometry::DVec3;
use ludwig_geometry::kernel::{CurveKind, EdgeInfo};
use ludwig_math::sorted::sort_by;

/// Ends and centres this near are one, mm.
const SAME: f64 = 1e-6;

/// A way, one long, that no line of a drawing is likely to be square to.
const ASLANT: DVec3 = DVec3::new(0.48, 0.6, 0.64);

/// For each face, the first and the number of those in a row that have its one name.
pub(crate) fn sides(faces: &[Vec<Face>]) -> Vec<(usize, usize)> {
    let mut out = Vec::with_capacity(faces.len());
    for same in faces.chunk_by(|a, b| a.len() == 1 && a == b) {
        out.extend(std::iter::repeat_n((out.len(), same.len()), same.len()));
    }
    out
}

/// For each edge, the first of those it stands for a curve with; none where it is a curve by itself. `between` has the faces
/// on both sides of each, and `sides` is of [`sides`].
pub(crate) fn courses(edges: &[EdgeInfo], between: &[[u32; 2]], sides: &[(usize, usize)]) -> Vec<Option<usize>> {
    let of = |f: u32| sides.get(f as usize).copied().unwrap_or((usize::MAX, 0));
    // A round side is made in halves, so two pieces tell nothing.
    let parted = |[a, b]: [u32; 2]| (of(a).1 > 2 || of(b).1 > 2).then(|| [of(a).0.min(of(b).0), of(a).0.max(of(b).0)]);
    // Both ends of each candidate, those between one pair of sides together, in the order they lie along a line that no figure is square
    // to: what meets lies side by side there. A curve made very large comes in more pieces than each can be asked about each.
    let candidates = between.iter().enumerate().filter_map(|(i, on)| Some((i, parted(*on)?)));
    let along = |p: [f64; 3]| DVec3::from_array(p).dot(ASLANT);
    let mut ends: Vec<_> =
        candidates.flat_map(|(i, on)| [edges[i].start, edges[i].end].map(|p| (on, along(p), p, i))).collect();
    sort_by(&mut ends, |a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut first: Vec<usize> = (0..edges.len()).collect();
    for (at, &(on, here, p, i)) in ends.iter().enumerate() {
        let beside = ends[at + 1..].iter().take_while(|next| next.0 == on && next.1 - here <= 2.0 * SAME);
        for &(.., j) in beside.filter(|next| near(p, next.2)) {
            let (a, b) = (root(&mut first, i), root(&mut first, j));
            first[a.max(b)] = a.min(b);
        }
    }
    (0..edges.len()).for_each(|i| first[i] = root(&mut first, i));
    // The curves that the pieces of each course are of, each told once where it goes on.
    let mut of = vec![Vec::<&EdgeInfo>::new(); edges.len()];
    for (edge, &first) in edges.iter().zip(&first) {
        if of[first].last().is_none_or(|last| last.kind != edge.kind) {
            of[first].push(edge);
        }
    }
    let alone = |i: usize| of[first[i]].iter().all(|piece| one_round(&edges[i], piece));
    (0..edges.len()).map(|i| (!alone(i)).then_some(first[i])).collect()
}

/// The first of those that `i` was joined to. The way there is made shorter for the next.
fn root(first: &mut [usize], mut i: usize) -> usize {
    while first[i] != i {
        first[i] = first[first[i]];
        i = first[i];
    }
    i
}

/// The course of the edge at `i`, end to end: each edge in turn, and whether it is gone along backwards.
pub(crate) fn chain(edges: &[EdgeInfo], courses: &[Option<usize>], i: usize) -> Vec<(usize, bool)> {
    let mut left: Vec<usize> = match courses[i] {
        Some(of) => (0..edges.len()).filter(|k| *k != i && courses[*k] == Some(of)).collect(),
        None => Vec::new(),
    };
    let mut out = std::collections::VecDeque::from([(i, false)]);
    let (mut from, mut to) = (edges[i].start, edges[i].end);
    let mut goes_on = |at: &mut [f64; 3]| {
        let k = left.iter().position(|k| near(edges[*k].start, *at) || near(edges[*k].end, *at))?;
        let k = left.swap_remove(k);
        let along = near(edges[k].start, *at);
        *at = if along { edges[k].end } else { edges[k].start };
        Some((k, along))
    };
    while let Some((k, along)) = goes_on(&mut to) {
        out.push_back((k, !along));
    }
    while let Some((k, along)) = goes_on(&mut from) {
        out.push_front((k, along));
    }
    out.into()
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    DVec3::from_array(a).distance(DVec3::from_array(b)) < SAME
}

/// Whether both go round one centre, as the pieces of a circle do.
fn one_round(a: &EdgeInfo, b: &EdgeInfo) -> bool {
    match (&a.kind, &b.kind) {
        (CurveKind::Circle { center: c, .. }, CurveKind::Circle { center: d, .. }) => near(*c, *d),
        (a, b) => a == b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a course is, each edge asked about each.
    fn plainly(edges: &[EdgeInfo], between: &[[u32; 2]], sides: &[(usize, usize)]) -> Vec<Option<usize>> {
        let of = |f: u32| sides.get(f as usize).copied().unwrap_or((usize::MAX, 0));
        let parted =
            |[a, b]: [u32; 2]| (of(a).1 > 2 || of(b).1 > 2).then(|| [of(a).0.min(of(b).0), of(a).0.max(of(b).0)]);
        let on: Vec<_> = between.iter().map(|on| parted(*on)).collect();
        let mut first: Vec<usize> = (0..edges.len()).collect();
        let pairs = (0..edges.len()).flat_map(|i| (i + 1..edges.len()).map(move |j| (i, j)));
        for (i, j) in pairs.filter(|&(i, j)| on[i].is_some() && on[i] == on[j] && meet(&edges[i], &edges[j])) {
            let (a, b) = (first[i].min(first[j]), first[i].max(first[j]));
            first.iter_mut().filter(|f| **f == b).for_each(|f| *f = a);
        }
        let alone =
            |i: usize| (0..edges.len()).filter(|&k| first[k] == first[i]).all(|k| one_round(&edges[i], &edges[k]));
        (0..edges.len()).map(|i| (!alone(i)).then_some(first[i])).collect()
    }

    fn meet(a: &EdgeInfo, b: &EdgeInfo) -> bool {
        [a.start, a.end].iter().any(|p| near(*p, b.start) || near(*p, b.end))
    }

    fn arc(start: [f64; 3], end: [f64; 3], center: [f64; 3]) -> EdgeInfo {
        EdgeInfo { kind: CurveKind::Circle { center, radius: 1.0 }, start, mid: start, end, length: 1.0 }
    }

    /// Edges between the corners of a coarse grid, so that many meet, in rows of faces of one to four pieces.
    #[test]
    fn courses_are_those_that_asking_each_about_each_finds() {
        let mut joined = 0;
        for round in 0..200_u32 {
            let mut state = round.wrapping_mul(2_654_435_761) | 1;
            let mut below = |n: u32| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 16) % n
            };
            let mut sides = Vec::new();
            while sides.len() < 14 {
                let (from, many) = (sides.len(), 1 + below(4) as usize);
                sides.extend(std::iter::repeat_n((from, many), many));
            }
            let mut corner = || [0, 0, 0].map(|_: u8| f64::from(below(3)) * 50.0);
            let edges: Vec<_> = (0..40).map(|_| arc(corner(), corner(), [corner()[0], 0.0, 0.0])).collect();
            let between: Vec<_> = edges.iter().map(|_| [below(14), below(15)]).collect();
            let found = courses(&edges, &between, &sides);
            assert_eq!(found, plainly(&edges, &between, &sides), "round {round}");
            joined += found.iter().flatten().count();
        }
        assert!(joined > 1000, "{joined}");
    }

    /// The rim of a smooth curve scaled by 2100 came in so many pieces that each asked about each took over 15 s (a night's find).
    #[test]
    fn a_rim_of_very_many_pieces_is_one_course() {
        const N: u32 = 100_000;
        let at = |k: u32| {
            let turn = f64::from(k % N) / f64::from(N) * core::f64::consts::TAU;
            [3e6 * turn.cos(), 1e6 * turn.sin(), 0.0]
        };
        let edges: Vec<_> = (0..N).map(|k| arc(at(k), at(k + 1), [f64::from(k), 0.0, 0.0])).collect();
        let between: Vec<_> = (0..N).map(|k| [k, N]).collect();
        let sides: Vec<_> = (0..N).map(|_| (0, N as usize)).chain([(N as usize, 1)]).collect();
        assert!(courses(&edges, &between, &sides).iter().all(|of| *of == Some(0)));
    }
}
