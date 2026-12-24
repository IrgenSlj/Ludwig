//! Where a free curve meets a line, a circle or any other curve.
//!
//! What it meets is given by one question: how far off a point is, below 0 on the right, and which way it runs there.
//! Each stretch of the curve is looked at. A part too far off to come within the tolerance is dropped, one within the
//! tolerance all along is kept as a run, and one that can only cross once has one zero in its bracket. That is so when
//! what it meets is one connected length there, and runs another way all along. Any other part is halved.
//!
//! Beside a touch a part is dropped by its bend: between two looks the curve comes nearer by no more than it can turn.
//! By its length alone a part has to be as short as the gap that is left, and a touch then takes minutes.

use super::{Hit, all_ends, along, on, order_by_parameter, param, push_new};
use crate::biarc::off_line;
use crate::curve::{Circle, Curve, Seg};
use ludwig_math::curve::{Circle2, Line2};
use ludwig_math::free::Free;
use ludwig_math::num::bracketed_root;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};

/// Halvings of a stretch: enough to bring one as long as model space below the resolution.
const HALVINGS: u8 = 48;
/// The sine of the least angle at which a crossing is plain; a flatter one is halved on.
const CLEAN: f64 = 0.02;
/// The sine of an angle at which two tangents differ.
const PARALLEL: f64 = 1e-6;
/// Where a part is looked at: at uneven shares, for an S meets its own chord at both ends and halfway.
const LOOKS: [f64; 5] = [0.0, 0.21, 0.5, 0.66, 1.0];
/// The widest step between two looks, by a part's reach: 0.34 of the parameter, at no more than twice the pace.
const STEP: f64 = 0.68;
/// Parts a search looks at to the last digit: three times what a drawing full of touches needs. Two curves that run beside
/// each other a tolerance apart have no end of them: from here on [`FLAT`] decides.
const EXACT: u32 = 1000;
/// A share of the tolerance. Past [`EXACT`], a part whose looks differ by no more is as far off as they are all along.
const FLAT: f64 = 0.01;

/// How far off a point is from what the curve meets, below 0 on its right, and the unit it runs along there.
type Off<'a> = dyn Fn(Point2) -> (f64, Vec2) + 'a;

/// A length of what the curve meets that turns by a few degrees.
struct Length {
    /// All of it lies within `reach` of `mid`.
    mid: Point2,
    reach: f64,
    /// Its direction at both ends; between them it has none beyond these.
    ways: [Vec2; 2],
    /// One over its least radius, or more.
    bend: f64,
}

/// One over the least radius from `s` to `e`, or more: a curve's bend changes little over a part of a stretch.
fn bend(free: &Free, s: f64, e: f64) -> f64 {
    2.0 * LOOKS.iter().map(|k| free.bend(s + (e - s) * k).abs()).fold(0.0, f64::max)
}

fn lengths(c: &Curve) -> Vec<Length> {
    let of = |s: f64, e: f64, reach: f64| Length {
        mid: c.at(0.5 * (s + e)),
        reach,
        ways: [s, e].map(|t| c.tangent(t).vec()),
        bend: match c {
            Curve::Seg(_) => 0.0,
            Curve::Arc(arc) => 1.0 / arc.radius(),
            Curve::Circle(circle) => 1.0 / circle.radius(),
            Curve::Free(free) => bend(free, s, e),
        },
    };
    let even = |n: u32, long: f64| {
        let share = |k: u32| f64::from(k) / f64::from(n);
        (0..n).map(|k| of(share(k), share(k + 1), 0.5 * long / f64::from(n))).collect()
    };
    match c {
        Curve::Seg(_) => even(1, c.length()),
        Curve::Arc(_) | Curve::Circle(_) => even(24, c.length()),
        Curve::Free(free) => {
            let parts = free.stretches();
            let quarters = parts.windows(2).flat_map(|w| {
                let step = (w[1] - w[0]) / 4.0;
                (0..4u8).map(move |k| (w[0] + step * f64::from(k), w[0] + step * f64::from(k + 1)))
            });
            quarters.map(|(s, e)| of(s, e, reach(free, s, e))).collect()
        }
    }
}

/// From its middle no place of a part is farther off: a stretch runs at most at twice the pace it has there.
fn reach(free: &Free, s: f64, e: f64) -> f64 {
    free.speed(0.5 * (s + e)).length() * (e - s)
}

