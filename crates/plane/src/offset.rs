//! Offsets: the curve at a distance to one side of another, a segment parallel and an arc concentric.
//!
//! A distance is measured to the left of the way the curve runs, so a negative one lies on its right. Run backwards on
//! the other side a curve or an open path has the same offset, to the bit: each point is worked out from its own
//! normal, never from a neighbour.

pub(crate) mod page;

use crate::biarc::bent;
use crate::curve::{Arc, Circle, Curve, Refusal, Seg};
use crate::graph::{self, Graph, arrange};
use crate::path::{Path, Refused, Span};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir2, Point2, Vec2};
pub use page::{answer, ask, serve};
use std::f64::consts::PI;

/// Why there is no offset at a distance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    /// Nothing is left: on an arc's or a circle's inner side, at or past its radius or shorter than the tolerance.
    Collapsed,
    /// The offset is not a curve the plane keeps.
    Refused(Refusal),
    /// The closed path crosses, touches or runs along itself, at `at` among other places.
    MeetsItself { at: Point2 },
    /// The path or its raw offset has no arrangement.
    Arranged(graph::Refusal),
}

impl From<Refusal> for Fault {
    fn from(why: Refusal) -> Self {
        Self::Refused(why)
    }
}

impl From<graph::Refusal> for Fault {
    fn from(why: graph::Refusal) -> Self {
        Self::Arranged(why)
    }
}

impl From<Refused> for Fault {
    fn from(refused: Refused) -> Self {
        Self::Refused(refused.why)
    }
}

/// What fills the gap a corner leaves on its outer side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Join {
    /// An arc about the corner.
    Round,
    /// The neighbours run on straight until they meet, or a bevel when that point is farther from the corner than
    /// `limit` times the distance.
    Miter { limit: f64 },
    /// A straight segment.
    Bevel,
}

/// The curve `d` mm to the left of `c`, or to its right when `d` is negative; it runs the same way.
pub fn curve(c: &Curve, d: f64, tol: Tol) -> Result<Curve, Fault> {
    if !d.is_finite() {
        return Err(Refusal::OutOfSpace.into());
    }
    if d == 0.0 {
        return Ok(*c);
    }
    match c {
        Curve::Seg(_) => {
            let [a, b] = moved(c, d);
            Ok(Seg::new(a, b, tol)?.into())
        }
        Curve::Arc(a) => {
            if vanishes(a, d, tol) {
                return Err(Fault::Collapsed);
            }
            let [start, end] = moved(c, d);
            match Arc::new(a.center(), start, end, a.ccw(), tol) {
                // The ends meet: nothing is left of a short arc, while a nearly whole one has only closed its gap.
                Err(Refusal::Degenerate) if a.sweep().abs() < PI => Err(Fault::Collapsed),
                made => Ok(made?.into()),
            }
        }
        Curve::Circle(c) => {
            let radius = c.radius() - d;
            if radius <= tol.mm() {
                return Err(Fault::Collapsed);
            }
            Ok(Circle::new(c.center(), radius, tol)?.into())
        }
        // Not of its kind: [`path`] draws it with arcs.
        Curve::Free(_) => Err(Refusal::OffCircle.into()),
    }
}

/// Which side of a path a point lies on, by the path's nearest point: 1 for the left, −1 for the right, 0 on it.
pub fn side(path: &Path, p: Point2) -> f64 {
    let Some((q, (a, b))) = beside(path, p) else { return 0.0 };
    let side = (a.vec() + b.map_or(Vec2::ZERO, |d| d.vec())).cross(p - q);
    if side == 0.0 { 0.0 } else { side.signum() }
}

/// How far to offset a path for it to come through a point, on the point's side of it. Past an open end that is how far the
/// point lies from the end's own line.
pub fn through(path: &Path, p: Point2, join: Join) -> f64 {
    let Some((q, (a, b))) = beside(path, p) else { return 0.0 };
    let by = p - q;
    let off = |d: Dir2| d.vec().cross(by).abs();
    match (b, join) {
        (None, _) => off(a),
        (Some(_), Join::Round) => by.length(),
        (Some(b), Join::Miter { .. }) => off(a).max(off(b)),
        // The bevel lies square to the way between the two.
        (Some(b), Join::Bevel) => {
            let way = a.vec() + b.vec();
            way.cross(by).abs() / way.dot(a.vec())
        }
    }
}

