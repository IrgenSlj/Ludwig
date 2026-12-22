//! Persistent names for the faces of a built part.
//!
//! Kernel face order is transient. A face is named by what generated it
//! (Capoyleas, Chen and Hoffmann, "Generic naming in generative,
//! constraint-based design", 1994/96): the side swept by an outline or
//! opening segment, or the start or end cap of the extrusion. A kernel that
//! says what made each face settles its name, however the faces lie. For one
//! that does not, every name has a closed-form carrier surface, and faces are
//! matched to names by geometry: two faces on one surface then share their
//! candidates. See research/picking-and-naming.

use ludwig_geometry::kernel::{FaceInfo, FaceSource, Surface};
use ludwig_geometry::profile::{Curve2, Profile};
use ludwig_geometry::{DVec2, DVec3};

use crate::model::PartGeometry;

/// Cap face at the extrusion's base plane (z = 0).
pub const CAP_START: &str = "cap.start";
/// Cap face at z = depth.
pub const CAP_END: &str = "cap.end";
const OUTER: &str = "outer";
/// |n·z| below this is a side face; above `1 - AXIS_EPS` a cap or a z axis.
const AXIS_EPS: f64 = 1e-9;

/// The side-face name for segment `segment` of the outline.
pub fn outer_side(segment: &str) -> String {
    format!("{OUTER}.{segment}")
}

/// Candidate names for each face: its [`sources`] by their names in the 3D document.
pub fn names(g: &PartGeometry, faces: &[Vec<FaceSource>]) -> Vec<Vec<String>> {
    faces.iter().map(|f| f.iter().filter_map(|s| made_by(g, *s)).collect()).collect()
}

/// What may have made each face, in kernel face order. Exactly one candidate
/// is a resolved name; several mean a symmetry the engine reports instead of
/// guessing (any of them carries the same surface); none means the face has
/// no generative origin, which for this part family is a defect.
pub fn sources(g: &PartGeometry, faces: &[FaceInfo], tol: f64) -> Vec<Vec<FaceSource>> {
    let sides: Vec<(FaceSource, &Curve2)> = std::iter::once(&g.outer)
        .chain(&g.openings)
        .enumerate()
        .flat_map(|(profile, p)| {
            let side = move |segment| FaceSource::Side { profile, segment };
            p.segments().iter().enumerate().map(move |(i, s)| (side(i), &s.curve))
        })
        .collect();
    let depth = g.depth.mm();
    let carried = |on: &dyn Fn(&Curve2) -> bool| sides.iter().filter(|(_, c)| on(c)).map(|(s, _)| *s).collect();
    let by_surface = |f: &FaceInfo| match &f.surface {
        Surface::Plane { origin, normal } => {
            let (o, n) = (DVec3::from_array(*origin), DVec3::from_array(*normal).normalize());
            if n.z.abs() > 1.0 - AXIS_EPS {
                let caps = [(FaceSource::Start, 0.0), (FaceSource::End, depth)];
                caps.iter().filter(|(_, z)| (o.z - z).abs() <= tol).map(|(s, _)| *s).collect()
            } else if n.z.abs() < AXIS_EPS {
                let on = |p: DVec2| (DVec3::new(p.x, p.y, o.z) - o).dot(n).abs() <= tol;
                carried(&|c| matches!(c, Curve2::Line { from, to } if on(*from) && on(*to)))
            } else {
                Vec::new()
            }
        }
        Surface::Cylinder { origin, axis, radius } => {
            let (o, a) = (DVec3::from_array(*origin), DVec3::from_array(*axis).normalize());
            if a.z.abs() < 1.0 - AXIS_EPS {
                return Vec::new();
            }
            carried(&|c| match c {
                Curve2::Arc { center, radius: r, .. } => {
                    (r - radius).abs() <= tol && (center - o.truncate()).length() <= tol
                }
                Curve2::Line { .. } => false,
            })
        }
        Surface::Other(_) => Vec::new(),
    };
    faces.iter().map(|f| f.source.map_or_else(|| by_surface(f), |s| vec![s])).collect()
}

/// The name of the face a source made; none when the part has no such segment.
/// An opening's segment ids are already qualified (`opening<id>.<side>`).
fn made_by(g: &PartGeometry, source: FaceSource) -> Option<String> {
    let segment = |p: &Profile, i: usize| p.segments().get(i).map(|s| s.id.as_str().to_owned());
    match source {
        FaceSource::Start => Some(CAP_START.to_owned()),
        FaceSource::End => Some(CAP_END.to_owned()),
        FaceSource::Side { profile: 0, segment: i } => segment(&g.outer, i).map(|s| outer_side(&s)),
        FaceSource::Side { profile, segment: i } => g.openings.get(profile - 1).and_then(|p| segment(p, i)),
    }
}

/// An edge's name: its two faces' resolved names, sorted, joined by `|`.
pub fn edge_name(names: &[Vec<String>], faces: [u32; 2]) -> Option<String> {
    let one = |i: u32| names.get(i as usize).filter(|n| n.len() == 1).map(|n| n[0].as_str());
    let (mut a, mut b) = (one(faces[0])?, one(faces[1])?);
    if b < a {
        std::mem::swap(&mut a, &mut b);
    }
    Some(format!("{a}|{b}"))
}

/// The one face carrying `name`, if exactly one does.
pub fn resolve(names: &[Vec<String>], name: &str) -> Option<usize> {
    let mut hits = names.iter().enumerate().filter(|(_, n)| n.len() == 1 && n[0] == name).map(|(i, _)| i);
    let first = hits.next()?;
    hits.next().is_none().then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(v: &[&[&str]]) -> Vec<Vec<String>> {
        v.iter().map(|n| n.iter().map(|s| s.to_string()).collect()).collect()
    }

    #[test]
    fn edges_are_named_by_sorted_face_pairs() {
        let names = named(&[&["outer.base"], &["cap.start"], &["a", "b"]]);
        assert_eq!(edge_name(&names, [0, 1]).as_deref(), Some("cap.start|outer.base"));
        assert_eq!(edge_name(&names, [1, 0]).as_deref(), Some("cap.start|outer.base"));
        assert_eq!(edge_name(&names, [0, 2]), None, "an ambiguous face gives no edge name");
        assert_eq!(edge_name(&names, [0, u32::MAX]), None);
    }

    #[test]
    fn resolve_needs_exactly_one_face() {
        let names = named(&[&["x"], &["y"], &["y"]]);
        assert_eq!(resolve(&names, "x"), Some(0));
        assert_eq!(resolve(&names, "y"), None, "two faces claim it");
        assert_eq!(resolve(&names, "z"), None);
    }
}
