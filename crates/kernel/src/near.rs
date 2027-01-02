//! Distances between points and edges in space.

use crate::body::Course;
use crate::fitted;
use crate::oval::crossings;
use ludwig_math::curve::{Arc3, Circle2, Line2};
use ludwig_math::helix::Helix;
use ludwig_math::intersect::{Hits2, PlaneCircle, circle_circle_2d, line_circle_2d, plane_circle};
use ludwig_math::interval::Box3;
use ludwig_math::num::{atan2, bracketed_root, cos, sin};
use ludwig_math::oval::{Form, OvalArc};
use ludwig_math::sorted::{ranked, sort_by};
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

/// The same pairs one by one, in no order that means anything, and how many boxes were held against each other for it. Found by going along x in
/// strips across y, in both lists at once: a wide box then meets only what lies as high.
pub(crate) fn each_close(first: &[Box3], second: &[Box3], mut met: impl FnMut(usize, usize)) -> usize {
    // What lies beside all of the other list meets none of it.
    let second = meeting(second, first.iter().copied());
    let first = meeting(first, second.iter().map(|b| b.0));
    let strips = Strips::of(&first, &second);
    let (one, two) = (strips.laid(&first), strips.laid(&second));
    let mut held = first.len() + second.len();
    for strip in 0..strips.many {
        let (mut one, mut two) = (one.of(strip), two.of(strip));
        // Whichever begins first meets those of the other list that begin before it ends.
        while let ([a, more @ ..], [b, others @ ..]) = (one, two) {
            let last = if a.is.min.x <= b.is.min.x { a } else { b };
            let over = if a.is.min.x <= b.is.min.x { two } else { one };
            for o in over.iter().take_while(|o| o.is.min.x <= last.is.max.x + RESOLUTION) {
                held += 1;
                // Two that share more strips meet in the first of them.
                if last.from.max(o.from) == strip && last.is.intersects(o.is, Tol::RESOLUTION) {
                    let (a, b) = if a.is.min.x <= b.is.min.x { (last, o) } else { (o, last) };
                    met(a.place, b.place);
                }
            }
            if a.is.min.x <= b.is.min.x { one = more } else { two = others }
        }
    }
    held
}

/// Those of a list that meet the box round others, with their places.
fn meeting(list: &[Box3], others: impl Iterator<Item = Box3>) -> Vec<(Box3, usize)> {
    let Some(round) = others.reduce(Box3::union) else { return vec![] };
    let all = list.iter().copied().zip(0..);
    all.filter(|(b, _)| b.intersects(round, Tol::RESOLUTION)).collect()
}

/// Strips across y, so many that a box lies in about two of them.
struct Strips {
    many: usize,
    low: f64,
    rate: f64,
}

/// The boxes of each strip, one strip after the other, by where they begin along x.
struct Laid {
    boxes: Vec<Lies>,
    begin: Vec<usize>,
}

/// A box by its place in its list, and the first strip that it lies in.
#[derive(Clone, Copy)]
struct Lies {
    is: Box3,
    place: usize,
    from: usize,
}

impl Strips {
    fn of(first: &[(Box3, usize)], second: &[(Box3, usize)]) -> Self {
        let all = || first.iter().chain(second).map(|b| &b.0);
        let (low, high) = all().fold((f64::MAX, f64::MIN), |(l, h), b| (l.min(b.min.y), h.max(b.max.y)));
        let (tall, own) = (high - low, all().map(|b| b.max.y - b.min.y).sum::<f64>());
        let count = first.len() + second.len();
        // Fewer than so many are gone through faster than they are laid out.
        let many = if count >= 64 && tall > 0.0 { (count as f64 * (tall / own).min(1.0)) as usize } else { 1 };
        let many = many.clamp(1, 1024);
        Self { many, low, rate: if many > 1 { many as f64 / tall } else { 0.0 } }
    }

    fn at(&self, y: f64) -> usize {
        (((y - self.low) * self.rate) as usize).min(self.many - 1)
    }

