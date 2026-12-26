//! Two arcs in place of a piece of a curve: what an offset, or a file of lines and arcs, has for a curve that is neither.
//!
//! They run along the piece at both of its ends and have one direction where they meet, so a chain of them is smooth.

use crate::curve::{Curve, Free};
use crate::path::{Path, Refused, Span};
use ludwig_math::tol::{EXTENT, RESOLUTION, Tol};
use ludwig_math::vec::{Point2, Vec2};

/// How far the arcs that stand for a curve may lie from it, in mm at true size.
pub const WITHIN: f64 = 0.01;
/// A bow this low is a straight line.
pub const FLAT: f64 = WITHIN / 10.0;
/// Points of a piece that are measured against its arcs; between them they may lie a little farther, so they are held
/// to nine tenths.
const SAMPLES: u8 = 10;
/// Halvings of a stretch: enough to bring one as wide as model space below the resolution.
const HALVINGS: u8 = 48;

/// Two arcs from one point to another.
pub struct Biarc {
    from: Point2,
    pub spans: [Span; 2],
    along: Vec2,
}

impl Biarc {
    /// From `from`, leaving along the unit `out`, to `to`, coming along the unit `back`. `None` where the piece turns by
    /// more than a third of a circle, or an arc would be too short or its centre outside model space.
    pub fn new(from: Point2, out: Vec2, to: Point2, back: Vec2) -> Option<Biarc> {
        let (chord, both, turn) = (to - from, out + back, out.dot(back));
        if turn < -0.5 {
            return None;
        }
        // The arcs' tangents are all this long, so that they meet halfway between these two corners.
        let ahead = chord.dot(both);
        let long = chord.dot(chord) / (ahead + (ahead * ahead + 2.0 * (1.0 - turn) * chord.dot(chord)).sqrt());
        let (a, b) = (from + out * long, to - back * long);
        let join = a.midpoint(b);
        if from.distance(join) <= RESOLUTION * 10.0 || join.distance(to) <= RESOLUTION * 10.0 {
            return None;
        }
        Some(Biarc { from, spans: [bend(from, out, join, join)?, bend(to, back, join, to)?], along: b - a })
    }

    /// Whether the piece, given by its points from share 0 to 1, lies as close to the arcs as they must.
    pub fn fits(&self, point: impl Fn(f64) -> Point2) -> bool {
        self.strays(point).all(|off| off <= WITHIN)
    }

    /// The farthest that the piece, given like that, lies from the arcs.
    pub fn off(&self, point: impl Fn(f64) -> Point2) -> f64 {
        self.strays(point).fold(0.0, f64::max)
    }

    /// How far some of the piece's points lie from the arcs, and a tenth more for those between them.
    fn strays(&self, point: impl Fn(f64) -> Point2) -> impl Iterator<Item = f64> {
        let join = self.spans[0].to();
        (1..SAMPLES).map(move |n| {
            let p = point(f64::from(n) / f64::from(SAMPLES));
            let first = (p - join).dot(self.along) < 0.0;
            let (start, span) = if first { (self.from, self.spans[0]) } else { (join, self.spans[1]) };
            let off = match span {
                Span::Arc { center, to, .. } => (p.distance(center) - to.distance(center)).abs(),
                span => off_line(p, start, span.to()),
            };
            off / 0.9
        })
    }
}

/// How far `p` lies from the line between `a` and `b`, its ends included.
pub fn off_line(p: Point2, a: Point2, b: Point2) -> f64 {
    let along = b - a;
    let t = (p - a).dot(along) / along.dot(along);
    p.distance(if t > 0.0 { a + along * t.min(1.0) } else { a })
}

/// The arc between `p`, where it runs along `along`, and `q`, as a span to `to`, one of them; `None` when its centre
/// lies outside model space.
fn bend(p: Point2, along: Vec2, q: Point2, to: Point2) -> Option<Span> {
    let chord = q - p;
    let aside = along.perp().dot(chord);
    if aside.abs() / 4.0 <= FLAT {
        return Some(Span::Line { to });
    }
    let center = p + along.perp() * (chord.dot(chord) / (2.0 * aside));
    let near = center.x.abs() < EXTENT && center.y.abs() < EXTENT;
    near.then_some(Span::Arc { center, to, ccw: aside > 0.0 })
}

/// The path with arcs within [`WITHIN`] for each free curve in it; any other as it is.
pub fn bent(path: &Path, tol: Tol) -> Result<Path, Refused> {
    if !path.curves().iter().any(|c| matches!(c, Curve::Free(_))) {
        return Ok(path.clone());
    }
    let mut out = Bent { at: path.start(), spans: Vec::new() };
    for curve in path.curves() {
        if let Curve::Free(free) = curve {
            for w in free.stretches().windows(2) {
                out.stretch(free, w[0], w[1], HALVINGS);
            }
            // A last piece too short to be kept: the one before it ends there.
            if let Some(Span::Line { to } | Span::Arc { to, .. }) = out.spans.last_mut() {
                *to = free.end();
            }
            out.at = free.end();
        } else {
            out.push(Span::of(curve));
        }
    }
    Path::new(path.start(), &out.spans, tol)
}

struct Bent {
    at: Point2,
    spans: Vec<Span>,
}

impl Bent {
    fn push(&mut self, span: Span) {
        self.at = span.to();
        self.spans.push(span);
    }

    fn stretch(&mut self, free: &Free, s: f64, e: f64, halvings: u8) {
        let (from, to) = (self.at, free.at(e));
        let at = |share: f64| free.at(s + (e - s) * share);
        if halvings == 0 || (1..4).all(|k| off_line(at(f64::from(k) / 4.0), from, to) <= FLAT / 2.0) {
            if from.distance(to) > RESOLUTION {
                self.push(Span::Line { to });
            }
            return;
        }
        let arcs = Biarc::new(from, free.tangent(s).vec(), to, free.tangent(e).vec());
        if let Some(arcs) = arcs.filter(|arcs| arcs.fits(at)) {
            return arcs.spans.into_iter().for_each(|span| self.push(span));
        }
        let mid = 0.5 * (s + e);
        self.stretch(free, s, mid, halvings - 1);
        self.stretch(free, mid, e, halvings - 1);
    }
}
