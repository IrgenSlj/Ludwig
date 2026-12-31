//! Distances between points and edges in space.

use crate::body::Course;
use crate::oval::crossings;
use ludwig_math::curve::{Circle2, Line2};
use ludwig_math::helix::Helix;
use ludwig_math::intersect::{Hits2, PlaneCircle, circle_circle_2d, line_circle_2d, plane_circle};
use ludwig_math::interval::Box3;
use ludwig_math::num::{atan2, bracketed_root, cos, sin};
use ludwig_math::oval::{Form, OvalArc};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::{RESOLUTION, Tol};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec2, Vec3};
use std::f64::consts::PI;

/// Every pair of a box of the first list and one of the second that meet, by their places, in the order of the lists.
pub(crate) fn close(first: &[Box3], second: &[Box3]) -> Vec<(usize, usize)> {
    let mut pairs = vec![];
    each_close(first, second, |i, j| pairs.push((i, j)));
    sort_by(&mut pairs, Ord::cmp);
    pairs
}

/// The same pairs one by one, in no order that means anything. Found by going along x, in both lists at once.
pub(crate) fn each_close(first: &[Box3], second: &[Box3], mut met: impl FnMut(usize, usize)) {
    let order = |list: &[Box3]| {
        let mut all: Vec<usize> = (0..list.len()).collect();
        sort_by(&mut all, |a, b| list[*a].min.x.total_cmp(&list[*b].min.x));
        all
    };
    let (one, two) = (order(first), order(second));
    let (mut i, mut j) = (0, 0);
    while i < one.len() && j < two.len() {
        let (a, b) = (&first[one[i]], &second[two[j]]);
        // Whichever begins first meets those of the other list that begin before it ends.
        if a.min.x <= b.min.x {
            for &k in two[j..].iter().take_while(|k| second[**k].min.x <= a.max.x + RESOLUTION) {
                if a.intersects(second[k], Tol::RESOLUTION) {
                    met(one[i], k);
                }
            }
            i += 1;
        } else {
            for &k in one[i..].iter().take_while(|k| first[**k].min.x <= b.max.x + RESOLUTION) {
                if first[k].intersects(*b, Tol::RESOLUTION) {
                    met(k, two[j]);
                }
            }
            j += 1;
        }
    }
}

/// Where along `a → b` the nearest point to `p` lies, from 0 to 1.
fn along(p: Point3, a: Point3, b: Point3) -> f64 {
    let d = b - a;
    let l2 = d.length_squared();
    if l2 > 0.0 { ((p - a).dot(d) / l2).clamp(0.0, 1.0) } else { 0.0 }
}

/// Distance from a point to a segment.
pub(crate) fn point_segment(p: Point3, [a, b]: [Point3; 2]) -> f64 {
    p.distance(a.lerp(b, along(p, a, b)))
}

/// Distance between two segments. Either they pass each other between their ends, or an end is nearest.
pub(crate) fn segment_segment(s: [Point3; 2], t: [Point3; 2]) -> f64 {
    let ends =
        point_segment(s[0], t).min(point_segment(s[1], t)).min(point_segment(t[0], s)).min(point_segment(t[1], s));
    let (u, v, w): (Vec3, Vec3, Vec3) = (s[1] - s[0], t[1] - t[0], s[0] - t[0]);
    let n = u.cross(v);
    let n2 = n.length_squared();
    if n2 == 0.0 {
        return ends;
    }
    // Where along the first the two carriers pass each other. When they are parallel but for a rounding that place is noise,
    // so what counts is how far it is from the second: never less than the truth.
    let i = v.cross(w).dot(n) / n2;
    if (0.0..=1.0).contains(&i) { ends.min(point_segment(s[0].lerp(s[1], i), t)) } else { ends }
}

