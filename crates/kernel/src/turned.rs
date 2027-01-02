//! Cones, spheres and rings: one curve carried round an axis. What is asked of the surface is asked in the half plane out of
//! the axis, where the curve is a line or a circle.

use crate::ball::{Rim, Shared};
use crate::body::Course;
use crate::cone::Slope;
use crate::draft::{Cylinder, Meridian, Surface, Turned};
use crate::surface::{SLANT, parallel};
use ludwig_math::curve::{Arc3, Circle2, Line2};
use ludwig_math::intersect::{Hits2, LineLine2, circle_circle_2d, line_circle_2d, line_line_2d};
use ludwig_math::num::{atan2, bracketed_root, cos, sin};
use ludwig_math::tol::Tol;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir2, Point2, Point3, Vec2, Vec3};
use std::f64::consts::{PI, TAU};

/// One radian of an unrolled turned face is this wide, mm. Any width would do: nothing is measured there.
pub(crate) const RADIAN: f64 = 1000.0;

/// A point by its place in the half plane, and the angle of that plane.
pub(crate) fn half(axis: &Frame, p: Point3) -> (Point2, f64) {
    let l = axis.to_local(p);
    (Point2::new(Vec2::new(l.x, l.y).length(), l.z), atan2(l.y, l.x))
}

/// The way out of the axis at an angle.
pub(crate) fn spoke(axis: &Frame, angle: f64) -> Vec3 {
    axis.x() * cos(angle) + axis.y() * sin(angle)
}

pub(crate) fn lifted(axis: &Frame, q: Point2, angle: f64) -> Point3 {
    axis.origin + spoke(axis, angle) * q.x + axis.z() * q.y
}

impl Meridian {
    /// How far a point lies off it, positive on the side of the solid.
    pub(crate) fn within(&self, q: Point2) -> f64 {
        match self {
            Meridian::Line(l) => l.signed_distance(q),
            Meridian::Arc { circle, ccw } => {
                (circle.radius - q.distance(circle.center)) * if *ccw { 1.0 } else { -1.0 }
            }
        }
    }

    /// How far along it a point lies. An arc comes back to every place: the one nearest to `near` counts.
    pub fn place(&self, q: Point2, near: f64) -> f64 {
        match self {
            Meridian::Line(l) => l.param(q),
            Meridian::Arc { circle, ccw } => {
                let (own, round) = (circle.angle_of(q) * way(*ccw) * circle.radius, TAU * circle.radius);
                own + ((near - own) / round).round() * round
            }
        }
    }

    pub fn at(&self, s: f64) -> Point2 {
        match self {
            Meridian::Line(l) => l.at(s),
            Meridian::Arc { circle, ccw } => circle.at(s / circle.radius * way(*ccw)),
        }
    }

    /// At a place of it: the point, which way it goes on, and how it bends there.
    pub(crate) fn course(&self, s: f64) -> (Point2, Vec2, Vec2) {
        let q = self.at(s);
        match self {
            Meridian::Line(l) => (q, l.dir.vec(), Vec2::new(0.0, 0.0)),
            Meridian::Arc { circle, ccw } => {
                let out = (q - circle.center) * (1.0 / circle.radius);
                (q, out.perp() * way(*ccw), out * (-1.0 / circle.radius))
            }
        }
    }

    /// Out of the solid, at a point of it.
    pub fn front(&self, q: Point2) -> Vec2 {
        match self {
            Meridian::Line(l) => -l.dir.perp().vec(),
            Meridian::Arc { circle, ccw } => (q - circle.center) * (way(*ccw) / q.distance(circle.center)),
        }
    }

    /// The same curve with the solid on its other side.
    pub fn back(self) -> Meridian {
        match self {
            Meridian::Line(l) => Meridian::Line(Line2 { dir: -l.dir, ..l }),
            Meridian::Arc { circle, ccw } => Meridian::Arc { circle, ccw: !ccw },
        }
    }

    /// How far from the axis it passes a height.
    pub(crate) fn level(&self, z: f64, tol: Tol) -> Vec<f64> {
        let line = Line2 { origin: Point2::new(0.0, z), dir: Dir2::X };
        self.meets(&Meridian::Line(line), tol).map_or(vec![], |all| all.into_iter().map(|q| q.x).collect())
    }