    fn laid(&self, list: &[(Box3, usize)]) -> Laid {
        let span = |b: &Box3| [self.at(b.min.y), self.at(b.max.y + RESOLUTION)];
        let spans: Vec<[usize; 2]> = list.iter().map(|(b, _)| span(b)).collect();
        let mut begin = vec![0; self.many + 1];
        spans.iter().for_each(|[from, to]| (*from..=*to).for_each(|strip| begin[strip + 1] += 1));
        (0..self.many).for_each(|strip| begin[strip + 1] += begin[strip]);
        let order = ranked(list.iter().map(|(b, _)| b.min.x));
        let Some(first) = order.first() else { return Laid { boxes: vec![], begin } };
        let mut boxes = vec![Lies { is: list[*first].0, place: 0, from: 0 }; begin[self.many]];
        let mut next = begin.clone();
        for at in order {
            let ([from, to], (is, place)) = (spans[at], list[at]);
            for strip in from..=to {
                boxes[next[strip]] = Lies { is, place, from };
                next[strip] += 1;
            }
        }
        Laid { boxes, begin }
    }
}

impl Laid {
    fn of(&self, strip: usize) -> &[Lies] {
        &self.boxes[self.begin[strip]..self.begin[strip + 1]]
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
            Course::Fitted(f) => f.distance(p),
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
            Course::Fitted(f) => f.reach(n),
        }
    }

    /// The point at a part of its way, from 0 to 1.
    pub fn at(&self, t: f64) -> Point3 {
        match self {
            Course::Straight([a, b]) => a.lerp(*b, t),
            Course::Round(arc) => arc.at(arc.sweep * t),
            Course::Oval(arc) => arc.at(arc.from + arc.sweep * t),
            Course::Helix(h) => h.at(h.from + h.sweep * t),
            Course::Fitted(f) => f.at(f.whole() * t),
        }
    }

    pub fn middle(&self) -> Point3 {
        match self {
            Course::Straight([a, b]) => a.lerp(*b, 0.5),
            Course::Round(a) => a.middle(),
            Course::Oval(a) => a.middle(),
            Course::Helix(h) => h.middle(),
            Course::Fitted(f) => f.middle(),
        }
    }

    pub fn bounds(&self) -> Box3 {
        match self {
            Course::Straight(s) => Box3::around(*s).expect("two points"),
            Course::Round(a) => a.bounds(),
            Course::Oval(a) => a.bounds(),
            Course::Helix(h) => h.bounds(),
            Course::Fitted(f) => f.bounds(),
        }
    }

    /// The point at an angle; a straight edge has none, and is never halved.
    fn turned(&self, angle: f64) -> Point3 {
        match self {
            Course::Straight([a, _]) => *a,
            Course::Round(a) => a.at(angle),
            Course::Oval(a) => a.at(angle),
            Course::Helix(h) => h.at(angle),
            Course::Fitted(f) => f.at(angle),
        }
    }

    /// How far the part between two angles bows out from its chord.
    fn bow(&self, [from, to]: [f64; 2]) -> f64 {
        let turn = to - from;
        match self {
            Course::Straight(_) => 0.0,
            Course::Round(a) => a.bow(turn),
            Course::Oval(a) => a.bow(turn),
            Course::Helix(h) => h.bow(turn),
            Course::Fitted(f) => f.chord([from, to]).1,
        }
    }

    pub fn whole(&self) -> Piece {
        let [from, to] = match self {
            Course::Straight(chord) => return Piece { angles: [0.0; 2], chord: *chord, bow: 0.0 },
            Course::Round(a) => [0.0, a.sweep],
            Course::Oval(a) => [a.from, a.from + a.sweep],
            Course::Helix(h) => [h.from, h.from + h.sweep],
            Course::Fitted(f) => [0.0, f.whole()],
        };
        Piece { angles: [from, to], chord: [self.turned(from), self.turned(to)], bow: self.bow([from, to]) }
    }

    /// Both halves of a piece: only the point between them is new.
    pub fn halves(&self, piece: &Piece) -> [Piece; 2] {
        let ([from, to], [a, b]) = (piece.angles, piece.chord);
        let middle = 0.5 * (from + to);
        let at = self.turned(middle);
        [([from, middle], [a, at]), ([middle, to], [at, b])].map(|(angles, chord)| Piece {
            angles,
            chord,
            bow: self.bow(angles),
        })
    }
}

