//! A body as triangles and polylines, for display. An arc is drawn in equal parts, the same in every face and edge it
//! belongs to, so faces meet without gaps. In a flat face holes are joined to the outline by bridges, then corners that
//! hold no other corner are cut off one by one (Held 2001, "FIST: fast industrial-strength triangulation of polygons").
//! A round face is a strip between two arcs.

use crate::body::{Body, Face, Joint};
use crate::draft::{Cylinder, Surface};
use ludwig_math::curve::{Arc3, Plane};
use ludwig_math::num::asin;
use ludwig_math::predicates::{Orientation, orient2d};
use ludwig_math::sorted::sort_by;
use ludwig_math::vec::{Dir3, Point2, Point3};

/// How finely arcs are drawn: how far a chord may lie from its arc, mm, and how wide a part it may stand for, radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fineness {
    pub bow: f64,
    pub turn: f64,
}

/// One face for display.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facets {
    /// The points along its loops, in order, and which way the face looks at each.
    pub points: Vec<Point3>,
    pub normals: Vec<Dir3>,
    /// Counter-clockwise from outside, each three of the points. Every point is a corner of a triangle, those within a
    /// straight side too.
    pub triangles: Vec<[usize; 3]>,
}

/// A body for display: its faces by their numbers, and its edges as [`Body::joints`] lists them.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    pub faces: Vec<Facets>,
    pub edges: Vec<Vec<Point3>>,
}

/// The most parts an arc is drawn in.
const PARTS: f64 = 4096.0;

impl Fineness {
    /// The number of parts of an arc. Two of one radius and sweep get the same number, whatever their last digits.
    fn parts(&self, arc: &Arc3) -> usize {
        // A part `a` wide bows out by 2r sin²(a/4).
        let s = (0.5 * self.bow / arc.circle.radius).clamp(0.0, 1.0);
        let widest = (4.0 * asin(s.sqrt())).min(self.turn);
        (arc.sweep / widest - 1e-6).ceil().clamp(1.0, PARTS) as usize
    }
}

impl Body {
    /// The body drawn as finely as asked, or finer where chords of two arcs close to each other would cross. `None` when
    /// a round face is no strip between two arcs: such faces come with cuts through them (S3).
    pub fn draw(&self, fine: Fineness) -> Option<Drawing> {
        let tries = (0..12).map(|k| Fineness { bow: fine.bow * 0.25f64.powi(k), ..fine });
        tries.into_iter().find_map(|fine| {
            let faces = self.faces.iter().map(|f| self.facets(f, &fine)).collect::<Option<_>>()?;
            Some(Drawing { faces, edges: self.joints().map(|j| self.polyline(&j, &fine)).collect() })
        })
    }

    fn facets(&self, f: &Face, fine: &Fineness) -> Option<Facets> {
        let loops: Vec<Vec<Point3>> =
            f.loops.iter().map(|l| l.clone().flat_map(|c| self.along_edge(c, fine)).collect()).collect();
        let points: Vec<Point3> = loops.iter().flatten().copied().collect();
        match &f.surface {
            Surface::Plane(p) => flat(p, &loops, points),
            Surface::Cylinder(c) => self.strip(f, c, points),
        }
    }

    /// The points of a coedge, without the one where the next begins.
    fn along_edge(&self, coedge: usize, fine: &Fineness) -> Vec<Point3> {
        let c = &self.coedges[coedge];
        let mut all = vec![self.vertices[c.from].at];
        if let Some(a) = c.arc {
            let arc = &self.arcs[a].curve;
            let n = fine.parts(arc);
            let at = |k: usize| arc.at(arc.sweep * k as f64 / n as f64);
            if self.along(coedge) { all.extend((1..n).map(at)) } else { all.extend((1..n).rev().map(at)) }
        }
        all
    }

    fn polyline(&self, j: &Joint, fine: &Fineness) -> Vec<Point3> {
        let mut all = vec![self.vertices[j.ends[0]].at];
        if let Some(a) = j.arc {
            let arc = &self.arcs[a].curve;
            let n = fine.parts(arc);
            let at = |k: usize| arc.at(arc.sweep * k as f64 / n as f64);
            if self.arcs[a].ends[0] == j.ends[0] {
                all.extend((1..n).map(at))
            } else {
                all.extend((1..n).rev().map(at))
            }
        }
        all.push(self.vertices[j.ends[1]].at);
        all
    }

    /// A round face between two arcs one above the other.
    fn strip(&self, f: &Face, c: &Cylinder, points: Vec<Point3>) -> Option<Facets> {
        let [l] = &f.loops[..] else { return None };
        let bent: Vec<bool> = self.coedges[l.clone()].iter().map(|c| c.arc.is_some()).collect();
        // Both arcs in as many parts: then half the points are on each.
        let first = bent.iter().position(|b| *b)?;
        if bent.len() != 4 || bent[(first + 2) % 4] != bent[first] || bent[(first + 1) % 4] || points.len() % 2 == 1 {
            return None;
        }
        let (n, m) = (points.len() / 2 - 1, points.len());
        let p = |k: usize| (k + first) % m;
        let quads = (0..n).flat_map(|k| [[p(k), p(k + 1), p(m - 1 - k)], [p(k + 1), p(m - 2 - k), p(m - 1 - k)]]);
        let out = |q: &Point3| {
            let l = c.axis.to_uv(*q);
            Dir3::new((c.axis.x() * l.x + c.axis.y() * l.y) * c.way())
        };
        let normals = points.iter().map(out).collect::<Option<_>>()?;
        Some(Facets { triangles: quads.collect(), normals, points })
    }
}

fn flat(p: &Plane, loops: &[Vec<Point3>], points: Vec<Point3>) -> Option<Facets> {
    let loops: Vec<Vec<Point2>> = loops.iter().map(|l| l.iter().map(|q| p.to_uv(*q)).collect()).collect();
    Some(Facets { triangles: split(&loops)?, normals: vec![p.normal(); points.len()], points })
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
    fn bridge(&mut self, outline: usize, m: usize) -> Option<()> {
        let p = self.at[m];
        // From near to far; the nearest is seldom hidden.
        let mut last = (-1.0, 0);
        let n = loop {
            let ways = self.ring(outline).map(|n| ((self.at[n] - p).length_squared(), n));
            let next = ways
                .filter(|w| *w > last && self.faces(w.1, p))
                .fold(None, |best: Option<(f64, usize)>, w| if best.is_none_or(|b| w < b) { Some(w) } else { best });
            let next = next?;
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
        Some(())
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
/// its number over all loops. `None` when some do cross, as chords of arcs close to each other may.
fn split(loops: &[Vec<Point2>]) -> Option<Vec<[usize; 3]>> {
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
        r.bridge(0, m)?;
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
    if left_over != 3 {
        return None;
    }
    triangles.push([r.prev[n], n, r.next[n]].map(|i| r.corner[i]));
    Some(triangles)
}
