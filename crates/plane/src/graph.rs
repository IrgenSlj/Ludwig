//! The arrangement: curves cut at every meeting into vertices, edges and faces.
//!
//! The input is put in one order and direction first (by kind, then by coordinates; a segment from its smaller
//! end, an arc counter-clockwise), so the graph does not depend on how the curves were given. Each curve is cut at
//! its [`hits`] with the others. Points merge into vertices without chaining: a point joins the vertex whose point
//! lies within the tolerance, stored ends before computed hits, and a point within the tolerance of two vertices is
//! refused. An edge is an exact segment or arc ending on its vertices' points bit for bit; where curves overlap,
//! one edge names every source. A circle, or any curve whose cuts all merged, is split at its middle so no edge
//! ends where it starts.
//!
//! Faces are traced from the half-edges in order around each vertex ([`faces`]).

mod around;
mod faces;
mod wind;

use crate::curve::{Arc, Curve, Seg, Way};
use crate::hit::{Hit, hits};
use ludwig_math::area::{Moments, Span, loop_moments, loop_winding};
use ludwig_math::interval::Box2;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::{MAX_TOL, Tol};
use ludwig_math::vec::Point2;
use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};

/// Why curves have no graph.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refusal {
    /// `at` lies within the tolerance of two vertices `near`: joining either would chain them.
    Crowded { at: Point2, near: [Point2; 2] },
    /// Two edges leave the vertex `at` on nearly one tangent, but their curves meet there by no touch, so their order
    /// around it is not decided.
    MissedTouch { at: Point2 },
    /// Two edges leave `at` on one tangent with one curvature: a carrier no overlap merged.
    SameCarrier { at: Point2 },
    /// The face walks or their boundary loops do not close consistently at `at`.
    Faces { at: Point2 },
}

/// A piece of one or more input curves between two vertices.
#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    /// The piece, a segment or an arc, run from `from` to `to` and ending on their points exactly.
    pub curve: Curve,
    pub from: usize,
    pub to: usize,
    /// The input curves it lies on, by index, ascending: more than one where curves overlap.
    pub sources: Vec<usize>,
}

/// A bounded face: the region left of its boundary, less its holes.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    /// The counter-clockwise boundary. Its edges separate different faces.
    pub boundary: Vec<usize>,
    /// Its clockwise hole boundaries, including holes reached by a bridge in the graph.
    pub holes: Vec<Vec<usize>>,
    /// mm², net of the holes.
    pub area: f64,
}

/// Curves cut into a planar graph. Half-edge `h` runs along edge `h / 2`, forward when `h` is even.
#[derive(Clone, Debug, PartialEq)]
pub struct Graph {
    pub vertices: Vec<Point2>,
    pub edges: Vec<Edge>,
    pub faces: Vec<Face>,
    /// The unbounded walks of pieces lying in no face. They may include wires.
    pub outside: Vec<Vec<usize>>,
}

impl Graph {
    /// The vertex the half-edge `h` leaves.
    pub fn origin(&self, h: usize) -> usize {
        origin(&self.edges, h)
    }

    /// The half-edge's curve, run in its direction.
    pub fn curve(&self, h: usize) -> Curve {
        let c = self.edges[h / 2].curve;
        if h.is_multiple_of(2) { c } else { c.reversed() }
    }

    /// A cycle of half-edges as K0's loop: the vertex each leaves, and its span to the next.
    pub fn outline(&self, cycle: &[usize]) -> (Vec<Point2>, Vec<Span>) {
        faces::outline(&self.vertices, &self.edges, cycle)
    }

    /// The face holding `p`: its boundary winds round `p` and none of its holes does. `None` outside every face, as
    /// in a region left open ([`Graph::open_ends`]).
    pub fn face_at(&self, p: Point2) -> Option<usize> {
        self.face_at_where(p, |_| true)
    }

    pub(crate) fn face_at_where(&self, p: Point2, mut candidate: impl FnMut(usize) -> bool) -> Option<usize> {
        let round = |cycle: &[usize]| {
            let (points, spans) = self.outline(cycle);
            loop_winding(&points, &spans, p) != 0
        };
        self.faces
            .iter()
            .enumerate()
            .find_map(|(i, f)| (candidate(i) && round(&f.boundary) && !f.holes.iter().any(|h| round(h))).then_some(i))
    }

    pub(crate) fn face_bounds(&self) -> impl Iterator<Item = Box2> {
        self.faces.iter().map(|f| faces::bounds(&self.vertices, &self.edges, &f.boundary))
    }