    /// Where it meets another; `None` when they are one curve.
    pub(crate) fn meets(&self, other: &Meridian, tol: Tol) -> Option<Vec<Point2>> {
        let hits = |h: Hits2| match h {
            Hits2::Coincident => None,
            Hits2::None => Some(vec![]),
            Hits2::Tangent(p) => Some(vec![p]),
            Hits2::Two(p, q) => Some(vec![p, q]),
        };
        match (self, other) {
            (Meridian::Line(a), Meridian::Line(b)) => match line_line_2d(a, b, tol) {
                LineLine2::Point { at, .. } => Some(vec![at]),
                LineLine2::Parallel => Some(vec![]),
                LineLine2::Coincident => None,
            },
            (Meridian::Line(l), Meridian::Arc { circle, .. }) | (Meridian::Arc { circle, .. }, Meridian::Line(l)) => {
                hits(line_circle_2d(l, circle, tol))
            }
            (Meridian::Arc { circle: a, .. }, Meridian::Arc { circle: b, .. }) => hits(circle_circle_2d(a, b, tol)),
        }
    }
}

impl Meridian {
    /// What the surface is called.
    pub fn name(&self) -> &'static str {
        match self {
            Meridian::Line(_) => "cone",
            Meridian::Arc { circle, .. } if circle.center.x == 0.0 => "sphere",
            Meridian::Arc { .. } => "torus",
        }
    }

    pub fn ccw(&self) -> bool {
        matches!(self, Meridian::Arc { ccw: true, .. })
    }

    /// How far it is right round: a line never comes back.
    pub fn round(&self) -> f64 {
        if let Meridian::Arc { circle, .. } = self { TAU * circle.radius } else { f64::INFINITY }
    }
}

fn way(ccw: bool) -> f64 {
    if ccw { 1.0 } else { -1.0 }
}

impl Cylinder {
    /// The same surface as a line carried round the axis.
    pub(crate) fn turned(&self) -> Turned {
        let dir = if self.hollow { -Dir2::Y } else { Dir2::Y };
        Turned { axis: self.axis, meridian: Meridian::Line(Line2 { origin: Point2::new(self.radius, 0.0), dir }) }
    }
}

impl Surface {
    /// The curve a round surface is made of, and the axis it goes round; one that rises as it turns has no such curve.
    pub(crate) fn round(&self) -> Option<Turned> {
        match self {
            Surface::Plane(_) | Surface::Rising(_) => None,
            Surface::Cylinder(c) => Some(c.turned()),
            Surface::Turned(t) => Some(*t),
        }
    }
}

impl Turned {
    pub(crate) fn off(&self, p: Point3) -> f64 {
        self.meridian.within(half(&self.axis, p).0).abs()
    }

    /// Which way it looks at a point of it, out of the solid.
    pub(crate) fn front(&self, p: Point3) -> Vec3 {
        let (q, angle) = half(&self.axis, p);
        let n = self.meridian.front(q);
        spoke(&self.axis, angle) * n.x + self.axis.z() * n.y
    }

    /// Which way the surface looks at a point on the axis, as seen from beside it.
    pub(crate) fn tip(&self, pole: Point3, beside: Point3) -> Vec3 {
        let n = self.meridian.front(half(&self.axis, pole).0);
        spoke(&self.axis, half(&self.axis, beside).1) * n.x + self.axis.z() * n.y
    }

    /// The point at an angle and a place on the meridian.
    pub(crate) fn at(&self, angle: f64, s: f64) -> Point3 {
        lifted(&self.axis, self.meridian.at(s), angle)
    }

    /// Whether the other goes round the same axis.
    pub(crate) fn beside(&self, axis: &Frame, limit: f64) -> bool {
        parallel(self.axis.z(), axis.z()) && self.axis.to_uv(axis.origin).to_vec().length() <= limit
    }

    /// Another surface round the same axis, as its curve lies in this one's half plane.
    fn curve(&self, other: &Turned) -> Meridian {
        let (lift, same) = (self.axis.to_local(other.axis.origin).z, self.axis.z().dot(other.axis.z()) > 0.0);
        let way = if same { 1.0 } else { -1.0 };
        let at = |q: Point2| Point2::new(q.x, lift + way * q.y);
        match other.meridian {
            Meridian::Line(l) => {
                let dir = Dir2::new(Vec2::new(l.dir.x(), way * l.dir.y())).unwrap_or(l.dir);
                Meridian::Line(Line2 { origin: at(l.origin), dir })
            }
            Meridian::Arc { circle, ccw } => {
                Meridian::Arc { circle: Circle2 { center: at(circle.center), ..circle }, ccw: ccw == same }
            }
        }
    }

