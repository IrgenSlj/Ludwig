//! [`TruckKernel`]: shapes live in an owned store keyed by [`ShapeKey`].

use std::cell::OnceCell;
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::rc::Rc;

use ludwig_geometry::DVec3;
use ludwig_geometry::kernel::{
    BackendInfo, Bounds, Deflection, DisplayMesh, EdgeInfo, FaceInfo, KernelAdapter, KernelError,
    KernelErrorCode as Code, MassProps, SectionLoop, SectionPlane, ShapeKey, StepRead, StepWrite, Validity,
};
use ludwig_geometry::placement::Placement;
use ludwig_geometry::profile::{Curve2, Profile};
use ludwig_geometry::units::{LengthUnit, PositiveDepthMm};
use truck_meshalgo::prelude::*;
use truck_modeling::{Solid, Wire, builder};
use truck_stepio::r#in as step_in;

use crate::body::Body;
use crate::measure::{Integrals, MESH_TOL_MM};

/// Tolerance handed to Truck's boolean operations, mm.
const BOOLEAN_TOL_MM: f64 = 0.01;

/// Geometry shared by a solid and all its occurrences.
struct Base {
    body: Box<dyn Body>,
    /// The modelled solid, for booleans and the consistency check; `None`
    /// for imported solids, whose curve types Truck cannot operate on.
    modeled: Option<Solid>,
    /// Measurement meshes, one per shell, built on first use. Meshing is
    /// the slow step, so mass, bounds and every occurrence share one mesh.
    meshes: OnceCell<Vec<PolygonMesh>>,
    consistent: OnceCell<Option<bool>>,
}

impl Base {
    fn new(body: Box<dyn Body>, modeled: Option<Solid>) -> Rc<Self> {
        Rc::new(Self { body, modeled, meshes: OnceCell::new(), consistent: OnceCell::new() })
    }

    fn modeled(solid: Solid) -> Rc<Self> {
        Self::new(Box::new(solid.clone()), Some(solid))
    }

    fn meshes(&self) -> &[PolygonMesh] {
        self.meshes.get_or_init(|| self.body.meshes(MESH_TOL_MM))
    }

    /// Truck's geometric consistency check. `None` where Truck cannot run it:
    /// imported solids, and intersection curves (Truck 0.6 panics with
    /// `unimplemented!`). Those are skipped before the call rather than caught,
    /// since a build without unwinding (the browser test site) cannot catch a
    /// panic. An unverifiable solid is not reported valid.
    fn consistent(&self) -> Option<bool> {
        *self.consistent.get_or_init(|| {
            let s = self.modeled.as_ref()?;
            if s.edge_iter().any(|e| matches!(e.curve(), truck_modeling::Curve::IntersectionCurve(_))) {
                return None;
            }
            catch_unwind(AssertUnwindSafe(|| s.is_geometric_consistent())).ok()
        })
    }
}

/// A stored shape: a base solid, or an occurrence of one under a placement.
/// Occurrences share the base instead of transforming it: Truck 0.6 hangs
/// transforming the intersection curves its booleans create.
struct Stored {
    base: Rc<Base>,
    placement: Option<Placement>,
}

impl Stored {
    fn base(base: Rc<Base>) -> Self {
        Self { base, placement: None }
    }

    /// Per-shell integrals in world coordinates.
    fn shell_integrals(&self) -> Vec<Integrals> {
        self.base.meshes().iter().map(|m| Integrals::of(m, self.placement.as_ref())).collect()
    }
}

/// Runs one kernel call, turning a panic inside Truck into a typed error so
/// one failing operation cannot abort the session.
fn guard<T>(op: &str, f: impl FnOnce() -> Result<T, KernelError>) -> Result<T, KernelError> {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|panic| {
        let msg = panic
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| panic.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic".into());
        Err(fail(Code::NativeException, op, format!("Truck panicked: {msg}")))
    })
}

/// One Truck session. Single-threaded like every adapter.
#[derive(Default)]
pub struct TruckKernel {
    shapes: HashMap<u32, Stored>,
    next: u32,
}

fn fail(code: Code, op: &str, detail: impl Into<String>) -> KernelError {
    KernelError::new(code, op, detail)
}

/// `outer ∘ inner`: the placement of an occurrence of an occurrence.
fn compose(outer: &Placement, inner: &Placement) -> Result<Placement, KernelError> {
    let b = outer.basis() * inner.basis();
    Placement::from_axes(b.x_axis, b.y_axis, b.z_axis, outer.transform_point(inner.origin()))
        .map_err(|e| fail(Code::InvalidInput, "place", e.to_string()))
}

fn p3(p: ludwig_geometry::DVec2, z: f64) -> Point3 {
    Point3::new(p.x, p.y, z)
}

impl TruckKernel {
    fn insert(&mut self, shape: Stored) -> ShapeKey {
        self.next += 1;
        self.shapes.insert(self.next, shape);
        ShapeKey(self.next)
    }

