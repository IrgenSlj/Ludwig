//! A ball's face with any outline of circles. In its own coordinates, the angle round the axis and the way along the meridian, a
//! circle that is neither level nor a meridian is a wave, as an ellipse is on an unrolled cylinder. It only runs one way as long as
//! no edge goes over the places where the circle turns back round the axis: there the joins put a corner. A circle through a pole
//! that is no meridian has no such wave and is refused.
//!
//! What such a face measures is told by its edges alone. For a function `Y` of the way out that is a spherical harmonic of the
//! degree `l`, `l (l + 1) ∫ Y` over the unit ball's piece is the integral round it of how fast `Y` falls outwards; the area
//! is what the edges' bends and the corners leave of a whole turn (Gauss and Bonnet).

use crate::body::{Body, Course, Face};
use crate::draft::{Bend, Meridian, Surface, Turned};
use crate::measure::{Cone, TWELVE, gauss};
use crate::oval::{Turn, Wave};
use crate::surface::{Flat, parallel};
use crate::turned::{RADIAN, half};
use ludwig_math::curve::{Arc3, Plane};
use ludwig_math::num::{Sum, atan2, cos, normalize_angle, sin};
use ludwig_math::tol::RESOLUTION;
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir3, Point2, Point3, Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// A circle that passes a pole nearer than this, mm, is a meridian or is not told.
pub(crate) const POLE: f64 = 1e-4;

/// A meridian passes both poles nearer than this, mm.
const BESIDE: f64 = 1e-5;

/// A circle on a ball, in the ball's coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lap {
    /// The circle's plane on the ball of radius one: how much its normal looks out of the axis and along it, and how far off it is.
    out: f64,
    high: f64,
    off: f64,
    /// The angle round the axis its normal looks at.
    turn: f64,
    /// Whether it is the upper or the lower of the two places at an angle.
    side: f64,
    /// Along the meridian from a height angle.
    scale: f64,
    from: f64,
}

/// An angle from half a turn back to half a turn on.
fn wrapped(angle: f64) -> f64 {
    angle - (angle / TAU).round() * TAU
}

impl Lap {
    /// The height angle at an angle round the axis.
    fn height(&self, angle: f64) -> f64 {
        let level = self.out * cos(angle - self.turn);
        let reach = Vec2::new(level, self.high).length();
        let aside = ((reach - self.off) * (reach + self.off)).max(0.0).sqrt();
        wrapped(atan2(self.high, level) + self.side * atan2(aside, self.off))
    }

    pub fn at(&self, x: f64) -> f64 {
        self.from + self.scale * self.height(x / RADIAN)
    }

    /// The area under it: near enough to tell which way a loop runs. Where it turns back it is upright, so the steps shrink there.
    pub fn under(&self, from: f64, to: f64) -> f64 {
        summed([from, to], |x| self.at(x))
    }

    /// Its highest and its lowest place, as far as they lie between two others.
    pub fn crests(&self, from: f64, to: f64) -> impl Iterator<Item = f64> {
        let (low, high) = (from.min(to) / RADIAN, from.max(to) / RADIAN);
        let first = ((low - self.turn) / PI).ceil() as i64;
        let it = *self;
        (first..first + 3)
            .map(move |k| it.turn + k as f64 * PI)
            .filter(move |a| *a < high)
            .map(move |a| it.at(a * RADIAN))
    }
}

/// Along x from one place to another, with small steps at both ends.
fn summed([from, to]: [f64; 2], value: impl Fn(f64) -> f64) -> f64 {
    let (middle, wide, mut sum) = (0.5 * (from + to), 0.5 * (to - from), 0.0);
    gauss(&TWELVE, -FRAC_PI_2, FRAC_PI_2, 4.0, |t, step| sum += value(middle + wide * sin(t)) * wide * cos(t) * step);
    sum
}

