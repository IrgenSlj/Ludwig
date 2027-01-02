//! A dimension's drawing (G4, M12), derived from its points, its placement, its number and the number's height,
//! with the number centred on the reading side, upright: left to right, or bottom to top when plumb.
//!
//! - Aligned and linear: the line runs a little past its ends, with an extension line and a tick at each. Without
//!   a placement the line runs through the points and the extension lines reach across it to both sides (the
//!   pad's); with one, the line passes through it and each extension line runs from a small gap off its point to a
//!   little past the line (after ISO 129-1).
//! - Radius: the line along the radius through its point, an arrowhead on the curve, `R` before the number; out to
//!   the number where the placement lies outside.
//! - Diameter: the line across the circle through its point, an arrowhead on the curve at each end, `Ø` before the
//!   number.
//! - Angle and arc length: the line an arc about the centre through the placement, an arrowhead at each end, an
//!   extension line along each radius where the arc does not reach its point; the arc length's sign before its
//!   number, drawn, since no face carries it.
//! - Level mark: a line level with its point to where the mark stands, an open triangle with its tip on that line, and the
//!   height over the line on top of it, on the side away from the point.
//! - Leader: a line from its arrowhead to the words, which stand upright over a line under them, on the side away from the
//!   point (after ISO 128-22).

use crate::model::{BASELINE, CAPITAL, Dimension, DimensionKind};
use crate::{Dir2, Point2, Vec2};
use ludwig_math::num;
use ludwig_plane::letter;
use std::f64::consts::FRAC_1_SQRT_2;

/// In em: how far the extension lines reach to each side of the line, the line past its points, half a tick.
const REACH: f64 = 0.8;
const PAST: f64 = 0.4;
const TICK: f64 = 0.5;
/// In em: the gap from the line to the number's base line, and the number's lettering height.
const GAP: f64 = 0.3;
const HEIGHT: f64 = CAPITAL;
/// In em: a character's width in the hand's font, a note's estimate, for a number the lettering cannot set.
const FIGURE: f64 = 0.56;
/// In em, with a placement: the gap between a point and its extension line, and the extension line past the line.
const OFF: f64 = 0.3;
const OVER: f64 = 0.6;
/// An arrowhead's length in em, and its half-width over its length: tan 15°, a closed head of 30°.
const HEAD: f64 = 0.8;
const SPREAD: f64 = 0.267_949_192_431_122_7;
/// In em: the room the arc-length sign takes before its number, and how far its line lies outside the arc when no
/// placement says.
const SIGN: f64 = 0.8;
const ROOM: f64 = 2.0;
/// In em: how high a level mark's triangle is, and half its width.
const MARK: f64 = 0.7;

/// A dimension's marks, in sheet units: thin lines and arcs, ticks drawn bolder, and filled arrowheads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    pub lines: Vec<[Point2; 2]>,
    /// Each from its start about its centre to its end, counter-clockwise.
    pub arcs: Vec<[Point2; 3]>,
    pub ticks: Vec<[Point2; 2]>,
    /// Each its tip, then the two corners of its base.
    pub heads: Vec<[Point2; 3]>,
}

/// How a dimension's number reads: along `t`, on the `up` side, centred over `mid`; `origin` is where its box is
/// measured from.
#[derive(Clone, Copy)]
struct Reading {
    t: Vec2,
    up: Vec2,
    mid: Point2,
    origin: Point2,
}

/// Whether a direction reads right to left or downwards, so that its text turns round.
fn turned(t: Vec2) -> bool {
    t.x < 0.0 || (t.x == 0.0 && t.y < 0.0)
}

/// Along `t` or against it, whichever reads from below or from the right, centred over `mid`.
fn read(t: Vec2, mid: Point2) -> Reading {
    let t = if turned(t) { t * -1.0 } else { t };
    Reading { t, up: t.perp(), mid, origin: mid }
}

/// The unit vector from `a` towards `p`; +x where they meet.
fn toward(a: Point2, p: Point2) -> Vec2 {
    let v = p - a;
    let len = v.length();
    if len > 0.0 { v * (1.0 / len) } else { Vec2::new(1.0, 0.0) }
}

/// `u` turned counter-clockwise by `angle` radians.
fn turn(u: Vec2, angle: f64) -> Vec2 {
    let (s, c) = (num::sin(angle), num::cos(angle));
    Vec2::new(u.x * c - u.y * s, u.x * s + u.y * c)
}