    fn get(&self, key: ShapeKey, op: &str) -> Result<&Stored, KernelError> {
        self.shapes.get(&key.0).ok_or_else(|| fail(Code::InvalidInput, op, format!("unknown shape {}", key.0)))
    }

    /// The modelled solid behind `key`, for operations that change geometry.
    fn modeled(&self, key: ShapeKey, op: &str) -> Result<&Solid, KernelError> {
        let stored = self.get(key, op)?;
        if stored.placement.is_some() {
            return Err(fail(
                Code::Unsupported,
                op,
                "operation on an occurrence; Truck 0.6 cannot transform its solid",
            ));
        }
        stored.base.modeled.as_ref().ok_or_else(|| fail(Code::Unsupported, op, "operation on an imported STEP solid"))
    }

    fn integrals(&self, key: ShapeKey, op: &str) -> Result<Integrals, KernelError> {
        self.get(key, op)?
            .shell_integrals()
            .into_iter()
            .reduce(|mut a, b| {
                a.add(&b);
                a
            })
            .ok_or_else(|| fail(Code::InvalidResult, op, "solid without boundary"))
    }
}

impl KernelAdapter for TruckKernel {
    fn measurement_method(&self) -> ludwig_geometry::kernel::MeasurementMethod {
        ludwig_geometry::kernel::MeasurementMethod::Tessellation
    }

    fn info(&self) -> BackendInfo {
        BackendInfo {
            name: "truck".into(),
            kernel_version: "truck-modeling 0.6.0, truck-shapeops 0.4.0, truck-stepio 0.3.0".into(),
            package: format!("crates.io; mass and bounds from truck-meshalgo 0.4.0 at {MESH_TOL_MM} mm"),
            qualifies: true,
        }
    }

    fn prism(&mut self, profile: &Profile, base_z: f64, depth: PositiveDepthMm) -> Result<ShapeKey, KernelError> {
        guard("prism", || {
            let segs = profile.segments();
            let first = builder::vertex(p3(segs[0].curve.start(), base_z));
            let mut from = first.clone();
            let mut wire = Wire::new();
            for (i, s) in segs.iter().enumerate() {
                let to = if i + 1 == segs.len() { first.clone() } else { builder::vertex(p3(s.curve.end(), base_z)) };
                wire.push_back(match s.curve {
                    Curve2::Line { .. } => builder::line(&from, &to),
                    Curve2::Arc { .. } => builder::circle_arc(&from, &to, p3(s.curve.point_at(0.5), base_z)),
                });
                from = to;
            }
            let mut face =
                builder::try_attach_plane(&[wire]).map_err(|e| fail(Code::OperationFailed, "prism", e.to_string()))?;
            if !profile.is_ccw() {
                face.invert();
            }
            let solid: Solid = builder::tsweep(&face, Vector3::new(0.0, 0.0, depth.mm()));
            Ok(self.insert(Stored::base(Base::modeled(solid))))
        })
    }

    fn cut(&mut self, target: ShapeKey, tool: ShapeKey) -> Result<ShapeKey, KernelError> {
        guard("cut", || {
            let a = self.modeled(target, "cut")?;
            let mut b = self.modeled(tool, "cut")?.clone();
            b.not();
            let out = truck_shapeops::and(a, &b, BOOLEAN_TOL_MM)
                .ok_or_else(|| fail(Code::OperationFailed, "cut", "truck-shapeops returned no result"))?;
            Ok(self.insert(Stored::base(Base::modeled(out))))
        })
    }

    fn place(&mut self, shape: ShapeKey, placement: &Placement) -> Result<ShapeKey, KernelError> {
        let stored = self.get(shape, "place")?;
        let placement = match &stored.placement {
            None => *placement,
            Some(inner) => compose(placement, inner)?,
        };
        let occurrence = Stored { base: Rc::clone(&stored.base), placement: Some(placement) };
        Ok(self.insert(occurrence))
    }

    fn validate(&mut self, shape: ShapeKey) -> Result<Validity, KernelError> {
        guard("validate", || {
            let stored = self.get(shape, "validate")?;
            let t = stored.base.body.topology();
            let n = |x: usize| x as u32;
            // A solid is a shell enclosing positive volume; voids are negative.
            let solids = stored.shell_integrals().iter().filter(|i| i.volume > 0.0).count();
            Ok(Validity {
                valid: stored.base.consistent() == Some(true) && t.shells > 0 && t.closed == t.shells,
                solids: n(solids),
                shells: n(t.shells),
                closed_shells: n(t.closed),
                faces: n(t.faces),
                edges: n(t.edges),
                vertices: n(t.vertices),
            })
        })
    }

    fn mass(&mut self, shape: ShapeKey) -> Result<MassProps, KernelError> {
        guard("mass", || Ok(self.integrals(shape, "mass")?.mass()))
    }

    fn bounds(&mut self, shape: ShapeKey) -> Result<Bounds, KernelError> {
        guard("bounds", || Ok(self.integrals(shape, "bounds")?.bounds()))
    }

