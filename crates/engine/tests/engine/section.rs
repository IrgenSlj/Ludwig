//! Parts cut where they stand: the flat frame of docs/KERNEL.md in its six places.

use crate::linked::{Rig, frame, p, pid, polyline, widen};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::model::Definition;
use ludwig_book::{Point3, Vec3};
use ludwig_engine::section::{DimensionKind, Section};
use ludwig_geometry::DVec3;
use ludwig_geometry::kernel::CurveKind;
use ludwig_geometry::kernel::SectionPlane;

fn plane(origin: [f64; 3], normal: [f64; 3]) -> SectionPlane {
    SectionPlane { origin, normal }
}

/// The values a maker reads off, least first.
fn values(cut: &Section) -> Vec<f64> {
    assert!(cut.dimensions.iter().all(|d| d.kind == DimensionKind::Length));
    let mut v: Vec<f64> = cut.dimensions.iter().map(|d| d.value_mm).collect();
    ludwig_math::sorted::sort_by(&mut v, f64::total_cmp);
    v
}

#[test]
fn six_frames_are_cut_at_once_and_dimensioned_once() {
    let mut r = Rig::new();
    let mid = plane([0.0, 0.0, 45.0], [0.0, 0.0, 1.0]);
    let cut = r.solids.section(&mid).unwrap();
    assert!(cut.exact);
    let places: Vec<_> = cut.loops.iter().map(|l| (l.part.0.as_str(), l.place.0)).collect();
    assert_eq!(places, (0..6).flat_map(|i| [("frame", i); 2]).collect::<Vec<_>>(), "outline and opening, each place");
    assert_eq!(values(&cut), [980.0, 1180.0, 1200.0, 1450.0]);
    // Each loop lies where its place stands: the last is three across, two up.
    let least = |k: usize| cut.loops[10].edges.iter().flat_map(|e| &e.points).map(|q| q[k]).fold(f64::MAX, f64::min);
    assert_eq!([least(0), least(1), least(2)], [2700.0, 1750.0, 45.0]);

    // The cut follows the drawing, and its undo.
    r.edit(vec![widen()]);
    assert_eq!(values(&r.solids.section(&mid).unwrap()), [1000.0, 1180.0, 1200.0, 1450.0]);
    r.undo();
    assert_eq!(r.solids.section(&mid).unwrap(), cut);

    // Upright, through the middle of the first column: two rails 90 deep in each of two rows.
    let upright = r.solids.section(&plane([600.0, 0.0, 0.0], [1.0, 0.0, 0.0])).unwrap();
    assert_eq!((upright.loops.len(), values(&upright)), (4, vec![70.0, 90.0, 90.0, 200.0]));
    // However long its direction is given, a plane is the same plane.
    assert_eq!(r.solids.section(&plane([600.0, 7.0, -3.0], [250.0, 0.0, 0.0])).unwrap(), upright);
}

#[test]
fn a_slanted_cut_is_exact_and_a_plane_that_meets_nothing_is_empty() {
    let mut r = Rig::new();
    // Beside the line between the first frame's least and greatest corners, and with a direction of any length.
    let (o, n) = (DVec3::new(900.0, 100.0, 45.0), DVec3::new(0.3, -0.5, 0.2).normalize());
    let cut = r.solids.section(&plane(o.to_array(), [0.3e9, -0.5e9, 0.2e9])).unwrap();
    assert!(cut.exact && cut.loops.iter().any(|l| l.place.0 == 0), "{:?}", cut.loops);
    let edges = || cut.loops.iter().flat_map(|l| &l.edges);
    assert!(edges().all(|e| e.kind == CurveKind::Line));
    assert!(edges().flat_map(|e| &e.points).all(|q| (DVec3::from_array(*q) - o).dot(n).abs() < 1e-9));
    let none = r.solids.section(&plane([5000.0, 0.0, 0.0], [1.0, 0.0, 0.0])).unwrap();
    assert_eq!((none.loops.len(), none.dimensions.len(), none.exact), (0, 0, true));
    for (at, along) in
        [([0.0; 3], [0.0; 3]), ([f64::NAN, 0.0, 0.0], [1.0, 0.0, 0.0]), ([0.0; 3], [f64::INFINITY, 0.0, 0.0])]
    {
        assert_eq!(r.solids.section(&plane(at, along)).unwrap_err().code, "not_a_plane");
    }
}

#[test]
fn a_part_stands_in_the_cut_as_it_stands_in_the_world_and_one_without_a_solid_stays_out() {
    let mut r = Rig::new();
    let wall =
        Frame::Plane { origin: Point3::new(0.0, 0.0, 700.0), u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 0.0, 1.0) };
    r.edit(vec![Edit::SetPart { id: pid("frame"), def: Definition { places: vec![wall].into(), ..frame() } }]);
    // A plan 1,700 up cuts both jambs of the upright window, 110 wide and 90 deep, one dimensioned as the other.
    let plan = plane([0.0, 0.0, 1700.0], [0.0, 0.0, 1.0]);
    let cut = r.solids.section(&plan).unwrap();
    assert_eq!((cut.loops.len(), values(&cut)), (2, vec![90.0, 90.0, 110.0, 110.0]));

    let panel = Definition { name: "Panel".into(), holes: vec![], places: vec![wall].into(), ..frame() };
    r.edit(vec![Edit::AddPart { id: pid("panel"), def: panel }]);
    let open = polyline(&[p(110.0, 200.0), p(500.0, 200.0), p(500.0, 900.0)]);
    r.edit(vec![Edit::Reshape { sheet: crate::linked::sid("plan"), id: crate::linked::iid("opening"), path: open }]);
    let cut = r.solids.section(&plan).unwrap();
    assert_eq!(cut.loops.iter().map(|l| l.part.0.as_str()).collect::<Vec<_>>(), ["panel"]);
}
