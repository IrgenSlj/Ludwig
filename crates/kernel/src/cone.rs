//! A cone's face with any outline of its own straight lines, level circles and ellipses. A plane that leans less than the cone's side
//! cuts it right round the axis in one ellipse. In the face's own coordinates, the angle round the axis and the way up the side, that
//! is a wave which only ever runs one way and never turns back. A steeper plane cuts a curve open to one side: `fitted.rs`.

use crate::draft::{Bend, Meridian, Turned};
use crate::fitted::Opened;
use crate::measure::{TWELVE, gauss};
use crate::oval::{STEEP, Turn};
use crate::surface::parallel;
use crate::turned::{RADIAN, half};
use ludwig_math::curve::{Line2, Plane};
use ludwig_math::num::{atan2, cos, sin};
use ludwig_math::oval::OvalArc;
use ludwig_math::tol::EXTENT;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Point3, Vec2, Vec3};
use std::f64::consts::FRAC_PI_2;

/// How far a plane has to be from one along the side for its ellipse to be an edge: one less the square of the share that its slope is
/// of the side's. Nearer to that the ellipse is as good as open, and its wave as good as upright.
const OPEN: f64 = 1e-4;

/// An ellipse on a cone, in the cone's coordinates: at an angle it is `-(off + foot · level) / (rate + grows · level)` up the side,
/// where `level = out · cos(angle − turn)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Skew {
    /// How much the plane's normal looks out of the axis, and at which angle.
    out: f64,
    turn: f64,
    /// How far off the plane the side's origin would be on the axis, and how far that is out of it.
    off: f64,
    foot: f64,
    /// How far a step up the side goes along the normal by its rise, and how far out it goes.
    rate: f64,
    grows: f64,
}

impl Skew {
    fn new(t: &Turned, l: &Line2, arc: &OvalArc) -> Skew {
        let n = arc.long.cross(arc.short);
        let n = n * (1.0 / n.length());
        let [x, y, z] = [t.axis.x(), t.axis.y(), t.axis.z()].map(|a| n.dot(a.vec()));
        Skew {
            out: Vec2::new(x, y).length(),
            turn: atan2(y, x),
            off: n.dot(t.axis.origin - arc.center) + z * l.origin.y,
            foot: l.origin.x,
            rate: z * l.dir.y(),
            grows: l.dir.x(),
        }
    }

    pub fn at(&self, x: f64) -> f64 {
        let level = self.out * cos(x / RADIAN - self.turn);
        -(self.off + self.foot * level) / (self.rate + self.grows * level)
    }

    /// How much it rises for a step of `x`.
    pub fn slope(&self, x: f64) -> f64 {
        let angle = x / RADIAN - self.turn;
        let under = self.rate + self.grows * self.out * cos(angle);
        let gain = self.foot * self.rate - self.off * self.grows;
        gain * self.out * sin(angle) / (under * under * RADIAN)
    }

    /// In how many parts it is summed from one x to another, without an error worth the name: the nearer it is to an open curve, the
    /// sharper it bends at its far end.
    pub fn parts(&self, from: f64, to: f64) -> f64 {
        let steep = (self.grows * self.out / self.rate).abs().min(1.0);
        let wide = (0.9 * ((1.0 - steep) * (1.0 + steep)).max(0.5 * OPEN).sqrt()).min(FRAC_PI_2);
        ((to - from).abs() / (RADIAN * wide)).ceil().max(1.0)
    }

    /// The area under it from one x to another.
    pub fn under(&self, from: f64, to: f64) -> f64 {
        let mut sum = 0.0;
        gauss(&TWELVE, from, to, self.parts(from, to), |x, step| sum += self.at(x) * step);
        sum
    }
}

/// How a plane cuts what goes round an axis, `radius` out at its origin and `grows` more for every mm up it.
pub(crate) enum Conic {
    /// Right round, in an ellipse that runs counter-clockwise about the plane's normal; and one less the square of the share that the
    /// plane's slope is of the side's.
    Closed(OvalArc, f64),
    /// Only its mirror image beyond the tip, or the tip itself.
    Beyond,
    /// In a curve open to one side.
    Open,
}

impl Conic {
    /// Of a plane that is not level.
    pub fn of(axis: &Frame, radius: f64, grows: f64, plane: &Plane) -> Conic {
        let (z, n) = (axis.z().vec(), plane.normal().vec());
        let rate = z.dot(n);
        let [i, j] = [n.dot(axis.x().vec()), n.dot(axis.y().vec())];
        let lean = Vec2::new(i, j).length();
        // The way out in which the cut goes farthest along the axis, and how far for every mm out.
        let out = (axis.x() * i + axis.y() * j) * (1.0 / lean);
        let along = out - z * (lean / rate);
        // Where the plane meets the axis it is this far out. At an angle from `out` it is `radius / (1 + e · cos)`.
        let up = -plane.signed_distance(axis.origin) / rate;
        let (radius, e) = (radius + grows * up, grows * lean / rate);
        let open = 1.0 - e * e;
        // Not a number is open too.
        if open.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
            return Conic::Open;
        }
        if radius <= 0.0 {
            return Conic::Beyond;
        }
        let center = axis.origin + z * up - along * (radius * e / open);
        let long = along * (radius / open);
        let short = z.cross(out) * (radius / open.sqrt() * rate.signum());
        Conic::Closed(OvalArc { center, long, short, from: 0.0, sweep: 0.0 }, open)
    }
}