/// How a circle lies on a ball.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Lies {
    /// Level, or a meridian: straight in the ball's coordinates.
    Straight,
    Wave,
    /// It goes through a pole and is no meridian.
    Pole,
}

impl Turned {
    /// The middle and the radius, if it is a ball.
    pub(crate) fn ball(&self) -> Option<(Point3, f64)> {
        match &self.meridian {
            Meridian::Arc { circle, .. } if circle.center.x == 0.0 => {
                Some((self.axis.origin + self.axis.z() * circle.center.y, circle.radius))
            }
            _ => None,
        }
    }

    /// How a circle on this ball lies, by its middle and the way it looks.
    pub(crate) fn lies(&self, center: Point3, n: Dir3) -> Lies {
        let Some((middle, radius)) = self.ball() else { return Lies::Straight };
        let (high, off) = (n.dot(self.axis.z()), (center - middle).dot(n.vec()) / radius);
        let near = |by: f64| by.abs() * radius <= POLE;
        if parallel(n, self.axis.z()) || (high.abs() + off.abs()) * radius <= BESIDE {
            Lies::Straight
        } else if near(high - off) || near(high + off) {
            Lies::Pole
        } else {
            Lies::Wave
        }
    }

    /// The wave a part of a circle is on this ball, near `near` along the meridian.
    pub(crate) fn lap(&self, arc: &Arc3, near: f64) -> Option<Lap> {
        let (center, n) = (arc.circle.frame.origin, arc.circle.frame.z());
        let (middle, radius) = self.ball()?;
        if self.lies(center, n) != Lies::Wave {
            return None;
        }
        let [x, y, high] = [self.axis.x(), self.axis.y(), self.axis.z()].map(|a| a.dot(n));
        let mut lap = Lap {
            out: Vec2::new(x, y).length(),
            high,
            off: (center - middle).dot(n.vec()) / radius,
            turn: atan2(y, x),
            side: 1.0,
            scale: if self.meridian.ccw() { radius } else { -radius },
            from: 0.0,
        };
        let (q, angle) = half(&self.axis, arc.middle());
        let own = atan2(q.y - (middle - self.axis.origin).dot(self.axis.z().vec()), q.x);
        let miss = |side: f64| wrapped(Lap { side, ..lap }.height(angle) - own).abs();
        lap.side = if miss(-1.0) < miss(1.0) { -1.0 } else { 1.0 };
        lap.from = self.meridian.place(q, near) - lap.scale * own;
        Some(lap)
    }

    /// The two places where a circle on this ball turns back round the axis, if it does.
    pub(crate) fn turns(&self, center: Point3, n: Dir3) -> Option<[Point3; 2]> {
        let (middle, radius) = self.ball()?;
        if self.lies(center, n) != Lies::Wave {
            return None;
        }
        // Seen so that it looks away from the ball's middle.
        let off = (center - middle).dot(n.vec()) / radius;
        let (n, off) = if off < 0.0 { (-n, -off) } else { (n, off) };
        let [x, y, high] = [self.axis.x(), self.axis.y(), self.axis.z()].map(|a| a.dot(n));
        if high.abs() >= off {
            return None;
        }
        let level = ((off - high) * (off + high)).sqrt();
        let aside = atan2(((1.0 - off) * (1.0 + off)).max(0.0).sqrt(), level);
        let turn = atan2(y, x);
        Some([turn - aside, turn + aside].map(|angle| {
            let out = self.axis.x() * cos(angle) + self.axis.y() * sin(angle);
            middle + (out * level + self.axis.z() * high) * (radius / off)
        }))
    }

    /// How far a part of a circle goes round the axis, when it is a wave and runs one way: on where the angle grows.
    pub(crate) fn runs(&self, arc: &Arc3) -> f64 {
        let (middle, _) = self.ball().expect("a wave is on a ball");
        let p = arc.middle();
        let along = arc.circle.frame.z().vec().cross(p - arc.circle.frame.origin);
        let grows = (p - middle).cross(along).dot(self.axis.z().vec()) > 0.0;
        let [a, b] = arc.ends().map(|p| half(&self.axis, p).1);
        if grows { far(b - a) } else { -far(a - b) }
    }
}