impl Course {
    pub fn distance(&self, p: Point3) -> f64 {
        match self {
            Course::Straight(s) => point_segment(p, *s),
            Course::Round(a) => a.distance(p),
            Course::Oval(a) => a.distance(p),
            Course::Helix(h) => h.distance(p),
        }
    }

    /// The least and the greatest of `n · p` along it.
    pub fn reach(&self, n: Vec3) -> (f64, f64) {
        match self {
            Course::Straight(ends) => {
                let [a, b] = ends.map(|p| p.to_vec().dot(n));
                (a.min(b), a.max(b))
            }
            Course::Round(arc) => {
                let (at, (low, high)) = (arc.circle.frame.origin.to_vec().dot(n), arc.reach(n));
                (at + low, at + high)
            }
            Course::Oval(arc) => {
                let (at, (low, high)) = (arc.center.to_vec().dot(n), arc.reach(n));
                (at + low, at + high)
            }
            Course::Helix(h) => {
                let (at, (low, high)) = (h.axis.origin.to_vec().dot(n), h.reach(n));
                (at + low, at + high)
            }
        }
    }

    /// The point at a part of its way, from 0 to 1.
    pub fn at(&self, t: f64) -> Point3 {
        match self {
            Course::Straight([a, b]) => a.lerp(*b, t),
            Course::Round(arc) => arc.at(arc.sweep * t),
            Course::Oval(arc) => arc.at(arc.from + arc.sweep * t),
            Course::Helix(h) => h.at(h.from + h.sweep * t),
        }
    }

    pub fn middle(&self) -> Point3 {
        match self {
            Course::Straight([a, b]) => a.lerp(*b, 0.5),
            Course::Round(a) => a.middle(),
            Course::Oval(a) => a.middle(),
            Course::Helix(h) => h.middle(),
        }
    }

    pub fn bounds(&self) -> Box3 {
        match self {
            Course::Straight(s) => Box3::around(*s).expect("two points"),
            Course::Round(a) => a.bounds(),
            Course::Oval(a) => a.bounds(),
            Course::Helix(h) => h.bounds(),
        }
    }

    /// The angles of the whole of it; a straight edge has none.
    fn whole(&self) -> [f64; 2] {
        match self {
            Course::Straight(_) => [0.0; 2],
            Course::Round(a) => [0.0, a.sweep],
            Course::Oval(a) => [a.from, a.from + a.sweep],
            Course::Helix(h) => [h.from, h.from + h.sweep],
        }
    }

    /// The chord of the part between two angles, and how far the edge bows out from it.
    fn chord(&self, [from, to]: [f64; 2]) -> ([Point3; 2], f64) {
        match self {
            Course::Straight(s) => (*s, 0.0),
            Course::Round(a) => ([a.at(from), a.at(to)], a.bow(to - from)),
            Course::Oval(a) => ([a.at(from), a.at(to)], a.bow(to - from)),
            Course::Helix(h) => ([h.at(from), h.at(to)], h.bow(to - from)),
        }
    }
}

/// Whether two edges come within `limit` of each other. Curved ones are halved until their chords decide; it errs on the
/// side of yes, by a hundredth of the limit.
pub(crate) fn nears(a: &Course, b: &Course, limit: f64) -> bool {
    let mut open = vec![(a.whole(), b.whole())];
    while let Some((i, j)) = open.pop() {
        let ((s, bow_a), (t, bow_b)) = (a.chord(i), b.chord(j));
        let gap = segment_segment(s, t);
        if gap > limit + bow_a + bow_b {
            continue;
        }
        if bow_a + bow_b <= 0.01 * limit {
            return true;
        }
        let halves = |[from, to]: [f64; 2]| [[from, 0.5 * (from + to)], [0.5 * (from + to), to]];
        if bow_a > bow_b {
            open.extend(halves(i).map(|h| (h, j)));
        } else {
            open.extend(halves(j).map(|h| (i, h)));
        }
    }
    false
}

