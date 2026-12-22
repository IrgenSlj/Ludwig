//! A flat face as triangles, for display. Holes are joined to the outline by bridges, then corners that hold no other
//! corner are cut off one by one (Held 2001, "FIST: fast industrial-strength triangulation of polygons").

use crate::body::Body;
use ludwig_math::predicates::{Orientation, orient2d};
use ludwig_math::sorted::sort_by;
use ludwig_math::vec::Point2;

impl Body {
    /// The triangles of one face, counter-clockwise from outside, each three of the body's vertices. Every corner of
    /// the face is a corner of a triangle, those within a straight side too, so faces meet without gaps. Empty when
    /// there is no such face.
    pub fn triangles(&self, face: usize) -> Vec<[usize; 3]> {
        let Some(f) = self.faces.get(face) else { return vec![] };
        let ids: Vec<usize> = f.loops.iter().flat_map(|l| self.ring(l)).collect();
        split(&self.flat(f).into_iter().map(|l| l.points).collect::<Vec<_>>())
            .into_iter()
            .map(|t| t.map(|i| ids[i]))
            .collect()
    }
}

/// The corners of the loops, joined in rings. A bridge doubles both its ends, so a corner may have several nodes.
struct Rings {
    at: Vec<Point2>,
    /// The number of a node's corner, counted over all loops.
    corner: Vec<usize>,
    next: Vec<usize>,
    prev: Vec<usize>,
}

fn left(a: Point2, b: Point2, c: Point2) -> bool {
    orient2d(a, b, c) == Orientation::Positive
}

impl Rings {
    fn new(loops: &[Vec<Point2>]) -> Rings {
        let at: Vec<Point2> = loops.iter().flatten().copied().collect();
        let (mut next, mut prev) = (vec![], vec![]);
        for l in loops {
            let (o, n) = (next.len(), l.len());
            next.extend((0..n).map(|i| o + (i + 1) % n));
            prev.extend((0..n).map(|i| o + (i + n - 1) % n));
        }
        Rings { corner: (0..at.len()).collect(), at, next, prev }
    }

    fn join(&mut self, a: usize, b: usize) {
        (self.next[a], self.prev[b]) = (b, a);
    }

    fn copy(&mut self, n: usize) -> usize {
        self.at.push(self.at[n]);
        self.corner.push(self.corner[n]);
        self.next.push(n);
        self.prev.push(n);
        self.at.len() - 1
    }

