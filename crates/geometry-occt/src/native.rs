//! The `cxx` bridge and the [`KernelAdapter`] implementation over it.
//!
//! C++ errors arrive as strings prefixed with a code (`invalid_input:`,
//! `operation_failed:`, `invalid_result:`, `io:`, `native_exception:`); any
//! other message is treated as a native exception.

#![allow(unsafe_code)] // `cxx::bridge` declares an `unsafe extern "C++"` block; cxx checks the signatures.

use std::path::Path;

use cxx::UniquePtr;
use ludwig_geometry::DVec2;
use ludwig_geometry::kernel::{
    BackendInfo, Bounds, CurveKind, Deflection, DisplayMesh, EdgeInfo, FaceInfo, KernelAdapter, KernelError,
    KernelErrorCode, MassProps, SectionLoop, SectionPlane, ShapeKey, StepRead, StepWrite, Surface, Validity,
};
use ludwig_geometry::placement::Placement;
use ludwig_geometry::profile::{Curve, Profile, Segment};
use ludwig_geometry::units::{LengthUnit, PositiveDepthMm};

#[cxx::bridge(namespace = "ludwig_occt")]
mod ffi {
    #[derive(Clone)]
    struct Seg {
        is_arc: bool,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        cx: f64,
        cy: f64,
        radius: f64,
        ccw: bool,
    }

    struct ValidityOut {
        valid: bool,
        solids: u32,
        shells: u32,
        closed_shells: u32,
        faces: u32,
        edges: u32,
        vertices: u32,
    }

    struct MassOut {
        volume: f64,
        area: f64,
        centroid: [f64; 3],
    }

    struct BoxOut {
        min: [f64; 3],
        max: [f64; 3],
    }

    struct EdgeOut {
        kind: String,
        start: [f64; 3],
        mid: [f64; 3],
        end: [f64; 3],
        /// Negative when the edge is not a circle.
        radius: f64,
        center: [f64; 3],
        length: f64,
    }

    struct SectionEdge {
        loop_index: u32,
        closed: bool,
        edge: EdgeOut,
    }

    struct StepReadOut {
        shape: u32,
        roots: u32,
        units: Vec<String>,
        products: Vec<String>,
        faces: Vec<String>,
    }

    /// Flat arrays: three floats per position, normal and edge point.
    struct MeshOut {
        positions: Vec<f32>,
        normals: Vec<f32>,
        triangles: Vec<u32>,
        /// Index into `edge_points` (in points) where each edge polyline starts.
        edge_starts: Vec<u32>,
        edge_points: Vec<f32>,
        /// First triangle of each face, in `faces` order.
        face_starts: Vec<u32>,
        /// Two face indices per edge polyline; `u32::MAX` when absent.
        edge_faces: Vec<u32>,
    }

    /// A face's carrier surface. `dir` is the outward normal for a plane and
    /// the axis for a cylinder.
    struct FaceOut {
        kind: String,
        origin: [f64; 3],
        dir: [f64; 3],
        /// Negative unless a cylinder.
        radius: f64,
        area: f64,
    }

