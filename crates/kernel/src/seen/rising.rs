//! A face that rises as it turns, and a ring at a slant, before the eye. Their outline has no closed form as a whole, but at each
//! place of the meridian the angles have one where the surface turns away: so it is followed along the meridian, there and
//! back. It and the helices are drawn in cubics, each of which knows how near the eye it is.

use super::{Bend, Depth, NEAR, Strand, flat};
use crate::draft::{Meridian, Rising};
use crate::surface::{Flat, SLANT, corners};
use crate::turned::RADIAN;
use ludwig_math::curve::{Circle2, Line2};
use ludwig_math::fitted::Fitted;
use ludwig_math::free::{Free, Way};
use ludwig_math::helix::Helix;
use ludwig_math::num::{acos, atan2, bracketed_root, cos, normalize_angle, sin};
use ludwig_math::oval::{Other, cubic_meets};
use ludwig_math::sorted::sort_by;
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir2, Point2, Point3, Vec2, Vec3};
use std::f64::consts::{PI, TAU};

/// A cubic lies no farther off the surface, mm, nor along it off the outline, at the places that are looked at.
const STRAYS: f64 = 1e-3;
/// A piece is halved so often at the most.
const HALVINGS: u32 = 12;
/// In so many parts of a turn of the meridian one looks for the places where the outline begins or turns back.
const PARTS: f64 = 48.0;
/// The outline is walked in steps that turn no more than this round the axis, radians.
const STEP: f64 = 0.2;
/// A line that lies this near to a surface runs on it, mm, and one looks along the surface where it leans no more than this.
const ON: f64 = 2e-3;
const ALONG: f64 = 1e-2;

/// A cubic in the view, where z points to the eye.
fn cubic(faces: [usize; 2], points: [Point3; 4]) -> Strand {
    let [p, a, b, q] = points.map(flat);
    let bend = Some(Bend::Oval(Free::through(p, Way::Cubic { a, b }, q)));
    Strand { faces, ends: [p, q], bend, depth: Depth::Cubic(points.map(|p| p.z)), cut: false, buried: false }
}

/// The strands of a helix. Seen along its axis it is an arc that comes nearer evenly; any other way it is drawn in cubics so short
/// that they lie on the faces beside it as every other edge does.
pub(super) fn helix(faces: [usize; 2], h: &Helix, to: &Transform) -> Vec<Strand> {
    let axis = to.apply_vec(h.axis.z().vec());
    if Vec2::new(axis.x, axis.y).length() <= SLANT {
        let center = flat(to.apply_point(h.axis.origin));
        let [a, b] = h.ends().map(|p| to.apply_point(p));
        let (ends, out) = ([flat(a), flat(b)], flat(a) - center);
        let bend = Bend::Round {
            circle: Circle2 { center, radius: h.radius },
            from: atan2(out.y, out.x),
            sweep: h.sweep * axis.z.signum(),
        };
        let depth = Depth::Straight([a.z, b.z]);
        return vec![Strand { faces, ends, bend: Some(bend), depth, cut: false, buried: false }];
    }
    // A cubic over the angle a strays by 1.81e-5 r a⁶ from its cylinder and by 1.12e-4 c a⁵ along it.
    let most = 0.25 * NEAR;
    let near = |a: f64| 1.9e-5 * h.radius * a.powi(6) + 1.2e-4 * h.climb.abs() * a.powi(5) <= most;
    let mut count = (h.sweep / 0.5).ceil().max(1.0);
    while !near(h.sweep / count) {
        count = (1.2 * count).ceil();
    }
    let step = h.sweep / count;
    let share = 4.0 / 3.0 * sin(0.25 * step) / cos(0.25 * step);
    let place = |k: u32| {
        let angle = h.from + step * f64::from(k);
        let round = h.axis.y() * cos(angle) - h.axis.x() * sin(angle);
        let on = round * h.radius + h.axis.z() * h.climb;
        (to.apply_point(h.at(angle)), to.apply_vec(on * share))
    };
    let strand = |k: u32| {
        let ((p, u), (q, v)) = (place(k), place(k + 1));
        cubic(faces, [p, p + u, q - v, q])
    };
    (0..count as u32).map(strand).collect()
}

/// The strands of cubics end to end.
pub(super) fn fitted(faces: [usize; 2], curve: &Fitted, to: &Transform) -> Vec<Strand> {
    curve.placed(to).pieces().map(|p| cubic(faces, p)).collect()
}

/// A surface and an eye: how much it looks to the eye at a place of the meridian and an angle round the axis from the eye's is
/// `a cos + b sin − c`, times what is above zero.
struct Before<'a> {
    of: &'a Rising,
    /// How much of the way to the eye goes out from the axis, at which angle, and how much along it.
    lean: f64,
    toward: f64,
    rate: f64,
    /// The angle in the middle of the face, and how far it goes to either side.
    middle: f64,
    half: f64,
}