    fn edges(&mut self, shape: ShapeKey) -> Result<Vec<EdgeInfo>, KernelError> {
        guard("edges", || {
            let stored = self.get(shape, "edges")?;
            let mut edges = stored.base.body.edges();
            if let Some(pl) = &stored.placement {
                let map = |p: [f64; 3]| pl.transform_point(DVec3::from_array(p)).to_array();
                for e in &mut edges {
                    (e.start, e.mid, e.end) = (map(e.start), map(e.mid), map(e.end));
                    e.center = e.center.map(map);
                }
            }
            Ok(edges)
        })
    }

    fn section(&mut self, _: ShapeKey, _: &SectionPlane) -> Result<Vec<SectionLoop>, KernelError> {
        Err(fail(Code::Unsupported, "section", "Truck 0.6 has no plane section"))
    }

    fn faces(&mut self, _: ShapeKey) -> Result<Vec<FaceInfo>, KernelError> {
        Err(fail(Code::Unsupported, "faces", "the Truck adapter does not report face surfaces"))
    }

    fn tessellate(&mut self, shape: ShapeKey, d: Deflection) -> Result<DisplayMesh, KernelError> {
        const OP: &str = "tessellate";
        if !(d.linear_mm > 0.0 && d.angular_rad > 0.0) {
            return Err(fail(Code::InvalidInput, OP, "deflection must be positive"));
        }
        let stored = self.get(shape, OP)?;
        guard(OP, || {
            // The measurement mesh is cached and finer than any display needs.
            let place = |p: Point3| {
                let v = DVec3::new(p.x, p.y, p.z);
                stored.placement.as_ref().map_or(v, |pl| pl.transform_point(v))
            };
            let f32x3 = |v: DVec3| [v.x as f32, v.y as f32, v.z as f32];
            let mirrored = stored.placement.as_ref().is_some_and(Placement::is_mirrored);
            let mut out = DisplayMesh::default();
            for mesh in stored.base.meshes() {
                let pos = mesh.positions();
                for t in mesh.tri_faces() {
                    let [a, b, c] = [t[0].pos, t[1].pos, t[2].pos].map(|i| place(pos[i]));
                    let (b, c) = if mirrored { (c, b) } else { (b, c) };
                    let n = (b - a).cross(c - a).normalize_or_zero();
                    let first = out.positions.len() as u32;
                    out.positions.extend([a, b, c].map(f32x3));
                    out.normals.extend([f32x3(n); 3]);
                    out.triangles.push([first, first + 1, first + 2]);
                }
            }
            out.edges = stored
                .base
                .body
                .edge_polylines(d.linear_mm)
                .into_iter()
                .map(|line| line.into_iter().map(|p| f32x3(place(p))).collect())
                .collect();
            out.check().map_err(|e| fail(Code::InvalidResult, OP, e))?;
            Ok(out)
        })
    }

    fn write_step(&mut self, shape: ShapeKey, path: &Path, unit: LengthUnit) -> Result<StepWrite, KernelError> {
        guard("write_step", || {
            if unit != LengthUnit::Millimetre {
                return Err(fail(
                    Code::Unsupported,
                    "write_step",
                    format!("truck-stepio writes mm only, not {}", unit.symbol()),
                ));
            }
            let stored = self.get(shape, "write_step")?;
            if stored.placement.is_some() {
                return Err(fail(Code::Unsupported, "write_step", "occurrence export; write the base solid"));
            }
            let text = stored.base.body.step_text();
            std::fs::write(path, &text)
                .map_err(|e| fail(Code::Io, "write_step", format!("{}: {e}", path.display())))?;
            Ok(StepWrite { bytes: text.len() as u64 })
        })
    }

    fn read_step(&mut self, path: &Path) -> Result<StepRead, KernelError> {
        guard("read_step", || {
            let op = "read_step";
            let text =
                std::fs::read_to_string(path).map_err(|e| fail(Code::Io, op, format!("{}: {e}", path.display())))?;
            let table =
                step_in::Table::from_step(&text).ok_or_else(|| fail(Code::OperationFailed, op, "unparseable STEP"))?;
            let mut shells = Vec::new();
            for holder in table.shell.values() {
                let c =
                    table.to_compressed_shell(holder).map_err(|e| fail(Code::OperationFailed, op, e.to_string()))?;
                shells
                    .push(truck_topology::Shell::extract(c).map_err(|e| fail(Code::InvalidResult, op, e.to_string()))?);
            }
            let roots = shells.len() as u32;
            let solid =
                truck_topology::Solid::try_new(shells).map_err(|e| fail(Code::InvalidResult, op, e.to_string()))?;
            // truck-stepio reads coordinates as written and does not report file units.
            let stored = Stored::base(Base::new(Box::new(solid), None));
            Ok(StepRead { shape: self.insert(stored), roots, file_length_units: Vec::new() })
        })
    }

    fn release(&mut self, shape: ShapeKey) {
        self.shapes.remove(&shape.0);
    }
}
