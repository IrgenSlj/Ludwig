//! A body as its maker describes it, before any check.

use ludwig_math::curve::Plane;
use ludwig_math::tol::Tol;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir3, Point3};

/// A corner of a body: where it is, and how far from its true place it may be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub at: Point3,
    pub tol: Tol,
}

/// A curved edge: the part of a circle from one vertex to another, counter-clockwise seen against `axis`. A whole circle
/// takes two or more, so an edge always has two ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DraftArc {
    pub center: Point3,
    pub axis: Dir3,
    pub ends: [usize; 2],
}

/// The round side of a cylinder: all points `radius` from the frame's z axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cylinder {
    pub axis: Frame,
    pub radius: f64,
    /// Whether the solid lies outside, as round a drilled hole, and the face looks at the axis.
    pub hollow: bool,
}

/// What a face lies on. Its front looks out of the solid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Surface {
    Plane(Plane),
    Cylinder(Cylinder),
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