/// A place where the curve comes within the tolerance.
struct Meet {
    t: f64,
    /// It goes on to the other side.
    crosses: bool,
    /// From where to where it stays within the tolerance; one place for a plain crossing.
    run: (f64, f64),
}

struct Search<'a> {
    free: &'a Free,
    off: &'a Off<'a>,
    other: &'a [Length],
    /// Where what it meets ends, if it does.
    ends: Option<(Point2, Point2)>,
    tol: f64,
    found: Vec<Meet>,
    /// How many parts it has looked at.
    parts: u32,
}

impl Search<'_> {
    fn off(&self, t: f64) -> f64 {
        (self.off)(self.free.at(t)).0
    }

    /// The sine of the angle at which the curve comes from the right.
    fn sine(&self, t: f64) -> f64 {
        (self.off)(self.free.at(t)).1.cross(self.free.tangent(t).vec())
    }

    /// Whether the part, within `reach` of `mid`, can cross what it meets only once.
    fn once(&self, looks: [f64; 5], mid: Point2, reach: f64) -> bool {
        let near = |l: &Length| l.mid.distance(mid) <= l.reach + reach + self.tol;
        let (Some(first), Some(last)) = (self.other.iter().position(near), self.other.iter().rposition(near)) else {
            return false;
        };
        let there = &self.other[first..=last];
        let ways = looks.map(|t| self.free.tangent(t).vec());
        let clean =
            |sign: f64| there.iter().all(|l| l.ways.iter().all(|w| ways.iter().all(|v| w.cross(*v) * sign > CLEAN)));
        there.iter().all(near) && (clean(1.0) || clean(-1.0))
    }

    /// How much nearer than at its looks a part may come between them, all of them on one side: a distance that bends by
    /// `k` falls below its chord by `k h² / 8` over a length `h`. Without end where its bend has no bound, and where more
    /// than one length of what it meets is near: between two looks it may go in through one and out through the other.
    fn dip(&self, s: f64, e: f64, mid: Point2, reach: f64, offs: [f64; 5]) -> f64 {
        let far = offs.iter().fold(0.0, |m: f64, d| m.max(d.abs())) + reach;
        let least = offs.iter().fold(f64::INFINITY, |m: f64, d| m.min(d.abs()));
        // What it is off from lies within `far` of each of its places.
        let near = |l: &Length| l.mid.distance(mid) <= l.reach + reach + far;
        let (mut round, mut pieces) = (0.0f64, 0);
        // A circle's last length goes on in its first.
        let mut before = self.ends.is_none() && self.other.last().is_some_and(near);
        for l in self.other {
            let here = near(l);
            if here {
                round = round.max(l.bend);
            }
            pieces += u32::from(here && !before);
            before = here;
        }
        if round * far > 0.5 || pieces > 1 {
            return f64::INFINITY;
        }
        // About an end the distance is that from a point, and bends as a circle there does.
        let end = self.ends.is_some_and(|(p, q)| p.distance(mid).min(q.distance(mid)) <= far + reach);
        let other = if end { (2.0 * round).max(1.0 / least) } else { 2.0 * round };
        let step = STEP * reach;
        (bend(self.free, s, e) + other) * step * step / 8.0
    }

    /// Whether a part is as far off all along, by its looks: they differ by little, and it hardly turns between them.
    fn flat(&self, s: f64, e: f64, reach: f64, offs: [f64; 5]) -> bool {
        let (least, most) = offs.iter().fold((f64::MAX, f64::MIN), |(a, b), d| (a.min(*d), b.max(*d)));
        most - least <= FLAT * self.tol && bend(self.free, s, e) * STEP * reach < 0.1
    }

    /// `ends` is how far off it is at `s` and `e`, where the part it is half of was looked at already.
    fn part(&mut self, [s, e]: [f64; 2], ends: [Option<f64>; 2], halvings: u8) {
        self.parts += 1;
        let half = s + (e - s) * LOOKS[2];
        let (mid, reach, middle) = (self.free.at(half), reach(self.free, s, e), self.off(half));
        // Most parts end here, after one look.
        if middle.abs() > reach + self.tol {
            return;
        }
        let looks = [s, s + (e - s) * LOOKS[1], half, s + (e - s) * LOOKS[3], e];
        let ends = [(ends[0], s), (ends[1], e)].map(|(known, t)| known.unwrap_or_else(|| self.off(t)));
        let offs = [ends[0], self.off(looks[1]), middle, self.off(looks[3]), ends[1]];
        let apart = offs.iter().all(|d| *d > self.tol) || offs.iter().all(|d| *d < -self.tol);
        let mut within = self.tol;
        if self.parts > EXACT && self.flat(s, e, reach, offs) {
            if apart {
                return;
            }
            within *= 1.0 + FLAT;
        }
        if apart {
            let dip = self.dip(s, e, mid, reach, offs);
            if offs.iter().all(|d| d.abs() - dip > self.tol) {
                return;
            }
        }
        if offs.iter().all(|d| d.abs() <= within) {
            return match self.found.last_mut() {
                Some(last) if last.run.1 == s && last.run.0 < s => last.run.1 = e,
                _ => self.found.push(Meet { t: s, crosses: false, run: (s, e) }),
            };
        }
        // Past an end of the other curve the side changes without a zero: what the bracket closes on is then none.
        if offs[0] * offs[4] < 0.0
            && self.once(looks, mid, reach)
            && let Some(t) = bracketed_root(|t| self.off(t), s, e, 1e-16).filter(|t| self.off(*t).abs() <= self.tol)
        {
            return self.found.push(Meet { t, crosses: true, run: (t, t) });
        }
        if halvings > 0 {
            self.part([s, half], [Some(offs[0]), Some(middle)], halvings - 1);
            self.part([half, e], [Some(middle), Some(offs[4])], halvings - 1);
        }
    }

    /// The place of a run: where the curve goes over, or else where it runs beside what it meets.
    fn settle(&self, meet: &mut Meet) {
        let (s, e) = meet.run;
        let beyond = (s - (e - s), e + (e - s));
        if beyond.0 >= 0.0
            && beyond.1 <= 1.0
            && self.off(beyond.0) * self.off(beyond.1) < 0.0
            && let Some(t) = bracketed_root(|t| self.off(t), beyond.0, beyond.1, 1e-16)
        {
            (meet.t, meet.crosses) = (t, true);
        } else {
            meet.t = bracketed_root(|t| self.sine(t), s, e, 1e-16).unwrap_or(0.5 * (s + e));
        }
    }
}

