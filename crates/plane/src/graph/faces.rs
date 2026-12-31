//! Faces from the half-edges in order around each vertex.
//!
//! Around a vertex the half-edges leaving it go counter-clockwise by tangent, then by signed curvature (left turns
//! positive, a line 0): near the vertex a curve of curvature `k` lies at angle `θ + k·s/2`, so ascending `(θ, k)` is
//! counter-clockwise. Tangents are compared by the sign of their cross product, except where the two curves meet by
//! a recorded touch or overlap: there they are tangent by construction and only curvature tells them apart. A cross
//! too small to sign with no touch recorded is refused, as is a tie in curvature, which only one carrier makes.
//!
//! Following each half-edge by the one just clockwise of its twin at its head walks around the face on its left. A
//! cycle of positive area bounds a face; each connected piece has one cycle of least area, its outer boundary, which
//! belongs to the smallest face of another piece holding one of its vertices, or else lies outside. An edge walked
//! in both directions along one face is a wire. Skip it when extracting that face's closed rims.

use super::around::Around;
use super::{Edge, Face, Refusal, origin};
use crate::curve::Curve;
use ludwig_math::area::{Span, loop_area, loop_winding};
use ludwig_math::interval::Box2;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::{MAX_TOL, Tol};
use ludwig_math::vec::{Point2, Vec2};
use std::cmp::Ordering;
use std::collections::BTreeSet;

/// Canonical curve pairs `(i, j)`, `i < j`, tangent at a vertex.
pub(super) type Touches = BTreeSet<(usize, usize, usize)>;

/// The half-edges around each vertex in their order, and the cycles they make.
struct Walk<'a> {
    vertices: &'a [Point2],
    edges: &'a [Edge],
    /// The half-edges that leave each vertex, counter-clockwise, and each one's place among them.
    around: Vec<Vec<usize>>,
    position: Vec<usize>,
    cycles: Vec<Vec<usize>>,
    /// The cycle each half-edge is on.
    on: Vec<usize>,
    /// A loop's arc ends lie on its circle within the distance their vertices may have moved.
    loose: Tol,
}

impl<'a> Walk<'a> {
    fn new(vertices: &'a [Point2], edges: &'a [Edge], touches: &Touches, tol: Tol) -> Result<Self, Refusal> {
        let halves = 2 * edges.len();
        let mut around: Vec<Vec<usize>> = vec![Vec::new(); vertices.len()];
        for h in 0..halves {
            around[origin(edges, h)].push(h);
        }
        for (v, leaving) in around.iter_mut().enumerate() {
            *leaving = turn_order(v, vertices[v], leaving, edges, touches, tol)?;
        }
        let mut position = vec![0; halves];
        for leaving in &around {
            for (k, &h) in leaving.iter().enumerate() {
                position[h] = k;
            }
        }
        let loose = Tol::new((4.0 * tol.mm()).min(MAX_TOL)).expect("a tolerance widened within the maximum");
        let (cycles, on) = (Vec::new(), vec![usize::MAX; halves]);
        let mut walk = Self { vertices, edges, around, position, cycles, on, loose };
        for start in 0..halves {
            if walk.on[start] != usize::MAX {
                continue;
            }
            let mut cycle = Vec::new();
            let mut h = start;
            while walk.on[h] == usize::MAX {
                walk.on[h] = walk.cycles.len();
                cycle.push(h);
                h = walk.next(h);
            }
            walk.cycles.push(cycle);
        }
        Ok(walk)
    }

    /// The half-edge just clockwise of this one's twin at its head.
    fn next(&self, h: usize) -> usize {
        let twin = h ^ 1;
        let leaving = &self.around[origin(self.edges, twin)];
        leaving[(self.position[twin] + leaving.len() - 1) % leaving.len()]
    }

    fn first(&self, cycle: &[usize]) -> Point2 {
        self.vertices[origin(self.edges, cycle[0])]
    }

    fn area(&self, cycle: &[usize]) -> Result<f64, Refusal> {
        let (points, spans) = outline(self.vertices, self.edges, cycle);
        loop_area(&points, &spans, self.loose).map_err(|_| Refusal::Faces { at: self.first(cycle) })
    }

