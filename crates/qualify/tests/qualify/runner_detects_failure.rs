//! A test double proves only that the runner detects failure. It reports
//! `qualifies: false`, so even a clean run could never return `Pass`.

use std::path::Path;

use ludwig_geometry::kernel::*;
use ludwig_geometry::placement::Placement;
use ludwig_geometry::profile::Profile;
use ludwig_geometry::units::{LengthUnit, PositiveDepthMm};
use ludwig_qualify::fixture::{Fixture, default_fixture_path};
use ludwig_qualify::report::{Report, Verdict};
use ludwig_qualify::runner;

/// Returns a valid-looking solid whose volume is 1 % high and supports nothing else.
struct WrongVolume {
    next: u32,
    area: Vec<f64>,
    depth: Vec<f64>,
}

fn unsupported<T>(op: &str) -> Result<T, KernelError> {
    Err(KernelError::new(KernelErrorCode::Unsupported, op, "test double"))
}

impl KernelAdapter for WrongVolume {
    fn info(&self) -> BackendInfo {
        BackendInfo { name: "double".into(), kernel_version: "none".into(), package: "test".into(), qualifies: false }
    }
    fn prism(&mut self, p: &Profile, _z: f64, d: PositiveDepthMm) -> Result<ShapeKey, KernelError> {
        self.area.push(p.area());
        self.depth.push(d.mm());
        self.next += 1;
        Ok(ShapeKey(self.next - 1))
    }
    fn cut(&mut self, a: ShapeKey, b: ShapeKey) -> Result<ShapeKey, KernelError> {
        let area = self.area[a.0 as usize] - self.area[b.0 as usize];
        let depth = self.depth[a.0 as usize];
        self.area.push(area);
        self.depth.push(depth);
        self.next += 1;
        Ok(ShapeKey(self.next - 1))
    }
    fn place(&mut self, s: ShapeKey, _p: &Placement) -> Result<ShapeKey, KernelError> {
        Ok(s)
    }
    fn validate(&mut self, _s: ShapeKey) -> Result<Validity, KernelError> {
        Ok(Validity { valid: true, solids: 1, shells: 1, closed_shells: 1, faces: 10, edges: 24, vertices: 16 })
    }
    fn mass(&mut self, s: ShapeKey) -> Result<MassProps, KernelError> {
        let v = self.area[s.0 as usize] * self.depth[s.0 as usize] * 1.01;
        Ok(MassProps { volume_mm3: v, surface_area_mm2: 0.0, centroid: [0.0; 3] })
    }
    fn bounds(&mut self, _s: ShapeKey) -> Result<Bounds, KernelError> {
        unsupported("bounds")
    }
    fn edges(&mut self, _s: ShapeKey) -> Result<Vec<EdgeInfo>, KernelError> {
        unsupported("edges")
    }
    fn section(&mut self, _s: ShapeKey, _p: &SectionPlane) -> Result<Vec<SectionLoop>, KernelError> {
        unsupported("section")
    }
    fn faces(&mut self, _s: ShapeKey) -> Result<Vec<FaceInfo>, KernelError> {
        unsupported("faces")
    }
    fn tessellate(&mut self, _s: ShapeKey, _d: Deflection) -> Result<DisplayMesh, KernelError> {
        unsupported("tessellate")
    }
    fn write_step(&mut self, _s: ShapeKey, _p: &Path, _u: LengthUnit) -> Result<StepWrite, KernelError> {
        unsupported("write_step")
    }
    fn read_step(&mut self, _p: &Path) -> Result<StepRead, KernelError> {
        unsupported("read_step")
    }
    fn release(&mut self, _s: ShapeKey) {}
}

fn check<'a>(r: &'a Report, id: &str) -> &'a ludwig_qualify::report::Check {
    r.checks.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("no check {id}"))
}

#[test]
fn runner_flags_wrong_volume_and_missing_operations() {
    let f = Fixture::load(&default_fixture_path()).unwrap();
    let mut k = WrongVolume { next: 0, area: Vec::new(), depth: Vec::new() };
    let r = runner::run(&f, &mut k, &std::env::temp_dir());

    assert_eq!(r.verdict, Verdict::Fail);
    let vol = check(&r, "base.volume");
    assert!(!vol.pass);
    assert!((vol.delta.unwrap() - 0.01 * 63_457_819.064210).abs() < 1.0);
    for step in ["base.bounds", "base.section", "step.mm.write"] {
        let s = r.steps.iter().find(|s| s.name == step).unwrap();
        assert!(!s.ok && s.error.as_deref().unwrap().contains("kernel_unsupported"), "{step}");
    }
    // Pre-kernel policy checks do not depend on the backend.
    assert!(check(&r, "failure.near_coincident_cut.error").pass);
    assert!(check(&r, "failure.open_loop.state_unchanged").pass);
    assert!(check(&r, "edit.stale_commit.error").pass);
}

#[test]
fn non_qualifying_backend_never_passes() {
    let backend = ludwig_qualify::report::Backend {
        name: "double".into(),
        kernel_version: "none".into(),
        package: "test".into(),
        qualifies: false,
    };
    let r = Report::new("x".into(), backend, Vec::new(), Vec::new());
    assert_eq!(r.verdict, Verdict::PassNotQualifying);
}
