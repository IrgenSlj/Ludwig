//! A dimension's drawing (G4, M12), derived from its points, its placement, its number and the number's height: the
//! line running a little past its ends, an extension line and a tick at each end, and the number centred on the
//! reading side, upright: left to right, or bottom to top when plumb. Without a placement the line runs through the
//! points and the extension lines reach across it to both sides (the pad's); with one, the line passes through it
//! and each extension line runs from a small gap off its point to a little past the line (after ISO 129-1).

use crate::model::{Dimension, DimensionKind};
use crate::{Point2, Vec2};
use std::f64::consts::FRAC_1_SQRT_2;

/// In em: how far the extension lines reach to each side of the line, the line past its points, half a tick.
const REACH: f64 = 0.8;
const PAST: f64 = 0.4;
const TICK: f64 = 0.5;
/// In em: the gap from the line to the number's baseline, and the baseline below the number's top (the painter's).
const GAP: f64 = 0.3;
const BASELINE: f64 = 1.0;
/// A character's width in em, to centre the number: a note's estimate.
const FIGURE: f64 = 0.56;
/// In em, with a placement: the gap between a point and its extension line, and the extension line past the line.
const OFF: f64 = 0.3;
const OVER: f64 = 0.6;

/// How a dimension reads: along `t`, its number on the `up` side, its line from `from` to `to`, the feet of the
/// points `of[0]` and `of[1]` it measures.
struct Axes {
    t: Vec2,
    up: Vec2,
    from: Point2,
    to: Point2,
    of: [Point2; 2],
}

fn axes(d: &Dimension) -> Axes {
    let v = match d.kind {
        DimensionKind::Aligned => d.b - d.a,
        DimensionKind::Linear(along) => along,
    };
    let len = v.length();
    let t = if len > 0.0 { v * (1.0 / len) } else { Vec2::new(1.0, 0.0) };
    // The line's ends: the points themselves, or their feet on the line through the placement.
    let (a, b) = match (d.kind, d.at) {
        (DimensionKind::Aligned, None) => (d.a, d.b),
        (_, at) => {
            let base = at.unwrap_or(d.a);
            let foot = |p: Point2| base + t * (p - base).dot(t);
            (foot(d.a), foot(d.b))
        }
    };
    // Read from below or from the right: never right to left, never downwards.
    if t.x < 0.0 || (t.x == 0.0 && t.y < 0.0) {
        Axes { t: t * -1.0, up: (t * -1.0).perp(), from: b, to: a, of: [d.b, d.a] }
    } else {
        Axes { t, up: t.perp(), from: a, to: b, of: [d.a, d.b] }
    }
}

/// The number's width, sheet units; an empty number keeps a place two figures wide, to be tapped and typed in.
fn width(d: &Dimension) -> f64 {
    let n = d.text.chars().count();
    (if n == 0 { 2 } else { n }) as f64 * FIGURE * d.em
}

/// The marks as segments: the line and the two extension lines, then the two ticks (drawn bolder).
pub fn marks(d: &Dimension) -> ([[Point2; 2]; 3], [[Point2; 2]; 2]) {
    let Axes { t, up, from, to, of } = axes(d);
    let e = d.em;
    let ext = |foot: Point2, p: Point2| match d.at {
        None => [foot - up * (REACH * e), foot + up * (REACH * e)],
        Some(_) => {
            let v = foot - p;
            let gap = v.length();
            let n = if gap > 0.0 { v * (1.0 / gap) } else { up };
            [p + n * (OFF * e).min(gap), foot + n * (OVER * e)]
        }
    };
    let slash = (t + up) * (TICK * FRAC_1_SQRT_2 * e);
    let tick = |p: Point2| [p - slash, p + slash];
    ([[from - t * (PAST * e), to + t * (PAST * e)], ext(from, of[0]), ext(to, of[1])], [tick(from), tick(to)])
}

/// Where the number is set: the painter's frame (its top left, one em along, one em down) and its box, clockwise
/// from the top left.
pub struct Slot {
    pub frame: [Point2; 3],
    pub corners: [Point2; 4],
}

pub fn slot(d: &Dimension) -> Slot {
    let Axes { t, up, from, to, .. } = axes(d);
    let e = d.em;
    let w = t * width(d);
    let top = from.midpoint(to) - w * 0.5 + up * ((GAP + BASELINE) * e);
    let down = up * -(BASELINE * e);
    Slot { frame: [top, top + t * e, top + up * -e], corners: [top, top + w, top + w + down, top + down] }
}

