//! A dimension's drawing (G4), derived from its two points, its number and the number's height: the line between
//! the points running a little past them, an extension line and a tick across each end, and the number centred on
//! the reading side, upright: left to right, or bottom to top when plumb.

use crate::model::Dimension;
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

/// How a dimension reads: along `t`, its number on the `up` side, from `from` to `to`.
struct Axes {
    t: Vec2,
    up: Vec2,
    from: Point2,
    to: Point2,
}

fn axes(d: &Dimension) -> Axes {
    let v = d.b - d.a;
    let len = v.length();
    let t = if len > 0.0 { v * (1.0 / len) } else { Vec2::new(1.0, 0.0) };
    // Read from below or from the right: never right to left, never downwards.
    if t.x < 0.0 || (t.x == 0.0 && t.y < 0.0) {
        Axes { t: t * -1.0, up: (t * -1.0).perp(), from: d.b, to: d.a }
    } else {
        Axes { t, up: t.perp(), from: d.a, to: d.b }
    }
}

/// The number's width, sheet units; an empty number keeps a place two figures wide, to be tapped and typed in.
fn width(d: &Dimension) -> f64 {
    let n = d.text.chars().count();
    (if n == 0 { 2 } else { n }) as f64 * FIGURE * d.em
}

/// The marks as segments: the line and the two extension lines, then the two ticks (drawn bolder).
pub fn marks(d: &Dimension) -> ([[Point2; 2]; 3], [[Point2; 2]; 2]) {
    let Axes { t, up, from, to } = axes(d);
    let e = d.em;
    let ext = |p: Point2| [p - up * (REACH * e), p + up * (REACH * e)];
    let slash = (t + up) * (TICK * FRAC_1_SQRT_2 * e);
    let tick = |p: Point2| [p - slash, p + slash];
    ([[from - t * (PAST * e), to + t * (PAST * e)], ext(from), ext(to)], [tick(from), tick(to)])
}

/// Where the number is set: the painter's frame (its top left, one em along, one em down) and its box, clockwise
/// from the top left.
pub struct Slot {
    pub frame: [Point2; 3],
    pub corners: [Point2; 4],
}

pub fn slot(d: &Dimension) -> Slot {
    let Axes { t, up, from, to } = axes(d);
    let e = d.em;
    let w = t * width(d);
    let top = from.midpoint(to) - w * 0.5 + up * ((GAP + BASELINE) * e);
    let down = up * -(BASELINE * e);
    Slot { frame: [top, top + t * e, top + up * -e], corners: [top, top + w, top + w + down, top + down] }
}

/// What it covers, clockwise from the top left on its reading side: the line past its points, the extension lines,
/// the number.
pub fn quad(d: &Dimension) -> [Point2; 4] {
    let Axes { t, up, from, to } = axes(d);
    let (e, len, w) = (d.em, (to - from).dot(t), width(d));
    let (s0, s1) = ((-PAST * e).min((len - w) / 2.0), (len + PAST * e).max((len + w) / 2.0));
    let (lo, hi) = (-REACH * e, (GAP + BASELINE) * e);
    let at = |s: f64, h: f64| from + t * s + up * h;
    [at(s0, hi), at(s1, hi), at(s1, lo), at(s0, lo)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hit::winding;

    fn dim(a: (f64, f64), b: (f64, f64), text: &str) -> Dimension {
        let (a, b) = (Point2::new(a.0, a.1), Point2::new(b.0, b.1));
        Dimension { a, b, text: text.into(), em: 4.0, scale: 0.5 }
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
        for (a, b, text) in [((0.0, 0.0), (100.0, 30.0), "104.40"), ((5.0, 5.0), (3.0, 9.0), "1 250")] {
            let d = dim(a, b, text);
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
