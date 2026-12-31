//! Triangles that know what lies across each of their sides, so that a side between two can be changed for the other one.

/// No triangle on that side.
const NONE: usize = usize::MAX;

pub(super) struct Net {
    pub triangles: Vec<[usize; 3]>,
    /// Of each triangle, the one across each of its sides; none along the outline.
    pub beside: Vec<[usize; 3]>,
}

impl Net {
    pub fn new(triangles: Vec<[usize; 3]>) -> Net {
        let mut net = Net { beside: vec![[NONE; 3]; triangles.len()], triangles };
        let points = net.triangles.iter().flatten().max().map_or(0, |last| last + 1);
        // Of each corner, the sides that end there and at a later one, as a chain through `after`.
        let (mut last, mut after) = (vec![NONE; points], vec![NONE; 3 * net.triangles.len()]);
        for i in 0..net.triangles.len() {
            for k in 0..3 {
                let ends = |side: usize| {
                    let t = net.triangles[side / 3];
                    let (a, b) = (t[side % 3], t[(side % 3 + 1) % 3]);
                    (a.min(b), a.max(b))
                };
                let (low, high) = ends(3 * i + k);
                let mut side = last[low];
                while side != NONE && ends(side).1 != high {
                    side = after[side];
                }
                if side == NONE {
                    (after[3 * i + k], last[low]) = (last[low], 3 * i + k);
                } else {
                    (net.beside[i][k], net.beside[side / 3][side % 3]) = (side / 3, i);
                }
            }
        }
        net
    }

    /// From a side of a triangle, its three sides' corners and what lies across them.
    pub fn from(&self, i: usize, k: usize) -> ([usize; 3], [usize; 3]) {
        let turned = |all: &[usize; 3]| [all[k], all[(k + 1) % 3], all[(k + 2) % 3]];
        (turned(&self.triangles[i]), turned(&self.beside[i]))
    }

    /// The triangle across a side, and which side of that one it is.
    pub fn across(&self, i: usize, k: usize) -> Option<(usize, usize)> {
        let j = self.beside[i][k];
        Some((j, self.beside.get(j)?.iter().position(|n| *n == i)?))
    }

    /// Tells a triangle that another one than before lies across one of its sides.
    pub fn told(&mut self, of: usize, was: usize, now: usize) {
        if let Some(side) = self.beside.get_mut(of).and_then(|b| b.iter_mut().find(|n| **n == was)) {
            *side = now;
        }
    }

    /// Every side of every triangle.
    pub fn sides(&self) -> Vec<(usize, usize)> {
        (0..self.triangles.len()).flat_map(|i| [0, 1, 2].map(|k| (i, k))).collect()
    }

    /// Changes sides between two triangles, of these and those that come to lie beside them, as long as `better` says so of the side
    /// from the first to the second corner: the third corner lies on its left and the fourth on its right.
    pub fn change(&mut self, mut open: Vec<(usize, usize)>, better: impl Fn([usize; 4]) -> bool) {
        // Each change makes the triangles better, so they end; as many as this no face needs.
        for _ in 0..200 * self.triangles.len() {
            let Some((i, k)) = open.pop() else { return };
            let Some((j, m)) = self.across(i, k) else { continue };
            let (([a, b, c], [_, bc, ca]), ([.., d], [_, ad, db])) = (self.from(i, k), self.from(j, m));
            if !better([a, b, c, d]) {
                continue;
            }
            (self.triangles[i], self.triangles[j]) = ([a, d, c], [d, b, c]);
            (self.beside[i], self.beside[j]) = ([ad, j, ca], [db, bc, i]);
            self.told(ad, j, i);
            self.told(bc, i, j);
            open.extend([(i, 0), (i, 2), (j, 0), (j, 1)]);
        }
    }
}