/// A way on round the axis, from nothing to a whole turn. Two places at one angle but for rounding are not a whole turn apart.
pub(crate) fn far(by: f64) -> f64 {
    Some(normalize_angle(by)).filter(|t| *t < TAU - 1e-9).unwrap_or(0.0)
}

/// The circle a ball has in common with a flat face or another ball.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rim {
    pub turn: Turn,
    /// Where it turns back round the axis of either ball: no edge finds these.
    corners: [Option<[Point3; 2]>; 2],
}

/// What a ball and another surface have in common.
pub(crate) enum Shared {
    /// One of the two is no ball, or they are told round an axis they share.
    Untold,
    /// The circle goes through a pole of one and is no meridian: that ball has to be turned first.
    Pole,
    /// Nothing, or a place where they touch.
    Nothing,
    Rim(Rim),
}

impl Rim {
    pub fn of(one: &Surface, two: &Surface, limit: f64) -> Shared {
        let ball = |s: &Surface| if let Surface::Turned(t) = s { t.ball().map(|b| (*t, b)) } else { None };
        let (t, (middle, radius), plane, other) = match (ball(one), ball(two), one, two) {
            (Some((t, b)), None, _, Surface::Plane(p)) | (None, Some((t, b)), Surface::Plane(p), _) => (t, b, *p, None),
            (Some((t, b)), Some((u, (far, wide))), ..) => {
                let way = far - b.0;
                let (apart, Some(n)) = (way.length(), Dir3::new(way)) else { return Shared::Untold };
                if t.beside(&u.axis, limit) {
                    return Shared::Untold;
                }
                if apart > b.1 + wide - limit || apart < (b.1 - wide).abs() + limit {
                    return Shared::Nothing;
                }
                let on = 0.5 * (apart + (b.1 - wide) * (b.1 + wide) / apart);
                (t, b, Plane::new(b.0 + n * on, n), Some(u))
            }
            _ => return Shared::Untold,
        };
        let (n, off) = (plane.normal(), plane.signed_distance(middle));
        let center = middle - n * off;
        let lies = [Some(t), other].map(|t| t.map_or(Lies::Wave, |t| t.lies(center, n)));
        if other.is_none() && lies[0] == Lies::Straight {
            return Shared::Untold;
        }
        if off.abs() >= radius - limit {
            return Shared::Nothing;
        }
        if lies.contains(&Lies::Pole) {
            return Shared::Pole;
        }
        let corners = [Some(t), other].map(|t| t?.turns(center, n));
        Shared::Rim(Rim { turn: Turn { center, axis: n, bend: Bend::Circle }, corners })
    }

    pub fn corners(&self) -> impl Iterator<Item = Point3> {
        self.corners.into_iter().flatten().flatten()
    }

    /// The places half way round from one point to another, either way.
    pub fn middles(&self, a: Point3, b: Point3) -> Vec<Point3> {
        [(a, b), (b, a)].into_iter().filter_map(|(a, b)| self.turn.between(a, b)).map(|e| e.middle()).collect()
    }

    /// The angle of a point round it.
    pub fn angle(&self, p: Point3) -> f64 {
        let q = Plane::new(self.turn.center, self.turn.axis).to_uv(p);
        atan2(q.y, q.x)
    }
}

/// Where a straight edge's line meets a ball: once where it touches it within `limit`.
pub(crate) fn pierced((middle, radius): (Point3, f64), [a, b]: [Point3; 2], limit: f64) -> Vec<Point3> {
    let Some(way) = Dir3::new(b - a) else { return vec![] };
    let foot = a + way * (middle - a).dot(way.vec());
    let off = foot.distance(middle);
    if (off - radius).abs() <= limit {
        vec![foot]
    } else if off > radius {
        vec![]
    } else {
        let far = ((radius - off) * (radius + off)).sqrt();
        vec![foot - way * far, foot + way * far]
    }
}

