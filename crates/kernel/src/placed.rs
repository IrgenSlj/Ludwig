//! A body moved, turned or mirrored.

use crate::body::{Body, Course};
use crate::draft::{Bend, Draft, DraftArc, DraftFace, Step, Surface};
use crate::fault::Fault;
use crate::oval::Turn;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir2, Vec2};

impl DraftArc {
    /// A curved edge as its maker would describe it.
    pub(crate) fn of(curve: &Course, ends: [usize; 2]) -> DraftArc {
        let Turn { center, axis, bend } = Turn::of(curve, true);
        DraftArc { center, axis, ends, bend }
    }
}

impl Body {
    /// The body as its maker would describe it, its parts in the same order.
    pub(crate) fn draft(&self) -> Draft {
        let arc = |a: &crate::body::Arc| DraftArc::of(&a.curve, a.ends);
        let ring = |l: &std::ops::Range<usize>| {
            self.coedges[l.clone()].iter().map(|c| Step { from: c.from, arc: c.arc }).collect()
        };
        let face = |f: &crate::body::Face| DraftFace { surface: f.surface, loops: f.loops.iter().map(ring).collect() };
        Draft {
            vertices: self.vertices.clone(),
            arcs: self.arcs.iter().map(arc).collect(),
            faces: self.faces.iter().map(face).collect(),
        }
    }

    /// The same body somewhere else, its parts in the same order. It is checked again: far from the origin a coordinate
    /// holds fewer decimals, so parts that were apart by little more than their tolerances may no longer be.
    pub fn placed(&self, by: &Transform) -> Result<Body, Vec<Fault>> {
        let mirrored = by.is_reflection();
        let frame = |f: &Frame| Frame::new(by.apply_point(f.origin), by.apply_dir(f.z()), Some(by.apply_dir(f.x())));
        // What winds to the right winds to the left in a mirror.
        let climbs = |climb: f64| if mirrored { -climb } else { climb };
        let mut draft = self.draft();
        for v in &mut draft.vertices {
            v.at = by.apply_point(v.at);
        }
        for a in &mut draft.arcs {
            // Seen in a mirror an arc runs the other way round.
            let axis = by.apply_dir(a.axis);
            (a.center, a.axis) = (by.apply_point(a.center), if mirrored { -axis } else { axis });
            match &mut a.bend {
                Bend::Circle => {}
                Bend::Oval { long, .. } => *long = by.apply_vec(*long),
                Bend::Helix { climb } => *climb = climbs(*climb),
                Bend::Fitted(f) => *f = f.placed(by),
            }
        }
        for f in &mut draft.faces {
            match &mut f.surface {
                Surface::Plane(p) => p.frame = frame(&p.frame),
                Surface::Cylinder(c) => c.axis = frame(&c.axis),
                Surface::Turned(t) => t.axis = frame(&t.axis),
                Surface::Rising(r) => {
                    (r.of.axis, r.climb) = (frame(&r.of.axis), climbs(r.climb));
                    if mirrored {
                        r.tilt = Dir2::new(Vec2::new(r.tilt.x(), -r.tilt.y())).unwrap_or(r.tilt);
                    }
                }
            }
            if mirrored {
                f.loops.iter_mut().for_each(|l| *l = back(l));
            }
        }
        Body::new(draft)
    }
}

/// A loop the other way round.
fn back(l: &[Step]) -> Vec<Step> {
    let n = l.len();
    (0..n).map(|i| Step { from: l[n - 1 - i].from, arc: l[(2 * n - 2 - i) % n].arc }).collect()
}
