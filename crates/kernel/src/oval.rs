//! Edges that are a part of an ellipse, as where a plane cuts a cylinder at a slant. Seen along that cylinder's axis the ellipse is its
//! circle, so its angle is the angle round the axis, and on the face unrolled it is a wave that only ever runs forward. Where it meets
//! a plane, a cylinder, a cone or a ball is one equation of the second degree in the cosine and sine of that angle.

use crate::ball::Lap;
use crate::body::Course;
use crate::cone::Skew;
use crate::draft::{Bend, Cylinder, DraftArc, Meridian, Surface};
use crate::fitted::Drawn;
use ludwig_math::curve::{Arc3, Plane};
use ludwig_math::fitted::Fitted;
use ludwig_math::helix::Helix;
use ludwig_math::num::{atan2, cos, normalize_angle, sin};
use ludwig_math::oval::{Form, OvalArc};
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};
use std::f64::consts::TAU;

/// An ellipse this much longer than wide is no longer told from two straight lines by corners that lie a resolution off.
pub(crate) const STEEP: f64 = 1e4;

/// An edge on an unrolled cylinder: as high as `level + cos · cos(x · per) + sin · sin(x · per) + tilt · x`. An ellipse
/// has no tilt, and a helix nothing but one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Slant {
    pub level: f64,
    pub cos: f64,
    pub sin: f64,
    pub per: f64,
    pub tilt: f64,
}

/// An edge that is no straight line in its face's own coordinates.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Wave {
    Slant(Slant),
    /// A circle on a ball.
    Lap(Lap),
    /// An ellipse on a cone.
    Skew(Skew),
    /// Cubics on a cylinder or a cone.
    Drawn(Drawn),
}

impl Wave {
    pub fn at(&self, x: f64) -> f64 {
        match self {
            Wave::Slant(w) => w.at(x),
            Wave::Lap(w) => w.at(x),
            Wave::Skew(w) => w.at(x),
            Wave::Drawn(w) => w.at(x),
        }
    }

    /// The area under it from one x to another.
    pub fn under(&self, from: f64, to: f64) -> f64 {
        match self {
            Wave::Slant(w) => w.under(from, to),
            Wave::Lap(w) => w.under(from, to),
            Wave::Skew(w) => w.under(from, to),
            Wave::Drawn(w) => w.under(from, to),
        }
    }
}

impl Slant {
    /// The wave a plane cuts in a cylinder it slants to.
    pub fn new(c: &Cylinder, center: Point3, normal: Vec3) -> Slant {
        let [x, y, z] = [c.axis.x(), c.axis.y(), c.axis.z()].map(|a| normal.dot(a.vec()));
        let off = normal.dot(c.axis.origin - center);
        Slant { level: -off / z, cos: -c.radius * x / z, sin: -c.radius * y / z, per: c.way() / c.radius, tilt: 0.0 }
    }

    /// The straight slant a helix about its axis is, unrolled, through a point of it there.
    pub fn climbing(c: &Cylinder, helix: &Helix, through: Point2) -> Slant {
        let per = c.way() / c.radius;
        let tilt = helix.climb * per;
        Slant { level: through.y - tilt * through.x, cos: 0.0, sin: 0.0, per, tilt }
    }

    pub fn at(&self, x: f64) -> f64 {
        self.level + self.cos * cos(x * self.per) + self.sin * sin(x * self.per) + self.tilt * x
    }

    /// How much it rises for a step of `x`.
    pub fn slope(&self, x: f64) -> f64 {
        (self.sin * cos(x * self.per) - self.cos * sin(x * self.per)) * self.per + self.tilt
    }

    /// The area under it from one x to another.
    pub fn under(&self, from: f64, to: f64) -> f64 {
        let [(c, s), (d, t)] = [from, to].map(|x| (cos(x * self.per), sin(x * self.per)));
        let bowed = (self.cos * (t - s) - self.sin * (d - c)) / self.per;
        (self.level + 0.5 * self.tilt * (from + to)) * (to - from) + bowed
    }
}

/// The way a curved edge goes round: counter-clockwise about an axis.
#[derive(Clone, Debug)]
pub(crate) struct Turn {
    pub center: Point3,
    pub axis: Dir3,
    pub bend: Bend,
}

impl From<&DraftArc> for Turn {
    fn from(a: &DraftArc) -> Turn {
        Turn { center: a.center, axis: a.axis, bend: a.bend.clone() }
    }
}

