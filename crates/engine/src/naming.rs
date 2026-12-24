//! What made each face of a swept solid.
//!
//! Kernel face order is transient, so a face goes by what generated it (Capoyleas, Chen and Hoffmann, "Generic naming
//! in generative, constraint-based design", 1994/96): the side one segment of a profile swept, or the start or end of
//! the sweep or the turn. A kernel that says what made each face settles it, however the faces lie. For one that does not, every
//! source has a closed-form carrier surface, and faces are matched by geometry: two faces on one surface then share
//! their candidates. [`crate::solids`] turns a source into the curve of the figure.

use ludwig_geometry::kernel::{FaceInfo, FaceSource, Surface};
use ludwig_geometry::profile::{Curve, Segment};
use ludwig_geometry::{DVec2, DVec3};

use crate::region::{How, PartGeometry};

/// |n·z| below this is a side face; above `1 - AXIS_EPS` a cap or a z axis.
const AXIS_EPS: f64 = 1e-9;

/// What may have made each face, in kernel face order. Exactly one candidate
/// is a resolved name; several mean a symmetry the engine reports instead of
/// guessing (any of them carries the same surface); none means the face has
/// no generative origin, which for this part family is a defect.
pub(crate) fn sources(g: &PartGeometry, faces: &[FaceInfo], tol: f64) -> Vec<Vec<FaceSource>> {
    let How::Depth(depth) = g.how else {
        // Only a kernel that says so can tell the two halves of a turn.
        return faces.iter().map(|f| f.source.into_iter().collect()).collect();
    };
    let depth = depth.mm();
    let sides: Vec<(FaceSource, &Segment)> = std::iter::once(&g.outer)
        .chain(&g.openings)
        .enumerate()
        .flat_map(|(profile, p)| {
            let side = move |segment| FaceSource::Side { profile, segment };
            p.segments().iter().enumerate().map(move |(i, s)| (side(i), s))
        })
        .collect();
    let carried = |on: &dyn Fn(&Segment) -> bool| sides.iter().filter(|(_, c)| on(c)).map(|(s, _)| *s).collect();
    let by_surface = |f: &FaceInfo| match &f.surface {
        Surface::Plane { origin, normal } => {
            let (o, n) = (DVec3::from_array(*origin), DVec3::from_array(*normal).normalize());
            if n.z.abs() > 1.0 - AXIS_EPS {
                let caps = [(FaceSource::Start, 0.0), (FaceSource::End, depth)];
                caps.iter().filter(|(_, z)| (o.z - z).abs() <= tol).map(|(s, _)| *s).collect()
            } else if n.z.abs() < AXIS_EPS {
                let on = |p: DVec2| (DVec3::new(p.x, p.y, o.z) - o).dot(n).abs() <= tol;
                carried(&|s| matches!(s.curve, Curve::Seg(_)) && s.ends().into_iter().all(on))
            } else {
                Vec::new()
            }
        }
        Surface::Cylinder { origin, axis, radius } => {
            let (o, a) = (DVec3::from_array(*origin), DVec3::from_array(*axis).normalize());
            if a.z.abs() < 1.0 - AXIS_EPS {
                return Vec::new();
            }
            carried(&|s| match &s.curve {
                Curve::Arc(arc) => {
                    let center = DVec2::new(arc.center().x, arc.center().y);
                    (arc.radius() - radius).abs() <= tol && (center - o.truncate()).length() <= tol
                }
                _ => false,
            })
        }
        Surface::Other(_) => Vec::new(),
    };
    faces.iter().map(|f| f.source.map_or_else(|| by_surface(f), |s| vec![s])).collect()
}