/// A part of the outline there and back: between two places of the meridian, by an angle whose cosine says how far it is between
/// them. It is walked from one angle to another.
#[derive(Clone, Copy)]
struct Walk {
    ends: [f64; 2],
    from: f64,
    to: f64,
}

/// A point of the outline: where, at which angle from the middle of the face, which way it goes on, and whether it goes round
/// the axis forwards.
struct Spot {
    at: Point3,
    angle: f64,
    on: Vec3,
    round: f64,
}

impl Before<'_> {
    /// `[a, b, c]` and how fast each changes, at a place of the meridian.
    fn terms(&self, s: f64) -> [[f64; 3]; 2] {
        let (q, t, b) = self.of.of.meridian.course(s);
        let (l, e, c) = (self.lean, self.rate, self.of.climb);
        let (up, back) = (self.of.tilt.x(), self.of.tilt.y());
        let on = q.x * up + c * back;
        // What the leaning adds: its up goes against the way round.
        let (high, gain) = (q.y * t.y, t.y * t.y + q.y * b.y);
        let own = [on * t.y * l, (-c * t.x + back * up * high) * l, (q.x * t.x + back * back * high) * e];
        let gains = [
            (up * t.x * t.y + on * b.y) * l,
            (-c * b.x + back * up * gain) * l,
            (t.x * t.x + q.x * b.x + back * back * gain) * e,
        ];
        [own, gains]
    }

    /// Above zero where the outline passes a place of the meridian, twice; and how fast that changes.
    fn passes(&self, s: f64) -> [f64; 2] {
        let [[a, b, c], [da, db, dc]] = self.terms(s);
        [a * a + b * b - c * c, 2.0 * (a * da + b * db - c * dc)]
    }

    fn spot(&self, w: &Walk, t: f64) -> Spot {
        let [low, high] = w.ends;
        let s = 0.5 * (low + high) - 0.5 * (high - low) * cos(t);
        let [[a, b, c], [da, db, dc]] = self.terms(s);
        let most = Vec2::new(a, b).length();
        let aside = acos(if most > 0.0 { (c / most).clamp(-1.0, 1.0) } else { 0.0 });
        let u = atan2(b, a) + if sin(t) < 0.0 { -aside } else { aside };
        let angle = normalize_angle(self.toward + u - self.middle + PI) - PI;
        // By the angle and along the meridian it goes on so that this way of looking to the eye stays nothing.
        let (round, up) = (da * cos(u) + db * sin(u) - dc, a * sin(u) - b * cos(u));
        let whole = self.middle + angle;
        let (q, way, _) = self.of.of.meridian.course(s);
        let ([out, high, ahead], (along, on)) = (self.of.sides(whole), self.of.pace(q));
        let on = (ahead * on + out * along.x + high * along.y) * round + (out * way.x + high * way.y) * up;
        Spot { at: self.of.at(whole, s), angle, on, round }
    }

    /// How far off the outline a point close to it lies: off the surface, and along the surface.
    fn off(&self, p: Point3) -> [f64; 2] {
        let (q, angle) = self.of.unwound(p);
        let [[a, b, c], [da, db, dc]] = self.terms(self.of.of.meridian.place(q, 0.0));
        let u = angle - self.toward;
        let slope = Vec2::new(
            (b * cos(u) - a * sin(u)) / Vec2::new(self.of.wide(q), self.of.climb).length(),
            da * cos(u) + db * sin(u) - dc,
        );
        [self.of.within(p).abs(), (a * cos(u) + b * sin(u) - c).abs() / slope.length()]
    }

    /// The parts of the outline between two places of the meridian.
    fn walks(&self, low: f64, high: f64) -> Vec<Walk> {
        let turn = match &self.of.of.meridian {
            Meridian::Line(_) => 1.0,
            Meridian::Arc { circle, .. } => ((high - low) / (TAU * circle.radius) * PARTS).ceil().max(2.0),
        };
        let at = |k: u32| if f64::from(k) == turn { high } else { low + (high - low) * f64::from(k) / turn };
        let mut stops = vec![low];
        // Between two places where it stands still it is zero once at the most.
        stops.extend((0..turn as u32).filter_map(|k| bracketed_root(|s| self.passes(s)[1], at(k), at(k + 1), 1e-12)));
        stops.push(high);
        let turns = stops.windows(2).filter_map(|w| bracketed_root(|s| self.passes(s)[0], w[0], w[1], 1e-15));
        let mut ends: Vec<f64> = turns.chain([low, high]).collect();
        sort_by(&mut ends, f64::total_cmp);
        let mut all = vec![];
        for w in ends.windows(2).filter(|w| w[0] < w[1] && self.passes(0.5 * (w[0] + w[1]))[0] > 0.0) {
            // At an end of the face it does not turn back: there it is taken to go on.
            let on = 0.5 * (w[1] - w[0]);
            let open = [w[0] == low, w[1] == high];
            let ends = [if open[0] { w[0] - on } else { w[0] }, if open[1] { w[1] + on } else { w[1] }];
            let told = |s: f64| acos(((ends[0] + ends[1] - 2.0 * s) / (ends[1] - ends[0])).clamp(-1.0, 1.0));
            let (a, b) = (told(w[0]), told(w[1]));
            let walk = |from: f64, to: f64| Walk { ends, from, to };
            match open {
                [false, false] => all.push(walk(-PI, PI)),
                [false, true] => all.push(walk(-b, b)),
                [true, false] => all.push(walk(a, TAU - a)),
                [true, true] => all.extend([walk(a, b), walk(-b, -a)]),
            }
        }
        all
    }

    /// The parts of a walk that lie on the face, each from an angle to an angle.
    fn within(&self, w: &Walk) -> Vec<[f64; 2]> {
        let mut stops: Vec<(f64, Spot)> = vec![];
        let mut open: Vec<f64> = (0..=16).rev().map(|k| w.from + (w.to - w.from) * f64::from(k) / 16.0).collect();
        while let Some(t) = open.pop() {
            let spot = self.spot(w, t);
            if let Some((last, before)) = stops.last() {
                let turned = normalize_angle(spot.angle - before.angle + PI) - PI;
                if turned.abs() > STEP && t - last > 1e-9 {
                    open.extend([t, 0.5 * (last + t)]);
                    continue;
                }
                if (spot.round > 0.0) != (before.round > 0.0)
                    && let Some(still) = bracketed_root(|t| self.spot(w, t).round, *last, t, 1e-12)
                    && still > *last
                    && still < t
                {
                    stops.push((still, self.spot(w, still)));
                }
            }
            stops.push((t, spot));
        }
        let over = |s: &Spot| s.angle.abs() - self.half;
        let mut all: Vec<[f64; 2]> = vec![];
        let mut start = (over(&stops[0].1) <= 0.0).then_some(w.from);
        for pair in stops.windows(2) {
            let [(s, a), (t, b)] = pair else { continue };
            if (over(a) <= 0.0) == (over(b) <= 0.0) {
                continue;
            }
            let cut = bracketed_root(|t| over(&self.spot(w, t)), *s, *t, 1e-14).unwrap_or(*t);
            match start.take() {
                Some(from) => all.push([from, cut]),
                None => start = Some(cut),
            }
        }
        all.extend(start.map(|from| [from, w.to]));
        all.retain(|[a, b]| a < b);
        all
    }

    /// Adds the cubics of a walk from one angle to another, in the body's coordinates.
    fn drawn(&self, w: &Walk, [s, t]: [f64; 2], halvings: u32, out: &mut Vec<[Point3; 4]>) {
        let [a, b] = [s, t].map(|t| self.spot(w, t));
        let chord = b.at - a.at;
        let long = chord.length();
        if long <= STRAYS || halvings == 0 {
            out.push([a.at, a.at.lerp(b.at, 1.0 / 3.0), a.at.lerp(b.at, 2.0 / 3.0), b.at]);
            return;
        }
        let ways = [&a, &b].map(|s| s.on * (1.0 / s.on.length()));
        let turns = ways[0].dot(ways[1]);
        if turns > 0.2 && ways.iter().all(|w| w.dot(chord) > 0.0) {
            // As long as an arc of a circle asks for that turns as far.
            let share = long * 2.0 / (3.0 * (1.0 + (0.5 * (1.0 + turns)).sqrt()));
            let [p, u, v, q] = [a.at, a.at + ways[0] * share, b.at - ways[1] * share, b.at];
            let strays = |t: f64| {
                let (m, n) = (u.lerp(v, t), p.lerp(u, t));
                let [off, along] = self.off(n.lerp(m, t).lerp(m.lerp(v.lerp(q, t), t), t));
                off > STRAYS || along > STRAYS
            };
            if ![0.25, 0.5, 0.75].into_iter().any(strays) {
                out.push([p, u, v, q]);
                return;
            }
        }
        let middle = 0.5 * (s + t);
        self.drawn(w, [s, middle], halvings - 1, out);
        self.drawn(w, [middle, t], halvings - 1, out);
    }
}