/// The nearest point of a path, and which way it goes there: at a corner both ways, the second one that of the other span.
fn beside(path: &Path, p: Point2) -> Option<(Point2, (Dir2, Option<Dir2>))> {
    let far = |c: &Curve| c.nearest(p).map_or(f64::MAX, |(_, q)| q.distance(p));
    let curves = path.curves();
    let mut near = 0;
    for i in 1..curves.len() {
        if far(&curves[i]) < far(&curves[near]) {
            near = i;
        }
    }
    let (t, q) = curves[near].nearest(p)?;
    // At a corner both spans have a say: the point lies between their normals.
    let other = if t <= 0.0 {
        near.checked_sub(1).or(path.closed().then_some(curves.len() - 1)).map(|i| curves[i].tangent(1.0))
    } else if t >= 1.0 {
        let next = if path.closed() { Some((near + 1) % curves.len()) } else { Some(near + 1) };
        next.and_then(|i| curves.get(i)).map(|c| c.tangent(0.0))
    } else {
        None
    };
    Some((q, (curves[near].tangent(t), other)))
}

/// The raw offset of a path `d` mm to its left: every span's own offset, joined into one connected path. A closed path
/// is joined round its start as well.
///
/// Where neighbours cross on a corner's inner side they are cut there, if the crossing is plain to see; if not, the
/// path goes through the corner between them. Nothing else is trimmed. Past an arc's radius the path goes through the
/// arc's centre. So it differs from the path by the outline of each span's
/// strip, each vanished arc's sector and each join, all run round one way, and the winding round it counts how many of
/// them cover a point.
pub fn raw(path: &Path, d: f64, join: Join, tol: Tol) -> Result<Path, Fault> {
    if !d.is_finite() {
        return Err(Refusal::OutOfSpace.into());
    }
    if d == 0.0 {
        return Ok(path.clone());
    }
    let path = &bent(path, tol)?;
    if let Some(circle) = path.circle() {
        let Curve::Circle(c) = curve(&circle.into(), d, tol)? else { unreachable!("a circle's offset is a circle") };
        return Ok(Path::from_circle(c, tol)?);
    }
    let mut chain = Chain::new(moved(&path.curves()[0], d)[0]);
    let mut spans = path.curves().iter().peekable();
    while let Some(c) = spans.next() {
        chain.span(c, d, tol);
        if let Some(next) = spans.peek() {
            chain.corner(c, next, d, join, tol);
        } else if path.closed() {
            chain.corner(c, &path.curves()[0], d, join, tol);
            chain.close();
        }
    }
    chain.path(path.closed(), tol)
}

/// The offset of a path `d` mm to its left, in one piece or several.
///
/// A closed path has loops: more than one where it splits or closes round a pocket. Those that bound the offset from
/// outside run the path's way, a pocket's the other. A free curve in the path is first drawn with arcs, as [`bent`] does. An open path has the parts of its raw offset that no other part
/// of the path comes nearer to, in the order they start along it.
pub fn path(path: &Path, d: f64, join: Join, tol: Tol) -> Result<Vec<Path>, Fault> {
    if d.abs() <= tol.mm() {
        return if path.closed() { winds(path, tol).map(|_| vec![path.clone()]) } else { Ok(vec![path.clone()]) };
    }
    let path = &bent(path, tol)?;
    if !path.closed() {
        return resolved(d, tol, |d| open(path, d, join, tol));
    }
    if let Some(inner) = inset(path, d, tol) {
        return inner.map(|ring| vec![ring]);
    }
    let way = winds(path, tol)?;
    resolved(d, tol, |d| closed(path, way, d, join, tol))
}

/// How many times the tolerance a distance may give way in [`resolved`].
const GIVES: [f64; 6] = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0];