impl Turn {
    /// The way a curved edge goes, or the way back.
    pub fn of(curve: &Course, forward: bool) -> Turn {
        let (center, axis, bend) = match curve {
            Course::Straight(_) => unreachable!("no curved edge is straight"),
            Course::Round(arc) => (arc.circle.frame.origin, arc.circle.frame.z(), Bend::Circle),
            Course::Oval(arc) => {
                let axis = Dir3::new(arc.long.cross(arc.short)).expect("an ellipse has two axes");
                (arc.center, axis, Bend::Oval { long: arc.long, short: arc.short.length() })
            }
            // Followed back and seen from its other end it rises as much.
            Course::Helix(h) => (h.axis.origin, h.axis.z(), Bend::Helix { climb: h.climb }),
            Course::Fitted(f) => return Turn::fitted(if forward { f.clone() } else { f.reversed() }),
        };
        Turn { center, axis: if forward { axis } else { -axis }, bend }
    }

    /// A curve that goes its own way. The centre and axis say nothing.
    pub fn fitted(f: Fitted) -> Turn {
        Turn { center: f.middle(), axis: Dir3::Z, bend: Bend::Fitted(f) }
    }

    pub fn back(self) -> Turn {
        match self.bend {
            Bend::Fitted(f) => Turn::fitted(f.reversed()),
            bend => Turn { axis: -self.axis, bend, ..self },
        }
    }

    /// The ellipse in which a plane cuts a cylinder. `None` when the plane is level or too steep.
    pub fn cut(c: &Cylinder, plane: &Plane) -> Option<Turn> {
        let (z, n) = (c.axis.z().vec(), plane.normal().vec());
        let rate = z.dot(n);
        let out = n - z * rate;
        let lean = out.length();
        let long = (out * (1.0 / lean) - z * (lean / rate)) * c.radius;
        let center = c.axis.origin - z * (plane.signed_distance(c.axis.origin) / rate);
        let fits = lean > 0.0 && rate != 0.0 && long.length() <= STEEP * c.radius;
        fits.then(|| Turn { center, axis: plane.normal(), bend: Bend::Oval { long, short: c.radius } })
    }

    /// The edge that goes this way from one point to another; both may lie a little off it.
    pub fn between(&self, from: Point3, to: Point3) -> Option<Course> {
        let (long, short) = match &self.bend {
            Bend::Fitted(f) => return f.part([f.nearest(from), f.nearest(to)]).map(Course::Fitted),
            Bend::Circle => return Arc3::between(self.center, self.axis, from, to).map(Course::Round),
            Bend::Helix { climb } => return self.climbing(*climb, from, to).map(Course::Helix),
            Bend::Oval { long, short } => (*long, *short),
        };
        let wide = long.length();
        let square = long.dot(self.axis.vec()).abs() <= 1e-9 * wide;
        // As wide as long but for rounding it may be either.
        if !(short > 0.0 && wide >= short * (1.0 - 1e-9) && wide <= STEEP * short && square) {
            return None;
        }
        let short = self.axis.vec().cross(long) * (short / wide);
        let whole = OvalArc { center: self.center, long, short, from: 0.0, sweep: TAU };
        let [from, to] = [from, to].map(|p| whole.foot(p));
        let sweep = normalize_angle(to - from);
        (sweep > 0.0).then_some(Course::Oval(OvalArc { from, sweep, ..whole }))
    }

    /// Its first end tells how wide it is and where it starts; whether it ends at the other is for the check to ask.
    fn climbing(&self, climb: f64, from: Point3, to: Point3) -> Option<Helix> {
        let z = self.axis.vec();
        let foot = (from - self.center).dot(z);
        let out = from - self.center - z * foot;
        let axis = Frame::new(self.center, self.axis, Some(Dir3::new(out)?));
        let l = axis.to_uv(to);
        let sweep = normalize_angle(atan2(l.y, l.x));
        (sweep > 0.0 && climb.is_finite()).then_some(Helix {
            axis,
            radius: out.length(),
            foot,
            climb,
            from: 0.0,
            sweep,
        })
    }
}

impl Surface {
    /// What is zero on it; a ring's is of the fourth degree, so it has none here.
    pub(crate) fn form(&self) -> Option<Form> {
        let flat = |origin, line| Form { origin, squares: vec![], line, level: 0.0 };
        let t = match self {
            Surface::Plane(p) => return Some(flat(p.origin(), p.normal().vec())),
            Surface::Cylinder(c) => c.turned(),
            Surface::Turned(t) => *t,
            Surface::Rising(_) => return None,
        };
        let [x, y, z] = [t.axis.x(), t.axis.y(), t.axis.z()].map(|a| a.vec());
        let squares = vec![(1.0, x), (1.0, y)];
        match &t.meridian {
            // At the height h it is as far out as `r + g h`.
            Meridian::Line(l) => {
                let n = l.dir.perp();
                let g = -n.y() / n.x();
                let r = l.origin.x - g * l.origin.y;
                let mut all = squares;
                if g != 0.0 {
                    all.push((-g * g, z));
                }
                Some(Form { origin: t.axis.origin, squares: all, line: z * (-2.0 * r * g), level: -r * r })
            }
            Meridian::Arc { circle, .. } if circle.center.x == 0.0 => {
                let mut all = squares;
                all.push((1.0, z));
                let origin = t.axis.origin + t.axis.z() * circle.center.y;
                Some(Form { origin, squares: all, line: Vec3::ZERO, level: -circle.radius * circle.radius })
            }
            Meridian::Arc { .. } => None,
        }
    }
}

