//! Offsets: the curve at a distance to one side of another, a segment parallel and an arc concentric.
//!
//! A distance is measured to the left of the way the curve runs, so a negative one lies on its right. Run backwards on
//! the other side a curve or an open path has the same offset, to the bit: each point is worked out from its own
//! normal, never from a neighbour.

use crate::curve::{Arc, Circle, Curve, Refusal, Seg};
use crate::path::{Path, Refused, Span};
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir2, Point2};
use std::f64::consts::PI;

/// Why there is no offset at a distance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Nothing is left: on an arc's or a circle's inner side, at or past its radius or shorter than the tolerance.
    Collapsed,
    /// The offset is not a curve the plane keeps.
    Refused(Refusal),
}

impl From<Refusal> for Fault {
    fn from(why: Refusal) -> Self {
        Self::Refused(why)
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
    }
}

/// The raw offset of a path `d` mm to its left: every span's own offset, joined into one connected path. A closed path
/// is joined round its start as well.
///
/// It is not trimmed: where neighbours cross, on a corner's inner side, a segment joins their ends, and a segment
/// stands for an arc past its radius. Both stay within `d` of the path, so they never bound what lies `d` away from
/// it, and the winding round the raw offset still tells that apart (Chen and McMains 2005).
pub fn raw(path: &Path, d: f64, join: Join, tol: Tol) -> Result<Path, Fault> {
    if !d.is_finite() {
        return Err(Refusal::OutOfSpace.into());
    }
    if d == 0.0 {
        return Ok(path.clone());
    }
    if let Some(circle) = path.circle() {
        let Curve::Circle(c) = curve(&circle.into(), d, tol)? else { unreachable!("a circle's offset is a circle") };
        return Ok(Path::from_circle(c, tol)?);
    }
    let mut chain = Chain::new(moved(&path.curves()[0], d)[0]);
    let mut spans = path.curves().iter().peekable();
    while let Some(c) = spans.next() {
        chain.span(c, d, tol)?;
        if let Some(next) = spans.peek() {
            chain.corner(c, next, d, join);
        } else if path.closed() {
            chain.corner(c, &path.curves()[0], d, join);
            chain.close();
        }
    }
    chain.path(path.closed(), tol)
}

/// The left normal at a span's start and at its end.
fn normals(c: &Curve) -> [Dir2; 2] {
    match c {
        Curve::Seg(s) => [s.tangent(0.0).perp(); 2],
        Curve::Arc(a) => [a.start(), a.end()].map(|p| {
            let ray = Dir2::new(p - a.center()).expect("a radius has a direction");
            if a.ccw() { -ray } else { ray }
        }),
        Curve::Circle(_) => unreachable!("a circle has no ends"),
    }
}

/// A span's ends, each `d` along its own left normal.
fn moved(c: &Curve, d: f64) -> [Point2; 2] {
    let (start, end) = c.ends().expect("a circle has no ends");
    let [n, m] = normals(c);
    [start + n * d, end + m * d]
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
    fn span(&mut self, c: &Curve, d: f64, tol: Tol) -> Result<(), Fault> {
        let way = match c {
            Curve::Arc(a) if !vanishes(a, d, tol) => {
                Way::Arc { center: a.center(), ccw: a.ccw(), long: a.sweep().abs() > PI }
            }
            _ => Way::Line,
        };
        self.to(way, moved(c, d)[1]);
        Ok(())
    }

    /// The way round the corner between two spans, to where the second one's offset starts.
    fn corner(&mut self, c: &Curve, next: &Curve, d: f64, join: Join) {
        let (at, [_, n], [m, _]) = (next.ends().expect("a span has ends").0, normals(c), normals(next));
        let to = at + m * d;
        // Turning to the other side opens a gap. So does turning straight back, to either side.
        let (turn, along) = (n.cross(m), n.dot(m));
        let gap = turn * d < 0.0 || (turn == 0.0 && along < 0.0);
        match join {
            Join::Round if gap => self.to(Way::Arc { center: at, ccw: d < 0.0, long: false }, to),
            // The miter point is 1 / cos(half the turn) times the distance from the corner.
            Join::Miter { limit } if gap && (1.0 + along) * limit * limit >= 2.0 => {
                let tip = at + (n.vec() + m.vec()) * (d / (1.0 + along));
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
