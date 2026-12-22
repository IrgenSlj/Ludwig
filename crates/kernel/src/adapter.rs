//! This kernel behind Ludwig's 3D seam. A shape is a swept body with what made each face.
//!
//! What it cannot do yet it says: arcs, cuts, occurrences and exchange files are `Unsupported`.

use crate::section::CutLoop;
use crate::sweep::{Source, Sweep, sweep};
use ludwig_geometry::kernel::{
    BackendInfo, Bounds, CurveKind, Deflection, DisplayMesh, EdgeInfo, FaceInfo, FaceSource, KernelAdapter,
    KernelError, KernelErrorCode as Code, MassProps, MeasurementMethod, SectionLoop, SectionPlane, ShapeKey, StepRead,
    StepWrite, Surface, Validity,
};
use ludwig_geometry::placement::Placement;
use ludwig_geometry::profile::{Curve2, Profile};
use ludwig_geometry::units::{LengthUnit, PositiveDepthMm};
use ludwig_math::curve::Plane;
use ludwig_math::tol::{RESOLUTION, Tol};
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};
use std::collections::HashMap;
use std::path::Path;

/// One session of our own kernel.
#[derive(Default)]
pub struct SolidKernel {
    shapes: HashMap<u32, Sweep>,
    last: u32,
}

fn unsupported<T>(op: &str, what: &str) -> Result<T, KernelError> {
    Err(KernelError::new(Code::Unsupported, op, what))
}

fn xyz(p: Point3) -> [f64; 3] {
    [p.x, p.y, p.z]
}

fn single(v: [f64; 3]) -> [f32; 3] {
    v.map(|x| x as f32)
}

fn line(a: Point3, b: Point3) -> EdgeInfo {
    let (start, mid, end) = (xyz(a), xyz(a.lerp(b, 0.5)), xyz(b));
    EdgeInfo { kind: CurveKind::Line, start, mid, end, radius: None, center: None, length: a.distance(b) }
}

/// A profile's corners, and the widest gap between one segment's end and the next one's start.
fn ring(profile: &Profile) -> Result<(Vec<Point2>, f64), KernelError> {
    let segments = profile.segments();
    let mut gap = 0.0f64;
    let corner = |(i, s): (usize, &ludwig_geometry::profile::Segment)| {
        let before = &segments[(i + segments.len() - 1) % segments.len()].curve;
        gap = gap.max(before.end().distance(s.curve.start()));
        match s.curve {
            Curve2::Line { from, .. } => Ok(Point2::new(from.x, from.y)),
            Curve2::Arc { .. } => unsupported("extrude", "an outline with an arc"),
        }
    };
    let points = segments.iter().enumerate().map(corner).collect::<Result<_, _>>()?;
    Ok((points, gap))
}

impl SolidKernel {
    fn get(&self, shape: ShapeKey, op: &str) -> Result<&Sweep, KernelError> {
        let unknown = || KernelError::new(Code::InvalidInput, op, format!("unknown shape {}", shape.0));
        self.shapes.get(&shape.0).ok_or_else(unknown)
    }
}

impl KernelAdapter for SolidKernel {
    fn info(&self) -> BackendInfo {
        BackendInfo {
            name: "ludwig".into(),
            kernel_version: concat!("ludwig-kernel ", env!("CARGO_PKG_VERSION")).into(),
            package: "part of this program".into(),
            qualifies: true,
        }
    }

    fn measurement_method(&self) -> MeasurementMethod {
        MeasurementMethod::Brep
    }

    fn prism(&mut self, profile: &Profile, base_z: f64, depth: PositiveDepthMm) -> Result<ShapeKey, KernelError> {
        self.extrude(profile, &[], base_z, depth)
    }

    fn extrude(
        &mut self,
        outer: &Profile,
        holes: &[Profile],
        base_z: f64,
        depth: PositiveDepthMm,
    ) -> Result<ShapeKey, KernelError> {
        let refused = |detail: String| KernelError::new(Code::InvalidInput, "extrude", detail);
        let (mut rings, mut gap) = (vec![], RESOLUTION);
        for profile in std::iter::once(outer).chain(holes) {
            let (points, wide) = ring(profile)?;
            rings.push(points);
            gap = gap.max(wide);
        }
        let tol = Tol::new(gap).ok_or_else(|| refused(format!("segments join with a gap of {gap} mm")))?;
        let frame = Frame::new(Point3::new(0.0, 0.0, base_z), Dir3::Z, Some(Dir3::X));
        let made = sweep(&rings, &frame, depth.mm(), tol).map_err(|faults| {
            let all: Vec<String> = faults.iter().map(ToString::to_string).collect();
            refused(all.join("; "))
        })?;
        self.last += 1;
        self.shapes.insert(self.last, made);
        Ok(ShapeKey(self.last))
    }

    fn cut(&mut self, _: ShapeKey, _: ShapeKey) -> Result<ShapeKey, KernelError> {
        unsupported("cut", "one body cut by another")
    }

    fn place(&mut self, _: ShapeKey, _: &Placement) -> Result<ShapeKey, KernelError> {
        unsupported("place", "an occurrence of a body")
    }

