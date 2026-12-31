//! A ball's face of any outline as triangles. It is laid flat by a projection from the far side of the ball, which keeps circles
//! circles and has no pole, and cut up there by its outline. Then inner edges that are too long are halved, all at once, until none
//! is, and an edge between two triangles is changed for the other one where that makes them fuller: where the next corner lies
//! within the circle through a triangle's three, in the flat as on the ball. The halves are taken in the flat too, where a
//! straight line between two corners never leaves the triangles beside it.

use super::net::Net;
use super::{Facets, Rings};
use crate::draft::Turned;
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};

/// A face with so many triangles is drawn as it is: `eased` keeps a body far below.
const MANY: usize = 4 * super::MOST;

/// A face laid flat: its triangles run left there.
struct Flat {
    points: Vec<Point2>,
    /// The same on the ball of radius one.
    round: Vec<Vec3>,
    net: Net,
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

    /// Changes sides between two triangles, of these and those that come to lie beside them, until no corner beyond one lies in the
    /// circle through a triangle's three.
    fn fuller(&mut self, open: Vec<(usize, usize)>) {
        let Flat { points, round, net, out, .. } = self;
        net.change(open, |[a, b, c, d]| {
            // On the ball that corner lies beyond the triangle's plane.
            let at = |i: usize| round[i];
            let n = (at(b) - at(a)).cross(at(c) - at(a)) * *out;
            let left = |t: [usize; 3]| {
                let [a, b, c] = t.map(|i| points[i]);
                (b - a).cross(c - a) > 0.0
            };
            (at(d) - at(a)).dot(n) > 1e-12 * n.length() && left([a, d, c]) && left([d, b, c])
        });
    }

    /// A triangle's longest side and how long that is; of two as long always the same.
    fn longest(&self, i: usize) -> (usize, (f64, usize, usize)) {
        let t = self.net.triangles[i];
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
        let (([a, b, c], [_, bc, ca]), ([.., d], [_, ad, db])) = (self.net.from(i, k), self.net.from(j, m));
        let (p, u, v) = (self.points.len(), self.net.triangles.len(), self.net.triangles.len() + 1);
        // In the flat it stays within the two, wherever the outline runs.
        let middle = self.points[a].midpoint(self.points[b]);
        self.round.push(self.over(middle));
        self.points.push(middle);
        (self.net.triangles[i], self.net.triangles[j]) = ([a, p, c], [b, p, d]);
        self.net.triangles.extend([[p, b, c], [p, a, d]]);
        (self.net.beside[i], self.net.beside[j]) = ([v, u, ca], [u, v, db]);
        self.net.beside.extend([[j, bc, i], [i, ad, j]]);
        self.net.told(bc, i, u);
        self.net.told(ad, j, v);
        self.fuller(vec![(i, 2), (u, 1), (j, 2), (v, 1)]);
    }

    /// Halves inner sides until none is longer than `most` on the ball. Each time it goes on from a triangle over its longest side
    /// until one is the longest of both beside it, so that no side is halved close to a longer one, and the corners lie evenly.
    fn halved(&mut self, most: f64) {
        let mut i = 0;
        // A change may leave a triangle that was done with a long side again.
        let mut again = false;
        while i < self.net.triangles.len() {
            let (mut at, mut side) = (i, self.longest(i));
            while side.1.0 > most * most && self.net.triangles.len() < MANY {
                let Some((j, m)) = self.net.across(at, side.0) else { break };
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
            if i == self.net.triangles.len() && again {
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
    let mut now = Flat { points, round, net: Net::new(triangles), axes, out };
    now.fuller(now.net.sides());
    now.halved(most);
    let looks = |t: &[usize; 3]| {
        let [a, b, c] = t.map(|i| now.round[i]);
        (b - a).cross(c - a).dot(a + b + c) * out > 0.0
    };
    if !now.net.triangles.iter().all(looks) {
        return None;
    }
    let normals = now.round.iter().map(|p| Dir3::new(*p * out)).collect::<Option<_>>()?;
    let inner = now.round[first..].iter().map(|p| middle + *p * radius);
    Some(Facets {
        points: loops.iter().flatten().copied().chain(inner).collect(),
        normals,
        triangles: now.net.triangles,
    })
}
