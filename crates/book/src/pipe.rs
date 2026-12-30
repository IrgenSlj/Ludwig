//! A region carried along a way in space, square to it all along (6.3): a handrail, a pipe, the bar of a gate, a spring. The way
//! is told as a person means it, by its corners, all bent to one radius, and by turns round an axis that may climb; what lines, arcs and helices
//! that makes is worked out here, for the solid and for every size told of it. No drawing shows it, so it is kept from the part's
//! place: x and y on that plane, z up from it. The middle of the region runs on the way, wherever on its figure it is drawn.

use crate::family::mm;
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::part::MOST_TURNED;
use crate::{Point3, Vec2, Vec3, extent};
use ludwig_math::curve::{Arc3, Run, Way3};
use ludwig_math::num::{atan2, cos, sin};
use ludwig_math::tol::{EXTENT, RESOLUTION};
use ludwig_math::vec::Dir3;
use ludwig_plane::path::Path;
use ludwig_plane::place::Motion;
use std::f64::consts::PI;

/// How many legs a way may have.
const MOST: usize = 1000;

/// Up, and round what a leg turns if nothing else is said.
const UP: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

#[derive(Clone, Debug, PartialEq)]
pub struct Pipe {
    pub from: Point3,
    pub legs: Vec<Leg>,
    /// The radius to which every corner between two straight legs is rounded; they are sharp at zero.
    pub bend: f64,
}

/// How the way goes on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Leg {
    /// Straight to a point.
    To(Point3),
    /// Round the axis through `center`, counter-clockwise seen against it, or the other way below zero, and evenly `climb` mm along
    /// it in all.
    Round { center: Point3, axis: Vec3, degrees: f64, climb: f64 },
}

/// The way at a point of it: where the region's zero is, where its x and its y go, and the way on.
#[derive(Clone, Copy)]
struct Stand {
    at: Point3,
    x: Vec3,
    y: Vec3,
}

impl Pipe {
    /// Along these points.
    pub fn through(points: &[Point3], bend: f64) -> Option<Self> {
        let (&from, rest) = points.split_first()?;
        Some(Self { from, legs: rest.iter().copied().map(Leg::To).collect(), bend })
    }

    /// Up round the z of the part's place, from its x on; clockwise below zero degrees.
    pub fn coil(radius: f64, degrees: f64, climb: f64) -> Self {
        let round = Leg::Round { center: Point3::ORIGIN, axis: UP, degrees, climb };
        Self { from: Point3::new(radius, 0.0, 0.0), legs: vec![round], bend: 0.0 }
    }

    /// The same way so many times as large, from the zero of the part's place.
    pub fn scale(&mut self, by: f64) {
        let larger = |p: Point3| Point3::ORIGIN + p.to_vec() * by;
        self.from = larger(self.from);
        self.bend *= by;
        for leg in &mut self.legs {
            match leg {
                Leg::To(p) => *p = larger(*p),
                Leg::Round { center, climb, .. } => (*center, *climb) = (larger(*center), *climb * by),
            }
        }
    }

    /// The radius, the degrees and the climb of such a one.
    pub fn coiled(&self) -> Option<[f64; 3]> {
        match self.legs[..] {
            [Leg::Round { degrees, climb, .. }] => {
                Some([self.from.x, degrees, climb]).filter(|[r, d, c]| Self::coil(*r, *d, *c) == *self)
            }
            _ => None,
        }
    }