    /// The ring that `start` belongs to.
    fn ring(&self, start: usize) -> impl Iterator<Item = usize> + '_ {
        let after = move |n: &usize| Some(self.next[*n]).filter(|n| *n != start);
        std::iter::successors(Some(start), after)
    }

    /// Whether the corner turns left: less than a straight angle on the inside.
    fn sharp(&self, n: usize) -> bool {
        left(self.at[self.prev[n]], self.at[n], self.at[self.next[n]])
    }

    /// Whether `p` lies on the inside of the corner. Of the nodes at one corner, this holds for one.
    fn faces(&self, n: usize, p: Point2) -> bool {
        let (before, after) = (left(self.at[self.prev[n]], self.at[n], p), left(self.at[n], self.at[self.next[n]], p));
        if self.sharp(n) { before && after } else { before || after }
    }

    /// Whether the straight line between two corners meets no side and no other corner.
    fn sees(&self, a: Point2, b: Point2) -> bool {
        let (x, y) = ((a.x.min(b.x), a.x.max(b.x)), (a.y.min(b.y), a.y.max(b.y)));
        let beside = |p: f64, q: f64, span: (f64, f64)| p.max(q) < span.0 || p.min(q) > span.1;
        let meets = |n: usize| {
            let (p, q) = (self.at[n], self.at[self.next[n]]);
            if beside(p.x, q.x, x) || beside(p.y, q.y, y) {
                return false;
            }
            let (sp, sq) = (orient2d(a, b, p), orient2d(a, b, q));
            let on = sp == Orientation::Zero && p != a && p != b && (p - a).dot(p - b) < 0.0;
            let across = |s: Orientation, t: Orientation| s != t && s != Orientation::Zero && t != Orientation::Zero;
            on || across(sp, sq) && across(orient2d(p, q, a), orient2d(p, q, b))
        };
        !(0..self.at.len()).any(meets)
    }

    /// Joins the hole whose rightmost corner is `m` to the ring of `outline`, at the nearest corner in sight. There is
    /// one, as long as every hole that reaches farther right has been joined.
    fn bridge(&mut self, outline: usize, m: usize) {
        let p = self.at[m];
        // From near to far; the nearest is seldom hidden.
        let mut last = (-1.0, 0);
        let n = loop {
            let ways = self.ring(outline).map(|n| ((self.at[n] - p).length_squared(), n));
            let next = ways
                .filter(|w| *w > last && self.faces(w.1, p))
                .fold(None, |best: Option<(f64, usize)>, w| if best.is_none_or(|b| w < b) { Some(w) } else { best });
            debug_assert!(next.is_some(), "a hole sees no corner of the outline");
            let Some(next) = next else { return };
            if self.sees(p, self.at[next.1]) {
                break next.1;
            }
            last = next;
        };
        let (after, last) = (self.next[n], self.prev[m]);
        let (n2, m2) = (self.copy(n), self.copy(m));
        self.join(n, m);
        self.join(last, m2);
        self.join(m2, n2);
        self.join(n2, after);
    }

    /// Whether the triangle at a corner can be cut off: the corner is sharp, and no blunt one lies in the triangle or
    /// on its sides. A sharp one there would have a blunt one with it.
    fn ear(&self, n: usize, blunt: &[usize]) -> bool {
        let [a, b, c] = [self.prev[n], n, self.next[n]].map(|i| self.at[i]);
        let (x, y) = ((a.x.min(b.x).min(c.x), a.x.max(b.x).max(c.x)), (a.y.min(b.y).min(c.y), a.y.max(b.y).max(c.y)));
        let holds = |p: Point2| {
            let near = p.x >= x.0 && p.x <= x.1 && p.y >= y.0 && p.y <= y.1;
            near && p != a && p != b && p != c && !left(b, a, p) && !left(c, b, p) && !left(a, c, p)
        };
        left(a, b, c) && !blunt.iter().any(|i| holds(self.at[*i]))
    }
}

/// The triangles of loops that neither cross nor touch, the first the outline and the others its holes, each corner by
/// its number over all loops.
fn split(loops: &[Vec<Point2>]) -> Vec<[usize; 3]> {
    let mut r = Rings::new(loops);
    let mut o = 0;
    let mut holes = vec![];
    for l in loops {
        let right = (o..o + l.len()).max_by(|a, b| r.at[*a].x.total_cmp(&r.at[*b].x));
        holes.extend(right.filter(|_| o > 0));
        o += l.len();
    }
    sort_by(&mut holes, |a, b| r.at[*b].x.total_cmp(&r.at[*a].x));
    for m in holes {
        r.bridge(0, m);
    }
    // Cutting corners off only ever sharpens the others, so this list may go stale but never lacks one.
    let blunt: Vec<usize> = r.ring(0).filter(|n| !r.sharp(*n)).collect();
    let mut left_over = r.ring(0).count();
    let mut triangles = Vec::with_capacity(left_over);
    let (mut n, mut tried) = (0, 0);
    while left_over > 3 && tried < left_over {
        if r.ear(n, &blunt) {
            let (a, c) = (r.prev[n], r.next[n]);
            triangles.push([a, n, c].map(|i| r.corner[i]));
            r.join(a, c);
            left_over -= 1;
            // Not the neighbour at once: that would fan out from one corner.
            (n, tried) = (r.next[c], 0);
        } else {
            (n, tried) = (r.next[n], tried + 1);
        }
    }
    debug_assert_eq!(left_over, 3, "a ring without an ear");
    triangles.push([r.prev[n], n, r.next[n]].map(|i| r.corner[i]));
    triangles
}