/// A part of an edge between two angles: its chord, and how far the edge bows out from that.
#[derive(Clone, Copy)]
pub(crate) struct Piece {
    pub angles: [f64; 2],
    pub chord: [Point3; 2],
    pub bow: f64,
}

/// Never more than the distance between two arcs. For arcs that turn about one axis, as those of a turned solid do, it is the
/// distance between their whole circles.
fn at_least(a: &Arc3, b: &Arc3) -> f64 {
    let (f, g, r) = (&a.circle.frame, &b.circle.frame, b.circle.radius);
    let way = g.origin - f.origin;
    let rise = way.dot(f.z().vec());
    // How far a point of the second may lie from where it were if it turned about the axis of the first.
    let off = (way - f.z() * rise).length() + 2.0 * r * f.z().vec().cross(g.z().vec()).length();
    Vec2::new(r - a.circle.radius, rise).length() - off
}

/// Whether two edges come within `limit` of each other. Curved ones are halved until their chords decide; it errs on the
/// side of yes, by a hundredth of the limit.
pub(crate) fn nears(a: &Course, b: &Course, limit: f64) -> bool {
    if let (Course::Round(a), Course::Round(b)) = (a, b)
        && at_least(a, b) > 1.01 * limit
    {
        return false;
    }
    let mut open = vec![];
    let mut next = Some((a.whole(), b.whole()));
    while let Some((i, j)) = next.take().or_else(|| open.pop()) {
        let bows = i.bow + j.bow;
        if segment_segment(i.chord, j.chord) > limit + bows {
            continue;
        }
        if bows <= 0.01 * limit {
            return true;
        }
        if i.bow > j.bow {
            open.extend(a.halves(&i).map(|half| (half, j)));
        } else {
            open.extend(b.halves(&j).map(|half| (i, half)));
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
        (own @ (Course::Fitted(_) | Course::Oval(_)), other) | (other, own @ (Course::Fitted(_) | Course::Oval(_))) => {
            let fresh = |p: Point3, end: Point3| own.parted(end, p, |q| other.distance(q) > limit);
            let places = match (own, other) {
                (Course::Fitted(f), other) | (other, Course::Fitted(f)) => fitted::crossings(f, other, limit),
                (Course::Oval(oval), other) => crossings(oval, other, limit),
                _ => unreachable!("one of the two"),
            };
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
        Course::Oval(_) | Course::Helix(_) | Course::Fitted(_) => vec![],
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
            Course::Straight(_) | Course::Helix(_) | Course::Fitted(_) => None,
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
            Course::Fitted(f) => f.nearest(p),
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
            Course::Fitted(f) => {
                let (o, whole) = (if forward { 0.0 } else { f.whole() }, f.whole());
                let (from, last) = (f.at(o), f.at(whole - o));
                let off = |t: f64| f.at((o - t).abs()).distance(from) - far;
                // The first cubic that ends this far away.
                let first = (1..=f.count()).map(|k| k as f64).find(|t| off(*t) >= 0.0);
                let t = first.and_then(|t| bracketed_root(off, t - 1.0, t, 1e-12));
                (from, t.map_or(last, |t| f.at((o - t).abs())))
            }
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
            Course::Fitted(f) => off(f.at(0.5 * (f.nearest(a) + f.nearest(b)))),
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
    use ludwig_math::curve::Circle3;
    use ludwig_math::transform::Frame;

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

    /// Into how many parts the edges are cut to measure how far apart they are.
    const POINTS: u32 = 100;

    /// The same question asked of points close together on both edges, which no shortcut takes part in.
    fn nearest(a: &Course, b: &Course) -> f64 {
        let points =
            |c: &Course| -> Vec<Point3> { (0..=POINTS).map(|k| c.at(f64::from(k) / f64::from(POINTS))).collect() };
        let (one, two) = (points(a), points(b));
        let gap = |s: &[Point3], t: &[Point3]| segment_segment([s[0], s[1]], [t[0], t[1]]);
        one.windows(2).flat_map(|s| two.windows(2).map(move |t| gap(s, t))).fold(f64::INFINITY, f64::min)
    }

    /// Edges of every kind, near each other and far apart, some about one axis and some all but: `nears` agrees with their distance.
    #[test]
    fn edges_near_each_other_are_told_from_those_apart() {
        let mut state = 7_u64;
        let mut some = |from: f64, to: f64| {
            state = state.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F);
            from + (to - from) * ((state >> 33) as f64 / f64::from(1_u32 << 31))
        };
        let (mut yes, mut no) = (0, 0);
        for turn in 0..480 {
            let axis = Vec3::new(some(-1.0, 1.0), some(-1.0, 1.0), some(0.2, 1.0));
            let mut one = |about: Option<Vec3>, k: u32| -> Course {
                let near = if about.is_some() { [0.0, 1e-9, 0.3][(turn % 3) as usize] } else { 6.0 };
                let way =
                    about.unwrap_or(axis) + Vec3::new(some(-near, near), some(-near, near), some(-near, near)) * 0.1;
                let z = Dir3::new(way).expect("a way");
                let up = if about.is_some() { z * some(-4.0, 4.0) } else { Vec3::ZERO };
                let origin = p(some(-near, near), some(-near, near), some(-near, near)) + up;
                let frame = Frame::new(origin, z, None);
                let (radius, sweep) = (some(1.0, 9.0), some(0.2, 6.2));
                let round = Arc3 { circle: Circle3 { frame, radius }, sweep };
                match k % 4 {
                    0 | 1 => Course::Round(round),
                    2 => Course::Straight([round.at(0.0), round.at(sweep) + z * some(-3.0, 3.0)]),
                    _ => Course::Oval(OvalArc {
                        center: origin,
                        long: frame.x() * radius,
                        short: frame.y() * (0.4 * radius),
                        from: some(0.0, 3.0),
                        sweep,
                    }),
                }
            };
            let a = one(None, turn);
            let b = one((turn % 2 == 0).then_some(axis), turn / 2);
            let gap = nearest(&a, &b);
            // So far inside the edges lie the chords of those parts at most: an eighth of a part's angle squared, times the radius.
            let blur = 2.0 * 9.0 * (6.2 / f64::from(POINTS)).powi(2) / 8.0;
            for limit in [0.02, 0.4, 2.0, 0.5 * gap - blur, gap + 2.0 * blur].into_iter().filter(|l| *l > 1e-4) {
                let near = nears(&a, &b, limit);
                assert_eq!(near, nears(&b, &a, limit), "either way round: {a:?} {b:?} {limit}");
                if gap > 1.01 * limit + blur {
                    assert!(!near, "{gap} apart, asked {limit}: {a:?} {b:?}");
                    no += 1;
                } else if gap < limit - blur {
                    assert!(near, "{gap} apart, asked {limit}: {a:?} {b:?}");
                    yes += 1;
                }
            }
        }
        assert!(yes > 300 && no > 300, "both answers are asked for: {yes} and {no}");
    }

    /// Boxes of every shape, flat ones as of a line that is level or plumb and those of points too: each pair that meets is found once, and no other.
    #[test]
    fn boxes_that_meet_are_found_once_however_they_lie() {
        let mut state = 11_u64;
        let mut some = |to: u32| {
            state = state.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F);
            f64::from((state >> 33) as u32 % to)
        };
        for (n, room) in [(3, 4), (20, 9), (90, 30), (300, 40), (300, 4)] {
            let mut list = |wide: u32, tall: u32| -> Vec<Box3> {
                let mut one = || {
                    let min = p(some(room), some(room), some(3));
                    Box3 { min, max: min + Vec3::new(some(wide), some(tall), some(2)) }
                };
                (0..n).map(|_| one()).collect()
            };
            for (a, b) in
                [(list(9, 2), list(1, 1)), (list(1, 9), list(9, 1)), (list(30, 30), list(2, 30)), (list(1, 1), vec![])]
            {
                let meets = |i: usize, j: usize| a[i].intersects(b[j], Tol::RESOLUTION).then_some((i, j));
                let all: Vec<_> = (0..a.len()).flat_map(|i| (0..b.len()).filter_map(move |j| meets(i, j))).collect();
                assert_eq!(close(&a, &b), all, "{n} boxes in {room} mm");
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