/// What `made` makes of a distance, or of the nearest one that resolves. Within some millionths of a millimetre of a
/// distance at which the outline changes its shape, pieces no longer than the tolerance are left, whose direction says
/// nothing, and the arrangement refuses them. Close beside it, on either side, there are none.
pub(crate) fn resolved<T>(d: f64, tol: Tol, mut made: impl FnMut(f64) -> Result<T, Fault>) -> Result<T, Fault> {
    let hair =
        |why: &Fault| matches!(why, Fault::Arranged(_) | Fault::Refused(Refusal::Degenerate | Refusal::OffCircle));
    let first = made(d);
    if !first.as_ref().is_err_and(hair) {
        return first;
    }
    // Away from 0 first: the same for a path run backwards on its other side.
    let near = GIVES.iter().flat_map(|by| [*by, -by]).map(|by| d + (by * tol.mm()).copysign(by * d));
    near.filter(|near| near * d > 0.0).map(made).find(|made| !made.as_ref().is_err_and(hair)).unwrap_or(first)
}

/// The raw offset winds round a point as often as the path does, less once on the left for every strip and join that
/// covers it. What is left inside the path, or what is added outside it, is where that is still positive (the winding
/// rule of Chen and McMains 2005).
fn closed(path: &Path, way: i32, d: f64, join: Join, tol: Tol) -> Result<Vec<Path>, Fault> {
    let raw = raw(path, d, join, tol)?;
    if raw.circle().is_some() {
        return Ok(vec![raw]);
    }
    let g = arrange(raw.curves(), tol)?;
    let winding = g.windings(raw.curves());
    let loops = g.outline_of(|f| winding[f] * way > 0);
    if loops.is_empty() {
        return Err(Fault::Collapsed);
    }
    loops
        .into_iter()
        .map(|mut cycle| {
            if way < 0 {
                cycle.reverse();
                cycle.iter_mut().for_each(|h| *h ^= 1);
            }
            whole(&g, &cycle, true, tol)
        })
        .collect()
}

/// Inside a convex polygon, each moved side is bounded by its two neighbours. If all sides still
/// run forwards, their ends already form the answer. If none has length left, nothing can fit.
/// Otherwise a side may meet a more distant neighbour and the full arrangement decides.
///
/// Going back to every original corner on a fine polygon would send thousands of lines across
/// one another near the centre. The normals must turn the same way exactly once to rule out stars.
pub(crate) fn inset(path: &Path, d: f64, tol: Tol) -> Option<Result<Path, Fault>> {
    let sides = path.curves();
    let Curve::Seg(last) = sides.last()? else { return None };
    if !path.closed() || d == 0.0 || !d.is_finite() {
        return None;
    }
    let mut corners = Vec::with_capacity(sides.len());
    let mut n = last.tangent(0.0).perp();
    let mut turns = 0;
    for side in sides {
        let Curve::Seg(s) = side else { return None };
        let m = s.tangent(0.0).perp();
        // Leave acute corners to the arrangement. The denominator of tip stays at least one.
        if n.cross(m) * d <= 0.0 || n.dot(m) < 0.0 {
            return None;
        }
        if n.y() < 0.0 && m.y() >= 0.0 {
            turns += 1;
        }
        corners.push(tip(s.a(), n, m, d));
        n = m;
    }
    if turns != 1 {
        return None;
    }
    let mut left = 0;
    for (i, side) in sides.iter().enumerate() {
        let along = corners[(i + 1) % sides.len()] - corners[i];
        if along.dot(side.tangent(0.0).vec()) > tol.mm() {
            left += 1;
        }
    }
    if left == 0 {
        return Some(Err(Fault::Collapsed));
    }
    if left != sides.len() {
        return None;
    }
    graph::start_polygon(&mut corners, d > 0.0);
    Some(crate::build::straight_loop(corners[0], corners[1..].iter().copied(), tol).map_err(Fault::from))
}

#[test]
fn turning_the_same_way_twice_does_not_make_a_convex_polygon() {
    let tol = Tol::RESOLUTION;
    let start = Point2::new(0.0, 0.0);
    let square = [(20.0, 0.0), (20.0, 20.0), (0.0, 20.0), (0.0, 0.0)];
    let once = square.map(|(x, y)| Span::Line { to: Point2::new(x, y) });
    let twice = Path::new(start, &[once, once].concat(), tol).unwrap();
    assert!(inset(&twice, 2.0, tol).is_none());
    assert!(matches!(path(&twice, 2.0, Join::Round, tol), Err(Fault::MeetsItself { .. })));
}