    /// Where two surfaces round one axis meet, in this one's half plane; `None` when they are one.
    pub(crate) fn rings(&self, other: &Turned, tol: Tol) -> Option<Vec<Point2>> {
        self.meridian.meets(&self.curve(other), tol)
    }

    /// Where a plane square to the axis meets it, in its half plane.
    pub(crate) fn levels(&self, z: f64, tol: Tol) -> Vec<Point2> {
        self.meridian.level(z, tol).into_iter().map(|r| Point2::new(r, z)).collect()
    }

    /// The farthest an edge gets from it, when both its ends are on it. Only circles round the axis and meridians count as
    /// on it: any other gets as far as it likes.
    pub(crate) fn strays(&self, edge: &Course) -> f64 {
        let z = self.axis.z().vec();
        match (edge, &self.meridian) {
            (Course::Straight([a, b]), Meridian::Line(_)) => self.off(a.lerp(*b, 0.5)),
            (Course::Straight(_), Meridian::Arc { .. }) => f64::INFINITY,
            (Course::Round(arc), m) => {
                if let Some((middle, radius)) = self.ball() {
                    // Any circle on a ball is on it: this far off where it comes nearest to the middle or gets farthest.
                    let to = arc.circle.frame.to_local(middle);
                    let aside = Vec2::new(to.x, to.y).length();
                    let off = [aside, -aside].map(|x| (Vec2::new(arc.circle.radius + x, to.z).length() - radius).abs());
                    return off[0].max(off[1]);
                }
                let (low, high) = arc.reach(z);
                let center = arc.circle.frame.origin;
                let (c, _) = half(&self.axis, center);
                let round = Point2::new(arc.circle.radius, c.y);
                let level = (c.x + self.meridian.within(round).abs()).max(high - low);
                let Meridian::Arc { circle, .. } = m else { return level };
                let (_, angle) = half(&self.axis, arc.middle());
                let (low, high) = arc.reach(z.cross(spoke(&self.axis, angle)));
                let upright = center.distance(lifted(&self.axis, circle.center, angle))
                    + (arc.circle.radius - circle.radius).abs();
                level.min(upright.max(high - low))
            }
            (Course::Oval(_) | Course::Helix(_) | Course::Fitted(_), _) => f64::INFINITY,
        }
    }

    /// Where it looks along `n` or against it. There, or at an edge, a face of it reaches farthest that way.
    pub(crate) fn tops(&self, n: Vec3) -> Vec<Point3> {
        let Meridian::Arc { circle, .. } = &self.meridian else { return vec![] };
        let (x, y, z) = (n.dot(self.axis.x().vec()), n.dot(self.axis.y().vec()), n.dot(self.axis.z().vec()));
        let (out, angle) = (Vec2::new(x, y).length(), atan2(y, x));
        let Some(d) = Dir2::new(Vec2::new(out, z)) else { return vec![] };
        let top = |(turn, side, sign): (f64, f64, f64)| {
            let q = circle.center + Vec2::new(d.x() * side, d.y()) * (circle.radius * sign);
            (q.x >= 0.0).then(|| lifted(&self.axis, q, angle + turn))
        };
        [(0.0, 1.0, 1.0), (0.0, 1.0, -1.0), (PI, -1.0, 1.0), (PI, -1.0, -1.0)].into_iter().filter_map(top).collect()
    }

    /// Where an edge meets it, for one that lies level or in a plane through its axis; `None` for any other. The inner
    /// `None` is one that keeps to it all along.
    pub(crate) fn meets(&self, edge: &Course, limit: f64, tol: Tol) -> Option<Option<Vec<Point3>>> {
        let (axis, z) = (&self.axis, self.axis.z().vec());
        let (low, high, some) = match edge {
            Course::Straight([a, b]) => (0.0, (*b - *a).dot(z).abs(), *a),
            Course::Round(arc) => {
                let (low, high) = arc.reach(z);
                (low, high, arc.circle.frame.origin + z * low)
            }
            // `oval.rs` and `rising.rs` ask for those.
            Course::Oval(_) | Course::Helix(_) | Course::Fitted(_) => return None,
        };
        if high - low <= limit {
            let height = axis.to_local(some).z;
            let mut all = vec![];
            for r in self.meridian.level(height, tol).into_iter().filter(|r| *r >= -limit) {
                let circle = Circle2 { center: Point2::ORIGIN, radius: r.max(0.0) };
                let hits = match edge {
                    Course::Straight([a, b]) => {
                        line_circle_2d(&Line2::through(axis.to_uv(*a), axis.to_uv(*b))?, &circle, tol)
                    }
                    Course::Round(arc) => {
                        let own = Circle2 { center: axis.to_uv(arc.circle.frame.origin), radius: arc.circle.radius };
                        circle_circle_2d(&circle, &own, tol)
                    }
                    Course::Oval(_) | Course::Helix(_) | Course::Fitted(_) => return None,
                };
                match hits {
                    Hits2::Coincident => return Some(None),
                    Hits2::None => {}
                    Hits2::Tangent(p) => all.push(p),
                    Hits2::Two(p, q) => all.extend([p, q]),
                }
            }
            return Some(Some(all.into_iter().map(|q| axis.to_world(Point3::new(q.x, q.y, height))).collect()));
        }
        let Some((curve, angle)) = self.upright(edge, limit) else {
            let Course::Round(arc) = edge else { return None };
            return self.across(arc, limit, tol);
        };
        let hits = self.meridian.meets(&curve, tol);
        Some(hits.map(|all| all.into_iter().map(|q| lifted(axis, q, angle)).collect()))
    }

