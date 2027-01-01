//! Where sheet units sit in the world.
//!
//! A sheet stores what it lies on, never the screen: screen pixels change with pan, zoom, window and device, the
//! world does not. Over a 2D view (plan, section, elevation) a sheet's units are model mm on the view plane, so a
//! trace stays on scale at any zoom; over a perspective view they are image-plane units of the view's camera,
//! which has no scale. The screen is mapped by [`crate::view::Viewport`], which is never stored.
//!
//! Keep a frame's origin near the work: sheet coordinates then stay small, which keeps them exact enough for f32
//! display buffers.

use crate::{Point2, Point3, Vec2, Vec3};

/// How far a stored axis may be from unit length or from square, so a frame written by any client reads back.
pub(crate) const AXIS_TOL: f64 = 1e-9;

/// An entry of a turn, without what a stored axis may be off.
pub fn whole(n: f64) -> f64 {
    let near = n.round();
    if (n - near).abs() <= AXIS_TOL { near + 0.0 } else { n }
}

/// To a billionth of a mm, without the dust of the sum.
pub fn tidy(high: f64) -> f64 {
    (high * 1e9).round() / 1e9 + 0.0
}

/// The view a sheet lies over, as the engine framed it when the sheet was made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Frame {
    /// An orthographic view: sheet x runs along `u`, y along `v`, from `origin`; one sheet unit is one model mm.
    /// The viewer looks along `-(u × v)`.
    Plane { origin: Point3, u: Vec3, v: Vec3 },
    /// A perspective view: sheet units are image-plane coordinates, x right and y up from the image centre, where
    /// 1 is the image's half height. `half_height` is that half height at unit distance from the eye (the tangent
    /// of half the vertical field of view, stored as is so no client needs trig). The image centre lies `shift` half heights
    /// over the point straight ahead: 0 but for a picture that is shifted, so that upright lines stay upright.
    Camera { eye: Point3, forward: Vec3, up: Vec3, half_height: f64, shift: f64 },
}

/// A ray from a sheet point into the model, for picking through a sketch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub from: Point3,
    /// Unit length.
    pub dir: Vec3,
}