    unsafe extern "C++" {
        include!("bridge.h");

        type Session;

        fn new_session() -> Result<UniquePtr<Session>>;
        fn kernel_version() -> String;

        fn prism(self: Pin<&mut Session>, segs: &[Seg], base_z: f64, depth: f64) -> Result<u32>;
        fn revolve(
            self: Pin<&mut Session>,
            segs: &[Seg],
            ax: f64,
            ay: f64,
            bx: f64,
            by: f64,
            angle: f64,
        ) -> Result<u32>;
        fn carry(self: Pin<&mut Session>, segs: &[Seg], way: &[Seg], closed: bool) -> Result<u32>;
        fn cut(self: Pin<&mut Session>, target: u32, tool: u32) -> Result<u32>;
        fn place(self: Pin<&mut Session>, shape: u32, m: &[f64]) -> Result<u32>;
        fn validate(self: &Session, shape: u32) -> Result<ValidityOut>;
        fn mass(self: &Session, shape: u32) -> Result<MassOut>;
        fn bounds(self: &Session, shape: u32) -> Result<BoxOut>;
        fn edges(self: &Session, shape: u32) -> Result<Vec<EdgeOut>>;
        #[allow(clippy::too_many_arguments)]
        fn section(
            self: &Session,
            shape: u32,
            ox: f64,
            oy: f64,
            oz: f64,
            nx: f64,
            ny: f64,
            nz: f64,
        ) -> Result<Vec<SectionEdge>>;
        fn tessellate(self: &Session, shape: u32, linear: f64, angular: f64) -> Result<MeshOut>;
        fn faces(self: &Session, shape: u32) -> Result<Vec<FaceOut>>;
        fn write_step(self: &Session, shape: u32, path: &str, unit: &str) -> Result<u64>;
        fn read_step(self: Pin<&mut Session>, path: &str) -> Result<StepReadOut>;
        fn release(self: Pin<&mut Session>, shape: u32);
    }
}

/// One OCCT session. Not `Send`: OCCT shapes and the session stay on the
/// thread that created them.
pub struct OcctKernel {
    session: UniquePtr<ffi::Session>,
}

fn err(operation: &str, e: cxx::Exception) -> KernelError {
    let msg = e.what();
    let (code, detail) = match msg.split_once(": ") {
        Some(("invalid_input", d)) => (KernelErrorCode::InvalidInput, d),
        Some(("operation_failed", d)) => (KernelErrorCode::OperationFailed, d),
        Some(("invalid_result", d)) => (KernelErrorCode::InvalidResult, d),
        Some(("io", d)) => (KernelErrorCode::Io, d),
        Some(("native_exception", d)) => (KernelErrorCode::NativeException, d),
        _ => (KernelErrorCode::NativeException, msg),
    };
    KernelError::new(code, operation, detail)
}

fn edge(e: ffi::EdgeOut) -> EdgeInfo {
    let kind = match e.kind.as_str() {
        "line" => CurveKind::Line,
        "circle" if e.radius >= 0.0 => CurveKind::Circle { center: e.center, radius: e.radius },
        _ => CurveKind::Other(e.kind),
    };
    EdgeInfo { kind, start: e.start, mid: e.mid, end: e.end, length: e.length }
}

fn segs(of: &[Segment]) -> Vec<ffi::Seg> {
    of.iter()
        .map(|s| {
            let [from, to] = s.ends();
            let straight = ffi::Seg {
                is_arc: false,
                x0: from.x,
                y0: from.y,
                x1: to.x,
                y1: to.y,
                cx: 0.0,
                cy: 0.0,
                radius: 0.0,
                ccw: true,
            };
            let Curve::Arc(arc) = &s.curve else { return straight };
            let (center, radius, ccw) = (arc.center(), arc.radius(), arc.ccw());
            ffi::Seg { is_arc: true, cx: center.x, cy: center.y, radius, ccw, ..straight }
        })
        .collect()
}

fn path_str<'a>(operation: &str, path: &'a Path) -> Result<&'a str, KernelError> {
    path.to_str().ok_or_else(|| KernelError::new(KernelErrorCode::InvalidInput, operation, "path is not UTF-8"))
}

impl OcctKernel {
    pub fn new() -> Result<Self, KernelError> {
        let session = ffi::new_session().map_err(|e| err("open", e))?;
        if session.is_null() {
            return Err(KernelError::new(KernelErrorCode::BackendUnavailable, "open", "OCCT session not created"));
        }
        Ok(Self { session })
    }
}

impl KernelAdapter for OcctKernel {
    fn measurement_method(&self) -> ludwig_geometry::kernel::MeasurementMethod {
        ludwig_geometry::kernel::MeasurementMethod::Brep
    }