/// Whether a face's outline is the plain one, two meridians and two levels, or has a tip for one of these.
pub(crate) fn plain(flat: &[Flat]) -> bool {
    flat.len() == 1 && flat[0].points.len() == 4 && flat[0].waves.is_empty()
}

impl Body {
    /// Whether a face lies on a ball or a cone and has an outline of its own.
    pub(crate) fn trimmed(&self, face: &Face, flat: &[Flat]) -> bool {
        matches!(&face.surface, Surface::Turned(t) if t.ball().is_some() || t.side().is_some()) && !plain(flat)
    }

    /// A whole ball turned about its middle, if a face of the other body cuts it in a circle through a pole, so that none does.
    /// Its shape and its faces' numbers stay: only the seam between its halves lies elsewhere.
    pub(crate) fn turned_clear(&self, other: &Body) -> Option<Body> {
        let [Face { surface: Surface::Turned(t), .. }, _] = &self.faces[..] else { return None };
        let (middle, radius) = t.ball()?;
        let clear = |b: &Body| {
            let Surface::Turned(t) = b.faces[0].surface else { return false };
            let axis = t.axis.z();
            // A plane a hair off the axis is a meridian by its look, but its face lies too far off to be held as one.
            let hair = |p: &Plane| {
                let (n, off) = (p.normal(), p.signed_distance(middle));
                let slack = n.dot(axis).abs() * radius + off.abs();
                !parallel(n, axis) && t.lies(middle - n * off, n) == Lies::Straight && slack > RESOLUTION
            };
            let pole = |f: &Face| {
                matches!(Rim::of(&b.faces[0].surface, &f.surface, RESOLUTION), Shared::Pole)
                    || matches!(&f.surface, Surface::Plane(p) if hair(p))
            };
            !other.faces.iter().any(pole)
        };
        if clear(self) {
            return None;
        }
        let turned = |k: i32| {
            let k = f64::from(k);
            let about = Dir3::new(t.axis.x().vec() + t.axis.y() * (0.37 * k))?;
            self.placed(&Transform::rotation(middle, about, 23.0 * k)).ok()
        };
        (1..8).filter_map(turned).find(clear)
    }

    /// Whether a ball's face can be told by its loops: each edge runs one way round the axis, and none of its circles goes through a
    /// pole.
    pub(crate) fn told(&self, face: &Face, t: &Turned) -> bool {
        face.loops.iter().cloned().flatten().all(|c| {
            let Course::Round(arc) = self.course(c) else { return false };
            let (center, n) = (arc.circle.frame.origin, arc.circle.frame.z());
            // An edge that comes to a place where it turns back may overshoot it by a rounding.
            let inside = |p: &Point3| arc.distance(*p) <= POLE && arc.ends().iter().all(|e| e.distance(*p) > POLE);
            match t.lies(center, n) {
                Lies::Straight => {
                    let (middle, radius) = t.ball().expect("asked of balls alone");
                    let poles = [1.0, -1.0].map(|s| middle + t.axis.z() * (s * radius));
                    parallel(n, t.axis.z()) || !poles.iter().any(inside)
                }
                Lies::Pole => false,
                Lies::Wave => !t.turns(center, n).is_some_and(|all| all.iter().any(inside)),
            }
        })
    }
}