/// Whether two edges that share the vertex at `from`, one of them curved, come together again after they have parted, other than at
/// their other ends if they share those too, at `to`.
pub(crate) fn again(one: &Course, other: &Course, from: Point3, to: Option<Point3>, limit: f64) -> bool {
    // Two arcs of one circle, or an arc and a chord that hardly part.
    if one.distance(other.middle()) <= limit || other.distance(one.middle()) <= limit {
        return true;
    }
    let (arc, other) = match (one, other) {
        (Course::Helix(h), other) | (other, Course::Helix(h)) => {
            let ends = [Some(from), to].map(|p| p.map(|p| h.nearest(p)));
            return parted(h, other, ends, limit).is_none_or(|rest| nears(&Course::Helix(rest), other, limit));
        }
        (Course::Oval(oval), other) | (other, Course::Oval(oval)) => {
            let own = Course::Oval(*oval);
            let fresh = |p: Point3, end: Point3| own.parted(end, p, |q| other.distance(q) > limit);
            let places = crossings(oval, other, limit);
            return places.into_iter().any(|p| fresh(p, from) && to.is_none_or(|to| fresh(p, to)));
        }
        (Course::Round(arc), other) | (other, Course::Round(arc)) => (arc, other),
        _ => return false,
    };
    // An arc and a straight edge, or two arcs, meet twice at most.
    if to.is_some() {
        return false;
    }
    let frame = &arc.circle.frame;
    let to_uv = |p: Point3| frame.to_uv(p);
    let level = |p: Point2, z: f64| frame.to_world(Point3::new(p.x, p.y, z));
    let circle = arc.circle.local();
    let two = |hits: Hits2| if let Hits2::Two(a, b) = hits { vec![a, b] } else { vec![] };
    let places: Vec<Point3> = match other {
        Course::Straight([a, b]) => {
            let line = Line2::through(to_uv(*a), to_uv(*b));
            let hits = line.map_or(vec![], |l| two(line_circle_2d(&l, &circle, Tol::RESOLUTION)));
            hits.into_iter().map(|p| level(p, 0.0)).collect()
        }
        Course::Round(b) => match plane_circle(&arc.circle.plane(), &b.circle, Tol::RESOLUTION) {
            PlaneCircle::Two { at: (p, q), .. } => vec![p, q],
            PlaneCircle::Contained => {
                let c = Circle2 { center: to_uv(b.circle.frame.origin), radius: b.circle.radius };
                two(circle_circle_2d(&circle, &c, Tol::RESOLUTION)).into_iter().map(|p| level(p, 0.0)).collect()
            }
            _ => vec![],
        },
        Course::Oval(_) | Course::Helix(_) => vec![],
    };
    places.into_iter().any(|p| {
        let on = arc.distance(p) <= limit && other.distance(p) <= limit;
        on && Course::Round(*arc).parted(from, p, |q| other.distance(q) > limit)
    })
}

/// What is left of a helix once it has parted from another edge at those of its ends where the two join; `None` when it
/// hardly does.
fn parted(h: &Helix, other: &Course, ends: [Option<f64>; 2], limit: f64) -> Option<Helix> {
    let middle = h.from + 0.5 * h.sweep;
    let first = 4.0 * limit / Vec2::new(h.radius, h.climb).length();
    let clear = |end: f64, way: f64| {
        let steps = std::iter::successors(Some(first), |s| Some(2.0 * s)).take_while(|s| *s < 0.5 * h.sweep);
        steps.map(|s| end + way * s).find(|t| other.distance(h.at(*t)) > 2.0 * limit)
    };
    let at = |low: bool| ends.iter().flatten().any(|t| (*t < middle) == low);
    let from = if at(true) { clear(h.from, 1.0)? } else { h.from };
    let to = if at(false) { clear(h.from + h.sweep, -1.0)? } else { h.from + h.sweep };
    // As high where it now starts as it was there.
    Some(Helix { from, sweep: to - from, foot: h.foot + h.climb * (from - h.from), ..*h })
}

