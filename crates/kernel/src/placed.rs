//! A body moved, turned or mirrored.

use crate::body::Body;
use crate::draft::{Cylinder, Draft, DraftArc, DraftFace, Step, Surface, Turned, Vertex};
use crate::fault::Fault;
use ludwig_math::curve::Plane;
use ludwig_math::transform::{Frame, Transform};

impl Body {
    /// The same body somewhere else, its parts in the same order. It is checked again: far from the origin a coordinate
    /// holds fewer decimals, so parts that were apart by little more than their tolerances may no longer be.
    pub fn placed(&self, by: &Transform) -> Result<Body, Vec<Fault>> {
        let mirrored = by.is_reflection();
        let frame = |f: &Frame| Frame::new(by.apply_point(f.origin), by.apply_dir(f.z()), Some(by.apply_dir(f.x())));
        let arc = |a: &crate::body::Arc| {
            let circle = &a.curve.circle.frame;
            // Seen in a mirror an arc runs the other way round.
            let axis = by.apply_dir(circle.z());
            DraftArc { center: by.apply_point(circle.origin), axis: if mirrored { -axis } else { axis }, ends: a.ends }
        };
        let face = |f: &crate::body::Face| {
            let surface = match &f.surface {
                Surface::Plane(p) => Surface::Plane(Plane { frame: frame(&p.frame) }),
                Surface::Cylinder(c) => Surface::Cylinder(Cylinder { axis: frame(&c.axis), ..*c }),
                Surface::Turned(t) => Surface::Turned(Turned { axis: frame(&t.axis), ..*t }),
            };
            let ring = |l: &std::ops::Range<usize>| {
                let steps: Vec<Step> =
                    self.coedges[l.clone()].iter().map(|c| Step { from: c.from, arc: c.arc }).collect();
                if mirrored { back(&steps) } else { steps }
            };
            DraftFace { surface, loops: f.loops.iter().map(ring).collect() }
        };
        Body::new(Draft {
            vertices: self.vertices.iter().map(|v| Vertex { at: by.apply_point(v.at), ..*v }).collect(),
            arcs: self.arcs.iter().map(arc).collect(),
            faces: self.faces.iter().map(face).collect(),
        })
    }
}

/// A loop the other way round.
fn back(l: &[Step]) -> Vec<Step> {
    let n = l.len();
    (0..n).map(|i| Step { from: l[n - 1 - i].from, arc: l[(2 * n - 2 - i) % n].arc }).collect()
}