    fn info(&self) -> BackendInfo {
        BackendInfo {
            name: "occt".into(),
            kernel_version: format!("Open CASCADE Technology {}", ffi::kernel_version()),
            package: env!("LUDWIG_OCCT_PREFIX").into(),
            qualifies: true,
        }
    }

    fn prism(&mut self, profile: &Profile, base_z: f64, depth: PositiveDepthMm) -> Result<ShapeKey, KernelError> {
        self.session
            .pin_mut()
            .prism(&segs(profile.segments()), base_z, depth.mm())
            .map(ShapeKey)
            .map_err(|e| err("prism", e))
    }

    /// Each hole is turned too and cut out.
    fn revolve(
        &mut self,
        outer: &Profile,
        holes: &[Profile],
        [a, b]: [DVec2; 2],
        angle: Option<f64>,
    ) -> Result<ShapeKey, KernelError> {
        let angle = angle.unwrap_or(std::f64::consts::TAU);
        let mut turned = |profile: &Profile| {
            let made = self.session.pin_mut().revolve(&segs(profile.segments()), a.x, a.y, b.x, b.y, angle);
            made.map(ShapeKey).map_err(|e| err("revolve", e))
        };
        let mut shape = turned(outer)?;
        let tools = holes.iter().map(turned).collect::<Result<Vec<_>, _>>()?;
        for tool in tools {
            shape = self.cut(shape, tool)?;
        }
        Ok(shape)
    }

    /// Each hole is carried too and cut out. A closed way starts in the middle of its first line, where it has one.
    fn carry(
        &mut self,
        outer: &Profile,
        holes: &[Profile],
        way: &[Segment],
        closed: bool,
    ) -> Result<ShapeKey, KernelError> {
        let mut way = segs(way);
        if let Some(i) = way.iter().position(|s| closed && !s.is_arc) {
            way.rotate_left(i);
            let first = way[0].clone();
            let (x, y) = ((first.x0 + first.x1) / 2.0, (first.y0 + first.y1) / 2.0);
            way[0] = ffi::Seg { x0: x, y0: y, ..first.clone() };
            way.push(ffi::Seg { x1: x, y1: y, ..first });
        }
        let mut carried = |profile: &Profile| {
            let made = self.session.pin_mut().carry(&segs(profile.segments()), &way, closed);
            made.map(ShapeKey).map_err(|e| err("carry", e))
        };
        let mut shape = carried(outer)?;
        let tools = holes.iter().map(carried).collect::<Result<Vec<_>, _>>()?;
        for tool in tools {
            shape = self.cut(shape, tool)?;
        }
        Ok(shape)
    }

    fn cut(&mut self, target: ShapeKey, tool: ShapeKey) -> Result<ShapeKey, KernelError> {
        self.session.pin_mut().cut(target.0, tool.0).map(ShapeKey).map_err(|e| err("cut", e))
    }

    fn place(&mut self, shape: ShapeKey, placement: &Placement) -> Result<ShapeKey, KernelError> {
        self.session.pin_mut().place(shape.0, &placement.row_major_3x4()).map(ShapeKey).map_err(|e| err("place", e))
    }

    fn validate(&mut self, shape: ShapeKey) -> Result<Validity, KernelError> {
        let v = self.session.validate(shape.0).map_err(|e| err("validate", e))?;
        Ok(Validity {
            valid: v.valid,
            solids: v.solids,
            shells: v.shells,
            closed_shells: v.closed_shells,
            faces: v.faces,
            edges: v.edges,
            vertices: v.vertices,
        })
    }

    fn mass(&mut self, shape: ShapeKey) -> Result<MassProps, KernelError> {
        let m = self.session.mass(shape.0).map_err(|e| err("mass", e))?;
        Ok(MassProps { volume_mm3: m.volume, surface_area_mm2: m.area, centroid: m.centroid })
    }

    fn bounds(&mut self, shape: ShapeKey) -> Result<Bounds, KernelError> {
        let b = self.session.bounds(shape.0).map_err(|e| err("bounds", e))?;
        Ok(Bounds { min: b.min, max: b.max })
    }