/// The places of the meridian that lie farthest from the axis and nearest to it, if it turns back between its ends.
fn widest(of: &Rising) -> Vec<Point2> {
    let back = of.tilt.y() * of.tilt.y();
    // How the square of the distance grows for a step along the meridian, by the half of it.
    let grows = |q: Point2, way: Vec2| q.x * way.x + back * q.y * way.y;
    match &of.of.meridian {
        // The distance along it: a line that goes straight out or runs with the axis never turns back.
        Meridian::Line(l) => {
            let bends = l.dir.x() * l.dir.x() + back * l.dir.y() * l.dir.y();
            if back == 0.0 { vec![] } else { vec![l.at(-grows(l.origin, l.dir.vec()) / bends)] }
        }
        Meridian::Arc { circle, .. } if back == 0.0 => {
            [1.0, -1.0].map(|side| circle.center + Vec2::new(side * circle.radius, 0.0)).to_vec()
        }
        Meridian::Arc { circle, .. } => {
            let at = |t: f64| circle.center + Vec2::new(cos(t), sin(t)) * circle.radius;
            let slope = |t: f64| grows(at(t), Vec2::new(-sin(t), cos(t)));
            let half = 0.5 * PI;
            let turns = [[-half, half], [half, 3.0 * half]].map(|[a, b]| bracketed_root(slope, a, b, 1e-14));
            turns.into_iter().flatten().map(at).collect()
        }
    }
}

