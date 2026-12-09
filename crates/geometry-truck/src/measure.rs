//! Measurement from a tessellation. Truck has no exact mass properties, so
//! volume, area, centroid and bounds integrate a triangle mesh whose chord
//! deviation is bounded by [`MESH_TOL_MM`]. The mesh error is part of what the
//! qualification run measures.

use std::borrow::Cow;

use ludwig_geometry::DVec3;
use ludwig_geometry::kernel::{Bounds, MassProps};
use ludwig_geometry::placement::Placement;
use truck_meshalgo::prelude::*;

/// Chord tolerance for measurement meshes, mm. Truck's mesher slows sharply
/// below this; whether the resulting volume error fits the fixture budget is
/// a qualification result, not an assumption.
pub const MESH_TOL_MM: f64 = 1e-2;

/// Volume, area and first moments of a closed, outward-oriented mesh.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Integrals {
    pub volume: f64,
    pub area: f64,
    moment: [f64; 3],
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Integrals {
    /// Integrates `mesh`, optionally under a rigid `placement`. A mirroring
    /// placement reverses triangle winding so the result stays outward.
    pub fn of(mesh: &PolygonMesh, placement: Option<&Placement>) -> Self {
        let pos: Cow<[Point3]> = match placement {
            None => Cow::Borrowed(mesh.positions()),
            Some(pl) => Cow::Owned(
                mesh.positions()
                    .iter()
                    .map(|p| {
                        let q = pl.transform_point(DVec3::new(p.x, p.y, p.z));
                        Point3::new(q.x, q.y, q.z)
                    })
                    .collect(),
            ),
        };
        let mirrored = placement.is_some_and(Placement::is_mirrored);
        let mut out = Integrals { min: [f64::INFINITY; 3], max: [f64::NEG_INFINITY; 3], ..Default::default() };
        for p in pos.iter() {
            for i in 0..3 {
                out.min[i] = out.min[i].min(p[i]);
                out.max[i] = out.max[i].max(p[i]);
            }
        }
        for t in mesh.faces().triangle_iter() {
            let (j, k) = if mirrored { (t[2].pos, t[1].pos) } else { (t[1].pos, t[2].pos) };
            let [a, b, c] = [pos[t[0].pos], pos[j], pos[k]].map(|p| p.to_vec());
            let cross = (b - a).cross(c - a);
            let v = a.dot(b.cross(c)) / 6.0;
            out.volume += v;
            out.area += cross.magnitude() / 2.0;
            let m = (a + b + c) * (v / 4.0);
            for i in 0..3 {
                out.moment[i] += m[i];
            }
        }
        out
    }

    pub fn add(&mut self, o: &Integrals) {
        self.volume += o.volume;
        self.area += o.area;
        for i in 0..3 {
            self.moment[i] += o.moment[i];
            self.min[i] = self.min[i].min(o.min[i]);
            self.max[i] = self.max[i].max(o.max[i]);
        }
    }

    pub fn mass(&self) -> MassProps {
        MassProps {
            volume_mm3: self.volume,
            surface_area_mm2: self.area,
            centroid: self.moment.map(|m| m / self.volume),
        }
    }

    pub fn bounds(&self) -> Bounds {
        Bounds { min: self.min, max: self.max }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tetrahedron_plain_and_mirrored() {
        let mesh = PolygonMesh::new(
            StandardAttributes {
                positions: vec![
                    Point3::new(0.0, 0.0, 0.0),
                    Point3::new(1.0, 0.0, 0.0),
                    Point3::new(0.0, 1.0, 0.0),
                    Point3::new(0.0, 0.0, 1.0),
                ],
                ..Default::default()
            },
            Faces::from_iter([[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]]),
        );
        let i = Integrals::of(&mesh, None);
        assert!((i.volume - 1.0 / 6.0).abs() < 1e-15);
        let c = i.mass().centroid;
        assert!(c.iter().all(|x| (x - 0.25).abs() < 1e-15));
        assert_eq!(i.bounds().max, [1.0; 3]);

        // Mirrored in x and moved: same volume and area, centroid follows.
        let mirror = Placement::from_axes(-DVec3::X, DVec3::Y, DVec3::Z, DVec3::new(10.0, 0.0, 0.0)).unwrap();
        let m = Integrals::of(&mesh, Some(&mirror));
        assert!((m.volume - i.volume).abs() < 1e-15 && (m.area - i.area).abs() < 1e-12);
        let c = m.mass().centroid;
        assert!((c[0] - 9.75).abs() < 1e-12 && (c[1] - 0.25).abs() < 1e-15);
        assert_eq!((m.bounds().min[0], m.bounds().max[0]), (9.0, 10.0));
    }
}