    fn edges(&mut self, shape: ShapeKey) -> Result<Vec<EdgeInfo>, KernelError> {
        Ok(self.session.edges(shape.0).map_err(|e| err("edges", e))?.into_iter().map(edge).collect())
    }

    fn section(&mut self, shape: ShapeKey, plane: &SectionPlane) -> Result<Vec<SectionLoop>, KernelError> {
        let [ox, oy, oz] = plane.origin;
        let [nx, ny, nz] = plane.normal;
        let raw = self.session.section(shape.0, ox, oy, oz, nx, ny, nz).map_err(|e| err("section", e))?;
        let mut loops: Vec<SectionLoop> = Vec::new();
        for s in raw {
            let i = s.loop_index as usize;
            while loops.len() <= i {
                loops.push(SectionLoop { closed: true, edges: Vec::new() });
            }
            loops[i].closed &= s.closed;
            loops[i].edges.push(edge(s.edge));
        }
        Ok(loops)
    }

    fn tessellate(&mut self, shape: ShapeKey, d: Deflection) -> Result<DisplayMesh, KernelError> {
        let m = self.session.tessellate(shape.0, d.linear_mm, d.angular_rad).map_err(|e| err("tessellate", e))?;
        let triples = |v: &[f32]| v.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>();
        let points = triples(&m.edge_points);
        let mut ends: Vec<usize> = m.edge_starts.iter().skip(1).map(|&i| i as usize).collect();
        ends.push(points.len());
        let edges = m.edge_starts.iter().zip(ends).map(|(&a, b)| points[a as usize..b].to_vec()).collect();
        let mesh = DisplayMesh {
            positions: triples(&m.positions),
            normals: triples(&m.normals),
            triangles: m.triangles.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
            edges,
            face_starts: m.face_starts,
            edge_faces: m.edge_faces.chunks_exact(2).map(|c| [c[0], c[1]]).collect(),
        };
        mesh.check().map_err(|e| KernelError::new(KernelErrorCode::InvalidResult, "tessellate", e))?;
        Ok(mesh)
    }

    fn faces(&mut self, shape: ShapeKey) -> Result<Vec<FaceInfo>, KernelError> {
        let raw = self.session.faces(shape.0).map_err(|e| err("faces", e))?;
        Ok(raw
            .into_iter()
            .map(|f| FaceInfo {
                surface: match f.kind.as_str() {
                    "plane" => Surface::Plane { origin: f.origin, normal: f.dir },
                    "cylinder" => Surface::Cylinder { origin: f.origin, axis: f.dir, radius: f.radius },
                    _ => Surface::Other(f.kind),
                },
                area_mm2: f.area,
                source: None,
            })
            .collect())
    }

    fn write_step(&mut self, shape: ShapeKey, path: &Path, unit: LengthUnit) -> Result<StepWrite, KernelError> {
        let p = path_str("write_step", path)?;
        let unit = match unit {
            LengthUnit::Millimetre => "MM",
            LengthUnit::Centimetre => "CM",
            LengthUnit::Metre => "M",
            LengthUnit::Inch => "INCH",
            LengthUnit::Foot => "FT",
        };
        let bytes = self.session.write_step(shape.0, p, unit).map_err(|e| err("write_step", e))?;
        Ok(StepWrite { bytes })
    }

    fn read_step(&mut self, path: &Path) -> Result<StepRead, KernelError> {
        let p = path_str("read_step", path)?;
        let r = self.session.pin_mut().read_step(p).map_err(|e| err("read_step", e))?;
        Ok(StepRead {
            shape: ShapeKey(r.shape),
            roots: r.roots,
            file_length_units: r.units,
            products: r.products,
            faces: r.faces,
        })
    }

    fn release(&mut self, shape: ShapeKey) {
        self.session.pin_mut().release(shape.0);
    }
}