    /// Where an arc that goes over the axis in a plane through it meets it: on either side of the axis, as in a half plane. `None` for an arc
    /// in another plane, and as [`Turned::meets`] for the inner one.
    fn across(&self, arc: &Arc3, limit: f64, tol: Tol) -> Option<Option<Vec<Point3>>> {
        let (axis, circle) = (&self.axis, &arc.circle);
        let (front, z, center) = (circle.frame.z().vec(), axis.z().vec(), circle.frame.origin - axis.origin);
        if front.dot(z).abs() * 2.0 * circle.radius > limit || center.dot(front).abs() > limit {
            return None;
        }
        let aside = front.cross(z);
        let angle = atan2(aside.dot(axis.y().vec()), aside.dot(axis.x().vec()));
        let out = center.dot(spoke(axis, angle));
        let mut all = vec![];
        for (x, angle) in [(out, angle), (-out, angle + PI)] {
            let own = Circle2 { center: Point2::new(x, center.dot(z)), radius: circle.radius };
            let Some(hits) = self.meridian.meets(&Meridian::Arc { circle: own, ccw: true }, tol) else {
                return Some(None);
            };
            all.extend(hits.into_iter().filter(|q| q.x >= -limit).map(|q| lifted(axis, q, angle)));
        }
        Some(Some(all))
    }

    /// An edge that lies in a half plane of the axis, there, and the angle of that.
    pub(crate) fn upright(&self, edge: &Course, limit: f64) -> Option<(Meridian, f64)> {
        let axis = &self.axis;
        let far = match edge {
            Course::Straight([a, b]) => [*a, *b],
            Course::Round(arc) => [arc.middle(), arc.at(0.0)],
            Course::Oval(_) | Course::Helix(_) | Course::Fitted(_) => return None,
        };
        let far = far.map(|p| half(axis, p));
        let angle = if far[0].0.x >= far[1].0.x { far[0].1 } else { far[1].1 };
        let (out, aside) = (spoke(axis, angle), axis.z().vec().cross(spoke(axis, angle)));
        let flat = |p: Point3| Point2::new((p - axis.origin).dot(out), (p - axis.origin).dot(axis.z().vec()));
        let beside = |p: Point3| (p - axis.origin).dot(aside).abs() <= limit;
        match edge {
            Course::Straight([a, b]) => {
                let within = beside(*a) && beside(*b) && flat(*a).x >= -limit && flat(*b).x >= -limit;
                Some((Meridian::Line(Line2::through(flat(*a), flat(*b)).filter(|_| within)?), angle))
            }
            Course::Round(arc) => {
                let center = arc.circle.frame.origin;
                let ((low, high), (inner, _)) = (arc.reach(aside), arc.reach(out));
                let within = beside(center) && high - low <= limit && flat(center).x + inner >= -limit;
                let circle = Circle2 { center: flat(center), radius: arc.circle.radius };
                within.then_some((Meridian::Arc { circle, ccw: true }, angle))
            }
            Course::Oval(_) | Course::Helix(_) | Course::Fitted(_) => None,
        }
    }