    /// A face's area, centroid and perimeter, net of its holes; its holes' edges count in the perimeter.
    pub fn measure(&self, face: usize) -> Moments {
        let f = &self.faces[face];
        let of = |cycle: &[usize]| {
            let (points, spans) = self.outline(cycle);
            // Arrange has checked every arc's ends against its circle.
            loop_moments(&points, &spans, Tol::new(MAX_TOL).expect("the widest tolerance")).expect("a traced cycle")
        };
        f.holes.iter().fold(of(&f.boundary), |m, h| m + of(h))
    }

    /// The free ends, vertices of one edge, nearest `p` first: where a region left open leaks.
    pub fn open_ends(&self, p: Point2) -> Vec<usize> {
        let mut degree = vec![0u32; self.vertices.len()];
        for e in &self.edges {
            degree[e.from] += 1;
            degree[e.to] += 1;
        }
        let mut ends: Vec<usize> = (0..self.vertices.len()).filter(|&v| degree[v] == 1).collect();
        let far = |v: usize| self.vertices[v].distance(p);
        sort_by(&mut ends, |&a, &b| far(a).total_cmp(&far(b)).then(a.cmp(&b)));
        ends
    }
}

fn origin(edges: &[Edge], h: usize) -> usize {
    let e = &edges[h / 2];
    if h.is_multiple_of(2) { e.from } else { e.to }
}

/// The graph of `curves`: the same bits for any order or direction of the input.
pub fn arrange(curves: &[Curve], tol: Tol) -> Result<Graph, Refusal> {
    let (input, canon) = canonical(curves);
    let mut points = Points::new(tol);
    let mut cuts: Vec<Vec<(f64, usize)>> = vec![Vec::new(); canon.len()];
    for (i, c) in canon.iter().enumerate() {
        if let Some((a, b)) = c.ends() {
            cuts[i].extend([(0.0, points.add(a)?), (1.0, points.add(b)?)]);
        }
        if let Curve::Free(free) = c
            && let Some([s, t]) = free.crossing()
        {
            let v = points.add(free.at(s))?;
            cuts[i].extend([(s, v), (t, v)]);
        }
    }
    // Pairs of curves meeting tangentially at a vertex: there the order around it is decided by curvature.
    let mut touches = BTreeSet::new();
    for (i, j) in pairs(&canon, tol) {
        for hit in hits(&canon[i], &canon[j], tol) {
            let (ats, t1s, t2s, touch) = match hit {
                Hit::Cross { at, t1, t2 } => (vec![at], vec![t1], vec![t2], false),
                Hit::Touch { at, t1, t2 } => (vec![at], vec![t1], vec![t2], true),
                Hit::Overlap { at, t1, t2 } => (at.to_vec(), t1.to_vec(), t2.to_vec(), true),
            };
            for k in 0..ats.len() {
                let v = points.add(ats[k])?;
                cuts[i].push((t1s[k], v));
                cuts[j].push((t2s[k], v));
                if touch {
                    touches.insert((i, j, v));
                }
            }
        }
    }
    let mut edges = Vec::new();
    let mut by_ends: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (i, (curve, cut)) in canon.iter().zip(cuts).enumerate() {
        for [(s, a), (t, b)] in runs(curve, cut, &mut points)? {
            let piece = piece(curve, [s, t], points.at[a], points.at[b], tol);
            let twins = by_ends.entry((a.min(b), a.max(b))).or_default();
            match twins.iter().find(|&&e| alike(&edges[e], &piece, tol)) {
                Some(&e) => {
                    let sources: &mut Vec<usize> = &mut edges[e].sources;
                    if sources.last() != Some(&i) {
                        sources.push(i);
                    }
                }
                None => {
                    twins.push(edges.len());
                    edges.push(Edge { curve: piece, from: a, to: b, sources: vec![i] });
                }
            }
        }
    }
    // Vertices no edge reaches (their pieces all merged away) are dropped; the rest keep their order.
    let mut used = vec![usize::MAX; points.at.len()];
    let mut vertices = Vec::new();
    for e in &mut edges {
        for v in [&mut e.from, &mut e.to] {
            if used[*v] == usize::MAX {
                used[*v] = vertices.len();
                vertices.push(points.at[*v]);
            }
            *v = used[*v];
        }
    }
    let touches: faces::Touches =
        touches.into_iter().filter(|t| used[t.2] != usize::MAX).map(|(i, j, v)| (i, j, used[v])).collect();
    let (faces, outside) = faces::trace(&vertices, &edges, &touches, tol)?;
    for e in &mut edges {
        for s in &mut e.sources {
            *s = input[*s];
        }
        sort_by(&mut e.sources, Ord::cmp);
    }
    Ok(Graph { vertices, edges, faces, outside })
}

