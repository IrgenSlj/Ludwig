//! Edges that no closed form holds: cubics end to end, as near to where two surfaces meet as the resolution. On a round face
//! unrolled such an edge is a wave that only ever runs one way, by the angle round the axis; a flat face has its cubics as they are.

use crate::body::Course;
use crate::draft::{Cylinder, Meridian, Surface, Turned};
use crate::near::segment_segment;
use crate::turned::RADIAN;
use ludwig_math::curve::{Line2, Plane};
use ludwig_math::fitted::{Fitted, Piece, Place};
use ludwig_math::num::{atan2, bracketed_root, cos, sin};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::RESOLUTION;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir2, Point2, Point3, Vec2, Vec3};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// Where it turns back round an axis, as parameters: an edge runs one way alone.
pub(crate) fn turns_back(curve: &Fitted, axis: &Frame) -> Vec<f64> {
    let round = |t: f64| {
        let (p, v) = (axis.to_local(curve.at(t)), curve.speed(t));
        p.x * v.dot(axis.y().vec()) - p.y * v.dot(axis.x().vec())
    };
    let steps: Vec<f64> = (0..=8 * curve.count()).map(|k| 0.125 * k as f64).collect();
    let changes = steps.windows(2).filter(|w| (round(w[0]) < 0.0) != (round(w[1]) < 0.0));
    changes.filter_map(|w| bracketed_root(round, w[0], w[1], 1e-13)).collect()
}

/// How near such an edge is made to the curve it stands for.
pub(crate) const NEAR: f64 = 0.5 * RESOLUTION;
/// Nearer than this to a cone's tip a plane counts as through it, mm: the curve would turn in a point there.
pub(crate) const TIP: f64 = 100.0 * RESOLUTION;
/// Two edges lie along each other over a stretch where they do at so many places of it and are both this smooth.
const PLACES: u32 = 7;

/// Such an edge on a cylinder or a cone, unrolled.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Drawn {
    /// In the axis' own frame.
    curve: Fitted,
    /// What the face is made of, in the half plane out of the axis.
    side: Line2,
    /// How wide one radian is there, less than zero where angles grow to the left.
    per: f64,
    /// The angle at each end of a cubic, on from the one before.
    turns: Arc<[f64]>,
}

/// One place of a wave with a step along it.
pub(crate) struct Stretch {
    pub at: Point2,
    pub by: Vec2,
}

impl Cylinder {
    pub(crate) fn drawn(&self, curve: &Fitted) -> Drawn {
        let side = Line2 { origin: Point2::new(self.radius, 0.0), dir: Dir2::Y };
        Drawn::new(curve, &self.axis, side, self.radius * self.way())
    }
}

impl Turned {
    /// `None` on what is made of an arc.
    pub(crate) fn drawn(&self, curve: &Fitted) -> Option<Drawn> {
        let Meridian::Line(side) = self.meridian else { return None };
        Some(Drawn::new(curve, &self.axis, side, RADIAN))
    }
}

impl Drawn {
    pub fn new(curve: &Fitted, axis: &Frame, side: Line2, per: f64) -> Drawn {
        let curve = curve.within(axis);
        let mut turns: Vec<f64> = vec![];
        for p in curve.points().iter().step_by(3) {
            let own = atan2(p.y, p.x);
            let near = turns.last().copied().unwrap_or(own);
            turns.push(own + ((near - own) / TAU).round() * TAU);
        }
        Drawn { curve, side, per, turns: turns.into() }
    }

    /// How far round the axis it goes, radians: on where the angle grows.
    pub fn winds(&self) -> f64 {
        self.turns[self.turns.len() - 1] - self.turns[0]
    }

    /// Whether it runs one way round the axis all along.
    fn steady(&self) -> bool {
        let way = self.winds().signum();
        let on = |t: f64| {
            let (p, v) = (self.curve.at(t), self.curve.speed(t));
            (p.x * v.y - p.y * v.x) * way >= -1e-9 * Vec2::new(p.x, p.y).length() * v.length()
        };
        self.turns.windows(2).all(|w| (w[1] - w[0]) * way > 0.0 && (w[1] - w[0]).abs() < 0.5 * PI)
            && (0..=8 * self.curve.count()).all(|k| on(0.125 * k as f64))
    }

    /// How far on from its start a parameter is, by the angle, and how high up.
    pub fn on(&self, t: f64) -> Point2 {
        let p = self.curve.at(t);
        let (own, near) = (atan2(p.y, p.x), self.turns[(t as usize).min(self.turns.len() - 1)]);
        let angle = own + ((near - own) / TAU).round() * TAU;
        Point2::new((angle - self.turns[0]) * self.per, self.up(p))
    }

    fn up(&self, p: Point3) -> f64 {
        self.side.param(Point2::new(Vec2::new(p.x, p.y).length(), p.z))
    }

    /// Which turn a place unrolled is meant in: its angle there, and how many turns farther on that is.
    fn turn(&self, x: f64) -> (f64, f64) {
        let (own, middle) = (x / self.per, 0.5 * (self.turns[0] + self.turns[self.turns.len() - 1]));
        let turns = ((middle - own) / TAU).round() * TAU;
        (own + turns, turns)
    }

