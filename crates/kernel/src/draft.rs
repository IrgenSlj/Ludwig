//! A body as its maker describes it, before any check.

use ludwig_math::curve::Plane;
use ludwig_math::tol::Tol;
use ludwig_math::vec::Point3;

/// A corner of a body: where it is, and how far from its true place it may be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub at: Point3,
    pub tol: Tol,
}

/// A flat face. Its plane faces out of the solid. The first loop is the outline and the others are holes, each a list
/// of the draft's vertices; seen from outside, the outline runs counter-clockwise and a hole clockwise.
#[derive(Clone, Debug, PartialEq)]
pub struct DraftFace {
    pub plane: Plane,
    pub loops: Vec<Vec<usize>>,
}

/// Vertices, and the faces that join them. [`Body::new`](crate::Body::new) checks it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    pub vertices: Vec<Vertex>,
    pub faces: Vec<DraftFace>,
}