    /// Why nothing can go so, whatever the region is.
    pub fn fault(&self) -> Option<&'static str> {
        let near = |p: Point3| [p.x, p.y, p.z].iter().all(|n| n.abs() <= EXTENT);
        if self.legs.is_empty() || self.legs.len() > MOST {
            return Some("a way in space has 1 to 1000 legs");
        }
        if !(self.bend >= 0.0 && self.bend <= EXTENT) {
            return Some("a way is bent by a radius of zero or more");
        }
        let sound = |leg: &Leg| match *leg {
            Leg::To(p) => near(p),
            Leg::Round { center, axis, degrees, climb } => {
                let round = degrees != 0.0 && degrees.abs() <= MOST_TURNED;
                near(center) && (axis.length() - 1.0).abs() < 1e-9 && round && climb.abs() <= EXTENT
            }
        };
        (!(near(self.from) && self.legs.iter().all(sound)))
            .then_some("a way goes to points of finite numbers, or up to 100 times round an axis of length 1")
    }

    /// The lines, arcs and helices it is made of. A corner is told by its number, the way's start being the first.
    pub fn way(&self) -> Result<Way3, String> {
        Ok(Way3 { from: self.from, up: self.up(), runs: self.runs()? })
    }

    fn runs(&self) -> Result<Vec<Run>, String> {
        self.fault().map_or(Ok(()), Err)?;
        let mut runs = Vec::new();
        let mut at = self.from;
        // How much of a straight leg the corner it starts with has taken.
        let mut taken = 0.0;
        for (i, leg) in self.legs.iter().enumerate() {
            let to = match *leg {
                Leg::To(to) => to,
                Leg::Round { center, axis, degrees, climb } => {
                    let axis = Dir3::new(if degrees < 0.0 { -axis } else { axis }).ok_or("an axis has a direction")?;
                    let out = at - center;
                    let out = out - axis * out.dot(axis.vec());
                    if out.length() <= RESOLUTION {
                        return Err(format!("leg {} goes round an axis that it starts on", i + 1));
                    }
                    let (angle, climb) = (degrees.abs().to_radians(), climb * degrees.signum());
                    let climb = climb / angle;
                    runs.push(Run::Helix { center, axis, angle, climb });
                    at = round(at, center, axis, angle, climb);
                    taken = 0.0;
                    continue;
                }
            };
            let long = at.distance(to);
            let way = Dir3::new(to - at).filter(|_| long > RESOLUTION);
            let way = way.ok_or_else(|| format!("corner {} is where the one before it is", i + 2))?;
            let next = if let Some(Leg::To(next)) = self.legs.get(i + 1) { Dir3::new(*next - to) } else { None };
            let bent = next.map(|next| (next, way.vec().cross(next.vec())));
            if bent.is_some_and(|(next, across)| way.dot(next) < 0.0 && across.length() <= 1e-9) {
                return Err(format!("the way goes straight back at corner {}", i + 2));
            }
            let bent = bent.filter(|(_, across)| self.bend > 0.0 && across.length() > 1e-9);
            // From the corner to where its bend starts: the radius by the tangent of half the turn.
            let cut = bent.map_or(0.0, |(next, across)| self.bend * across.length() / (1.0 + way.dot(next)));
            let room = long - taken - cut;
            if room < -RESOLUTION {
                let (bend, near) = (mm(self.bend), if cut > 0.0 { i + 2 } else { i + 1 });
                return Err(format!("a bend of {bend} mm does not fit at corner {near}: a leg there is too short"));
            }
            let from = to - way * cut;
            if room > RESOLUTION {
                runs.push(Run::Line(from));
            }
            if let Some((next, axis)) = bent.and_then(|(next, across)| Some((next, Dir3::new(across)?))) {
                let center = from + axis.vec().cross(way.vec()) * self.bend;
                runs.push(Run::Arc { center, axis, to: to + next * cut });
            }
            (at, taken) = (to, cut);
        }
        Ok(runs)
    }

    /// The motion that lays the region of this outline out for its way: no turn, and its middle at zero.
    pub fn laid(outline: &Path) -> Option<Motion> {
        let [left, right, low, high] = extent::upright(outline, Vec2::new(0.0, 1.0))?;
        Motion::similar(1.0, 0.0, -Vec2::new(left + right, low + high) * 0.5).ok()
    }

    /// Which way the region's y goes at the start, as near as lies square to the way: up, or along the place's y where the way
    /// itself starts upright.
    fn up(&self) -> Dir3 {
        let level = |v: Vec3| Vec2::new(v.x, v.y).length() > 1e-6 * v.length();
        let on = match self.legs.first() {
            Some(Leg::To(p)) => *p - self.from,
            Some(Leg::Round { center, axis, degrees, climb }) => {
                axis.cross(self.from - *center) * degrees.to_radians() + *axis * *climb
            }
            None => UP,
        };
        if level(on) { Dir3::Z } else { Dir3::Y }
    }

    /// How far the solid reaches along the unit vector `on` of the part's place, where `region` says from where to where the region does
    /// along any vector of its drawing and `round` that it is a circle. `None` where the way climbs round an axis that `on` stands
    /// askew to, or with a region that has corners: each of those turns back at a place of its own.
    pub(crate) fn reach(&self, on: Vec3, round: bool, region: impl Fn(Vec2) -> [f64; 2]) -> Option<[f64; 2]> {
        let [mut low, mut high] = [f64::INFINITY, f64::NEG_INFINITY];
        let mut tell = |s: &Stand| {
            let [a, b] = region(Vec2::new(s.x.dot(on), s.y.dot(on)));
            let at = s.at.to_vec().dot(on);
            [low, high] = [low.min(at + a), high.max(at + b)];
        };
        let mut stand: Option<(Stand, Dir3)> = None;
        let whole = self.way().ok()?;
        for run in whole.runs {
            let at = stand.map_or(self.from, |(s, _)| s.at);
            let (axis, angle, climb, foot) = match run {
                Run::Line(to) => (None, 0.0, 0.0, to),
                Run::Arc { center, axis, to } => {
                    (Some(axis), Arc3::between(center, axis, at, to)?.sweep, 0.0, middle(at, center, axis))
                }
                Run::Helix { center, axis, angle, climb } => (Some(axis), angle, climb, middle(at, center, axis)),
            };
            // Its way on where it starts, square to the axis but for what it climbs.
            let way = match axis {
                None => Dir3::new(foot - at)?,
                Some(axis) => Dir3::new(axis.vec().cross(at - foot) + axis * climb)?,
            };
            let mut now = match stand {
                None => {
                    let y = Dir3::new(whole.up.vec() - way * whole.up.dot(way))?.vec();
                    Stand { at, x: way.vec().cross(y), y }
                }
                Some((s, came)) => {
                    // Up to the plane that halves the corner, and on from there with no turn about the way.
                    let half = came.vec() + way.vec();
                    let open = 1.0 + came.dot(way);
                    tell(&s.each(at, |v| v - came * (v.dot(half) / open)));
                    s.each(at, |v| v - half * (v.dot(way.vec()) / open))
                }
            };
            tell(&now);
            let Some(axis) = axis else {
                now.at = foot;
                stand = Some((now, way));
                continue;
            };
            let gone = |by: f64| {
                let turn = |v: Vec3| turned(v, axis, by);
                now.each(foot + turn(at - foot) + axis * (climb * by), turn)
            };
            // Between its ends it turns back where it goes round square to `on`.
            let level = on - axis * on.dot(axis.vec());
            if level.length() > 1e-9 {
                // Along the axis it goes on as it turns; square to that it only turns.
                if climb != 0.0 && !(round && on.dot(axis.vec()).abs() < 1e-9) {
                    return None;
                }
                let out = at - foot;
                let most = atan2(axis.vec().cross(out).dot(level), out.dot(level));
                for by in (0..4).map(|k| f64::from(k) * PI + most).filter(|by| *by > 0.0 && *by < angle) {
                    tell(&gone(by));
                }
            }
            let end = gone(angle);
            tell(&end);
            stand = Some((end, Dir3::new(turned(way.vec(), axis, angle))?));
        }
        tell(&stand?.0);
        (low.is_finite() && high.is_finite()).then_some([low, high])
    }
}