/// The counter-clockwise turn from `u` to `v`, in `[0, 2π)`.
fn between(u: Vec2, v: Vec2) -> f64 {
    num::normalize_angle(num::atan2(u.cross(v), u.dot(v)))
}

/// An arrowhead with its tip at `tip` and its base back along the unit vector `back`.
fn head(tip: Point2, back: Vec2, e: f64) -> [Point2; 3] {
    let base = tip + back * (HEAD * e);
    let side = back.perp() * (HEAD * SPREAD * e);
    [tip, base + side, base - side]
}

/// An extension line from a gap off `p` to a little past `foot`, along the way from one to the other.
fn extension(p: Point2, foot: Point2, e: f64) -> Option<[Point2; 2]> {
    let v = foot - p;
    let gap = v.length();
    let n = (gap > 0.0).then(|| v * (1.0 / gap))?;
    Some([p + n * (OFF * e).min(gap), foot + n * (OVER * e)])
}

/// The marks an aligned or linear dimension draws, and how it reads.
fn straight(d: &Dimension) -> (Reading, Marks) {
    let v = match d.kind {
        DimensionKind::Linear(along) => along,
        _ => d.b - d.a,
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
    let (from, to, of) = if turned(t) { (b, a, [d.b, d.a]) } else { (a, b, [d.a, d.b]) };
    let Reading { t, up, .. } = read(t, from);
    let reading = Reading { t, up, mid: from.midpoint(to), origin: from };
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
    let lines = vec![[from - t * (PAST * e), to + t * (PAST * e)], ext(from, of[0]), ext(to, of[1])];
    (reading, Marks { lines, ticks: vec![tick(from), tick(to)], ..Marks::default() })
}

/// Takes the lines away that lead from a distance's points to its line: it is then measured where its line is, with a short mark at each end.
pub(crate) fn simple(d: &mut Dimension) {
    let along = match d.kind {
        DimensionKind::Linear(along) => along,
        DimensionKind::Aligned => d.b - d.a,
        _ => return,
    };
    let (Some(at), long) = (d.at, along.length()) else { return };
    if long > 0.0 {
        let t = along * (1.0 / long);
        let foot = |p: Point2| at + t * (p - at).dot(t);
        (d.a, d.b, d.at) = (foot(d.a), foot(d.b), None);
        d.kind = DimensionKind::Linear(t);
    }
}

/// The marks a radius or a diameter draws, and how it reads: the number where the placement's foot lies on the
/// line, at the middle of a radius or the centre of a diameter without one.
fn radial(d: &Dimension) -> (Reading, Marks) {
    let (c, u, r, e) = (d.a, toward(d.a, d.b), d.a.distance(d.b), d.em);
    let across = d.kind == DimensionKind::Diameter;
    let near = if across { -r } else { 0.0 };
    let s = d.at.map_or(if across { 0.0 } else { 0.5 * r }, |p| (p - c).dot(u)).max(near);
    let half = 0.5 * width(d);
    let at = |s: f64| c + u * s;
    let mut marks = Marks::default();
    if s > r && !across {
        // Out from the curve to the number, the head on the curve from outside.
        marks.lines.push([d.b, at(s + half)]);
        marks.heads.push(head(d.b, u, e));
    } else {
        marks.lines.push([at(near.min(s - half)), at(r.max(s + half))]);
        marks.heads.push(head(d.b, u * -1.0, e));
        if across {
            marks.heads.push(head(at(-r), u, e));
        }
    }
    (read(u, at(s)), marks)
}

/// The marks an angle or an arc length draws, and how it reads: its line an arc about `a` through the placement,
/// through the nearer arm's point for an angle without one, or a little outside the arc for an arc length.
fn round(d: &Dimension) -> (Reading, Marks) {
    let (c, e, sweep) = (d.a, d.em, d.sweep());
    let end = d.c.unwrap_or(d.b);
    let (ub, uc) = (toward(c, d.b), toward(c, end));
    let arc = d.kind == DimensionKind::ArcLength;
    let r = c.distance(d.b);
    let fallback = if arc { r + ROOM * e } else { r.min(c.distance(end)) };
    let big = d.at.map(|p| c.distance(p)).filter(|x| *x > 0.0).unwrap_or(fallback);
    let (p, q) = (c + ub * big, c + uc * big);
    let mut marks = Marks { arcs: vec![[p, c, q]], ..Marks::default() };
    // The points the arc's ends stand for: an angle's arm points, which the arc meets itself when it lies inside
    // them; an arc length's ends on its arc.
    let feet = if arc { [c + ub * r, c + uc * r] } else { [d.b, end] };
    for (point, foot) in feet.into_iter().zip([p, q]) {
        if arc || c.distance(point) < big {
            marks.lines.extend(extension(point, foot, e));
        }
    }
    let step = (HEAD * e / big).min(0.5 * sweep);
    marks.heads.push(head(p, toward(p, c + turn(ub, step) * big), e));
    marks.heads.push(head(q, toward(q, c + turn(uc, -step) * big), e));
    let m = turn(ub, 0.5 * sweep);
    // Along the arc clockwise, so that its number stands outside it where that reads upright.
    (read(Vec2::new(m.y, -m.x), c + m * big), marks)
}

/// The side of `from` that `to` lies on along `t`, 1 where it is neither.
fn side(from: Point2, to: Point2, t: Vec2) -> f64 {
    if (to - from).dot(t) < 0.0 { -1.0 } else { 1.0 }
}

/// A line under the number from `start` to a side of it along `t`, a little longer than the number or than `least`.
fn shelf(d: &Dimension, start: Point2, t: Vec2, side: f64, least: f64) -> [Point2; 2] {
    [start, start + t * (side * (width(d) + 2.0 * GAP * d.em).max(least))]
}

/// The marks a level mark draws, and how it reads.
fn level(d: &Dimension, up: Vec2) -> (Reading, Marks) {
    let (t, e) = (Vec2::new(up.y, -up.x), d.em);
    let tip = d.a + t * d.at.map_or(0.0, |p| (p - d.a).dot(t));
    let (out, high) = (side(d.a, tip, t), up * (MARK * e));
    let half = t * (out * MARK * e);
    let shelf = shelf(d, tip + high - half, t, out, 2.0 * MARK * e);
    // From a gap off the point to past the tip, or only under the mark where it stands on the point.
    let off = d.a + t * (out * OFF * e);
    let from = if d.a.distance(tip) > (MARK + OFF) * e { off } else { tip - half };
    let lines = vec![[from, tip + half], [tip, tip + high - half], [tip, tip + high + half], shelf];
    (read(t, shelf[0].midpoint(shelf[1])), Marks { lines, ..Marks::default() })
}

/// The marks a leader draws, and how it reads: upright on the page however it was turned.
fn leader(d: &Dimension) -> (Reading, Marks) {
    let t = Vec2::new(1.0, 0.0);
    let shelf = shelf(d, d.b, t, side(d.a, d.b, t), 0.0);
    let heads = vec![head(d.a, toward(d.a, d.b), d.em)];
    (read(t, shelf[0].midpoint(shelf[1])), Marks { lines: vec![[d.a, d.b], shelf], heads, ..Marks::default() })
}

fn layout(d: &Dimension) -> (Reading, Marks) {
    match d.kind {
        DimensionKind::Level(up) => level(d, up),
        DimensionKind::Leader => leader(d),
        DimensionKind::Aligned | DimensionKind::Linear(_) => straight(d),
        DimensionKind::Radius | DimensionKind::Diameter => radial(d),
        DimensionKind::Angular | DimensionKind::ArcLength => round(d),
    }
}

/// The number as drawn: after `R` for a radius, `Ø` for a diameter.
pub fn shown(d: &Dimension) -> String {
    shown_as(d, &d.text)
}

fn shown_as(d: &Dimension, text: &str) -> String {
    // The words of a leader are true wherever its point went.
    if d.unresolved && d.kind != DimensionKind::Leader {
        return "UNRESOLVED".to_owned();
    }
    match d.kind {
        DimensionKind::Radius => format!("R{text}"),
        DimensionKind::Diameter => format!("Ø{text}"),
        _ => text.to_owned(),
    }
}

/// The number's lettering height, sheet units.
pub fn height(d: &Dimension) -> f64 {
    HEIGHT * d.em
}

/// The room before the number for a drawn sign, in em: the arc length's.
fn sign(d: &Dimension) -> f64 {
    if d.kind == DimensionKind::ArcLength { SIGN } else { 0.0 }
}

/// The number's width with its letter, sheet units, as lettered, or by the hand font's estimate when the lettering
/// lacks one of its characters; an empty number keeps a place two figures wide, to be tapped and typed in.
fn width(d: &Dimension) -> f64 {
    let shown = shown_as(d, if d.text.is_empty() { "00" } else { &d.text });
    letter::width(&shown, height(d)).unwrap_or_else(|_| shown.chars().count() as f64 * FIGURE * d.em)
}

/// The marks: the line, the extension lines and arcs, then the ticks and arrowheads, and an arc length's sign.
pub fn marks(d: &Dimension) -> Marks {
    let (r, mut marks) = layout(d);
    if sign(d) > 0.0 {
        // A low arc over the chord, before the number, its ends and middle in em above the base line.
        let (e, base) = (d.em, slot_at(d, r).corners[3]);
        let at = |along: f64, above: f64| base + r.t * (along * e) + r.up * (above * e);
        marks.arcs.push([at(0.7, 0.4), at(0.4, 0.275), at(0.1, 0.4)]);
    }
    marks
}

/// Where the number is set: the start of its base line after any sign, and the direction it reads; the hand font's
/// frame on that base line (its top left, one em along, one em down), for typing and for a number the lettering
/// cannot set; and its box with any sign before it, clockwise from the top left.
pub struct Slot {
    pub at: Point2,
    pub along: Dir2,
    pub frame: [Point2; 3],
    pub corners: [Point2; 4],
}

pub fn slot(d: &Dimension) -> Slot {
    slot_at(d, layout(d).0)
}

fn slot_at(d: &Dimension, r: Reading) -> Slot {
    let Reading { t, up, mid, .. } = r;
    let e = d.em;
    let room = sign(d) * e;
    let w = t * (width(d) + room);
    let base = mid - w * 0.5 + up * (GAP * e);
    let (top, at) = (base + up * (HEIGHT * e), base + t * room);
    let hand = at + up * (BASELINE * e);
    Slot {
        at,
        along: Dir2::new(t).unwrap_or(Dir2::X),
        frame: [hand, hand + t * e, hand + up * -e],
        corners: [top, top + w, base + w, base],
    }
}

/// What it covers, clockwise from the top left on its reading side: the box along its number round its marks and
/// its number.
pub fn quad(d: &Dimension) -> [Point2; 4] {
    let (r, _) = layout(d);
    let Reading { t, up, origin, .. } = r;
    let (marks, corners) = (marks(d), slot_at(d, r).corners);
    let mut points: Vec<Point2> = marks.lines.iter().chain(&marks.ticks).flatten().copied().collect();
    points.extend(marks.heads.iter().flatten().chain(&corners));
    for &[s, c, e] in &marks.arcs {
        // The ends, and wherever the arc reaches furthest along the box's sides.
        let (start, radius) = (toward(c, s), c.distance(s));
        let span = between(start, toward(c, e));
        let reach = [t, t * -1.0, up, up * -1.0].into_iter().filter(|u| between(start, *u) <= span);
        points.extend([s, e].into_iter().chain(reach.map(|u| c + u * radius)));
    }
    let (mut s, mut h) = ([f64::INFINITY, f64::NEG_INFINITY], [f64::INFINITY, f64::NEG_INFINITY]);
    for p in points {
        let (u, v) = ((p - origin).dot(t), (p - origin).dot(up));
        (s[0], s[1], h[0], h[1]) = (s[0].min(u), s[1].max(u), h[0].min(v), h[1].max(v));
    }
    let at = |s: f64, h: f64| origin + t * s + up * h;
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
        assert_eq!(d.measure(), crate::model::Measure::Length(100.0));
        let [line, ea, eb] = marks(&d).lines[..] else { panic!("three lines") };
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
            assert_eq!((s.along, s.at.y, s.frame[0].y), (Dir2::X, GAP * 4.0, (GAP + BASELINE) * 4.0), "above the line");
            let w = letter::width("2.40", HEIGHT * 4.0).unwrap();
            assert!((s.at.x + 0.5 * w - 50.0).abs() < 1e-9, "centred");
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
        let round = [
            round(DimensionKind::Radius, None, Some((30.0, 4.0))),
            round(DimensionKind::Diameter, None, None),
            round(DimensionKind::Angular, Some((-6.0, 8.0)), Some((-3.0, 14.0))),
            round(DimensionKind::ArcLength, Some((0.0, -10.0)), None),
        ];
        for d in cases.map(|(a, b, text)| dim(a, b, text)).into_iter().chain([placed()]).chain(round) {
            let q = quad(&d);
            let inside = |p: Point2| {
                // Grown a hair so points on the edge count.
                let c = q[0].midpoint(q[2]);
                winding(p + (c - p) * 1e-9, &q) != 0
            };
            let m = marks(&d);
            let mut points: Vec<Point2> = m.lines.iter().chain(&m.ticks).flatten().copied().collect();
            points.extend(m.heads.iter().flatten().chain(&slot(&d).corners));
            for &[s, c, e] in &m.arcs {
                let (start, span) = (toward(c, s), between(toward(c, s), toward(c, e)));
                points.extend((0..=64).map(|i| c + turn(start, span * f64::from(i) / 64.0) * c.distance(s)));
            }
            assert!(points.into_iter().all(inside), "{:?}", d.kind);
        }
    }

    /// About the centre (0, 0) through (10, 0), at a size of 1, its third point and its placement as given.
    fn round(kind: DimensionKind, c: Option<(f64, f64)>, at: Option<(f64, f64)>) -> Dimension {
        let p = |(x, y): (f64, f64)| Point2::new(x, y);
        Dimension { kind, c: c.map(p), at: at.map(p), em: 1.0, ..dim((0.0, 0.0), (10.0, 0.0), "10") }
    }

    #[test]
    fn a_radius_runs_from_its_centre_to_the_curve_or_out_to_its_number() {
        let d = round(DimensionKind::Radius, None, None);
        let m = marks(&d);
        assert_eq!(m.lines, vec![[Point2::new(0.0, 0.0), Point2::new(10.0, 0.0)]]);
        assert_eq!(m.heads[0][0], d.b, "the head on the curve");
        assert!(m.heads[0][1].x < 10.0, "from inside");
        assert_eq!(shown(&d), "R10");
        let out = Dimension { at: Some(Point2::new(20.0, 3.0)), ..d };
        let m = marks(&out);
        assert_eq!(
            m.lines,
            vec![[Point2::new(10.0, 0.0), Point2::new(20.0 + 0.5 * letter::width("R10", HEIGHT).unwrap(), 0.0)]],
            "out to its number"
        );
        assert!(m.heads[0][1].x > 10.0, "from outside");
    }

    #[test]
    fn a_diameter_crosses_its_circle_with_a_head_on_the_curve_at_each_end() {
        let d = round(DimensionKind::Diameter, None, None);
        let m = marks(&d);
        assert_eq!(m.lines, vec![[Point2::new(-10.0, 0.0), Point2::new(10.0, 0.0)]]);
        let tips: Vec<Point2> = m.heads.iter().map(|h| h[0]).collect();
        assert_eq!(tips, vec![Point2::new(10.0, 0.0), Point2::new(-10.0, 0.0)]);
        assert!(m.heads.iter().all(|h| h[1].x.abs() < 10.0), "from inside");
        assert_eq!(shown(&d), "Ø10");
    }

    #[test]
    fn an_angle_runs_its_arc_through_the_placement_with_its_number_outside() {
        let d = round(DimensionKind::Angular, Some((0.0, 10.0)), Some((3.0, 4.0)));
        let m = marks(&d);
        assert_eq!(m.arcs, vec![[Point2::new(5.0, 0.0), Point2::new(0.0, 0.0), Point2::new(0.0, 5.0)]]);
        assert!(m.lines.is_empty(), "the arc meets its arms inside their points");
        assert_eq!(
            m.heads.iter().map(|h| h[0]).collect::<Vec<_>>(),
            vec![Point2::new(5.0, 0.0), Point2::new(0.0, 5.0)]
        );
        let s = slot(&d);
        assert!(s.frame[0].distance(d.a) > 5.0, "outside the arc");
        let far = Dimension { at: Some(Point2::new(0.0, 15.0)), ..d };
        let m = marks(&far);
        assert_eq!(m.lines.len(), 2, "out from its arms' points to the arc");
        assert_eq!(m.lines[0], [Point2::new(10.0 + OFF, 0.0), Point2::new(15.0 + OVER, 0.0)]);
    }

    #[test]
    fn an_arc_length_lies_outside_its_arc_with_its_sign_before_the_number() {
        let d = round(DimensionKind::ArcLength, Some((0.0, 10.0)), None);
        let m = marks(&d);
        assert_eq!(m.arcs[0][0], Point2::new(10.0 + ROOM, 0.0));
        assert_eq!(m.lines[0], [Point2::new(10.0 + OFF, 0.0), Point2::new(10.0 + ROOM + OVER, 0.0)]);
        assert_eq!(m.arcs.len(), 2, "the line and the sign");
        let s = slot(&d);
        assert!((s.at.distance(s.corners[3]) - SIGN).abs() < 1e-9, "the number after its sign");
        let [_, sc, se] = m.arcs[1];
        assert!(s.corners[0].distance(se) < SIGN && sc.distance(se) > 0.0, "the sign in its room");
    }
}