    /// The cycle of least area of each connected piece, its outer boundary. `piece` is each vertex's, `home` each cycle's.
    fn outer(&self, areas: &[f64], piece: &[usize], home: &[usize]) -> Result<Vec<usize>, Refusal> {
        let count = piece.iter().max().map_or(0, |&p| p + 1);
        // Per piece: vertices, edges, cycles, and the cycle of least area.
        let mut tally = vec![(0usize, 0usize, 0usize, usize::MAX); count];
        for &p in piece {
            tally[p].0 += 1;
        }
        for e in self.edges {
            tally[piece[e.from]].1 += 1;
        }
        for (k, &p) in home.iter().enumerate() {
            let t = &mut tally[p];
            t.2 += 1;
            if t.3 == usize::MAX || areas[k] < areas[t.3] {
                t.3 = k;
            }
        }
        if let Some(p) = tally.iter().position(|&(v, e, f, _)| v + f != e + 2) {
            let v = piece.iter().position(|&q| q == p).expect("a piece has vertices");
            return Err(Refusal::Faces { at: self.vertices[v] });
        }
        Ok(tally.iter().map(|t| t.3).collect())
    }

    /// The closed rims of a cycle with their areas, its wires left out. `seen` has the half-edges of all rims so far.
    fn rims(&self, cycle: &[usize], area: f64, seen: &mut [bool]) -> Result<Vec<(Vec<usize>, f64)>, Refusal> {
        let separates_faces = |h: usize| self.on[h] != self.on[h ^ 1];
        if cycle.iter().all(|&h| separates_faces(h)) {
            return Ok(vec![(cycle.to_vec(), area)]);
        }
        let mut rims = Vec::new();
        for &start in cycle {
            if seen[start] || !separates_faces(start) {
                continue;
            }
            let mut rim = Vec::new();
            let mut h = start;
            while !seen[h] {
                seen[h] = true;
                rim.push(h);
                h = self.next(h);
                while !separates_faces(h) {
                    // Skip a wire by continuing clockwise at the same vertex. The incoming edge's twin survives.
                    h = self.next(h ^ 1);
                }
            }
            if h != start {
                return Err(Refusal::Faces { at: self.first(&rim) });
            }
            let area = self.area(&rim)?;
            rims.push((rim, area));
        }
        Ok(rims)
    }

    /// The face that a cycle bounds, with the holes that its own wires close.
    fn face(&self, cycle: &[usize], area: f64, seen: &mut [bool]) -> Result<Face, Refusal> {
        let mut face = Face { boundary: Vec::new(), holes: Vec::new(), area: 0.0 };
        for (rim, area) in self.rims(cycle, area, seen)? {
            if area > 0.0 && face.boundary.is_empty() {
                face.boundary = rim;
            } else if area < 0.0 {
                face.holes.push(rim);
            } else {
                return Err(Refusal::Faces { at: self.first(&rim) });
            }
            face.area += area;
        }
        if face.boundary.is_empty() { Err(Refusal::Faces { at: self.first(cycle) }) } else { Ok(face) }
    }
}