/// The curves turned forward and sorted, with each one's index in the input.
fn canonical(curves: &[Curve]) -> (Vec<usize>, Vec<Curve>) {
    let turned: Vec<Curve> = curves.iter().map(forward).collect();
    let mut input: Vec<usize> = (0..curves.len()).collect();
    sort_by(&mut input, |&a, &b| rank(&turned[a]).cmp(&rank(&turned[b])).then_with(|| order(&turned[a], &turned[b])));
    let canon = input.iter().map(|&k| turned[k]).collect();
    (input, canon)
}

/// A segment from its smaller end, an arc counter-clockwise.
fn forward(c: &Curve) -> Curve {
    match *c {
        Curve::Seg(s) if lexical(&[s.b().x, s.b().y], &[s.a().x, s.a().y]) == Ordering::Less => {
            Curve::Seg(s.reversed())
        }
        Curve::Arc(a) if !a.ccw() => Curve::Arc(a.reversed()),
        Curve::Free(f) if lexical(&[f.end().x, f.end().y], &[f.start().x, f.start().y]) == Ordering::Less => {
            Curve::Free(f.reversed())
        }
        c => c,
    }
}

fn rank(c: &Curve) -> u8 {
    match c {
        Curve::Seg(_) => 0,
        Curve::Arc(_) => 1,
        Curve::Circle(_) => 2,
        Curve::Free(_) => 3,
    }
}

fn order(a: &Curve, b: &Curve) -> Ordering {
    let coordinates = |c: &Curve| match *c {
        Curve::Seg(s) => vec![s.a().x, s.a().y, s.b().x, s.b().y],
        Curve::Arc(a) => vec![a.center().x, a.center().y, a.start().x, a.start().y, a.end().x, a.end().y],
        Curve::Circle(c) => vec![c.center().x, c.center().y, c.radius()],
        Curve::Free(f) => {
            let mut of = vec![f.start().x, f.start().y, f.end().x, f.end().y];
            of.extend(match f.way() {
                Way::Ellipse { center, long, ratio, ccw } => {
                    [center.x, center.y, long.x, long.y, ratio, if ccw { 1.0 } else { 0.0 }]
                }
                Way::Cubic { a, b } => [a.x, a.y, b.x, b.y, 0.0, 0.0],
            });
            of
        }
    };
    lexical(&coordinates(a), &coordinates(b))
}

/// Coordinates compared in turn, −0.0 as 0.0.
fn lexical(a: &[f64], b: &[f64]) -> Ordering {
    a.iter().zip(b).map(|(x, y)| (x + 0.0).total_cmp(&(y + 0.0))).find(|o| o.is_ne()).unwrap_or(Ordering::Equal)
}

/// Start a simple polygon where `outline_of` starts it, without building the graph. The least
/// edge joins the least vertex to the lesser of its two neighbours. Trace it counter-clockwise.
pub(crate) fn start_polygon(points: &mut [Point2], ccw: bool) {
    let n = points.len();
    let xy = |k: usize| [points[k].x, points[k].y];
    let cmp = |a, b| lexical(&xy(a), &xy(b));
    let Some(k) = (0..n).min_by(|&a, &b| cmp(a, b)) else { return };
    let (prev, next) = ((k + n - 1) % n, (k + 1) % n);
    let (before, after) = if ccw { (prev, next) } else { (next, prev) };
    points.rotate_left(if cmp(before, after).is_lt() { before } else { k });
}

/// Index pairs `(i, j)`, `i < j`, whose boxes come within the tolerance, ascending: a sweep along x.
fn pairs(curves: &[Curve], tol: Tol) -> Vec<(usize, usize)> {
    let boxes: Vec<_> = curves.iter().map(Curve::bbox).collect();
    let mut along: Vec<usize> = (0..curves.len()).collect();
    sort_by(&mut along, |&a, &b| boxes[a].min.x.total_cmp(&boxes[b].min.x).then(a.cmp(&b)));
    let gap = tol.mm();
    let mut out = Vec::new();
    for (k, &i) in along.iter().enumerate() {
        for &j in &along[k + 1..] {
            if boxes[j].min.x > boxes[i].max.x + gap {
                break;
            }
            if boxes[i].min.y <= boxes[j].max.y + gap && boxes[j].min.y <= boxes[i].max.y + gap {
                out.push((i.min(j), i.max(j)));
            }
        }
    }
    sort_by(&mut out, Ord::cmp);
    out
}

