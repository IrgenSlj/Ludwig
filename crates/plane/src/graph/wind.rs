//! Winding over the faces, and the outline of a set of them.

use super::Graph;
use crate::curve::Curve;

/// No face: outside, or a wire's side.
const NONE: usize = usize::MAX;

impl Graph {
    /// How often the closed chains in `curves`, the graph's own input, run round each face, counter-clockwise positive.
    ///
    /// It is 0 outside. Crossing an edge to its left adds the curves that run along it and takes away those that run
    /// against it, so chains that overlap in opposite directions cancel.
    pub fn windings(&self, curves: &[Curve]) -> Vec<i32> {
        self.windings_of(curves, |_| true)
    }

    /// The same for some of the curves alone, themselves closed chains.
    pub fn windings_of(&self, curves: &[Curve], among: impl Fn(usize) -> bool) -> Vec<i32> {
        let face = self.face_of_halves();
        let outside = self.faces.len();
        let place = |f: usize| if f == NONE { outside } else { f };
        let mut across = vec![Vec::new(); outside + 1];
        for (i, e) in self.edges.iter().enumerate() {
            let (left, right) = (place(face[2 * i]), place(face[2 * i + 1]));
            if left != right {
                let (mid, along) = (e.curve.at(0.5), e.curve.tangent(0.5));
                let with = |&s: &usize| {
                    let (t, _) = curves[s].nearest(mid).expect("an edge lies on its sources, off their centres");
                    if curves[s].tangent(t).dot(along) > 0.0 { 1 } else { -1 }
                };
                let count: i32 = e.sources.iter().filter(|s| among(**s)).map(with).sum();
                across[right].push((left, count));
                across[left].push((right, -count));
            }
        }
        let mut winding = vec![None; outside + 1];
        winding[outside] = Some(0);
        let mut next = vec![outside];
        while let Some(f) = next.pop() {
            let here = winding[f].expect("a face is reached with its winding");
            for &(g, count) in &across[f] {
                match winding[g] {
                    None => {
                        winding[g] = Some(here + count);
                        next.push(g);
                    }
                    Some(there) => debug_assert_eq!(there, here + count, "the curves are closed chains"),
                }
            }
        }
        winding[..outside].iter().map(|w| w.expect("every face is reached from outside")).collect()
    }

    /// The outline of the faces `keep` names, taken together: cycles of half-edges with a kept face on their left and
    /// none on their right.
    pub fn outline_of(&self, keep: impl Fn(usize) -> bool) -> Vec<Vec<usize>> {
        let face = self.face_of_halves();
        let mut next = vec![NONE; face.len()];
        for cycle in self.rims() {
            for (k, &h) in cycle.iter().enumerate() {
                next[h] = cycle[(k + 1) % cycle.len()];
            }
        }
        let kept: Vec<bool> = face.iter().map(|&f| f != NONE && keep(f)).collect();
        let on = |h: usize| kept[h] && !kept[h ^ 1];
        let mut seen = vec![false; face.len()];
        let mut out = Vec::new();
        for start in 0..face.len() {
            if seen[start] || !on(start) {
                continue;
            }
            let mut cycle = Vec::new();
            let mut h = start;
            while !seen[h] {
                seen[h] = true;
                cycle.push(h);
                h = next[h];
                while !on(h) {
                    // An edge between two kept faces: go on round its end, in the face beyond it.
                    h = next[h ^ 1];
                }
            }
            out.push(cycle);
        }
        out
    }

    fn rims(&self) -> impl Iterator<Item = &Vec<usize>> {
        self.faces.iter().flat_map(|f| std::iter::once(&f.boundary).chain(&f.holes))
    }

    /// The face on each half-edge's left, wires aside.
    fn face_of_halves(&self) -> Vec<usize> {
        let mut face = vec![NONE; 2 * self.edges.len()];
        for (i, f) in self.faces.iter().enumerate() {
            for &h in std::iter::once(&f.boundary).chain(&f.holes).flatten() {
                face[h] = i;
            }
        }
        face
    }
}