impl Frame {
    /// A plan seen from above: sheet x is model x, sheet y is model y, from `origin`.
    pub fn plan(origin: Point3) -> Self {
        Frame::Plane { origin, u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 1.0, 0.0) }
    }

    /// Draw on a face looking from outside. Keep world up upright and a plan aligned to world X, where a face that is
    /// flat but for the rounding of a turn is a plan too.
    pub fn upright(plane: ludwig_math::curve::Plane) -> Self {
        use ludwig_math::vec::Dir3;
        let n = plane.normal().vec();
        let flat = n.x.abs() <= AXIS_TOL && n.y.abs() <= AXIS_TOL;
        let along = if flat { None } else { Dir3::new(Dir3::Z.vec().cross(n)) };
        let u = along.unwrap_or(Dir3::X).vec();
        Self::Plane { origin: plane.origin(), u, v: n.cross(u) }
    }

    /// Whether it looks straight down or up: a plan.
    pub fn is_plan(&self) -> bool {
        matches!(self, Frame::Plane { u, v, .. } if {
            let out = u.cross(*v);
            out.x.abs() <= AXIS_TOL && out.y.abs() <= AXIS_TOL
        })
    }

    /// Where a drawing on this plane has the model's 0,0,0, and the ways that its x, y and upright run there: the two that are seen
    /// longest, each with its number, one long. None for a camera.
    pub fn zero(&self) -> Option<(Point2, [(usize, Vec2); 2])> {
        let Frame::Plane { origin, u, v } = *self else { return None };
        let from = Point3::new(0.0, 0.0, 0.0) - origin;
        let axes = [(u.x, v.x), (u.y, v.y), (u.z, v.z)].map(|(x, y)| Vec2::new(x, y));
        let least = (0..3).rev().min_by(|a, b| axes[*a].length().total_cmp(&axes[*b].length()))?;
        let [first, second] = [usize::from(least == 0), if least == 2 { 1 } else { 2 }];
        let one = |i: usize| (i, axes[i] * axes[i].length().max(AXIS_TOL).recip());
        Some((Point2::new(from.dot(u), from.dot(v)), [one(first), one(second)]))
    }

    /// The same view, stepped along its normal to a plane that lies as its own does, whichever side that is seen from. `None`
    /// where the planes are not parallel, or one is a camera.
    pub fn stepped_to(&self, to: &Self) -> Option<Self> {
        let (Frame::Plane { origin, u, v }, Frame::Plane { origin: there, u: a, v: b }) = (*self, *to) else {
            return None;
        };
        let n = u.cross(v);
        if n.cross(a.cross(b)).length() > AXIS_TOL {
            return None;
        }
        let mut at = origin + n * (there - origin).dot(n);
        // Along an axis the number that was said is kept to the bit.
        for (n, at, there) in [(n.x, &mut at.x, there.x), (n.y, &mut at.y, there.y), (n.z, &mut at.z, there.z)] {
            if n.abs() == 1.0 {
                *at = there;
            }
        }
        Some(Frame::Plane { origin: at, u, v })
    }

    /// Whether the axes are unit and square and every number is finite.
    pub fn check(&self) -> Result<(), &'static str> {
        let unit = |a: Vec3| a.is_finite() && (a.length() - 1.0).abs() <= AXIS_TOL;
        let square = |a: Vec3, b: Vec3| a.dot(b).abs() <= AXIS_TOL;
        match *self {
            Frame::Plane { origin, u, v } => {
                if !origin.is_finite() || !unit(u) || !unit(v) || !square(u, v) {
                    return Err("a view plane needs a finite origin and unit, square axes");
                }
            }
            Frame::Camera { eye, forward, up, half_height, shift } => {
                if !eye.is_finite() || !unit(forward) || !unit(up) || !square(forward, up) {
                    return Err("a camera needs a finite eye and unit, square forward and up");
                }
                if !(half_height.is_finite() && half_height > 0.0) {
                    return Err("a camera's half height must be positive");
                }
                if !shift.is_finite() {
                    return Err("a camera's shift must be finite");
                }
            }
        }
        Ok(())
    }

    /// Whether a plane that lies flat is seen from above, or from below; `None` for any other.
    pub fn faces(&self) -> Option<bool> {
        let Frame::Plane { u, v, .. } = self else { return None };
        let up = u.cross(*v).z;
        (up.abs() >= 1.0 - AXIS_TOL).then_some(up > 0.0)
    }

    /// Model mm per sheet unit, or `None` for a perspective view (no scale).
    pub fn world_per_unit(&self) -> Option<f64> {
        match self {
            Frame::Plane { .. } => Some(1.0),
            Frame::Camera { .. } => None,
        }
    }

    /// The model point under a sheet point: on the view plane, or `None` for a camera (a point there is a ray).
    pub fn to_world(&self, p: Point2) -> Option<Point3> {
        match *self {
            Frame::Plane { origin, u, v } => Some(origin + u * p.x + v * p.y),
            Frame::Camera { .. } => None,
        }
    }

    /// Where a model point lands on the sheet: projected along the view direction onto the plane, or through the
    /// eye onto the image plane. `None` for a point at or behind a camera's eye.
    pub fn from_world(&self, w: Point3) -> Option<Point2> {
        match *self {
            Frame::Plane { origin, u, v } => {
                let d = w - origin;
                Some(Point2::new(d.dot(u), d.dot(v)))
            }
            Frame::Camera { eye, forward, up, half_height, shift } => {
                let d = w - eye;
                let depth = d.dot(forward);
                if depth <= 0.0 {
                    return None;
                }
                let k = depth * half_height;
                Some(Point2::new(d.dot(forward.cross(up)) / k, d.dot(up) / k - shift))
            }
        }
    }

    /// How high the plane lies over 0,0,0 as it is looked at; `None` on a page.
    pub fn high(&self) -> Option<f64> {
        self.over(Point3::ORIGIN).map(|under| 0.0 - under)
    }

    /// How high a place is over the plane, to the eye; `None` on a page.
    pub fn over(&self, at: Point3) -> Option<f64> {
        let Self::Plane { origin, u, v } = *self else { return None };
        Some((at - origin).dot(u.cross(v)))
    }

    /// The ray through a sheet point, looking into the model.
    pub fn ray(&self, p: Point2) -> Ray {
        match *self {
            Frame::Plane { origin, u, v } => Ray { from: origin + u * p.x + v * p.y, dir: v.cross(u) },
            Frame::Camera { eye, forward, up, half_height, shift } => {
                let right = forward.cross(up);
                let d = forward + right * (p.x * half_height) + up * ((p.y + shift) * half_height);
                Ray { from: eye, dir: d * (1.0 / d.length()) }
            }
        }
    }
}