/// The vertex pairs a curve's cuts make, in order along it. A circle closes back to its first cut; a curve with one
/// vertex only is cut at its middle as well.
fn runs(curve: &Curve, mut cut: Vec<(f64, usize)>, points: &mut Points) -> Result<Vec<[(f64, usize); 2]>, Refusal> {
    let closed = curve.ends().is_none();
    if closed {
        for c in &mut cut {
            c.0 = c.0.rem_euclid(1.0);
        }
        if cut.is_empty() {
            cut.push((0.0, points.add(curve.at(0.0))?));
        }
    }
    sort_by(&mut cut, |a, b| a.0.total_cmp(&b.0));
    if let Curve::Free(free) = curve {
        // Round its own crossing it comes back to one vertex, and is cut halfway as well.
        for k in (1..cut.len()).rev() {
            let [(s, a), (t, b)] = [cut[k - 1], cut[k]];
            let mid = 0.5 * (s + t);
            if a == b && s < t && free.at(mid).distance(free.at(s)) > 2.0 * points.tol {
                cut.insert(k, (mid, points.add(free.at(mid))?));
            }
        }
    }
    cut.dedup_by_key(|c| c.1);
    let first = cut[0];
    if cut.iter().all(|c| c.1 == first.1) {
        let middle = if closed { first.0 + 0.5 } else { 0.5 };
        cut = vec![first, (middle, points.add(curve.at(middle.rem_euclid(1.0)))?)];
        if !closed {
            cut.push((1.0, first.1));
        }
    }
    if closed {
        cut.push((first.0 + 1.0, first.1));
    }
    Ok(cut.windows(2).filter(|w| w[0].1 != w[1].1).map(|w| [w[0], w[1]]).collect())
}

/// The piece of `curve` from `a` to `b`, both vertices on it within the tolerance.
fn piece(curve: &Curve, at: [f64; 2], a: Point2, b: Point2, tol: Tol) -> Curve {
    match curve {
        Curve::Seg(_) => Curve::Seg(Seg::new(a, b, tol).expect("vertices lie farther apart than the tolerance")),
        Curve::Arc(arc) => Curve::Arc(Arc::through(arc.center(), a, b, arc.ccw())),
        Curve::Circle(c) => Curve::Arc(Arc::through(c.center(), a, b, true)),
        Curve::Free(f) => Curve::Free(f.piece(at, a, b)),
    }
}

/// Whether a piece between the same two vertices as `edge` is the same edge: of one kind, its middle on the edge
/// within the tolerance its vertices may have moved (twice the tolerance).
fn alike(edge: &Edge, piece: &Curve, tol: Tol) -> bool {
    let mid = piece.at(0.5);
    std::mem::discriminant(&edge.curve) == std::mem::discriminant(piece)
        && edge.curve.nearest(mid).is_some_and(|(_, q)| q.distance(mid) <= 2.0 * tol.mm())
}

/// Vertices so far, and a grid of cells one tolerance wide to find those near a point.
struct Points {
    tol: f64,
    at: Vec<Point2>,
    grid: HashMap<(i64, i64), Vec<usize>>,
}

impl Points {
    fn new(tol: Tol) -> Points {
        Points { tol: tol.mm(), at: Vec::new(), grid: HashMap::new() }
    }

    fn cell(&self, p: Point2) -> (i64, i64) {
        // Model space is ±1e7 mm and the tolerance at least 1e-6 mm, so a cell index fits.
        ((p.x / self.tol).floor() as i64, (p.y / self.tol).floor() as i64)
    }

    /// The vertex `p` joins, or a new one at `p`.
    fn add(&mut self, p: Point2) -> Result<usize, Refusal> {
        let (cx, cy) = self.cell(p);
        let mut near: Option<usize> = None;
        for key in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (cx + dx, cy + dy))) {
            for &v in self.grid.get(&key).into_iter().flatten() {
                if self.at[v].distance(p) <= self.tol {
                    match near {
                        Some(n) if n != v => {
                            return Err(Refusal::Crowded { at: p, near: [self.at[n.min(v)], self.at[n.max(v)]] });
                        }
                        _ => near = Some(v),
                    }
                }
            }
        }
        if let Some(v) = near {
            return Ok(v);
        }
        self.at.push(p);
        self.grid.entry((cx, cy)).or_default().push(self.at.len() - 1);
        Ok(self.at.len() - 1)
    }
}
