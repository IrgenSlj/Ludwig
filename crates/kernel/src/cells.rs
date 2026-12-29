//! Parts that are shown to keep clear of each other by halving. A part of an edge or of a face lies in a ball round its middle. Where
//! that ball keeps off the other face's surface, or out of the box that face fills, the part is clear; any other is halved. What
//! touches is never shown clear so, however near it is looked at.

use crate::body::Course;
use crate::draft::Surface;
use crate::parts::{On, Parts};
use crate::surface::corners;
use crate::turned::RADIAN;
use ludwig_math::interval::Box3;
use ludwig_math::vec::{Point2, Point3, Vec2};

/// A part is halved until it is this short, mm, or until so many were.
const SHORT: f64 = 1e-3;
const OFTEN: usize = 20_000;

/// A face to keep clear of.
struct Kept<'a> {
    surface: &'a Surface,
    room: Box3,
}

/// What is known of a ball and a face.
enum Near {
    Clear,
    /// Halving it may tell.
    Open,
    /// It lies by the axis or behind it, where no angle is sure.
    Behind,
}

impl<'a> Kept<'a> {
    fn new(parts: &'a Parts, f: usize) -> Kept<'a> {
        let face = &parts.body.faces[f];
        let edges = || face.loops.iter().cloned().flatten().map(|c| parts.body.course(c).bounds());
        let room = match face.surface.patch() {
            Some(_) => parts.body.face_box(face, &parts.flat[f]),
            None => edges().reduce(Box3::union).expect("a face has edges"),
        };
        Kept { surface: &face.surface, room: room.expand(parts.tol(On::Face(f))) }
    }

    fn near(&self, p: Point3, reach: f64) -> Near {
        let (low, high) = (self.room.min - p, self.room.max - p);
        if low.x.max(low.y).max(low.z) > reach || high.x.min(high.y).min(high.z) < -reach {
            return Near::Clear;
        }
        match self.surface {
            Surface::Rising(r) => match r.keeps_off(p, reach) {
                Some(true) => Near::Clear,
                Some(false) => Near::Open,
                None => Near::Behind,
            },
            surface if surface.off(p) > reach => Near::Clear,
            _ => Near::Open,
        }
    }
}

/// Halves what is open until all of it is clear. `ball` gives a part's middle and how far the part gets from it.
fn clear<P>(
    kept: &Kept,
    whole: P,
    limit: f64,
    ball: impl Fn(&P) -> (Point3, f64),
    halves: impl Fn(P) -> [P; 2],
) -> bool {
    let mut open = vec![whole];
    for _ in 0..OFTEN {
        let Some(part) = open.pop() else { return true };
        let (middle, reach) = ball(&part);
        match kept.near(middle, reach + limit) {
            Near::Clear => {}
            _ if reach > SHORT => open.extend(halves(part)),
            // No face goes so far round.
            Near::Behind => {}
            Near::Open => return false,
        }
    }
    false
}

/// Whether an edge keeps clear of a face all along.
pub(crate) fn edge(edge: &Course, parts: &Parts, f: usize, limit: f64) -> bool {
    let (kept, long) = (Kept::new(parts, f), edge.longest());
    let ball = |[a, b]: &[f64; 2]| (edge.at(0.5 * (a + b)), 0.5 * long * (b - a));
    clear(&kept, [0.0, 1.0], limit, ball, |[a, b]| [[a, 0.5 * (a + b)], [0.5 * (a + b), b]])
}

/// Whether a face that leans as it rises keeps clear of another all over. Of any other face it says no.
pub(crate) fn face(a: &Parts, f: usize, b: &Parts, g: usize, limit: f64) -> bool {
    let Surface::Rising(r) = &a.body.faces[f].surface else { return false };
    if r.tilt.y() == 0.0 {
        return false;
    }
    let kept = Kept::new(b, g);
    // Half of a part round the axis, in radians, and along the meridian.
    let sizes = |[low, high]: &[Point2; 2]| (0.5 * (high.x - low.x) / RADIAN, 0.5 * (high.y - low.y));
    let ball = |part: &[Point2; 2]| {
        let (middle, (round, along)) = (part[0].midpoint(part[1]), sizes(part));
        let angle = middle.x / RADIAN;
        let wide = r.wide(r.of.meridian.at(middle.y)) + along;
        (r.at(angle, middle.y), round * Vec2::new(wide, r.climb).length() + along)
    };
    let halves = |part: [Point2; 2]| {
        let ([low, high], (round, along)) = (part, sizes(&part));
        let middle = low.midpoint(high);
        if round * Vec2::new(r.wide(r.of.meridian.at(middle.y)), r.climb).length() > along {
            [[low, Point2::new(middle.x, high.y)], [Point2::new(middle.x, low.y), high]]
        } else {
            [[low, Point2::new(high.x, middle.y)], [Point2::new(low.x, middle.y), high]]
        }
    };
    let (low, high) = corners(&a.flat[f][0]);
    clear(&kept, [low, high], limit, ball, halves)
}