/// Every place where the curve comes within the tolerance of what `off` measures, along the curve.
fn meets(free: &Free, off: &Off, other: &[Length], ends: Option<(Point2, Point2)>, tol: Tol) -> Vec<Meet> {
    let mut search = Search { free, off, other, ends, tol: tol.mm(), found: Vec::new(), parts: 0 };
    for w in free.stretches().windows(2) {
        search.part([w[0], w[1]], [None; 2], HALVINGS);
    }
    let mut found: Vec<Meet> = Vec::new();
    for meet in std::mem::take(&mut search.found) {
        // At the edge of the tolerance rounding can part one run in two.
        match found.last_mut() {
            Some(last) if free.at(last.run.1).distance(free.at(meet.run.0)) <= tol.mm() => {
                last.run.1 = meet.run.1;
                if meet.crosses {
                    (last.t, last.crosses) = (meet.t, true);
                }
            }
            _ => found.push(meet),
        }
    }
    // Where the two cross at a small angle, a part just before the crossing or after it may lie within the tolerance as a
    // whole. That is the same meeting.
    let crossings: Vec<(Point2, f64)> =
        found.iter().filter(|m| m.crosses).map(|m| (free.at(m.t), search.sine(m.t).abs())).collect();
    let beside = |run: (f64, f64)| {
        let ends = [run.0, run.1].map(|t| free.at(t));
        crossings.iter().any(|(at, sine)| ends.iter().all(|p| p.distance(*at) * sine <= 2.0 * tol.mm()))
    };
    found.retain(|m| m.crosses || !beside(m.run));
    for meet in found.iter_mut().filter(|m| !m.crosses && m.run.0 < m.run.1) {
        search.settle(meet);
    }
    found
}