    /// The parameter at an angle; beyond its ends the nearer one.
    fn place(&self, angle: f64) -> f64 {
        let on = self.winds() >= 0.0;
        let i = self.turns.partition_point(|t| if on { *t <= angle } else { *t >= angle });
        if i == 0 || i == self.turns.len() {
            return if i == 0 { 0.0 } else { self.curve.whole() };
        }
        let (c, s) = (cos(angle), sin(angle));
        let off = |t: f64| {
            let p = self.curve.at(t);
            p.y * c - p.x * s
        };
        let share = (angle - self.turns[i - 1]) / (self.turns[i] - self.turns[i - 1]);
        bracketed_root(off, (i - 1) as f64, i as f64, 1e-13).unwrap_or((i - 1) as f64 + share)
    }

    pub fn at(&self, x: f64) -> f64 {
        self.up(self.curve.at(self.place(self.turn(x).0)))
    }

    /// The area under all of it, from the end at one x to the end at the other.
    pub fn under(&self, from: f64, to: f64) -> f64 {
        let mut sum = 0.0;
        self.along(from, to, |s| sum += s.at.y * s.by.x);
        sum
    }

    /// Calls `f` with places all along it, from the end at one x to the end at the other, and the step each stands for. By the curve's own
    /// parameter: where it turns back round the axis it stands upright, and no sum by the angle would tell it. Nor would an end found by its
    /// angle do there: a corner a millionth of a mm off would leave out some hundredths of the edge.
    pub fn along(&self, from: f64, to: f64, mut f: impl FnMut(Stretch)) {
        let back = self.turn(from).1;
        let way = if (to - from) * self.per * self.winds() >= 0.0 { 1.0 } else { -1.0 };
        for i in 0..self.curve.count() {
            let ends = [i, i + 1].map(|t| t as f64);
            crate::measure::gauss(&crate::measure::TWELVE, ends[0], ends[1], 1.0, |t, step| {
                let (p, v) = (self.curve.at(t), self.curve.speed(t));
                let out = Vec2::new(p.x, p.y);
                let r = out.length();
                let (own, near) = (atan2(p.y, p.x), self.turns[i]);
                let angle = own + ((near - own) / TAU).round() * TAU - back;
                let (round, away) = (out.cross(Vec2::new(v.x, v.y)) / (r * r), out.dot(Vec2::new(v.x, v.y)) / r);
                let rise = self.side.dir.vec().dot(Vec2::new(away, v.z));
                let by = Vec2::new(round * self.per, rise) * (step * way);
                f(Stretch { at: Point2::new(angle * self.per, self.up(p)), by });
            });
        }
    }
}

/// Where such an edge meets a surface within `limit`: the outer `None` is one that is not judged, the inner one an edge that keeps to
/// the surface all along.
pub(crate) fn meets(curve: &Fitted, surface: &Surface, limit: f64) -> Option<Option<Vec<Point3>>> {
    let near = |t: f64| surface.off(curve.at(t)) <= limit;
    Some(settled(curve, together(&curve.stops(&surface.form()?), near)))
}

/// The stretches where `near` holds, among the parameters where it may begin to.
fn together(stops: &[f64], near: impl Fn(f64) -> bool) -> Vec<[f64; 2]> {
    let mut found: Vec<[f64; 2]> = vec![];
    for t in stops.iter().filter(|t| near(**t)) {
        match found.last_mut() {
            Some(last) if near(0.5 * (last[1] + t)) => last[1] = *t,
            _ => found.push([*t; 2]),
        }
    }
    found
}

/// The middle of each stretch; `None` when one is the whole of it.
fn settled(curve: &Fitted, found: Vec<[f64; 2]>) -> Option<Vec<Point3>> {
    (found != [[0.0, curve.whole()]]).then(|| found.into_iter().map(|[a, b]| curve.at(0.5 * (a + b))).collect())
}

/// The farthest it gets from a surface that its ends lie on. Without end where the surface has no such edges, or the edge turns back
/// round the axis.
pub(crate) fn strays(curve: &Fitted, surface: &Surface) -> f64 {
    let told = match surface {
        Surface::Plane(_) => true,
        Surface::Cylinder(c) => c.drawn(curve).steady(),
        Surface::Turned(t) => t.drawn(curve).is_some_and(|w| w.steady()),
        Surface::Rising(_) => false,
    };
    if told { off(curve, surface) } else { f64::INFINITY }
}

pub(crate) fn off(curve: &Fitted, surface: &Surface) -> f64 {
    (0..=8 * curve.count()).map(|k| surface.off(curve.at(0.125 * k as f64))).fold(0.0, f64::max)
}

