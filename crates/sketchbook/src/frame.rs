//! Where sheet units sit in the world.
//!
//! A sheet stores what it lies on, never the screen: screen pixels change with pan, zoom, window and device, the
//! world does not. Over a 2D view (plan, section, elevation) a sheet's units are model mm on the view plane, so a
//! trace stays on scale at any zoom; over a perspective view they are image-plane units of the view's camera,
//! which has no scale. The screen is mapped by [`crate::view::Viewport`], which is never stored.
//!
//! Keep a frame's origin near the work: sheet coordinates then stay small, which keeps them exact enough for f32
//! display buffers.

use crate::V2;
use crate::json::{Error, FromJson, Out, ToJson, Value};

/// A point or vector in model coordinates (mm), stored as `[x, y, z]`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl V3 {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }
    pub fn plus(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
    pub fn minus(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    pub fn scale(self, k: f64) -> Self {
        Self::new(self.x * k, self.y * k, self.z * k)
    }
    pub fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: Self) -> Self {
        Self::new(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn len(self) -> f64 {
        self.dot(self).sqrt()
    }
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

impl From<[f64; 3]> for V3 {
    fn from([x, y, z]: [f64; 3]) -> Self {
        Self { x, y, z }
    }
}

impl From<V3> for [f64; 3] {
    fn from(v: V3) -> Self {
        [v.x, v.y, v.z]
    }
}

impl ToJson for V3 {
    fn write(&self, out: &mut Out) {
        [self.x, self.y, self.z].write(out);
    }
}

impl FromJson for V3 {
    fn read(v: &Value) -> Result<Self, Error> {
        <[f64; 3]>::read(v).map(Self::from)
    }
}

/// How far a stored axis may be from unit length or from square, so a frame written by any client reads back.
const AXIS_TOL: f64 = 1e-9;

/// The view a sheet lies over, as the engine framed it when the sheet was made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Frame {
    /// An orthographic view: sheet x runs along `u`, y along `v`, from `origin`; one sheet unit is one model mm.
    /// The viewer looks along `-(u × v)`.
    Plane { origin: V3, u: V3, v: V3 },
    /// A perspective view: sheet units are image-plane coordinates, x right and y up from the image centre, where
    /// 1 is the image's half height. `half_height` is that half height at unit distance from the eye (the tangent
    /// of half the vertical field of view, stored as is so no client needs trig).
    Camera { eye: V3, forward: V3, up: V3, half_height: f64 },
}

/// A ray from a sheet point into the model, for picking through a sketch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub from: V3,
    /// Unit length.
    pub dir: V3,
}

impl Frame {
    /// A plan seen from above: sheet x is model x, sheet y is model y, from `origin`.
    pub fn plan(origin: V3) -> Self {
        Frame::Plane { origin, u: V3::new(1.0, 0.0, 0.0), v: V3::new(0.0, 1.0, 0.0) }
    }

    /// Whether the axes are unit and square and every number is finite.
    pub fn check(&self) -> Result<(), &'static str> {
        let unit = |a: V3| a.is_finite() && (a.len() - 1.0).abs() <= AXIS_TOL;
        let square = |a: V3, b: V3| a.dot(b).abs() <= AXIS_TOL;
        match *self {
            Frame::Plane { origin, u, v } => {
                if !origin.is_finite() || !unit(u) || !unit(v) || !square(u, v) {
                    return Err("a view plane needs a finite origin and unit, square axes");
                }
            }
            Frame::Camera { eye, forward, up, half_height } => {
                if !eye.is_finite() || !unit(forward) || !unit(up) || !square(forward, up) {
                    return Err("a camera needs a finite eye and unit, square forward and up");
                }
                if !(half_height.is_finite() && half_height > 0.0) {
                    return Err("a camera's half height must be positive");
                }
            }
        }
        Ok(())
    }

    /// Model mm per sheet unit, or `None` for a perspective view (no scale).
    pub fn world_per_unit(&self) -> Option<f64> {
        match self {
            Frame::Plane { .. } => Some(1.0),
            Frame::Camera { .. } => None,
        }
    }

    /// The model point under a sheet point: on the view plane, or `None` for a camera (a point there is a ray).
    pub fn to_world(&self, p: V2) -> Option<V3> {
        match *self {
            Frame::Plane { origin, u, v } => Some(origin.plus(u.scale(p.x)).plus(v.scale(p.y))),
            Frame::Camera { .. } => None,
        }
    }

    /// Where a model point lands on the sheet: projected along the view direction onto the plane, or through the
    /// eye onto the image plane. `None` for a point at or behind a camera's eye.
    pub fn from_world(&self, w: V3) -> Option<V2> {
        match *self {
            Frame::Plane { origin, u, v } => {
                let d = w.minus(origin);
                Some(V2::new(d.dot(u), d.dot(v)))
            }
            Frame::Camera { eye, forward, up, half_height } => {
                let d = w.minus(eye);
                let depth = d.dot(forward);
                if depth <= 0.0 {
                    return None;
                }
                let k = depth * half_height;
                Some(V2::new(d.dot(forward.cross(up)) / k, d.dot(up) / k))
            }
        }
    }

    /// The ray through a sheet point, looking into the model.
    pub fn ray(&self, p: V2) -> Ray {
        match *self {
            Frame::Plane { origin, u, v } => {
                Ray { from: origin.plus(u.scale(p.x)).plus(v.scale(p.y)), dir: v.cross(u) }
            }
            Frame::Camera { eye, forward, up, half_height } => {
                let right = forward.cross(up);
                let d = forward.plus(right.scale(p.x * half_height)).plus(up.scale(p.y * half_height));
                Ray { from: eye, dir: d.scale(1.0 / d.len()) }
            }
        }
    }
}