impl Course {
    /// A curved one as a part of an ellipse; a circle has two half axes of one length.
    pub fn oval(&self) -> Option<OvalArc> {
        match self {
            Course::Straight(_) | Course::Helix(_) => None,
            Course::Round(arc) => {
                let (f, r) = (&arc.circle.frame, arc.circle.radius);
                Some(OvalArc { center: f.origin, long: f.x() * r, short: f.y() * r, from: 0.0, sweep: arc.sweep })
            }
            Course::Oval(arc) => Some(*arc),
        }
    }

    /// How far along it, by its own measure, the point of it nearest to another lies.
    pub fn place(&self, p: Point3) -> f64 {
        match self {
            Course::Straight([a, b]) => (p - *a).dot(*b - *a),
            Course::Round(arc) => {
                let l = arc.circle.frame.to_uv(p);
                arc.within(atan2(l.y, l.x))
            }
            Course::Oval(arc) => arc.nearest(p),
            Course::Helix(h) => h.nearest(p),
        }
    }

    /// The way from its start, or from its end back, to the first point of it that lies this far from there as the crow flies.
    pub fn reaches(&self, far: f64, forward: bool) -> Vec3 {
        let (start, there) = match self {
            Course::Straight([a, b]) => {
                let way = if forward { *b - *a } else { *a - *b };
                return way * (far / way.length());
            }
            Course::Round(arc) => {
                let half = far / (2.0 * arc.circle.radius);
                let angle = 2.0 * atan2(half, ((1.0 - half) * (1.0 + half)).max(0.0).sqrt());
                let [start, there] = if forward { [0.0, angle] } else { [arc.sweep, arc.sweep - angle] };
                (arc.at(start), arc.at(there))
            }
            Course::Oval(arc) => return step(arc, far, forward),
            Course::Helix(h) => {
                let (start, end) = if forward { (h.from, h.from + h.sweep) } else { (h.from + h.sweep, h.from) };
                let o = h.at(start);
                // Within half a turn it only goes away.
                let part = (end - start).clamp(-PI, PI);
                let off = |t: f64| h.at(start + part * t).distance(o) - far;
                (o, bracketed_root(off, 0.0, 1.0, 1e-12).map_or(h.at(end), |t| h.at(start + part * t)))
            }
        };
        there - start
    }

    /// Whether it leaves something between two of its points: half way along it, by `off`.
    pub fn parted(&self, a: Point3, b: Point3, off: impl Fn(Point3) -> bool) -> bool {
        match self {
            Course::Straight(_) => off(a.lerp(b, 0.5)),
            Course::Round(arc) => {
                let one = Circle2 { center: Point2::ORIGIN, radius: 1.0 };
                let angle = |p: Point3| one.angle_of(arc.circle.frame.to_uv(p));
                // An end may lie a rounding before the start.
                off(arc.at(0.5 * (arc.within(angle(a)) + arc.within(angle(b)))))
            }
            Course::Oval(arc) => off(arc.at(0.5 * (arc.nearest(a) + arc.nearest(b)))),
            Course::Helix(h) => off(h.at(0.5 * (h.nearest(a) + h.nearest(b)))),
        }
    }
}