/// The bounded faces with their holes, and the outer boundaries that lie in no face.
pub(super) fn trace(
    vertices: &[Point2],
    edges: &[Edge],
    touches: &Touches,
    tol: Tol,
) -> Result<(Vec<Face>, Vec<Vec<usize>>), Refusal> {
    let walk = Walk::new(vertices, edges, touches, tol)?;
    let cycles = &walk.cycles;
    let areas = cycles.iter().map(|c| walk.area(c)).collect::<Result<Vec<_>, _>>()?;
    let piece = pieces(vertices.len(), edges);
    let home: Vec<usize> = cycles.iter().map(|c| piece[origin(edges, c[0])]).collect();
    let outer = walk.outer(&areas, &piece, &home)?;
    let mut is_outer = vec![false; cycles.len()];
    for &o in &outer {
        is_outer[o] = true;
    }
    if let Some(k) = (0..cycles.len()).find(|&k| !is_outer[k] && areas[k] <= 0.0) {
        return Err(Refusal::Faces { at: walk.first(&cycles[k]) });
    }

    let mut seen = vec![false; 2 * edges.len()];
    let mut faces: Vec<Face> = Vec::new();
    let mut face_of = vec![usize::MAX; cycles.len()];
    for (k, c) in cycles.iter().enumerate().filter(|(k, _)| !is_outer[*k]) {
        face_of[k] = faces.len();
        faces.push(walk.face(c, areas[k], &mut seen)?);
    }
    let inner = cycles.iter().enumerate().filter(|(k, _)| !is_outer[*k]);
    let around = Around::new(inner.map(|(k, cycle)| (k, bounds(vertices, edges, cycle))), tol);
    let mut outside = Vec::new();
    for (p, &o) in outer.iter().enumerate() {
        let probe = walk.first(&cycles[o]);
        let mut holding: Vec<usize> = around.holding(probe).filter(|&k| home[k] != p).collect();
        sort_by(&mut holding, |&a, &b| areas[a].total_cmp(&areas[b]).then(a.cmp(&b)));
        let smallest = holding.into_iter().find(|&k| {
            let (points, spans) = outline(vertices, edges, &cycles[k]);
            loop_winding(&points, &spans, probe) != 0
        });
        match smallest {
            Some(k) => {
                let face = &mut faces[face_of[k]];
                for (rim, area) in walk.rims(&cycles[o], areas[o], &mut seen)? {
                    if area >= 0.0 {
                        return Err(Refusal::Faces { at: walk.first(&rim) });
                    }
                    face.holes.push(rim);
                    face.area += area;
                }
            }
            None => outside.push(cycles[o].clone()),
        }
    }
    Ok((faces, outside))
}

/// A conservative box for the winding test. An arc can reach beyond its two joined vertices.
pub(super) fn bounds(vertices: &[Point2], edges: &[Edge], cycle: &[usize]) -> Box2 {
    let points = cycle.iter().flat_map(|&h| {
        let edge = &edges[h / 2];
        let (a, b) = (vertices[edge.from], vertices[edge.to]);
        if let Curve::Free(free) = edge.curve {
            let b = free.bbox();
            [vertices[edge.from], vertices[edge.to], b.min, b.max]
        } else if let Curve::Arc(arc) = edge.curve {
            let c = arc.center();
            let r = 0.5 * (a.distance(c) + b.distance(c));
            let radius = Vec2::new(r, r);
            [a, b, c - radius, c + radius]
        } else {
            [a, b, a, b]
        }
    });
    Box2::around(points).expect("a traced boundary has vertices")
}

/// The cycle's vertices and spans for K0's loop functions.
pub(super) fn outline(vertices: &[Point2], edges: &[Edge], cycle: &[usize]) -> (Vec<Point2>, Vec<Span>) {
    let points = cycle.iter().map(|&h| vertices[origin(edges, h)]).collect();
    let spans = cycle
        .iter()
        .map(|&h| match edges[h / 2].curve {
            Curve::Arc(a) => Span::Arc { center: a.center(), ccw: a.ccw() == (h.is_multiple_of(2)) },
            Curve::Free(f) => Span::Free { way: if h.is_multiple_of(2) { f.way() } else { f.way().reversed() } },
            _ => Span::Line,
        })
        .collect();
    (points, spans)
}

/// Each vertex's connected piece, numbered by first vertex.
fn pieces(count: usize, edges: &[Edge]) -> Vec<usize> {
    let mut parent: Vec<usize> = (0..count).collect();
    fn root(parent: &mut [usize], mut v: usize) -> usize {
        while parent[v] != v {
            parent[v] = parent[parent[v]];
            v = parent[v];
        }
        v
    }
    for e in edges {
        let (a, b) = (root(&mut parent, e.from), root(&mut parent, e.to));
        parent[a.max(b)] = a.min(b);
    }
    let mut number = vec![usize::MAX; count];
    let mut next = 0;
    (0..count)
        .map(|v| {
            let r = root(&mut parent, v);
            if number[r] == usize::MAX {
                number[r] = next;
                next += 1;
            }
            number[r]
        })
        .collect()
}

