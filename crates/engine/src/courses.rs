//! Which edges of a solid are pieces of one drawn curve. Arcs stand for an ellipse and for a smooth curve, so its rim is many
//! edges: a hand is to find one curve there, with no corner where two arcs meet and no centre of an arc that nobody drew.

use crate::solids::Face;
use ludwig_geometry::DVec3;
use ludwig_geometry::kernel::{CurveKind, EdgeInfo};

/// Ends and centres this near are one, mm.
const SAME: f64 = 1e-6;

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
    let candidates: Vec<_> = between.iter().enumerate().filter_map(|(i, on)| Some((i, parted(*on)?))).collect();
    let mut first: Vec<usize> = (0..edges.len()).collect();
    for (at, (i, on)) in candidates.iter().enumerate() {
        for (j, _) in candidates[at + 1..].iter().filter(|(j, other)| on == other && meet(&edges[*i], &edges[*j])) {
            let (a, b) = (first[*i].min(first[*j]), first[*i].max(first[*j]));
            candidates.iter().for_each(|(k, _)| first[*k] = if first[*k] == b { a } else { first[*k] });
        }
    }
    let alone = |i: usize| {
        candidates.iter().filter(|(k, _)| first[*k] == first[i]).all(|(k, _)| one_round(&edges[i], &edges[*k]))
    };
    (0..edges.len()).map(|i| (!alone(i)).then_some(first[i])).collect()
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

fn meet(a: &EdgeInfo, b: &EdgeInfo) -> bool {
    [a.start, a.end].iter().any(|p| near(*p, b.start) || near(*p, b.end))
}

/// Whether both go round one centre, as the pieces of a circle do.
fn one_round(a: &EdgeInfo, b: &EdgeInfo) -> bool {
    match (&a.kind, &b.kind) {
        (CurveKind::Circle { center: c, .. }, CurveKind::Circle { center: d, .. }) => near(*c, *d),
        (a, b) => a == b,
    }
}
