//! Incidence: faces join in edges and edges in vertices, without a look at where anything lies.

use super::settled;
use crate::body::{Body, Coedge, Face};
use crate::draft::Draft;
use crate::fault::Fault;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::in_model_space;

/// The draft's lists make sense by themselves.
pub(super) fn lists(draft: &Draft) -> Vec<Fault> {
    let mut faults = vec![];
    if draft.faces.is_empty() {
        faults.push(Fault::Empty);
    }
    let n = draft.vertices.len();
    let mut last_face = vec![None; n];
    for (face, f) in draft.faces.iter().enumerate() {
        if f.loops.is_empty() {
            faults.push(Fault::Loop { face, ring: 0 });
        }
        for (ring, l) in f.loops.iter().enumerate() {
            if l.len() < 3 || l.iter().any(|v| *v >= n) {
                faults.push(Fault::Loop { face, ring });
            }
            for &vertex in l.iter().filter(|v| **v < n) {
                if last_face[vertex] == Some(face) {
                    faults.push(Fault::Twice { face, vertex });
                }
                last_face[vertex] = Some(face);
            }
        }
    }
    for (vertex, v) in draft.vertices.iter().enumerate() {
        if !in_model_space(v.at) {
            faults.push(Fault::Outside { vertex });
        }
        if last_face[vertex].is_none() {
            faults.push(Fault::Unused { vertex });
        }
    }
    faults
}

/// Pairs the two uses of every edge. Needs [`lists`].
pub(super) fn link(draft: Draft) -> Result<Body, Vec<Fault>> {
    let mut coedges: Vec<Coedge> = vec![];
    let mut faces = vec![];
    for (face, f) in draft.faces.into_iter().enumerate() {
        let mut loops = vec![];
        for l in &f.loops {
            let first = coedges.len();
            let end = first + l.len();
            coedges.extend(l.iter().enumerate().map(|(i, &from)| {
                let next = if first + i + 1 == end { first } else { first + i + 1 };
                Coedge { from, next, twin: usize::MAX, face }
            }));
            loops.push(first..end);
        }
        faces.push(Face { plane: f.plane, loops, shell: 0 });
    }
    // Uses of one edge come together: by its vertices, lower first.
    let ends = |c: usize| {
        let (a, b) = (coedges[c].from, coedges[coedges[c].next].from);
        [a.min(b), a.max(b)]
    };
    let mut by_edge: Vec<usize> = (0..coedges.len()).collect();
    sort_by(&mut by_edge, |a, b| ends(*a).cmp(&ends(*b)));
    let (mut faults, mut twins) = (vec![], vec![]);
    for uses in by_edge.chunk_by(|a, b| ends(*a) == ends(*b)) {
        let edge = ends(uses[0]);
        match *uses {
            [c] => faults.push(Fault::Open { edge, face: coedges[c].face }),
            [c, d] if coedges[c].from == coedges[d].from => {
                faults.push(Fault::SameWay { edge, faces: [coedges[c].face, coedges[d].face] });
            }
            [c, d] => twins.push((c, d)),
            _ => faults.push(Fault::Crowded { edge, faces: uses.iter().map(|c| coedges[*c].face).collect() }),
        }
    }
    settled(faults)?;
    for (c, d) in twins {
        (coedges[c].twin, coedges[d].twin) = (d, c);
    }
    Ok(Body { vertices: draft.vertices, coedges, faces, shells: 0 })
}

/// The faces round each vertex make one fan: going from face to face over the edges at the vertex meets them all.
pub(super) fn fans(body: &Body) -> Vec<Fault> {
    let mut fans = vec![0usize; body.vertices.len()];
    let mut met = vec![false; body.coedges.len()];
    for start in 0..body.coedges.len() {
        if met[start] {
            continue;
        }
        fans[body.coedges[start].from] += 1;
        let mut c = start;
        while !met[c] {
            met[c] = true;
            c = body.coedges[body.coedges[c].twin].next;
        }
    }
    (0..fans.len()).filter(|v| fans[*v] > 1).map(|vertex| Fault::Pinched { vertex, fans: fans[vertex] }).collect()
}
