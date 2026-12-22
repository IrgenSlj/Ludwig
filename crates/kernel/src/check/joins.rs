//! Incidence: faces join in edges and edges in vertices, without a look at where anything lies.

use super::settled;
use crate::body::{Arc, Body, Coedge, Face};
use crate::draft::{Draft, Step};
use crate::fault::Fault;
use ludwig_math::curve::Arc3;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::in_model_space;

/// The draft's lists make sense by themselves.
pub(super) fn lists(draft: &Draft) -> Vec<Fault> {
    let mut faults = vec![];
    if draft.faces.is_empty() {
        faults.push(Fault::Empty);
    }
    let n = draft.vertices.len();
    let mut used = vec![false; draft.arcs.len()];
    let mut last_face = vec![None; n];
    for (face, f) in draft.faces.iter().enumerate() {
        if f.loops.is_empty() {
            faults.push(Fault::Loop { face, ring: 0 });
        }
        for (ring, l) in f.loops.iter().enumerate() {
            // Two edges go round when they are not the same edge.
            let known = l.iter().all(|s| s.from < n && s.arc.is_none_or(|a| a < used.len()));
            if l.len() < 2 || l.len() == 2 && l[0].arc == l[1].arc || !known {
                faults.push(Fault::Loop { face, ring });
            }
            l.iter().filter_map(|s| s.arc.filter(|a| *a < draft.arcs.len())).for_each(|a| used[a] = true);
            for vertex in l.iter().map(|s| s.from).filter(|v| *v < n) {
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
    let ends = |a: usize| draft.arcs[a].ends.iter().all(|v| *v < n);
    faults.extend((0..used.len()).filter(|a| !used[*a] || !ends(*a)).map(|arc| Fault::Arc { arc }));
    faults
}

/// The arcs between their vertices, their radius from the first. Needs [`lists`].
fn arcs(draft: &Draft) -> Result<Vec<Arc>, Vec<Fault>> {
    let (mut arcs, mut faults) = (vec![], vec![]);
    for (arc, a) in draft.arcs.iter().enumerate() {
        let [from, to] = a.ends.map(|v| draft.vertices[v]);
        // Its far end on it, both ends level with its centre.
        let on = |c: &Arc3| {
            [from, to].iter().all(|v| c.distance(v.at) <= v.tol.mm()) && in_model_space(c.circle.frame.origin)
        };
        match Arc3::between(a.center, a.axis, from.at, to.at).filter(on) {
            Some(curve) => arcs.push(Arc { curve, ends: a.ends }),
            None => faults.push(Fault::Arc { arc }),
        }
    }
    settled(faults)?;
    Ok(arcs)
}

/// Pairs the two uses of every edge. Needs [`lists`].
pub(super) fn link(draft: Draft) -> Result<Body, Vec<Fault>> {
    let arcs = arcs(&draft)?;
    let mut coedges: Vec<Coedge> = vec![];
    let mut faces = vec![];
    for (face, f) in draft.faces.into_iter().enumerate() {
        let mut loops = vec![];
        for l in &f.loops {
            let first = coedges.len();
            let end = first + l.len();
            coedges.extend(l.iter().enumerate().map(|(i, &Step { from, arc })| {
                let next = if first + i + 1 == end { first } else { first + i + 1 };
                Coedge { from, next, twin: usize::MAX, face, arc }
            }));
            loops.push(first..end);
        }
        faces.push(Face { surface: f.surface, loops, shell: 0 });
    }
    // Uses of one edge come together: by its vertices, lower first, and its arc.
    let ends = |c: usize| {
        let (a, b) = (coedges[c].from, coedges[coedges[c].next].from);
        [a.min(b), a.max(b)]
    };
    let key = |c: usize| (ends(c), coedges[c].arc);
    let mut by_edge: Vec<usize> = (0..coedges.len()).collect();
    sort_by(&mut by_edge, |a, b| key(*a).cmp(&key(*b)));
    let (mut faults, mut twins) = (vec![], vec![]);
    for uses in by_edge.chunk_by(|a, b| key(*a) == key(*b)) {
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
    // An arc named by an edge between other vertices.
    let stray = |c: &Coedge| {
        c.arc.filter(|a| !arcs[*a].ends.contains(&c.from) || !arcs[*a].ends.contains(&coedges[c.next].from))
    };
    faults.extend(coedges.iter().filter_map(stray).map(|arc| Fault::Arc { arc }));
    settled(faults)?;
    for (c, d) in twins {
        (coedges[c].twin, coedges[d].twin) = (d, c);
    }
    Ok(Body { vertices: draft.vertices, arcs, coedges, faces, shells: 0 })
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