/// Every place where it crosses or touches another edge, or the middle of a stretch they have in common. Both are halved until their
/// chords decide.
pub(crate) fn crossings(curve: &Fitted, other: &Course, limit: f64) -> Vec<Point3> {
    let own = Course::Fitted(curve.clone());
    let near = |t: f64| other.distance(curve.at(t)) <= limit;
    let mut open = vec![(own.whole(), other.whole())];
    let mut found: Vec<[f64; 2]> = vec![];
    while let Some((i, j)) = open.pop() {
        let [from, to] = i.angles;
        if segment_segment(i.chord, j.chord) > limit + i.bow + j.bow || found.iter().any(|f| f[0] <= from && to <= f[1])
        {
            continue;
        }
        let along = |k: u32| near(from + (to - from) * f64::from(k) / f64::from(PLACES - 1));
        if to - from <= 1.0 && (0..PLACES).all(along) {
            found.push([from, to]);
            continue;
        }
        let [long, wide] = [i, j].map(|p| p.chord[0].distance(p.chord[1]).max(p.bow));
        if long <= limit && j.bow <= limit {
            let middle = 0.5 * (from + to);
            found.extend(near(middle).then_some([middle; 2]));
            continue;
        }
        // A straight one has no halves: its chord is all of it.
        if long >= wide || matches!(other, Course::Straight(_)) {
            open.extend(own.halves(&i).map(|half| (half, j)));
        } else {
            open.extend(other.halves(&j).map(|half| (i, half)));
        }
    }
    sort_by(&mut found, |a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    // What is near all the way from one to the next is one stretch.
    let mut joined: Vec<[f64; 2]> = vec![];
    for f in found {
        match joined.last_mut() {
            Some(last) if f[0] <= last[1] || near(0.5 * (last[1] + f[0])) => last[1] = last[1].max(f[1]),
            _ => joined.push(f),
        }
    }
    settled(curve, joined).unwrap_or_else(|| vec![curve.middle()])
}

/// Whether a cubic may go a third round an axis or more. One may hold a parabola all round a cone, and how far round it goes is told piece
/// by piece, from its ends.
pub(crate) fn wide(axis: &Frame, piece: &Piece) -> bool {
    let [a, b, c, d] = piece.map(|p| axis.to_uv(p).to_vec());
    [b, c, d].iter().any(|p| a.dot(*p) < 0.5 * a.length() * p.length())
}

/// The curve in which a plane as steep as a cone's side or steeper cuts it, from its point nearest to the tip: a step `u` along the
/// level way there goes `v` up the plane, where `v² · bend = 2 wide v - u²`. So told it is one curve whether the plane is a little
/// steeper than the side or a little less, where the ellipse is as good as open.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Opened {
    axis: Frame,
    apex: Point3,
    /// Level, the way angles grow.
    along: Vec3,
    up: Vec3,
    wide: f64,
    bend: f64,
}

impl Opened {
    /// `None` when the plane passes the cone by or goes through its tip.
    pub fn of(t: &Turned, side: &Line2, plane: &Plane) -> Option<Opened> {
        let grows = side.dir.x() / side.dir.y();
        let z = t.axis.z().vec();
        let tip = t.axis.origin + z * (side.origin.y - side.origin.x / grows);
        // Away from the tip the cone opens this way.
        let (opens, grows) = (z * grows.signum(), grows.abs());
        let off = -plane.signed_distance(tip);
        let (n, off) = (plane.normal().vec() * off.signum(), off.abs());
        let rate = n.dot(opens);
        let lean = n - opens * rate;
        let steep = lean.length();
        let under = rate + grows * steep;
        if off <= TIP || steep == 0.0 || under <= 0.0 {
            return None;
        }
        let out = lean * (1.0 / steep);
        let high = off / under;
        Some(Opened {
            axis: t.axis,
            apex: tip + out * (grows * high) + opens * high,
            along: z.cross(out),
            up: opens * steep - out * rate,
            wide: grows * off,
            bend: (rate - grows * steep) * under,
        })
    }

    fn at(&self, u: f64) -> Place {
        let root = ((self.wide - self.bend.max(0.0).sqrt() * u.abs())
            * (self.wide + self.bend.max(0.0).sqrt() * u.abs())
            - self.bend.min(0.0) * u * u)
            .max(0.0)
            .sqrt();
        let at = self.apex + self.along * u + self.up * (u * u / (self.wide + root));
        Place { at, speed: self.along + self.up * (u / root) }
    }

    /// How far on it a point is, the way angles grow.
    pub fn far(&self, p: Point3) -> f64 {
        (p - self.apex).dot(self.along)
    }

    /// The point half way between two of its own.
    pub fn between(&self, a: Point3, b: Point3) -> Point3 {
        self.at(0.5 * (self.far(a) + self.far(b))).at
    }

    /// The part that has all these points, the way angles grow. `None` when it is too sharp or too long to be told.
    pub fn through(&self, points: impl Iterator<Item = Point3>) -> Option<Fitted> {
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in points {
            // A plane a little less steep cuts an ellipse, and near its far end this is none of its halves.
            if self.bend * (p - self.apex).dot(self.up) > 0.3 * self.wide {
                return None;
            }
            (low, high) = (low.min(self.far(p)), high.max(self.far(p)));
        }
        if low >= high {
            return None;
        }
        Fitted::to(|u| self.at(u), [low, high], NEAR)?.parted(|piece| wide(&self.axis, piece))
    }
}