/// What it covers, clockwise from the top left on its reading side: the box along its line round its marks and its
/// number.
pub fn quad(d: &Dimension) -> [Point2; 4] {
    let Axes { t, up, from, .. } = axes(d);
    let ((lines, ticks), corners) = (marks(d), slot(d).corners);
    let points = lines.iter().chain(&ticks).flatten().chain(&corners);
    let (mut s, mut h) = ([f64::INFINITY, f64::NEG_INFINITY], [f64::INFINITY, f64::NEG_INFINITY]);
    for p in points {
        let (u, v) = ((*p - from).dot(t), (*p - from).dot(up));
        (s[0], s[1], h[0], h[1]) = (s[0].min(u), s[1].max(u), h[0].min(v), h[1].max(v));
    }
    let at = |s: f64, h: f64| from + t * s + up * h;
    [at(s[0], h[1]), at(s[1], h[1]), at(s[1], h[0]), at(s[0], h[0])]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hit::winding;

    fn dim(a: (f64, f64), b: (f64, f64), text: &str) -> Dimension {
        let (a, b) = (Point2::new(a.0, a.1), Point2::new(b.0, b.1));
        Dimension::new(a, b, text.into(), 4.0, 0.5)
    }

    /// Horizontal, from (0, 0) to (100, 30), its line through (50, -20).
    fn placed() -> Dimension {
        let d = dim((0.0, 0.0), (100.0, 30.0), "100");
        Dimension { kind: DimensionKind::Linear(Vec2::new(1.0, 0.0)), at: Some(Point2::new(50.0, -20.0)), ..d }
    }

    #[test]
    fn a_placed_dimension_runs_its_line_through_the_placement_and_its_extension_lines_off_its_points() {
        let d = placed();
        assert_eq!(d.length(), 100.0);
        let ([line, ea, eb], _) = marks(&d);
        assert_eq!((line[0], line[1]), (Point2::new(-1.6, -20.0), Point2::new(101.6, -20.0)), "past its ends");
        // From a gap off each point to a little past the line, downwards to it.
        assert_eq!((ea[0], ea[1]), (Point2::new(0.0, -1.2), Point2::new(0.0, -22.4)));
        assert_eq!((eb[0], eb[1]), (Point2::new(100.0, 28.8), Point2::new(100.0, -22.4)));
        let s = slot(&d);
        assert!(s.frame[0].y > -20.0 && near(s.frame[1] - s.frame[0], Vec2::new(4.0, 0.0)), "above, left to right");
    }

    fn near(v: Vec2, w: Vec2) -> bool {
        (v - w).length() < 1e-9
    }

    #[test]
    fn the_number_reads_from_below_or_the_right_whichever_way_it_was_drawn() {
        for (a, b) in [((0.0, 0.0), (100.0, 0.0)), ((100.0, 0.0), (0.0, 0.0))] {
            let s = slot(&dim(a, b, "2.40"));
            assert!(near(s.frame[1] - s.frame[0], Vec2::new(4.0, 0.0)), "left to right");
            assert_eq!(s.frame[0].y, (GAP + BASELINE) * 4.0, "above the line");
            assert!((s.frame[0].x + 2.0 * 4.0 * FIGURE - 50.0).abs() < 1e-9, "centred");
        }
        for (a, b) in [((0.0, 0.0), (0.0, 100.0)), ((0.0, 100.0), (0.0, 0.0))] {
            let s = slot(&dim(a, b, "2.40"));
            assert!(near(s.frame[1] - s.frame[0], Vec2::new(0.0, 4.0)), "bottom to top");
            assert!(s.frame[0].x < 0.0, "on the left of the line");
        }
    }

    #[test]
    fn it_covers_its_marks_and_its_number_even_when_wider_than_the_line() {
        let cases = [((0.0, 0.0), (100.0, 30.0), "104.40"), ((5.0, 5.0), (3.0, 9.0), "1 250")];
        for d in cases.map(|(a, b, text)| dim(a, b, text)).into_iter().chain([placed()]) {
            let text = d.text.clone();
            let q = quad(&d);
            let (lines, ticks) = marks(&d);
            let inside = |p: Point2| {
                // Grown a hair so points on the edge count.
                let c = q[0].midpoint(q[2]);
                winding(p + (c - p) * 1e-9, &q) != 0
            };
            let points = lines.iter().chain(&ticks).flatten().chain(&slot(&d).corners).copied().collect::<Vec<_>>();
            assert!(points.into_iter().all(inside), "{text}");
        }
    }
}