    fn validate(&mut self, shape: ShapeKey) -> Result<Validity, KernelError> {
        // Only a body that has passed every check is ever kept, and a sweep makes one solid.
        let c = self.get(shape, "validate")?.body.counts();
        let [shells, faces, edges, vertices] = [c.shells, c.faces, c.edges, c.vertices].map(|n| n as u32);
        Ok(Validity { valid: true, solids: 1, shells, closed_shells: shells, faces, edges, vertices })
    }

    fn mass(&mut self, shape: ShapeKey) -> Result<MassProps, KernelError> {
        let m = self.get(shape, "mass")?.body.measures();
        Ok(MassProps { volume_mm3: m.volume, surface_area_mm2: m.area, centroid: xyz(m.centroid) })
    }

    fn bounds(&mut self, shape: ShapeKey) -> Result<Bounds, KernelError> {
        let b = self.get(shape, "bounds")?.body.bounds();
        Ok(Bounds { min: xyz(b.min), max: xyz(b.max) })
    }

    fn edges(&mut self, shape: ShapeKey) -> Result<Vec<EdgeInfo>, KernelError> {
        let b = &self.get(shape, "edges")?.body;
        Ok(b.joints().map(|j| j.ends.map(|v| b.vertices[v].at)).map(|[p, q]| line(p, q)).collect())
    }

    fn section(&mut self, shape: ShapeKey, plane: &SectionPlane) -> Result<Vec<SectionLoop>, KernelError> {
        let body = &self.get(shape, "section")?.body;
        let ([x, y, z], [i, j, k]) = (plane.origin, plane.normal);
        let normal = Dir3::new(Vec3::new(i, j, k)).filter(|_| plane.origin.iter().all(|v| v.is_finite()));
        let refused = |detail: String| KernelError::new(Code::InvalidInput, "section", detail);
        let normal = normal.ok_or_else(|| refused(format!("no plane: {plane:?}")))?;
        let cut = body.section(&Plane::new(Point3::new(x, y, z), normal)).map_err(|e| refused(e.to_string()))?;
        let closed = |l: &CutLoop| {
            let to = l.points.iter().cycle().skip(1);
            SectionLoop { closed: true, edges: l.points.iter().zip(to).map(|(a, b)| line(*a, *b)).collect() }
        };
        Ok(cut.loops.iter().map(closed).collect())
    }

    /// Flat faces are drawn as they are, so any deflection is kept.
    fn tessellate(&mut self, shape: ShapeKey, _: Deflection) -> Result<DisplayMesh, KernelError> {
        let body = &self.get(shape, "tessellate")?.body;
        let mut mesh = DisplayMesh::default();
        // Each face has corners of its own, since each has its own normal.
        let mut place = vec![0; body.vertices.len()];
        for (i, f) in body.faces.iter().enumerate() {
            let Some(plane) = f.surface.plane() else { return unsupported("tessellate", "a round face") };
            let n = plane.normal().vec();
            for v in f.loops.iter().flat_map(|l| body.ring(l)) {
                place[v] = mesh.positions.len() as u32;
                mesh.positions.push(single(xyz(body.vertices[v].at)));
                mesh.normals.push(single([n.x, n.y, n.z]));
            }
            mesh.face_starts.push(mesh.triangles.len() as u32);
            mesh.triangles.extend(body.triangles(i).into_iter().map(|t| t.map(|v| place[v])));
        }
        for j in body.joints() {
            mesh.edges.push(j.ends.map(|v| single(xyz(body.vertices[v].at))).to_vec());
            mesh.edge_faces.push(j.faces.map(|f| f as u32));
        }
        mesh.check().map_err(|e| KernelError::new(Code::InvalidResult, "tessellate", e))?;
        Ok(mesh)
    }

    fn faces(&mut self, shape: ShapeKey) -> Result<Vec<FaceInfo>, KernelError> {
        let s = self.get(shape, "faces")?;
        let info = |(i, source): (usize, &Source)| {
            let surface = match s.body.faces[i].surface {
                crate::draft::Surface::Plane(p) => {
                    let n = p.normal().vec();
                    Surface::Plane { origin: xyz(p.origin()), normal: [n.x, n.y, n.z] }
                }
                crate::draft::Surface::Cylinder(c) => {
                    let n = c.axis.z().vec();
                    Surface::Cylinder { origin: xyz(c.axis.origin), axis: [n.x, n.y, n.z], radius: c.radius }
                }
            };
            FaceInfo {
                surface,
                area_mm2: s.body.face_area(i).unwrap_or_default(),
                source: Some(match *source {
                    Source::Start => FaceSource::Start,
                    Source::End => FaceSource::End,
                    Source::Side { ring, span } => FaceSource::Side { profile: ring, segment: span },
                }),
            }
        };
        Ok(s.sources.iter().enumerate().map(info).collect())
    }

    fn write_step(&mut self, _: ShapeKey, _: &Path, _: LengthUnit) -> Result<StepWrite, KernelError> {
        unsupported("write_step", "writing an exchange file")
    }

    fn read_step(&mut self, _: &Path) -> Result<StepRead, KernelError> {
        unsupported("read_step", "reading an exchange file")
    }

    fn release(&mut self, shape: ShapeKey) {
        self.shapes.remove(&shape.0);
    }
}