/// The raw offset together with the rest of the way round the path, about its ends and along its other side, runs
/// round everything nearer to it than `d`, a bevel's corner left out. What the raw offset has on that outline stays.
fn open(path: &Path, d: f64, join: Join, tol: Tol) -> Result<Vec<Path>, Fault> {
    let raw = raw(path, d, join, tol)?;
    let (spans, mine) = (path.curves(), raw.curves().len());
    let mut before = spans[spans.len() - 1];
    let mut chain = Chain::new(raw.end());
    for back in spans.iter().rev().map(Curve::reversed) {
        chain.corner(&before, &back, d, Join::Round, tol);
        chain.span(&back, d, tol);
        before = back;
    }
    chain.corner(&before, &spans[0], d, Join::Round, tol);
    let curves = [raw.curves(), chain.path(false, tol)?.curves()].concat();
    let g = arrange(&curves, tol)?;
    let winding = g.windings(&curves);
    let mut parts = Vec::new();
    for mut cycle in g.outline_of(|f| winding[f] != 0) {
        if d > 0.0 {
            cycle.reverse();
            cycle.iter_mut().for_each(|h| *h ^= 1);
        }
        let source = |h: usize| g.edges[h / 2].sources[0];
        let Some(first) = cycle.iter().position(|&h| source(h) >= mine) else {
            parts.push((0, 0.0, whole(&g, &cycle, true, tol)?));
            continue;
        };
        cycle.rotate_left(first);
        for part in cycle.split(|&h| source(h) >= mine).filter(|part| !part.is_empty()) {
            let made = whole(&g, part, false, tol)?;
            let from = source(part[0]);
            let along = curves[from].nearest(made.start()).map_or(0.0, |(t, _)| t);
            parts.push((from, along, made));
        }
    }
    if parts.is_empty() {
        return Err(Fault::Collapsed);
    }
    sort_by(&mut parts, |a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    Ok(parts.into_iter().map(|part| part.2).collect())
}

/// 1 for a closed path that runs counter-clockwise, −1 for a clockwise one; refused where it meets itself.
pub(crate) fn winds(path: &Path, tol: Tol) -> Result<i32, Fault> {
    let g = arrange(path.curves(), tol)?;
    let mut degree = vec![0; g.vertices.len()];
    for e in &g.edges {
        degree[e.from] += 1;
        degree[e.to] += 1;
    }
    if let Some(v) = degree.iter().position(|&n| n != 2) {
        return Err(Fault::MeetsItself { at: g.vertices[v] });
    }
    match g.windings(path.curves())[..] {
        [way @ (1 | -1)] => Ok(way),
        _ => Err(Fault::MeetsItself { at: path.start() }),
    }
}

/// Half-edges of the graph that follow each other, as a path; `closed` when the last leads to the first. Pieces that follow each other on one source, or on sources that overlap, are made
/// one span again where that span still passes their ends.
pub(crate) fn whole(g: &Graph, cycle: &[usize], closed: bool, tol: Tol) -> Result<Path, Fault> {
    let n = cycle.len();
    let half = |k: usize| cycle[k % n];
    let head = |k: usize| g.vertices[g.origin(half(k) ^ 1)];
    let runs_on = |k: usize| {
        let [a, b] = [k, k + 1].map(|k| &g.edges[half(k) / 2].sources);
        a.iter().any(|s| b.contains(s))
    };
    let span = |h: usize, to: Point2| match g.curve(h) {
        Curve::Arc(a) => Span::Arc { center: a.center(), to, ccw: a.ccw() },
        Curve::Free(f) => Span::Free { way: f.way(), to },
        _ => Span::Line { to },
    };
    let first = if closed { (0..n).find(|&k| !runs_on(k + n - 1)).unwrap_or(0) } else { 0 };
    let start = g.vertices[g.origin(half(first))];
    let mut spans: Vec<Span> = Vec::with_capacity(n);
    let mut k = first;
    while k < first + n {
        let last = (k..first + n - 1).find(|&k| !runs_on(k)).unwrap_or(first + n - 1);
        let from = spans.last().map_or(start, Span::to);
        // The graph numbers its edges alike whichever way the path runs, so its first one speaks for the run.
        let one = span((k..=last).map(half).min().expect("a run has a piece"), head(last));
        let passes = |made: Path| (k..last).all(|k| made.curves()[0].point_on(head(k), tol).is_some());
        if last > k && Path::new(from, &[one], tol).is_ok_and(passes) {
            spans.push(one);
        } else {
            spans.extend((k..=last).map(|k| span(half(k), head(k))));
        }
        k = last + 1;
    }
    Ok(Path::new(start, &spans, tol)?)
}

/// The left normal at a span's start and at its end.
fn normals(c: &Curve) -> [Dir2; 2] {
    match c {
        Curve::Seg(s) => [s.tangent(0.0).perp(); 2],
        Curve::Arc(a) => [a.start(), a.end()].map(|p| {
            let ray = Dir2::new(p - a.center()).expect("a radius has a direction");
            if a.ccw() { -ray } else { ray }
        }),
        Curve::Free(f) => [f.tangent(0.0).perp(), f.tangent(1.0).perp()],
        Curve::Circle(_) => unreachable!("a circle has no ends"),
    }
}

/// A span's ends, each `d` along its own left normal.
fn moved(c: &Curve, d: f64) -> [Point2; 2] {
    let (start, end) = c.ends().expect("a circle has no ends");
    let [n, m] = normals(c);
    [start + n * d, end + m * d]
}

/// Whether a span's offset can end at `tip` and not at `end`: the point is on it, and cuts off a quarter at most, so
/// that both its ends can be cut.
fn cut_by(c: &Curve, end: Point2, tip: Point2, d: f64, tol: Tol) -> bool {
    let (length, off) = match c {
        Curve::Arc(a) if vanishes(a, d, tol) => return false,
        Curve::Arc(a) => {
            let radius = end.distance(a.center());
            (radius * a.sweep().abs(), (tip.distance(a.center()) - radius).abs())
        }
        c => (c.length(), 0.0),
    };
    4.0 * tip.distance(end) <= length && 2.0 * off <= tol.mm()
}

/// The sine of the turn between two spans, positive to the left. At a cusp, where the second leaves back along the
/// first, the tangents do not tell the side and the bends do; it is 0 where those agree as well.
fn turn(c: &Curve, next: &Curve, tol: Tol) -> f64 {
    let ([_, n], [m, _]) = (normals(c), normals(next));
    let shorter = c.length().min(next.length());
    let turn = n.cross(m);
    if n.dot(m) > 0.0 || turn.abs() * shorter > tol.mm() {
        return turn;
    }
    let bend = |c: &Curve| match c {
        Curve::Arc(a) if a.ccw() => 1.0 / a.radius(),
        Curve::Arc(a) => -1.0 / a.radius(),
        _ => 0.0,
    };
    let part = -(bend(c) + bend(next));
    if part.abs() * shorter * shorter > 2.0 * tol.mm() { part.signum() } else { 0.0 }
}

/// Whether an arc's offset is at or past its centre.
fn vanishes(a: &Arc, d: f64, tol: Tol) -> bool {
    let out = if a.ccw() { -d } else { d };
    [a.start(), a.end()].iter().any(|p| p.distance(a.center()) + out <= tol.mm())
}

/// A raw offset as it grows: points, and the way from each to the next.
struct Chain {
    points: Vec<Point2>,
    ways: Vec<Way>,
}

/// Where neighbouring offsets meet along their tangents, at the distance divided by the cosine of half the turn.
fn tip(at: Point2, n: Dir2, m: Dir2, d: f64) -> Point2 {
    at + (n.vec() + m.vec()) * (d / (1.0 + n.dot(m)))
}

#[derive(Clone, Copy)]
enum Way {
    Line,
    /// `long` for more than half a turn, whose ends may meet with the arc still there.
    Arc {
        center: Point2,
        ccw: bool,
        long: bool,
    },
}

impl Chain {
    fn new(start: Point2) -> Self {
        Self { points: vec![start], ways: Vec::new() }
    }

    fn to(&mut self, way: Way, to: Point2) {
        self.ways.push(way);
        self.points.push(to);
    }

    /// The span's own offset, from the chain's last point.
    fn span(&mut self, c: &Curve, d: f64, tol: Tol) {
        let end = moved(c, d)[1];
        match c {
            Curve::Arc(a) if vanishes(a, d, tol) => {
                self.to(Way::Line, a.center());
                self.to(Way::Line, end);
            }
            Curve::Arc(a) => {
                self.to(Way::Arc { center: a.center(), ccw: a.ccw(), long: a.sweep().abs() > PI }, end);
            }
            _ => self.to(Way::Line, end),
        }
    }

    /// The way round the corner between two spans, to where the second one's offset starts.
    fn corner(&mut self, c: &Curve, next: &Curve, d: f64, join: Join, tol: Tol) {
        let (at, [_, n], [m, _]) = (next.ends().expect("a span has ends").0, normals(c), normals(next));
        let to = at + m * d;
        // Turning to the other side opens a gap. So does turning straight back, to either side.
        let (turn, along) = (turn(c, next, tol), n.dot(m));
        let gap = turn * d < 0.0 || (turn == 0.0 && along < 0.0);
        let tip = tip(at, n, m, d);
        let last = self.points.last_mut().expect("a chain has a start");
        let apart = last.distance(to);
        // A gap whose ends both lie within the tolerance of the tip has no room for a join.
        let closes = along > 0.0 && apart <= 2.0 * tol.mm();
        if apart > tol.mm() && (!gap || closes) {
            if cut_by(c, *last, tip, d, tol) && cut_by(next, to, tip, d, tol) {
                *last = tip;
                return;
            }
            if !gap {
                self.to(Way::Line, at);
            }
        }
        match join {
            Join::Round if gap => self.to(Way::Arc { center: at, ccw: d < 0.0, long: false }, to),
            Join::Miter { limit } if gap && (1.0 + along) * limit * limit >= 2.0 => {
                // A segment runs on to the point itself; an arc goes on along its tangent.
                if let (Curve::Seg(_), Some(last)) = (c, self.points.last_mut()) {
                    *last = tip;
                } else {
                    self.to(Way::Line, tip);
                }
                if !matches!(next, Curve::Seg(_)) {
                    self.to(Way::Line, to);
                }
            }
            _ => self.to(Way::Line, to),
        }
    }

    /// Ends the chain of a closed path where it starts: at the miter point, when its last corner has one.
    fn close(&mut self) {
        self.points[0] = self.points[self.points.len() - 1];
    }

    /// The chain without the ways that have no length: the points either side of such a run become one, halfway
    /// between its ends, so a tangent join and a fillet offset by its own radius each leave a single point.
    fn path(mut self, closed: bool, tol: Tol) -> Result<Path, Fault> {
        let n = self.ways.len();
        let empty = |chain: &Self, i: usize| {
            !matches!(chain.ways[i], Way::Arc { long: true, .. })
                && chain.points[i].distance(chain.points[i + 1]) <= tol.mm()
        };
        let first = (0..n).find(|&i| !empty(&self, i)).ok_or(Fault::Collapsed)?;
        if closed {
            // Start on a way that is there, so that a run of empty ones is never cut in two.
            self.ways.rotate_left(first);
            self.points.pop();
            self.points.rotate_left(first);
            self.points.push(self.points[0]);
        }
        let mut points = Vec::with_capacity(n + 1);
        let mut ways = Vec::with_capacity(n);
        let mut i = 0;
        while i <= n {
            let from = i;
            while i < n && empty(&self, i) {
                i += 1;
            }
            points.push(match (from, i) {
                (0, _) if !closed => self.points[0],
                (_, i) if i == n && !closed => self.points[n],
                _ => self.points[from].midpoint(self.points[i]),
            });
            ways.extend(self.ways.get(i));
            i += 1;
        }
        if closed {
            points[0] = points[points.len() - 1];
        }
        let spans: Vec<_> = ways
            .iter()
            .zip(&points[1..])
            .map(|(way, &to)| match *way {
                Way::Line => Span::Line { to },
                Way::Arc { center, ccw, .. } => Span::Arc { center, to, ccw },
            })
            .collect();
        Ok(Path::new(points[0], &spans, tol)?)
    }
}