/// What a ball's face of any outline adds to a body, seen from `tip`.
pub(crate) fn measured(body: &Body, face: &Face, t: &Turned, flat: &[Flat], tip: Point3) -> Cone {
    let (middle, radius) = t.ball().expect("asked of balls alone");
    // The area of the piece of the unit ball as its coordinates tell it, not to the last digit: it only says how many whole turns
    // the corners make.
    let under = |([a, b], wave): ([Point2; 2], Option<&Wave>)| {
        let y = |x: f64| wave.map_or_else(|| 0.5 * (a.y + b.y), |w| w.at(x));
        summed([a.x, b.x], |x| sin(y(x) / radius)) / RADIAN
    };
    let about = flat.iter().flat_map(Flat::edges).map(under).sum::<f64>().abs();
    let way = if t.meridian.ccw() { 1.0 } else { -1.0 };
    // Of the ball of radius one, its middle the origin: the bends and corners, `∮ p × dp`, and `∮ (v pᵀ + p vᵀ) ds` with `v` out of the
    // face and along the ball.
    let mut bent = Sum::default();
    let (mut looks, mut mixed) = ([Sum::default(); 3], [[Sum::default(); 3]; 3]);
    for l in &face.loops {
        let mut ends: Vec<[(Vec3, Vec3); 2]> = vec![];
        for c in l.clone() {
            let Course::Round(arc) = body.course(c) else { unreachable!("told by circles alone") };
            // Round the face as seen from outside the ball.
            let on = if body.along(c) == (way > 0.0) { 1.0 } else { -1.0 };
            let n = arc.circle.frame.z().vec() * on;
            let foot = (arc.circle.frame.origin - middle) * (1.0 / radius);
            let wide = arc.circle.radius / radius;
            let place = |angle: f64| {
                let p = (arc.at(angle) - middle) * (1.0 / radius);
                (p, n.cross(p - foot) * (1.0 / wide))
            };
            bent.add(arc.sweep * foot.dot(n));
            gauss(&TWELVE, 0.0, arc.sweep, (arc.sweep / FRAC_PI_2).ceil().max(1.0), |angle, step| {
                let (p, along) = place(angle);
                let ds = step * wide;
                let (out, turned) = (along.cross(p), p.cross(along));
                let [p, out, turned] = [p, out, turned].map(|v| [v.x, v.y, v.z]);
                for i in 0..3 {
                    looks[i].add(turned[i] * ds);
                    (0..3).for_each(|j| mixed[i][j].add((out[i] * p[j] + p[i] * out[j]) * ds));
                }
            });
            let (first, last) = (place(0.0), place(arc.sweep));
            ends.push(if on > 0.0 { [first, last] } else { [last, first] });
        }
        // Going the other way round the solid, a loop's edges come in the other order.
        let next = |i: usize| if way > 0.0 { (i + 1) % ends.len() } else { (i + ends.len() - 1) % ends.len() };
        for i in 0..ends.len() {
            let ((p, a), (_, b)) = (ends[i][1], ends[next(i)][0]);
            bent.add(atan2(p.dot(a.cross(b)), a.dot(b)));
        }
    }
    let square = radius * radius;
    let left = TAU * (2.0 - face.loops.len() as f64) - bent.value();
    let area = left + TAU * ((about - left) / TAU).round();
    // `∫ p` and `∫ p pᵀ` over the piece.
    let looks = looks.map(|s| 0.5 * s.value());
    let looks = Vec3::new(looks[0], looks[1], looks[2]);
    let second = |v: Vec3| {
        let v = [v.x, v.y, v.z];
        let row = |i: usize| {
            let own: f64 = (0..3).map(|j| -mixed[i][j].value() / 6.0 * v[j]).sum();
            own + area / 3.0 * v[i]
        };
        Vec3::new(row(0), row(1), row(2))
    };
    // From the tip a point is at `to + radius p`, and the face looks along `way p`: `(to + r p) ((to + r p) · way p)`.
    let to = middle - tip;
    let volume = way * square * (to.dot(looks) + radius * area) / 3.0;
    let moment = (to * (to.dot(looks) + radius * area) + second(to) * radius + looks * square) * (way * square * 0.25);
    Cone { area: area * square, volume, moment }
}