impl Stand {
    fn each(self, at: Point3, by: impl Fn(Vec3) -> Vec3) -> Self {
        Self { at, x: by(self.x), y: by(self.y) }
    }
}

/// The point of an axis that lies level with this one.
fn middle(p: Point3, center: Point3, axis: Dir3) -> Point3 {
    center + axis * (p - center).dot(axis.vec())
}

fn turned(v: Vec3, axis: Dir3, angle: f64) -> Vec3 {
    let up = axis * v.dot(axis.vec());
    up + (v - up) * cos(angle) + axis.vec().cross(v) * sin(angle)
}

/// Where a point goes round an axis by so much, and up it.
fn round(p: Point3, center: Point3, axis: Dir3, angle: f64, climb: f64) -> Point3 {
    let foot = middle(p, center, axis);
    foot + turned(p - foot, axis, angle) + axis * (climb * angle)
}

impl ToJson for Pipe {
    fn write(&self, out: &mut Out) {
        out.obj().field("from", &self.from).field("legs", &self.legs).field_if(self.bend != 0.0, "bend", &self.bend);
    }
}

impl FromJson for Pipe {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let pipe = Self { from: f.req("from")?, legs: f.req("legs")?, bend: f.or("bend", 0.0)? };
        pipe.fault().map_or(Ok(pipe), |why| Err(Error::new(why)))
    }
}

impl ToJson for Leg {
    fn write(&self, out: &mut Out) {
        match self {
            Leg::To(p) => {
                out.obj().field("to", p);
            }
            Leg::Round { center, axis, degrees, climb } => {
                out.obj()
                    .field("center", center)
                    .field_if(*axis != UP, "axis", axis)
                    .field("degrees", degrees)
                    .field_if(*climb != 0.0, "climb", climb);
            }
        }
    }
}

impl FromJson for Leg {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(match f.opt("to")? {
            Some(to) => Leg::To(to),
            None => Leg::Round {
                center: f.req("center")?,
                axis: f.or("axis", UP)?,
                degrees: f.req("degrees")?,
                climb: f.or("climb", 0.0)?,
            },
        })
    }
}