    /// Where a ray strikes it, no farther than `far`, as distances along the unit vector `along`; `None` when it grazes it.
    pub(crate) fn struck(&self, p: Point3, along: Vec3, far: f64) -> Option<Vec<f64>> {
        let l = self.axis.to_local(p);
        let v = [self.axis.x(), self.axis.y(), self.axis.z()].map(|a| a.vec().dot(along));
        // The square of the distance from the axis, along the ray.
        let out = [l.x * l.x + l.y * l.y, 2.0 * (l.x * v[0] + l.y * v[1]), v[0] * v[0] + v[1] * v[1]];
        // How far off the surface the ray is, on its own side of the axis, and where along the ray that may turn round.
        let within = |t: f64| self.meridian.within(half(&self.axis, p + along * t).0);
        let mut slack = 1e-3;
        let turns = match &self.meridian {
            Meridian::Line(m) => {
                // The distance from the axis has to grow as fast as this for the ray to run along a cone.
                let ([c, b, a], n) = (out, m.dir.perp());
                let pace = -n.y() * v[2] / n.x();
                let steep = a * (a - pace * pace);
                let least = (c - 0.25 * b * b / a).max(0.0);
                // Straight up, or steeper than the cone, it goes through once.
                let turn = (steep > 0.0).then(|| -0.5 * b / a + pace * (least / steep).sqrt());
                turn.filter(|t| *t > 0.0 && *t < far).into_iter().collect()
            }
            Meridian::Arc { circle, .. } => {
                let (z, wide, r) = (l.z - circle.center.y, circle.center.x, circle.radius);
                let sum = [out[0] + z * z + (wide - r) * (wide + r), out[1] + 2.0 * z * v[2], out[2] + v[2] * v[2]];
                // A hair from a ball it turns where that does. The equation of a ring would have a second surface beside it.
                if wide.abs() < 0.01 {
                    slack += 2.0 * wide.abs();
                    roots(&derivative(&sum), far)
                } else {
                    let ([a, b, c], less) = (sum, 4.0 * wide * wide);
                    let square = [a * a, 2.0 * a * b, b * b + 2.0 * a * c, 2.0 * b * c, c * c];
                    let ring = [
                        square[0] - less * out[0],
                        square[1] - less * out[1],
                        square[2] - less * out[2],
                        square[3],
                        square[4],
                    ];
                    roots(&derivative(&ring), far)
                }
            }
        };
        if turns.iter().any(|t| within(*t).abs() <= slack) {
            return None;
        }
        let all = between(within, turns, far);
        let grazes = |t: &f64| self.front(p + along * *t).dot(along).abs() < 1e-3;
        (!all.iter().any(grazes)).then_some(all)
    }
}

fn derivative(c: &[f64]) -> Vec<f64> {
    c.iter().enumerate().skip(1).map(|(i, c)| i as f64 * c).collect()
}

/// The places from 0 to `far` where a polynomial, its constant first, is nothing: between those of its derivative.
fn roots(c: &[f64], far: f64) -> Vec<f64> {
    match c {
        [] | [_] => vec![],
        [a, b] => Some(-a / b).filter(|t| *t > 0.0 && *t < far).into_iter().collect(),
        _ => between(|t| c.iter().rev().fold(0.0, |sum, c| sum * t + c), roots(&derivative(c), far), far),
    }
}

/// Where a function is nothing from 0 to `far`, given where it may turn round.
fn between(value: impl Fn(f64) -> f64, turns: Vec<f64>, far: f64) -> Vec<f64> {
    let stops: Vec<f64> = std::iter::once(0.0).chain(turns).chain([far]).collect();
    stops.windows(2).filter_map(|w| bracketed_root(&value, w[0], w[1], 1e-9)).collect()
}

/// Whether two surfaces meet only in lines that no face holds a whole round of: the check finds those by their ends.
pub(crate) fn ends(one: &Surface, two: &Surface, limit: f64) -> bool {
    match (one, two) {
        (Surface::Rising(r), other) | (other, Surface::Rising(r)) => r.ends(other, limit),
        // They touch or keep clear.
        _ if matches!(Rim::of(one, two, limit), Shared::Nothing) => true,
        (Surface::Turned(t), Surface::Plane(p)) | (Surface::Plane(p), Surface::Turned(t)) => {
            let (slope, off) = (p.normal().dot(t.axis.z()).abs(), p.signed_distance(t.axis.origin).abs());
            parallel(p.normal(), t.axis.z()) || slope <= SLANT && off <= limit || !matches!(t.sloped(p), Slope::Untold)
        }
        (Surface::Turned(t), other) | (other, Surface::Turned(t)) => {
            other.round().is_some_and(|o| t.beside(&o.axis, limit))
        }
        (Surface::Cylinder(c), Surface::Cylinder(d)) => parallel(c.axis.z(), d.axis.z()),
        _ => true,
    }
}