/// Every hit of the free curve, which is `a`, with `b`.
fn from_free(free: &Free, a: &Curve, b: &Curve, tol: Tol) -> Vec<Hit> {
    let near = if let Curve::Free(b) = b { Some(b.near()) } else { None };
    let off = |p: Point2| {
        // From the centre of a circle each point is as near.
        let (s, q) = near.as_ref().map_or_else(|| b.nearest(p), |b| Some(b.nearest(p))).unwrap_or((0.0, b.at(0.0)));
        let way = b.tangent(s).vec();
        (p.distance(q).copysign(way.cross(p - q)), way)
    };
    let shared: Vec<Point2> = all_ends(a, b).filter(|&e| on(a, e, tol) && on(b, e, tol)).collect();
    let end_near = |p: Point2, mm: f64| shared.iter().find(|e| e.distance(p) <= mm).copied();
    let (mut points, mut out) = (Vec::new(), Vec::new());
    let mut single = Vec::new();
    for meet in meets(free, &off, &lengths(b), b.ends(), tol) {
        let (s, e) = meet.run;
        let (p, q) = (free.at(s), free.at(e));
        // Two of these curves that run together do so until one of them ends; any other run is a touch.
        let ends = [p, q].map(|p| end_near(p, 8.0 * tol.mm()));
        if let [Some(p), Some(q)] = ends
            && p.distance(q) > tol.mm()
        {
            points.extend([p, q]);
            let t1 = [param(a, p), param(a, q)];
            out.push(Hit::Overlap { at: [p, q], t1, t2: along(a, b, param(b, p), param(b, q)) });
        } else {
            // An end within the run is where they touch: what lies beside it is the same touch.
            let inside = |end: &&Point2| (s..=e).contains(&param(a, **end));
            let end = ends[0].or(ends[1]).or_else(|| shared.iter().find(inside).copied());
            single.push((end.filter(|_| s < e).unwrap_or(free.at(meet.t)), meet.crosses));
        }
    }
    let ends = shared.iter().map(|&e| (e, false));
    for (p, crosses) in single.into_iter().chain(ends) {
        let at = end_near(p, tol.mm()).unwrap_or(p);
        let before = points.len();
        // What is met beyond its own end is not met.
        if on(b, at, tol) {
            push_new(&mut points, at, tol);
        }
        if points.len() > before {
            let (t1, t2) = (param(a, at), param(b, at));
            let differ = a.tangent(t1).cross(b.tangent(t2)).abs() > PARALLEL;
            out.push(if crosses || differ { Hit::Cross { at, t1, t2 } } else { Hit::Touch { at, t1, t2 } });
        }
    }
    out
}

/// Every hit of `a` with `b`, one of them free, by ascending `t1`.
pub(super) fn hits(a: &Curve, b: &Curve, tol: Tol) -> Vec<Hit> {
    let mut out = match (a, b) {
        (Curve::Free(free), _) => from_free(free, a, b, tol),
        (_, Curve::Free(free)) => from_free(free, b, a, tol).into_iter().map(turned).collect(),
        _ => Vec::new(),
    };
    order_by_parameter(&mut out, Hit::t1);
    out
}

/// Every hit of an unbounded line with the curve, as [`super::line_hits`] tells them.
pub(super) fn line_hits(line: &Line2, free: &Free, tol: Tol) -> Vec<Hit> {
    let mut out: Vec<Hit> = Vec::new();
    let all = Length { mid: line.origin, reach: f64::INFINITY, ways: [line.dir.vec(); 2], bend: 0.0 };
    for meet in meets(free, &|p| (line.signed_distance(p), line.dir.vec()), &[all], None, tol) {
        let near = |p: Point2, end: Point2| p.distance(end) <= tol.mm() && line.signed_distance(end).abs() <= tol.mm();
        let (mut at, mut t2) = (free.at(meet.t), meet.t);
        if meet.run == (0.0, 1.0) {
            let (ends, ts) = ([free.start(), free.end()], [0.0, 1.0]);
            let t1 = ends.map(|p| line.param(p));
            return vec![if t1[0] <= t1[1] {
                Hit::Overlap { at: ends, t1, t2: ts }
            } else {
                Hit::Overlap { at: [ends[1], ends[0]], t1: [t1[1], t1[0]], t2: [1.0, 0.0] }
            }];
        }
        for (end, t) in [(free.start(), 0.0), (free.end(), 1.0)] {
            if near(at, end) || meet.run.0 <= t && t <= meet.run.1 {
                (at, t2) = (end, t);
            }
        }
        let t1 = line.param(at);
        let differ = line.dir.cross(free.tangent(t2)).abs() > PARALLEL;
        let cross = meet.crosses || differ;
        out.push(if cross { Hit::Cross { at, t1, t2 } } else { Hit::Touch { at, t1, t2 } });
    }
    order_by_parameter(&mut out, Hit::t1);
    out
}