/// The lines along which a face turns away from the eye.
pub(super) fn outline(face: usize, of: &Rising, flats: &[Flat], to: &Transform, eye: Vec3) -> Vec<Strand> {
    let axis = &of.of.axis;
    let [x, y, rate] = [axis.x(), axis.y(), axis.z()].map(|a| a.vec().dot(eye));
    let (low, high) = corners(&flats[0]);
    let (from, sweep) = (low.x / RADIAN, (high.x - low.x) / RADIAN);
    let lean = Vec2::new(x, y).length();
    if lean <= SLANT {
        // From along the axis: the widest and the narrowest helix.
        let lines = widest(of).into_iter().flat_map(|q| {
            let s = of.of.meridian.place(q, 0.5 * (low.y + high.y));
            let on = s > low.y && s < high.y && q.x > NEAR;
            if on { helix([face; 2], &of.helix(q, from, sweep), to) } else { vec![] }
        });
        return lines.collect();
    }
    let half = 0.5 * sweep;
    let b = Before { of, lean, toward: atan2(y, x), rate, middle: from + half, half };
    let mut all = vec![];
    for w in b.walks(low.y, high.y) {
        for run in b.within(&w) {
            let ends = run.map(|t| b.spot(&w, t));
            let straight = matches!(of.of.meridian, Meridian::Line(_))
                && (ends[0].angle - ends[1].angle).abs() <= 1e-12
                && ends.iter().all(|e| e.round.abs() <= 1e-12 * e.on.length());
            if straight {
                all.push(Strand::line([face; 2], ends.map(|e| to.apply_point(e.at))));
                continue;
            }
            let mut found = vec![];
            b.drawn(&w, run, HALVINGS, &mut found);
            all.extend(found.into_iter().map(|c| cubic([face; 2], c.map(|p| to.apply_point(p)))));
        }
    }
    all
}

impl Rising {
    /// How far along a line of sight from `q` it meets the surface, no farther than `far`, but for where that is only `p`, beside `q`,
    /// again: where `p` lies on the surface, and the surface goes on from there. `size` is that of the face.
    pub(super) fn sights(&self, [p, q]: [Point3; 2], eye: Vec3, far: f64, size: f64) -> Vec<f64> {
        let mut found = self.pierced(q, eye, far);
        if self.within(p).abs() <= ON {
            // So far off it bends back over a line it turns away along.
            let wide = 3.0 * (2.0 * size * ON).sqrt();
            let rate = self.front(p).dot(eye);
            if rate.abs() <= ALONG {
                found.retain(|(t, _)| *t > wide);
            } else if found.first().is_some_and(|(t, out)| *t <= wide && *out == (rate > 0.0)) {
                found.remove(0);
            }
        }
        found.into_iter().map(|(t, _)| t).collect()
    }
}

/// The depth of a cubic at its parameter, and where that is zero.
pub(super) fn depth([p, a, b, q]: [f64; 4], t: f64) -> f64 {
    let mix = |a: f64, b: f64| a + (b - a) * t;
    let (m, n) = (mix(a, b), mix(p, a));
    mix(mix(n, m), mix(m, mix(b, q)))
}

pub(super) fn levels(c: [f64; 4]) -> Vec<f64> {
    let points = [0, 1, 2, 3].map(|k| Point2::new(k as f64 / 3.0, c[k]));
    let zero = Line2 { origin: Point2::ORIGIN, dir: Dir2::X };
    cubic_meets(&points, &Other::Line(zero)).into_iter().map(|p| p.x).collect()
}
