//! A ball's face of any outline as triangles. It is laid flat by a projection from the far side of the ball, which keeps circles
//! circles and has no pole, and cut up there by its outline. Then inner edges that are too long are halved, all at once, until none
//! is, and an edge between two triangles is changed for the other one where that makes them fuller: where the next corner lies
//! within the circle through a triangle's three, in the flat as on the ball. The halves are taken in the flat too, where a
//! straight line between two corners never leaves the triangles beside it.

use super::{Facets, Rings};
use crate::draft::Turned;
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};

/// No triangle on that side.
const NONE: usize = usize::MAX;

/// A face with so many triangles is drawn as it is: `eased` keeps a body far below.
const MANY: usize = 4 * super::MOST;

/// A face laid flat: its triangles run left there.
struct Flat {
    points: Vec<Point2>,
    /// The same on the ball of radius one.
    round: Vec<Vec3>,
    triangles: Vec<[usize; 3]>,
    /// Of each triangle, the one across each of its sides; none along the outline.
    beside: Vec<[usize; 3]>,
    /// Seen from where the flat lies as drawn: along, up it, and out of the ball.
    axes: [Vec3; 3],
    /// 1 where the flat is seen from outside the ball, -1 from inside.
    out: f64,
}

impl Flat {
    /// The place on the ball over one in the flat.
    fn over(&self, p: Point2) -> Vec3 {
        let (far, [x, y, up]) = (p.x * p.x + p.y * p.y, self.axes);
        (x * (2.0 * p.x) + y * (2.0 * p.y) + up * (1.0 - far)) * (1.0 / (1.0 + far))
    }

    /// Finds the triangle across each side anew.
    fn join(&mut self) {
        self.beside = vec![[NONE; 3]; self.triangles.len()];
        // Of each corner, the sides that end there and at a later one, as a chain through `after`.
        let (mut last, mut after) = (vec![NONE; self.points.len()], vec![NONE; 3 * self.triangles.len()]);
        for i in 0..self.triangles.len() {
            for k in 0..3 {
                let ends = |side: usize| {
                    let t = self.triangles[side / 3];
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
                    (self.beside[i][k], self.beside[side / 3][side % 3]) = (side / 3, i);
                }
            }
        }
    }

    /// From a side of a triangle, its three sides' corners and what lies across them.
    fn from(&self, i: usize, k: usize) -> ([usize; 3], [usize; 3]) {
        let turned = |all: &[usize; 3]| [all[k], all[(k + 1) % 3], all[(k + 2) % 3]];
        (turned(&self.triangles[i]), turned(&self.beside[i]))
    }

    /// The triangle across a side, and which side of that one it is.
    fn across(&self, i: usize, k: usize) -> Option<(usize, usize)> {
        let j = self.beside[i][k];
        Some((j, self.beside.get(j)?.iter().position(|n| *n == i)?))
    }

    /// Tells a triangle that another one than before lies across one of its sides.
    fn told(&mut self, of: usize, was: usize, now: usize) {
        if let Some(side) = self.beside.get_mut(of).and_then(|b| b.iter_mut().find(|n| **n == was)) {
            *side = now;
        }
    }

    /// Changes sides between two triangles, of these and those that come to lie beside them, until no corner beyond one lies in the
    /// circle through a triangle's three.
    fn fuller(&mut self, mut open: Vec<(usize, usize)>) {
        // Each change makes the triangles fuller, so they end; as many as this no face needs.
        for _ in 0..200 * self.triangles.len() {
            let Some((i, k)) = open.pop() else { return };
            let Some((j, m)) = self.across(i, k) else { continue };
            let (([a, b, c], [_, bc, ca]), ([.., d], [_, ad, db])) = (self.from(i, k), self.from(j, m));
            // On the ball that corner lies beyond the triangle's plane.
            let at = |i: usize| self.round[i];
            let n = (at(b) - at(a)).cross(at(c) - at(a)) * self.out;
            let left = |t: [usize; 3]| {
                let [a, b, c] = t.map(|i| self.points[i]);
                (b - a).cross(c - a) > 0.0
            };
            if (at(d) - at(a)).dot(n) <= 1e-12 * n.length() || !left([a, d, c]) || !left([d, b, c]) {
                continue;
            }
            (self.triangles[i], self.triangles[j]) = ([a, d, c], [d, b, c]);
            (self.beside[i], self.beside[j]) = ([ad, j, ca], [db, bc, i]);
            self.told(ad, j, i);
            self.told(bc, i, j);
            open.extend([(i, 0), (i, 2), (j, 0), (j, 1)]);
        }
    }

