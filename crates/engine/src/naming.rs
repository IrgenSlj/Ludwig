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

use ludwig_geometry::DVec3;
use ludwig_geometry::kernel::{FaceInfo, FaceSource, Surface};
use ludwig_geometry::profile::{Curve2, Profile};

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

/// Candidate names for each face, in kernel face order. Exactly one candidate
/// is a resolved name; several mean a symmetry the engine reports instead of
/// guessing (any of them carries the same surface); none means the face has
/// no generative origin, which for this part family is a defect.
pub fn name_faces(g: &PartGeometry, faces: &[FaceInfo], tol: f64) -> Vec<Vec<String>> {
    // Opening segment ids are already qualified (`opening<id>.<side>`).
    let sides: Vec<(String, &Curve2)> = side_segments(&g.outer, outer_side)
        .chain(g.openings.iter().flat_map(|p| side_segments(p, str::to_owned)))
        .collect();
    let depth = g.depth.mm();
    let by_surface = |f: &FaceInfo| match &f.surface {
        Surface::Plane { origin, normal } => {
            let (o, n) = (DVec3::from_array(*origin), DVec3::from_array(*normal).normalize());
            if n.z.abs() > 1.0 - AXIS_EPS {
                [(CAP_START, 0.0), (CAP_END, depth)]
                    .iter()
                    .filter(|(_, z)| (o.z - z).abs() <= tol)
                    .map(|(name, _)| (*name).to_owned())
                    .collect()
            } else if n.z.abs() < AXIS_EPS {
                let on = |p: ludwig_geometry::DVec2| (DVec3::new(p.x, p.y, o.z) - o).dot(n).abs() <= tol;
                sides
                    .iter()
                    .filter(|(_, c)| matches!(c, Curve2::Line { from, to } if on(*from) && on(*to)))
                    .map(|(name, _)| name.clone())
                    .collect()
            } else {
                Vec::new()
            }
        }
        Surface::Cylinder { origin, axis, radius } => {
            let (o, a) = (DVec3::from_array(*origin), DVec3::from_array(*axis).normalize());
            if a.z.abs() < 1.0 - AXIS_EPS {
                return Vec::new();
            }
            sides
                .iter()
                .filter(|(_, c)| match c {
                    Curve2::Arc { center, radius: r, .. } => {
                        (r - radius).abs() <= tol && (center - o.truncate()).length() <= tol
                    }
                    Curve2::Line { .. } => false,
                })
                .map(|(name, _)| name.clone())
                .collect()
        }
        Surface::Other(_) => Vec::new(),
    };
    let named = |f: &FaceInfo| match f.source {
        Some(source) => made_by(g, source).into_iter().collect(),
        None => by_surface(f),
    };
    faces.iter().map(named).collect()
}

/// The name of the face a source made; none when the part has no such segment.
fn made_by(g: &PartGeometry, source: FaceSource) -> Option<String> {
    let segment = |p: &Profile, i: usize| p.segments().get(i).map(|s| s.id.as_str().to_owned());
    match source {
        FaceSource::Start => Some(CAP_START.to_owned()),
        FaceSource::End => Some(CAP_END.to_owned()),
        FaceSource::Side { profile: 0, segment: i } => segment(&g.outer, i).map(|s| outer_side(&s)),
        FaceSource::Side { profile, segment: i } => g.openings.get(profile - 1).and_then(|p| segment(p, i)),
    }
}

fn side_segments<'a>(
    p: &'a Profile,
    name: impl Fn(&str) -> String + 'a,
) -> impl Iterator<Item = (String, &'a Curve2)> + 'a {
    p.segments().iter().map(move |s| (name(s.id.as_str()), &s.curve))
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
