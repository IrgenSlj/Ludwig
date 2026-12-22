//! What the seam gives a kernel that only knows prisms and cuts: holes, and no shape left behind.

use ludwig_geometry::DVec2;
use ludwig_geometry::kernel::*;
use ludwig_geometry::placement::Placement;
use ludwig_geometry::profile::Profile;
use ludwig_geometry::units::{LengthUnit, PositiveDepthMm};
use std::path::Path;

/// Keeps which shapes live and what it was asked; the `fail`th request fails.
#[derive(Default)]
struct Notes {
    live: Vec<u32>,
    asked: Vec<String>,
    fail: Option<usize>,
}

impl Notes {
    fn make(&mut self, what: String) -> Result<ShapeKey, KernelError> {
        self.asked.push(what);
        if self.fail == Some(self.asked.len()) {
            return Err(KernelError::new(KernelErrorCode::OperationFailed, "test", "as told"));
        }
        self.live.push(self.asked.len() as u32);
        Ok(ShapeKey(self.asked.len() as u32))
    }
}

impl KernelAdapter for Notes {
    fn info(&self) -> BackendInfo {
        unreachable!()
    }
    fn prism(&mut self, p: &Profile, z: f64, depth: PositiveDepthMm) -> Result<ShapeKey, KernelError> {
        self.make(format!("{} mm² at {z} by {}", p.area(), depth.mm()))
    }
    fn cut(&mut self, a: ShapeKey, b: ShapeKey) -> Result<ShapeKey, KernelError> {
        assert!(self.live.contains(&a.0) && self.live.contains(&b.0));
        self.make(format!("{} less {}", a.0, b.0))
    }
    fn place(&mut self, _: ShapeKey, _: &Placement) -> Result<ShapeKey, KernelError> {
        unreachable!()
    }
    fn validate(&mut self, _: ShapeKey) -> Result<Validity, KernelError> {
        unreachable!()
    }
    fn mass(&mut self, _: ShapeKey) -> Result<MassProps, KernelError> {
        unreachable!()
    }
    fn bounds(&mut self, _: ShapeKey) -> Result<Bounds, KernelError> {
        unreachable!()
    }
    fn edges(&mut self, _: ShapeKey) -> Result<Vec<EdgeInfo>, KernelError> {
        unreachable!()
    }
    fn section(&mut self, _: ShapeKey, _: &SectionPlane) -> Result<Vec<SectionLoop>, KernelError> {
        unreachable!()
    }
    fn tessellate(&mut self, _: ShapeKey, _: Deflection) -> Result<DisplayMesh, KernelError> {
        unreachable!()
    }
    fn faces(&mut self, _: ShapeKey) -> Result<Vec<FaceInfo>, KernelError> {
        unreachable!()
    }
    fn write_step(&mut self, _: ShapeKey, _: &Path, _: LengthUnit) -> Result<StepWrite, KernelError> {
        unreachable!()
    }
    fn read_step(&mut self, _: &Path) -> Result<StepRead, KernelError> {
        unreachable!()
    }
    fn release(&mut self, shape: ShapeKey) {
        let at = self.live.iter().position(|s| *s == shape.0).expect("released once, while it lives");
        self.live.remove(at);
    }
}

fn square(x: f64, side: f64) -> Profile {
    Profile::rectangle("r", DVec2::new(x, 0.0), DVec2::new(x + side, side), 1e-3).unwrap()
}

#[test]
fn holes_are_cut_one_by_one_and_only_the_result_stays() {
    let (outer, holes) = (square(0.0, 100.0), [square(10.0, 20.0), square(50.0, 30.0)]);
    let depth = PositiveDepthMm::from_mm(90.0).unwrap();
    let mut k = Notes::default();
    let shape = k.extrude(&outer, &holes, 5.0, depth).unwrap();
    let asked = ["10000 mm² at 5 by 90", "400 mm² at 4 by 92", "1 less 2", "900 mm² at 4 by 92", "3 less 4"];
    assert_eq!(k.asked, asked, "each cutter reaches past both ends");
    assert_eq!(k.live, [shape.0]);
    for fail in 1..=asked.len() {
        let mut k = Notes { fail: Some(fail), ..Notes::default() };
        assert_eq!(k.extrude(&outer, &holes, 5.0, depth).unwrap_err().detail, "as told");
        assert!(k.live.is_empty(), "step {fail} leaves {:?}", k.live);
    }
}
