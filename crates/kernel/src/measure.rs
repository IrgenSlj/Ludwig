//! What a body measures: exact formulas for flat faces, summed with their rounding kept apart.

use crate::body::{Body, Face};
use ludwig_math::area::{Moments, Span, loop_moments};
use ludwig_math::curve::Plane;
use ludwig_math::interval::Box3;
use ludwig_math::num::Sum;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point3, Vec3};

/// A body's volume in mm³, the area of all its faces in mm², and its centre of volume.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measures {
    pub volume: f64,
    pub area: f64,
    pub centroid: Point3,
}

impl Body {
    pub fn measures(&self) -> Measures {
        let o = self.vertices[0].at;
        let (mut volume, mut area, mut moment) = (Sum::default(), Sum::default(), [Sum::default(); 3]);
        for f in &self.faces {
            let m = moments(self, f);
            let cone = cone(f, &m, o);
            volume.add(cone);
            area.add(m.area);
            // A cone's centre lies a quarter of the way from its base's centre to its tip.
            let to = (f.plane.at_uv(m.centroid().expect("a checked face has an area")) - o) * (0.75 * cone);
            for (sum, x) in moment.iter_mut().zip([to.x, to.y, to.z]) {
                sum.add(x);
            }
        }
        let volume = volume.value();
        let [x, y, z] = moment.map(|m| m.value() / volume);
        Measures { volume, area: area.value(), centroid: o + Vec3::new(x, y, z) }
    }

    /// The smallest box along the axes that holds the body.
    pub fn bounds(&self) -> Box3 {
        Box3::around(self.vertices.iter().map(|v| v.at)).expect("a checked body has vertices")
    }

    /// The plane of one face, looking out of the solid.
    pub fn face_plane(&self, face: usize) -> Option<Plane> {
        self.faces.get(face).map(|f| f.plane)
    }

    /// The area of one face in mm², by its number in the draft; `None` when there is no such face.
    pub fn face_area(&self, face: usize) -> Option<f64> {
        self.faces.get(face).map(|f| moments(self, f).area)
    }
}

/// The volume one shell, or the whole body, goes round: negative when its faces look inwards.
pub(crate) fn volume(body: &Body, shell: Option<usize>) -> f64 {
    let o = body.vertices[0].at;
    let mut sum = Sum::default();
    for f in body.faces.iter().filter(|f| shell.is_none_or(|s| s == f.shell)) {
        sum.add(cone(f, &moments(body, f), o));
    }
    sum.value()
}

/// A face's area and first moment in its own plane; its holes run the other way and take theirs away.
fn moments(body: &Body, f: &Face) -> Moments {
    let ring = |l: &[_]| {
        loop_moments(l, &vec![Span::Line; l.len()], Tol::RESOLUTION)
            .expect("straight loops of finite points have moments")
    };
    let flat = body.flat(f);
    flat[1..].iter().fold(ring(&flat[0]), |m, l| m + ring(l))
}

/// The signed volume of the cone from `tip` to a face: positive when the face looks away from the tip.
fn cone(f: &Face, m: &Moments, tip: Point3) -> f64 {
    -f.plane.signed_distance(tip) * m.area / 3.0
}