/// A half-edge as it leaves its vertex.
struct Leaving {
    h: usize,
    dir: Vec2,
    /// Signed curvature: left turns positive.
    bend: f64,
    length: f64,
}

fn leaving(edges: &[Edge], h: usize) -> Leaving {
    let curve = edges[h / 2].curve;
    let forward = h.is_multiple_of(2);
    let (dir, bend) = match curve {
        Curve::Arc(a) => {
            let k = if a.ccw() { 1.0 / a.radius() } else { -1.0 / a.radius() };
            if forward { (a.tangent(0.0).vec(), k) } else { (-a.tangent(1.0).vec(), -k) }
        }
        Curve::Free(f) if forward => (f.tangent(0.0).vec(), f.bend(0.0)),
        Curve::Free(f) => (-f.tangent(1.0).vec(), -f.bend(1.0)),
        c => {
            let d = c.tangent(0.0).vec();
            (if forward { d } else { -d }, 0.0)
        }
    };
    Leaving { h, dir, bend, length: curve.length() }
}

/// The half-edges leaving vertex `v` at `at`, counter-clockwise from +x.
fn turn_order(
    v: usize,
    at: Point2,
    hs: &[usize],
    edges: &[Edge],
    touches: &Touches,
    tol: Tol,
) -> Result<Vec<usize>, Refusal> {
    let out: Vec<Leaving> = hs.iter().map(|&h| leaving(edges, h)).collect();
    // Tangent groups: half-edges heading one way because their curves touch here.
    let mut group: Vec<usize> = (0..out.len()).collect();
    for a in 0..out.len() {
        for b in a + 1..out.len() {
            let (p, q) = (&out[a], &out[b]);
            if p.dir.dot(q.dir) <= 0.0 {
                continue;
            }
            let shorter = p.length.min(q.length);
            if touched(edges, p.h, q.h, v, touches) {
                let (ga, gb) = (group[a], group[b]);
                group.iter_mut().filter(|g| **g == gb).for_each(|g| *g = ga);
            } else if p.dir.cross(q.dir).abs() * shorter <= tol.mm() {
                return Err(Refusal::MissedTouch { at });
            }
        }
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for k in 0..out.len() {
        match groups.iter_mut().find(|g| group[g[0]] == group[k]) {
            Some(g) => g.push(k),
            None => groups.push(vec![k]),
        }
    }
    for g in &mut groups {
        sort_by(g, |&a, &b| out[a].bend.total_cmp(&out[b].bend));
        for w in g.windows(2) {
            let (p, q) = (&out[w[0]], &out[w[1]]);
            // Bends this close part by less than the tolerance along the shorter edge: one carrier.
            let shorter = p.length.min(q.length);
            if (q.bend - p.bend) * shorter * shorter <= 2.0 * tol.mm() {
                return Err(Refusal::SameCarrier { at });
            }
        }
    }
    sort_by(&mut groups, |a, b| counter_clockwise(out[a[0]].dir, out[b[0]].dir));
    Ok(groups.into_iter().flatten().map(|k| out[k].h).collect())
}

/// Whether two half-edges' curves meet tangentially at vertex `v`.
fn touched(edges: &[Edge], a: usize, b: usize, v: usize, touches: &Touches) -> bool {
    let (sa, sb) = (&edges[a / 2].sources, &edges[b / 2].sources);
    sa.iter().any(|&i| sb.iter().any(|&j| i != j && touches.contains(&(i.min(j), i.max(j), v))))
}

/// Directions by angle counter-clockwise from +x: the upper half first, then by the sign of their cross product.
fn counter_clockwise(a: Vec2, b: Vec2) -> Ordering {
    let lower = |d: Vec2| d.y < 0.0 || (d.y == 0.0 && d.x < 0.0);
    lower(a).cmp(&lower(b)).then_with(|| 0.0.partial_cmp(&a.cross(b)).unwrap_or(Ordering::Equal))
}