/// Where a circle meets the curve; `None` where all of the curve runs along it.
pub(super) fn circle_hits(circle: &Circle2, free: &Free, tol: Tol) -> Option<Vec<Point2>> {
    let off = |p: Point2| {
        let arm = p - circle.center;
        let far = arm.length();
        (circle.radius - far, if far > 0.0 { arm.perp() * (1.0 / far) } else { arm })
    };
    let round = lengths(&Curve::Circle(Circle::stored(circle.center, circle.radius)));
    let mut points = Vec::new();
    for meet in meets(free, &off, &round, None, tol) {
        if meet.run == (0.0, 1.0) {
            return None;
        }
        push_new(&mut points, free.at(meet.t), tol);
    }
    Some(points)
}

/// Whether the curve comes within `aperture` of the line from `a` to `b`, which may be one point.
pub fn free_near_segment(free: &Free, a: Point2, b: Point2, aperture: f64, tol: Tol) -> bool {
    let near = |p: Point2| off_line(p, a, b) <= aperture;
    if [a, b].iter().any(|&p| free.nearest(p).1.distance(p) <= aperture) || near(free.start()) || near(free.end()) {
        return true;
    }
    // No end is near: then the two cross, or the curve comes nearest where it runs along the line.
    let Ok(line) = Seg::new(a, b, tol) else { return false };
    let across = line.tangent(0.0).vec().perp();
    free.turns(across).any(|t| near(free.at(t))) || !hits(&(*free).into(), &line.into(), tol).is_empty()
}

/// The hit as the second curve has it.
fn turned(hit: Hit) -> Hit {
    match hit {
        Hit::Cross { at, t1, t2 } => Hit::Cross { at, t1: t2, t2: t1 },
        Hit::Touch { at, t1, t2 } => Hit::Touch { at, t1: t2, t2: t1 },
        Hit::Overlap { at, t1, t2 } if t2[0] <= t2[1] => Hit::Overlap { at, t1: t2, t2: t1 },
        Hit::Overlap { at: [p, q], t1: [s, e], t2: [u, v] } => Hit::Overlap { at: [q, p], t1: [v, u], t2: [e, s] },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ludwig_math::free::Way;
    use std::cell::Cell;
    use std::f64::consts::PI;

    /// How far off a place is costs a search of the other curve. A part that is far off is dropped after one look, and half a
    /// part has two looks of its whole: it was five for each part.
    #[test]
    fn a_part_is_looked_at_fewer_than_three_times() {
        let half = |x: f64, y: f64, long: Vec2| {
            let center = Point2::new(x, y);
            Free::stored(center + long, Way::Ellipse { center, long, ratio: 0.6, ccw: true }, center - long, 0.0, PI)
        };
        let round =
            |k: u32| half(40.0 * f64::from(k), 25.0 * f64::from(k % 5), Vec2::new(700.0, 90.0 * f64::from(k % 7)));
        let (mut asks, mut parts) = (0, 0);
        for (a, b) in (0..12).flat_map(|a| (0..a).map(move |b| (round(a), Curve::from(round(b))))) {
            let asked = Cell::new(0);
            let off = |p: Point2| {
                asked.set(asked.get() + 1);
                let (s, q) = b.nearest(p).unwrap();
                let way = b.tangent(s).vec();
                (p.distance(q).copysign(way.cross(p - q)), way)
            };
            let other = lengths(&b);
            let mut search = Search {
                free: &a,
                off: &off,
                other: &other,
                ends: b.ends(),
                tol: Tol::default().mm(),
                found: Vec::new(),
                parts: 0,
            };
            for w in a.stretches().windows(2) {
                search.part([w[0], w[1]], [None; 2], HALVINGS);
            }
            parts += search.parts;
            asks += asked.get();
        }
        // Finding a crossing to the last digit takes some ten asks more.
        println!("{asks} asks for {parts} parts");
        assert!(asks < 3 * parts, "{asks} asks for {parts} parts");
    }
}