/// What a flat face and a cone have in common, where the flat one is neither level nor through the axis.
pub(crate) enum Slope {
    /// It is no cone, or the plane is level or goes through the tip.
    Untold,
    /// Nothing, or the tip.
    Nothing,
    Ellipse(Turn),
    /// A curve open to one side, or an ellipse that is as good as open.
    Open(Opened),
}

impl Turned {
    /// The line it is made of, if it is a cone.
    pub(crate) fn side(&self) -> Option<&Line2> {
        if let Meridian::Line(l) = &self.meridian { Some(l).filter(|l| l.dir.x() != 0.0) } else { None }
    }

    pub(crate) fn sloped(&self, plane: &Plane) -> Slope {
        let Some(l) = self.side().filter(|_| !parallel(plane.normal(), self.axis.z())) else { return Slope::Untold };
        let grows = l.dir.x() / l.dir.y();
        let steep = || Opened::of(self, l, plane).map_or(Slope::Untold, Slope::Open);
        match Conic::of(&self.axis, l.origin.x - l.origin.y * grows, grows, plane) {
            Conic::Open => steep(),
            Conic::Beyond => Slope::Nothing,
            Conic::Closed(arc, open) => {
                let (long, short) = (arc.long.length(), arc.short.length());
                let told = open >= OPEN && long <= STEEP * short && long <= EXTENT;
                let bend = Bend::Oval { long: arc.long, short };
                if told { Slope::Ellipse(Turn { center: arc.center, axis: plane.normal(), bend }) } else { steep() }
            }
        }
    }

    /// The wave a part of an ellipse is on this cone.
    pub(crate) fn skew(&self, arc: &OvalArc) -> Option<Skew> {
        self.side().map(|l| Skew::new(self, l, arc))
    }

    /// How far a part of an ellipse goes round this cone: on where the angle grows.
    pub(crate) fn winds(&self, arc: &OvalArc) -> f64 {
        let up = arc.long.cross(arc.short).dot(self.axis.z().vec()) > 0.0;
        let [a, b] = [arc.from, arc.from + arc.sweep].map(|t| half(&self.axis, arc.at(t)).1);
        if up { crate::ball::far(b - a) } else { -crate::ball::far(a - b) }
    }

    /// How far from a cone's axis and how high above its tip a point lies, each by how much the surface looks that way.
    pub(crate) fn past_tip(&self, l: &Line2, p: Point3) -> (Vec2, f64) {
        let (n, p) = (self.meridian.front(l.origin), self.axis.to_local(p));
        let tip = l.origin.y - l.origin.x * l.dir.y() / l.dir.x();
        (Vec2::new(p.x, p.y) * n.x, (p.z - tip) * n.y)
    }

    /// Where a line along the unit vector `way` meets the cone and its mirror image beyond the tip.
    pub(crate) fn sight_of(&self, l: &Line2, p: Point3, way: Vec3) -> Sight {
        let n = self.meridian.front(l.origin);
        let [x, y, z] = [self.axis.x(), self.axis.y(), self.axis.z()].map(|d| d.vec().dot(way));
        let ((out, up), way, rise) = (self.past_tip(l, p), Vec2::new(x, y) * n.x, z * n.y);
        let c = (out.length() - up) * (out.length() + up);
        Sight { a: way.length_squared() - rise * rise, b: out.dot(way) - up * rise, c }
    }

    /// Where a straight edge's line meets the cone: once where it touches it within `limit`.
    pub(crate) fn pierced(&self, l: &Line2, [a, b]: [Point3; 2], limit: f64) -> Vec<Point3> {
        let long = a.distance(b);
        let way = (b - a) * (1.0 / long);
        let sight = self.sight_of(l, a, way);
        let on = |t: f64| Some(a + way * t).filter(|p| t.is_finite() && self.off(*p) <= limit);
        if let Some(touch) = on(-sight.b / sight.a) {
            return vec![touch];
        }
        sight.places(false).into_iter().flatten().filter_map(on).collect()
    }
}

/// A line of sight and a surface of the second degree: `a t² + 2 b t + c`.
pub(crate) struct Sight {
    pub a: f64,
    pub b: f64,
    pub c: f64,
}

impl Sight {
    /// Both places along the line, always in the same order from one line to a parallel one beside it. One that only just
    /// passes by an `on` point of the surface touches it there.
    pub fn places(&self, on: bool) -> Option<[f64; 2]> {
        let Sight { a, b, c } = *self;
        let under = b * b - a * c;
        if under < 0.0 && !on {
            return None;
        }
        let root = under.max(0.0).sqrt();
        // The sum that loses nothing, and the other place from the product of both.
        let far = if b > 0.0 { -b - root } else { root - b };
        if far == 0.0 {
            return Some([0.0; 2]);
        }
        Some(if b > 0.0 { [far / a, c / far] } else { [c / far, far / a] })
    }
}