/// The places on an arc where `inside` holds, among the angles where it may; those between which it holds all along are one, half way.
/// `None` when it holds from end to end.
fn places(arc: &OvalArc, stops: &[f64], inside: impl Fn(Point3) -> bool) -> Option<Vec<Point3>> {
    let mut found: Vec<[f64; 2]> = vec![];
    for t in stops.iter().filter(|t| inside(arc.at(**t))) {
        match found.last_mut() {
            Some(last) if inside(arc.at(0.5 * (last[1] + t))) => last[1] = *t,
            _ => found.push([*t; 2]),
        }
    }
    let ends = [arc.from, arc.from + arc.sweep];
    (found != [ends]).then(|| found.into_iter().map(|[a, b]| arc.at(0.5 * (a + b))).collect())
}

/// A part of a circle as one of an ellipse as wide as long.
pub(crate) fn rounded(arc: &Arc3) -> OvalArc {
    let (frame, wide) = (&arc.circle.frame, arc.circle.radius);
    OvalArc { center: frame.origin, long: frame.x() * wide, short: frame.y() * wide, from: 0.0, sweep: arc.sweep }
}

/// Where it meets a surface within `limit`: the outer `None` is a ring, which is not judged, the inner one an arc that keeps to the
/// surface all along.
pub(crate) fn meets(arc: &OvalArc, surface: &Surface, limit: f64) -> Option<Option<Vec<Point3>>> {
    let stops = arc.stops(&surface.form()?);
    Some(places(arc, &stops, |p| surface.off(p) <= limit))
}

/// The farthest it gets from a flat face, a cylinder or a cone. No edge of another turned face is an ellipse.
pub(crate) fn strays(arc: &OvalArc, surface: &Surface) -> f64 {
    match surface.form().filter(|_| !matches!(surface, Surface::Turned(t) if t.side().is_none())) {
        Some(form) => arc.stops(&form).into_iter().map(|t| surface.off(arc.at(t))).fold(0.0, f64::max),
        None => f64::INFINITY,
    }
}

/// Every place where it crosses or touches another edge, or the middle of a stretch they have in common.
pub(crate) fn crossings(arc: &OvalArc, other: &Course, limit: f64) -> Vec<Point3> {
    let (c, normal) = (arc.center, arc.long.cross(arc.short));
    let normal = normal * (1.0 / normal.length());
    let level = |[center, long, short]: [Vec3; 3]| {
        let own = |v: Vec3| normal.dot(v).abs();
        own(center) + own(long) + own(short) <= limit
    };
    let axes = |origin: Point3, w: [Vec3; 2]| {
        let squares = w.map(|w| (1.0, w * (1.0 / w.length_squared()))).to_vec();
        Form { origin, squares, line: Vec3::ZERO, level: -1.0 }
    };
    let flat = |origin: Point3, line: Vec3| Form { origin, squares: vec![], line, level: 0.0 };
    let form = match other {
        // The plane that stands on this one along the line, or cuts it in the point where the line does.
        Course::Straight([a, b]) => {
            let along = *b - *a;
            let across = normal.cross(along);
            if normal.dot(*a - c).abs() <= limit && normal.dot(*b - c).abs() <= limit {
                flat(*a, across * (1.0 / across.length()))
            } else {
                let [da, db] = [*a, *b].map(|p| normal.dot(p - c));
                let p = a.lerp(*b, (da / (da - db)).clamp(0.0, 1.0));
                let near = arc.at(arc.nearest(p));
                return if near.distance(p) <= limit { vec![near] } else { vec![] };
            }
        }
        Course::Round(b) => {
            let f = &b.circle.frame;
            let [x, y] = [f.x() * b.circle.radius, f.y() * b.circle.radius];
            if level([f.origin - c, x, y]) { axes(f.origin, [x, y]) } else { flat(f.origin, f.z().vec()) }
        }
        Course::Oval(b) => {
            let n = b.long.cross(b.short);
            if level([b.center - c, b.long, b.short]) {
                axes(b.center, [b.long, b.short])
            } else {
                flat(b.center, n * (1.0 / n.length()))
            }
        }
        Course::Helix(_) | Course::Fitted(_) => unreachable!("asked of the other"),
    };
    let near = |p: Point3| other.distance(p) <= limit;
    places(arc, &arc.stops(&form), near).unwrap_or_else(|| vec![arc.middle()])
}
