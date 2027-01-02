//! A body as its maker describes it, before any check.

use ludwig_math::curve::{Circle2, Line2, Plane};
use ludwig_math::fitted::Fitted;
use ludwig_math::tol::Tol;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir2, Dir3, Point3, Vec3};

/// A corner of a body: where it is, and how far from its true place it may be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub at: Point3,
    pub tol: Tol,
}

/// What a curved edge is a part of.
#[derive(Clone, Debug, PartialEq)]
pub enum Bend {
    Circle,
    /// The long half axis of an ellipse and the length of the short one. It bounds flat faces, cylinders and cones alone.
    Oval {
        long: Vec3,
        short: f64,
    },
    /// A circle that rises as it goes round: so much along the axis for each radian. It bounds cylinders and rising
    /// faces alone.
    Helix {
        climb: f64,
    },
    /// A curve that no closed form holds, by cubics as near to it as the resolution: where a steep plane cuts a cone. The edge goes
    /// the way the curve does, so the arc's centre and axis say nothing.
    Fitted(Fitted),
}

/// A curved edge: from one vertex to another, counter-clockwise seen against `axis`. A whole circle takes two or more,
/// so an edge always has two ends. A helix may have its centre anywhere on its axis, and goes less than once round.
#[derive(Clone, Debug, PartialEq)]
pub struct DraftArc {
    pub center: Point3,
    pub axis: Dir3,
    pub ends: [usize; 2],
    pub bend: Bend,
}

/// The round side of a cylinder: all points `radius` from the frame's z axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cylinder {
    pub axis: Frame,
    pub radius: f64,
    /// Whether the solid lies outside, as round a drilled hole, and the face looks at the axis.
    pub hollow: bool,
}

/// A curve in the half plane out of an axis: `x` is the distance from the axis, `y` the height along it. It runs with the
/// solid on its left, so seen from outside its way and the way round are to each other as `y` is to `x`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Meridian {
    Line(Line2),
    /// Counter-clockwise when the solid is within.
    Arc {
        circle: Circle2,
        ccw: bool,
    },
}

/// What a meridian sweeps when it is carried round the frame's z axis: a cone, a sphere or a ring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turned {
    pub axis: Frame,
    pub meridian: Meridian,
}

/// What a meridian sweeps when it rises as it is carried round, `climb` higher for each radian: the top of a ramp, the
/// side of a spring. It is one turn alone, half a one to either side of the frame's x, where the meridian stands at its
/// own height.
///
/// The meridian lies in a plane that `tilt` leans back about its way out: a step up in it goes as far along the axis as `tilt`'s x
/// says, and against the way round as its y does. [`Dir2::X`] stands upright; the bar of a spring is round in the plane square to
/// it, which leans as steeply as it climbs. It leans back where the surface rises and forward where it falls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rising {
    pub of: Turned,
    pub climb: f64,
    pub tilt: Dir2,
}

/// What a face lies on. Its front looks out of the solid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Surface {
    Plane(Plane),
    Cylinder(Cylinder),
    /// A face on a ring is one patch, between two circles round the axis and two meridians; on a ball or a cone it has any outline.
    Turned(Turned),
    /// One patch too, between two helices round the axis and two meridians.
    Rising(Rising),
}

impl Surface {
    /// The plane, when it is flat.
    pub fn plane(&self) -> Option<Plane> {
        if let Surface::Plane(p) = self { Some(*p) } else { None }
    }
}

/// One edge of a loop: the vertex it leaves, and the arc it follows to the next one's; a straight edge has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub from: usize,
    pub arc: Option<usize>,
}

/// A straight edge from this vertex.
impl From<usize> for Step {
    fn from(from: usize) -> Step {
        Step { from, arc: None }
    }
}

/// A face. The first loop is the outline and the others are holes, each by the draft's vertices and arcs; seen from
/// outside, the outline runs counter-clockwise and a hole clockwise. No loop goes right round a cylinder.
#[derive(Clone, Debug, PartialEq)]
pub struct DraftFace {
    pub surface: Surface,
    pub loops: Vec<Vec<Step>>,
}

impl DraftFace {
    /// A flat face with straight edges alone.
    pub fn flat(plane: Plane, loops: Vec<Vec<usize>>) -> DraftFace {
        let steps = |l: Vec<usize>| l.into_iter().map(Step::from).collect();
        DraftFace { surface: Surface::Plane(plane), loops: loops.into_iter().map(steps).collect() }
    }
}

/// Vertices, arcs, and the faces that join them. [`Body::new`](crate::Body::new) checks it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    pub vertices: Vec<Vertex>,
    pub arcs: Vec<DraftArc>,
    pub faces: Vec<DraftFace>,
}
