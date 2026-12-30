//! Two arcs in place of a piece of a curve: what an offset, or a file of lines and arcs, has for a curve that is neither.
//!
//! They run along the piece at both of its ends and have one direction where they meet, so a chain of them is smooth.

use crate::curve::{Curve, Free};
use crate::path::{Path, Refused, Span};
use ludwig_math::free::Way;
use ludwig_math::tol::{EXTENT, RESOLUTION, Tol};
use ludwig_math::vec::{Point2, Vec2};
use std::f64::consts::TAU;

/// How far the arcs that stand for a curve may lie from it, in mm at true size.
pub const WITHIN: f64 = 0.01;
/// A bow this low is a straight line.
pub const FLAT: f64 = WITHIN / 10.0;
/// The bow by the length of a stretch that is a straight line even where nothing may show between two pieces: they turn by a
/// ten-millionth there.
const STRAIGHT: f64 = 2.5e-8;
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
        Self::with(from, out, to, back, false)
    }

    /// The same; `smooth` where a low bow stays an arc, so that it goes on in one direction on both sides.
    fn with(from: Point2, out: Vec2, to: Point2, back: Vec2, smooth: bool) -> Option<Biarc> {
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
        let spans = [bend(from, out, join, join, smooth)?, bend(to, back, join, to, smooth)?];
        Some(Biarc { from, spans, along: b - a })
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

/// How low the bow of a stretch this long is where a straight line stands for it. One under a tenth of a millimetre long is too
/// short for more.
fn flat(long: f64, smooth: bool) -> f64 {
    if smooth && long > 10.0 * WITHIN { FLAT.min(long * STRAIGHT) } else { FLAT }
}

/// The arc between `p`, where it runs along `along`, and `q`, as a span to `to`, one of them; `None` when its centre
/// lies outside model space.
fn bend(p: Point2, along: Vec2, q: Point2, to: Point2, smooth: bool) -> Option<Span> {
    let chord = q - p;
    let aside = along.perp().dot(chord);
    let bow = aside.abs() / 4.0;
    if bow <= flat(chord.length(), smooth) {
        return Some(Span::Line { to });
    }
    let center = p + along.perp() * (chord.dot(chord) / (2.0 * aside));
    if center.x.abs() < EXTENT && center.y.abs() < EXTENT {
        return Some(Span::Arc { center, to, ccw: aside > 0.0 });
    }
    (bow <= FLAT).then_some(Span::Line { to })
}

/// The path with arcs within [`WITHIN`] for each free curve in it; any other as it is.
pub fn bent(path: &Path, tol: Tol) -> Result<Path, Refused> {
    if !path.curves().iter().any(|c| matches!(c, Curve::Free(_))) {
        return Ok(path.clone());
    }
    let mut out = Bent { at: path.start(), spans: Vec::new(), smooth: false };
    for curve in path.curves() {
        if let Curve::Free(free) = curve {
            for w in free.stretches().windows(2) {
                out.stretch(free, w[0], w[1], HALVINGS);
            }
            out.end(free.end());
        } else {
            out.push(Span::of(curve));
        }
    }
    Path::new(path.start(), &out.spans, tol)
}

/// The arcs of a solid's side that is drawn with a free curve, end to end and within [`WITHIN`] of it. They run on from each other
/// as smoothly as the curve does, or within 0.00003 of a radian where an arc would have its centre outside model space, so no line
/// shows between the faces they make. An ellipse is parted at the same angles in any piece
/// of it: two solids that follow one ellipse lie on the same arcs, but for the last at either end.
pub fn smooth(free: &Free, tol: Tol) -> Result<Vec<Curve>, Refused> {
    let mut out = Bent { at: free.start(), spans: Vec::new(), smooth: true };
    let parted = if let Way::Ellipse { .. } = free.way() { quartered(free) } else { free.stretches() };
    for w in parted.windows(2) {
        out.stretch(free, w[0], w[1], HALVINGS);
    }
    out.end(free.end());
    Ok(Path::new(free.start(), &out.spans, tol)?.curves().to_vec())
}

/// The parameters that part a piece of an ellipse where arcs part the whole one, 0 and 1 among them.
fn quartered(piece: &Free) -> Vec<f64> {
    let Way::Ellipse { center, long, ccw, .. } = piece.way() else { return vec![0.0, 1.0] };
    let far = center + long;
    let whole = Free::stored(far, piece.way(), far, 0.0, if ccw { TAU } else { -TAU });
    let start = piece.from() / whole.sweep();
    let (start, much) = (start - start.floor(), piece.sweep() / whole.sweep());
    let mut out = vec![0.0];
    // Once more round for a piece that goes on past where the whole one starts.
    for (round, quarter) in (0..2_u8).flat_map(|round| (0..4_u8).map(move |quarter| (f64::from(round), quarter))) {
        let from = f64::from(quarter) / 4.0;
        let part = [start - round, start - round + much];
        out.extend(knots(&whole, [from, from + 0.25], part, HALVINGS).into_iter().map(|t| (t + round - start) / much));
    }
    // A short end goes with the piece beside it: it would have no direction to hold. Both ends are judged before either goes, so that
    // the piece is parted alike the other way along it.
    let short = |ends: [f64; 3]| (ends[1] - ends[0]).abs() < (ends[2] - ends[1]).abs() / 4.0;
    let first = matches!(out[..], [a, b, c, ..] if short([a, b, c]));
    if matches!(out[..], [.., c, b, a] if short([a, b, c])) {
        out.remove(out.len() - 2);
    }
    if first {
        out.remove(1);
    }
    out
}

/// Where the arcs of a stretch of a whole ellipse end that reach into `part`, the last of them cut off there.
fn knots(whole: &Free, [s, e]: [f64; 2], part: [f64; 2], halvings: u8) -> Vec<f64> {
    if e.min(part[1]) - s.max(part[0]) <= 1e-12 {
        return Vec::new();
    }
    let mut arcs = Bent { at: whole.at(s), spans: Vec::new(), smooth: true };
    if halvings == 0 || arcs.fits(whole, s, e) {
        return vec![if part[1] - e <= 1e-12 { part[1] } else { e }];
    }
    let mid = 0.5 * (s + e);
    [[s, mid], [mid, e]].into_iter().flat_map(|half| knots(whole, half, part, halvings - 1)).collect()
}

struct Bent {
    at: Point2,
    spans: Vec<Span>,
    /// Whether nothing may show between two pieces.
    smooth: bool,
}

impl Bent {
    fn push(&mut self, span: Span) {
        self.at = span.to();
        self.spans.push(span);
    }

    /// The last piece ends at `end`: one too short to be kept leaves that to the one before it.
    fn end(&mut self, end: Point2) {
        if let Some(Span::Line { to } | Span::Arc { to, .. }) = self.spans.last_mut() {
            *to = end;
        }
        self.at = end;
    }

    fn stretch(&mut self, free: &Free, s: f64, e: f64, halvings: u8) {
        if self.fits(free, s, e) {
            return;
        }
        if halvings == 0 {
            let to = free.at(e);
            if self.at.distance(to) > RESOLUTION {
                self.push(Span::Line { to });
            }
            return;
        }
        let mid = 0.5 * (s + e);
        self.stretch(free, s, mid, halvings - 1);
        self.stretch(free, mid, e, halvings - 1);
    }

    /// Takes a line or two arcs for this stretch where they lie close enough to it.
    fn fits(&mut self, free: &Free, s: f64, e: f64) -> bool {
        let (from, to) = (self.at, free.at(e));
        let at = |share: f64| free.at(s + (e - s) * share);
        let flat = flat(from.distance(to), self.smooth);
        if (1..4).all(|k| off_line(at(f64::from(k) / 4.0), from, to) <= flat / 2.0) {
            if from.distance(to) > RESOLUTION {
                self.push(Span::Line { to });
            }
            return true;
        }
        let arcs = Biarc::with(from, free.tangent(s).vec(), to, free.tangent(e).vec(), self.smooth);
        let arcs = arcs.filter(|arcs| arcs.fits(at));
        let fits = arcs.is_some();
        arcs.into_iter().flat_map(|arcs| arcs.spans).for_each(|span| self.push(span));
        fits
    }
}