    /// A triangle's longest side and how long that is; of two as long always the same.
    fn longest(&self, i: usize) -> (usize, (f64, usize, usize)) {
        let t = self.triangles[i];
        let long = |k: usize| {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            ((self.round[a] - self.round[b]).length_squared(), a.min(b), a.max(b))
        };
        let more = |a: (f64, usize, usize), b: (f64, usize, usize)| {
            a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2))
        };
        (0..3).map(|k| (k, long(k))).max_by(|a, b| more(a.1, b.1)).expect("a triangle has sides")
    }

    /// Halves the side between two triangles.
    fn halve(&mut self, (i, k): (usize, usize), (j, m): (usize, usize)) {
        let (([a, b, c], [_, bc, ca]), ([.., d], [_, ad, db])) = (self.from(i, k), self.from(j, m));
        let (p, u, v) = (self.points.len(), self.triangles.len(), self.triangles.len() + 1);
        // In the flat it stays within the two, wherever the outline runs.
        let middle = self.points[a].midpoint(self.points[b]);
        self.round.push(self.over(middle));
        self.points.push(middle);
        (self.triangles[i], self.triangles[j]) = ([a, p, c], [b, p, d]);
        self.triangles.extend([[p, b, c], [p, a, d]]);
        (self.beside[i], self.beside[j]) = ([v, u, ca], [u, v, db]);
        self.beside.extend([[j, bc, i], [i, ad, j]]);
        self.told(bc, i, u);
        self.told(ad, j, v);
        self.fuller(vec![(i, 2), (u, 1), (j, 2), (v, 1)]);
    }

    /// Halves inner sides until none is longer than `most` on the ball. Each time it goes on from a triangle over its longest side
    /// until one is the longest of both beside it, so that no side is halved close to a longer one, and the corners lie evenly.
    fn halved(&mut self, most: f64) {
        let mut i = 0;
        // A change may leave a triangle that was done with a long side again.
        let mut again = false;
        while i < self.triangles.len() {
            let (mut at, mut side) = (i, self.longest(i));
            while side.1.0 > most * most && self.triangles.len() < MANY {
                let Some((j, m)) = self.across(at, side.0) else { break };
                let next = self.longest(j);
                if next.0 == m {
                    self.halve((at, side.0), (j, m));
                    again = true;
                    (at, side) = (i, self.longest(i));
                } else {
                    (at, side) = (j, next);
                }
            }
            i += 1;
            if i == self.triangles.len() && again {
                (i, again) = (0, false);
            }
        }
    }
}

/// The face within these loops, no edge of a triangle inside it longer than `most` for a radius of one.
pub(super) fn trimmed(t: &Turned, loops: &[Vec<Point3>], most: f64) -> Option<Facets> {
    let (middle, radius) = t.ball()?;
    let out = if t.meridian.ccw() { 1.0 } else { -1.0 };
    let round: Vec<Vec3> = loops.iter().flatten().map(|p| (*p - middle) * (1.0 / radius)).collect();
    let (mut first, mut looks) = (0, Vec3::ZERO);
    for l in loops {
        for i in 0..l.len() {
            looks += round[first + i].cross(round[first + (i + 1) % l.len()]);
        }
        first += l.len();
    }
    // The way out of the ball at the face's middle; a loop runs the other way round where the solid lies outside.
    let up = Dir3::new(looks * out)?;
    let x = up.any_perpendicular().vec();
    let axes = [x, up.vec().cross(x) * out, up.vec()];
    let laid = |p: &Vec3| {
        let by = 1.0 / (1.0 + p.dot(axes[2]));
        Point2::new(p.dot(axes[0]) * by, p.dot(axes[1]) * by)
    };
    let points: Vec<Point2> = round.iter().map(laid).collect();
    let mut rest = &points[..];
    let mut flat = vec![];
    for l in loops {
        let (own, more) = rest.split_at(l.len());
        flat.push(own.to_vec());
        rest = more;
    }
    let triangles = Rings::joined(&flat)?.split()?;
    let mut now = Flat { points, round, triangles, beside: vec![], axes, out };
    now.join();
    now.fuller((0..now.triangles.len()).flat_map(|i| [0, 1, 2].map(|k| (i, k))).collect());
    now.halved(most);
    let looks = |t: &[usize; 3]| {
        let [a, b, c] = t.map(|i| now.round[i]);
        (b - a).cross(c - a).dot(a + b + c) * out > 0.0
    };
    if !now.triangles.iter().all(looks) {
        return None;
    }
    let normals = now.round.iter().map(|p| Dir3::new(*p * out)).collect::<Option<_>>()?;
    let inner = now.round[first..].iter().map(|p| middle + *p * radius);
    Some(Facets { points: loops.iter().flatten().copied().chain(inner).collect(), normals, triangles: now.triangles })
}