/// The same along an ellipse. It is asked about its middle: far from the origin a short step is lost in the rounding.
fn step(arc: &OvalArc, far: f64, forward: bool) -> Vec3 {
    let arc = OvalArc { center: Point3::ORIGIN, ..*arc };
    let [from, to] = [arc.from, arc.from + arc.sweep];
    let (start, end, way) = if forward { (from, to, 1.0) } else { (to, from, -1.0) };
    let o = arc.at(start);
    let (long, short) = (arc.long.length(), arc.short.length());
    let there = if far * long <= short * short {
        // Two places are as far apart as twice the sine of half the angle between them, times how fast the ellipse goes half way.
        // Up to its tightest bend's radius that only grows, and is reached within this angle.
        let most = (0.5 * arc.sweep).min(0.6 * short / long);
        let fast = |t: f64| (arc.short * cos(t) - arc.long * sin(t)).length();
        let off = |half: f64| 2.0 * sin(half) * fast(start + way * half) - far;
        bracketed_root(off, 0.0, most, 1e-10 * far / long).map(|half| arc.at(start + way * 2.0 * half))
    } else {
        let squares = [Dir3::X, Dir3::Y, Dir3::Z].map(|d| (1.0, d.vec())).to_vec();
        let mut stops = arc.stops(&Form { origin: o, squares, line: Vec3::ZERO, level: -far * far });
        if !forward {
            stops.reverse();
        }
        // The place itself is among them, to a rounding.
        stops.into_iter().map(|t| arc.at(t)).find(|p| p.distance(o) >= far * (1.0 - 1e-7))
    };
    there.unwrap_or(arc.at(end)) - o
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    /// A short step along an ellipse is as long as asked and goes the right way, however far off and pointed the ellipse is.
    #[test]
    fn a_step_along_an_ellipse() {
        for (off, short) in [(0.0, 5.0), (3e6, 5.0), (3e6, 0.4), (0.0, 10.0), (1e3, 0.05)] {
            for k in 0..64 {
                let from = 0.1 * f64::from(k);
                let (long, short) = (Vec3::new(0.0, 6.0, 8.0), Vec3::new(short, 0.0, 0.0));
                let arc = OvalArc { center: p(off, -off, 0.5 * off), long, short, from, sweep: 2.0 };
                let course = Course::Oval(arc);
                let most = arc.ends()[0].distance(arc.ends()[1]);
                for far in [1e-3, 0.02, 0.3, 2.0].into_iter().filter(|f| *f < most) {
                    for forward in [true, false] {
                        let step = course.reaches(far, forward);
                        assert!(
                            (step.length() - far).abs() < 1e-6 * far,
                            "{off} {from} {far} {forward}: {}",
                            step.length()
                        );
                        // It is the first such place: none before it is as far.
                        let start = arc.ends()[usize::from(!forward)];
                        let there = arc.nearest(start + step);
                        let first = if forward { from } else { from + 2.0 };
                        let off = |i: i32| arc.at(first + (there - first) * f64::from(i) / 50.0).distance(start);
                        assert!(
                            (0..50).all(|i| off(i) < far * (1.0 + 1e-6)),
                            "{off:?} {from} {far} {forward}",
                            off = off(49)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn segments_pass_or_an_end_is_nearest() {
        let s = [p(0.0, 0.0, 0.0), p(10.0, 0.0, 0.0)];
        assert_eq!(point_segment(p(3.0, 4.0, 0.0), s), 4.0);
        assert_eq!(point_segment(p(13.0, 4.0, 0.0), s), 5.0);
        // Crossing above the middle, passing beyond an end, side by side, and end to end in line.
        assert_eq!(segment_segment(s, [p(5.0, -5.0, 2.0), p(5.0, 5.0, 2.0)]), 2.0);
        assert_eq!(segment_segment(s, [p(13.0, 4.0, 0.0), p(13.0, 9.0, 0.0)]), 5.0);
        assert_eq!(segment_segment(s, [p(2.0, 3.0, 0.0), p(20.0, 3.0, 0.0)]), 3.0);
        assert_eq!(segment_segment(s, [p(12.0, 0.0, 0.0), p(20.0, 0.0, 0.0)]), 2.0);
        // Side by side but for a rounding, in one plane; and crossing at that slant, half way.
        assert_eq!(segment_segment(s, [p(-1.0, 3.0, 0.0), p(11.0, 3.0 + 4e-16, 0.0)]), 3.0);
        assert!(segment_segment(s, [p(0.0, -1e-9, 0.0), p(10.0, 1e-9, 0.0)]) < 1e-15);
    }
}
