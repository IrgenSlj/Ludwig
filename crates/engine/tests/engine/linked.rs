//! The parts of a drawing book as solids (L4): the flat frame of docs/KERNEL.md, drawn as a figure, swept 90 mm and
//! stood in six places. The drawing is edited through the book's own edits and the solids only follow.

use ludwig_book::edit::{Edit, History, Stamp, commit, recut, redo, undo};
use ludwig_book::frame::Frame;
use ludwig_book::model::{Anchor, Body, Book, Definition, How, ItemId, PartId, Path, Pen, Place, SheetId, SheetKind};
use ludwig_book::refs::CurveRef;
use ludwig_book::{Point2, Point3, Vec2, Vec3};
use ludwig_engine::solids::{Face, Placed, Shape, Solids, Stood};
use ludwig_geometry::kernel::{
    BackendInfo, Bounds, Combine, Combined, Cover, Deflection, DisplayMesh, Ease, Eased, EdgeInfo, FaceInfo,
    KernelAdapter, KernelError, KernelErrorCode, MassProps, NotSeen, RoofFace, SectionLoop, SectionPlane, SeenLine,
    ShapeKey, Shown, Standing, StepPart, StepRead, StepWrite, Top, Validity,
};
use ludwig_geometry::placement::Placement;
use ludwig_geometry::profile::{Profile, Segment};
use ludwig_geometry::units::{LengthUnit, PositiveDepthMm};
use ludwig_geometry::{DVec2, DVec3};
use ludwig_kernel::SolidKernel;
use ludwig_math::curve::Way3;
use ludwig_math::tol::Tol;
use ludwig_plane::curve::{Circle, Way};
use ludwig_plane::path::{self, Span};
use std::cell::Cell;
use std::path as file;
use std::rc::Rc;

pub fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

pub fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}

pub fn iid(id: &str) -> ItemId {
    ItemId(id.into())
}

pub fn pid(id: &str) -> PartId {
    PartId(id.into())
}

pub fn side(item: &str, span: usize) -> Face {
    Face::Side(CurveRef { item: iid(item), span })
}

pub fn polyline(points: &[Point2]) -> path::Path {
    let spans: Vec<Span> = points[1..].iter().map(|&to| Span::Line { to }).collect();
    path::Path::new(points[0], &spans, Tol::RESOLUTION).unwrap()
}

/// Its spans: the bottom, the right, the top, the left.
pub fn rectangle(a: Point2, b: Point2) -> path::Path {
    polyline(&[a, p(b.x, a.y), b, p(a.x, b.y), a])
}

pub fn add(id: &str, path: path::Path) -> Edit {
    Edit::Add {
        sheet: sid("plan"),
        id: iid(id),
        pen: Pen::default(),
        layer: None,
        body: Body::Path(Path::new(path, 1.0)),
    }
}

fn places() -> Vec<Frame> {
    (0..6).map(|i| Frame::plan(Point3::new(1350.0 * f64::from(i % 3), 1750.0 * f64::from(i / 3), 0.0))).collect()
}

pub fn frame() -> Definition {
    let holes = vec![iid("opening")];
    Definition {
        name: "Frame".into(),
        of: sid("plan"),
        outline: iid("outline"),
        holes,
        how: How::Depth(90.0),
        places: places().into(),
        with: vec![],
        finish: Default::default(),
        halves: vec![],
        about: Default::default(),
    }
}

/// A book with its history, and the solids that follow it on a kernel that counts the shapes it holds.
pub struct Rig {
    pub book: Book,
    history: History,
    pub solids: Solids,
    pub held: Rc<Cell<i32>>,
    /// Set, its kernel draws the first of what it is to see no more.
    pub blind: Rc<Cell<bool>>,
    step: u32,
}

impl Rig {
    pub fn new() -> Self {
        let held = Rc::new(Cell::new(0));
        let blind = Rc::new(Cell::new(false));
        let kernel = Counted { kernel: SolidKernel::default(), held: held.clone(), blind: blind.clone() };
        let solids = Solids::new(Box::new(kernel));
        let mut rig = Rig { book: Book::new("Frame"), history: History::default(), solids, held, blind, step: 0 };
        let anchor = Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) };
        rig.edit(vec![
            Edit::AddSheet { id: sid("plan"), name: "Plan".into(), kind: SheetKind::Paper, anchor },
            add("outline", rectangle(p(0.0, 0.0), p(1200.0, 1450.0))),
            add("opening", rectangle(p(110.0, 200.0), p(1090.0, 1380.0))),
        ]);
        assert_eq!(rig.edit(vec![Edit::AddPart { id: pid("frame"), def: frame() }]), ["frame"]);
        rig
    }

    fn stamp(&mut self) -> Stamp {
        self.step += 1;
        Stamp { nonce: self.step, at_ms: 0 }
    }

    pub fn follow(&mut self) -> Vec<String> {
        self.solids.follow(&self.book).into_iter().map(|id| id.0).collect()
    }

    /// Commits one step; the parts it built again.
    pub fn edit(&mut self, edits: Vec<Edit>) -> Vec<String> {
        let stamp = self.stamp();
        commit(&mut self.book, &mut self.history, edits, stamp).unwrap();
        self.follow()
    }

    pub fn refused(&mut self, edit: Edit) -> String {
        let stamp = self.stamp();
        commit(&mut self.book, &mut self.history, vec![edit], stamp).unwrap_err().to_string()
    }

    pub fn redo(&mut self) -> Vec<String> {
        let stamp = self.stamp();
        assert!(redo(&mut self.book, &mut self.history, stamp));
        self.follow()
    }

    pub fn undo(&mut self) -> Vec<String> {
        let stamp = self.stamp();
        assert!(undo(&mut self.book, &mut self.history, stamp));
        self.follow()
    }

    pub fn part(&self, id: &str) -> &Placed {
        self.solids.part(&pid(id)).unwrap().as_ref().unwrap()
    }

    pub fn shape(&self, id: &str) -> &Shape {
        &self.part(id).shape
    }

    fn fault(&self, id: &str) -> (&'static str, &str) {
        let fault = self.solids.part(&pid(id)).unwrap().as_ref().err().expect("no solid");
        (fault.code, &fault.detail)
    }

    /// Writes what the solids are cut to into the book's sections; whether anything changed.
    pub fn recut(&mut self) -> bool {
        let cuts = self.solids.cuts(&self.book);
        let stamp = self.stamp();
        recut(&mut self.book, &mut self.history, &cuts, stamp)
    }

    /// The least and greatest x of the one face of that name.
    fn across(&self, face: &Face) -> (f64, f64) {
        let part = self.shape("frame");
        let at: Vec<usize> = part.named(face).collect();
        let [at] = at[..] else { panic!("one face is {face:?}, not {at:?}") };
        let mesh = &part.mesh;
        let to = mesh.face_starts.get(at + 1).map_or(mesh.triangles.len(), |t| *t as usize);
        let x = mesh.triangles[mesh.face_starts[at] as usize..to].iter().flatten();
        let x = x.map(|i| f64::from(mesh.positions[*i as usize][0]));
        (x.clone().fold(f64::MAX, f64::min), x.fold(f64::MIN, f64::max))
    }
}

pub fn widen() -> Edit {
    Edit::Reshape { sheet: sid("plan"), id: iid("opening"), path: rectangle(p(100.0, 200.0), p(1100.0, 1380.0)) }
}

#[test]
fn six_frames_follow_the_drawing_and_one_undo_takes_both_back() {
    let mut r = Rig::new();
    let volume = |r: &Rig| (r.shape("frame").measures.volume_mm3, r.part("frame").places.len());
    assert_eq!(volume(&r), (52_524_000.0, 6));
    let (drawn, mesh) = (r.book.sheet(&sid("plan")).unwrap().items[1].body.clone(), r.shape("frame").mesh.clone());

    assert_eq!(r.edit(vec![widen()]), ["frame"], "one definition is built, not six");
    assert_eq!(volume(&r), (52_524_000.0 - 2_124_000.0, 6));
    assert_eq!((r.shape("frame").measures.min, r.shape("frame").measures.max), ([0.0; 3], [1200.0, 1450.0, 90.0]));

    // Opened again and built from nothing, the widened book gives the same solids.
    let again = Book::from_json(&r.book.to_json()).unwrap();
    let mut fresh = Solids::new(Box::new(SolidKernel::default()));
    assert_eq!(fresh.follow(&again), [pid("frame")]);
    let (a, b) = (fresh.part(&pid("frame")).unwrap().as_ref().unwrap(), r.part("frame"));
    assert_eq!(a.places, b.places);
    let (a, b) = (&a.shape, &b.shape);
    assert_eq!((a.measures, &a.mesh, &a.faces), (b.measures, &b.mesh, &b.faces));

    assert_eq!(r.undo(), ["frame"]);
    assert_eq!(volume(&r), (52_524_000.0, 6));
    assert_eq!((&r.book.sheet(&sid("plan")).unwrap().items[1].body, &r.shape("frame").mesh), (&drawn, &mesh));
    let stamp = r.stamp();
    assert!(redo(&mut r.book, &mut r.history, stamp));
    assert_eq!((r.follow().len(), volume(&r).0, r.held.get()), (1, 50_400_000.0, 1));
}

#[test]
fn a_face_goes_by_the_curve_that_swept_it() {
    let mut r = Rig::new();
    let names = |r: &Rig| r.shape("frame").faces.clone();
    assert!(names(&r).iter().all(|f| f.len() == 1) && names(&r).len() == 10);
    assert_eq!((r.across(&side("opening", 1)), r.across(&side("opening", 3))), ((1090.0, 1090.0), (110.0, 110.0)));
    assert_eq!((r.across(&side("outline", 1)), r.across(&Face::End)), ((1200.0, 1200.0), (0.0, 1200.0)));
    let before = names(&r);
    r.edit(vec![widen()]);
    assert_eq!(
        (names(&r), r.across(&side("opening", 1)), r.across(&side("opening", 3))),
        (before, (1100.0, 1100.0), (100.0, 100.0))
    );
    r.undo();

    // A corner cut off: the jambs keep their names, and the new face has one of its own.
    let cut = polyline(&[
        p(110.0, 200.0),
        p(1090.0, 200.0),
        p(1090.0, 1300.0),
        p(1010.0, 1380.0),
        p(110.0, 1380.0),
        p(110.0, 200.0),
    ]);
    let kept = vec![Some(0), Some(1), None, Some(2), Some(3)];
    r.edit(vec![Edit::RebuildPath { sheet: sid("plan"), id: iid("opening"), path: cut, kept, moved: vec![] }]);
    assert_eq!((r.across(&side("opening", 3)), r.across(&side("opening", 4))), ((110.0, 110.0), (1010.0, 1090.0)));
    assert_eq!(r.shape("frame").named(&side("opening", 5)).count(), 0);

    // The opening moved on its sheet takes its faces along.
    r.edit(vec![Edit::Place { sheet: sid("plan"), id: iid("opening"), place: Place::translate(Vec2::new(20.0, 0.0)) }]);
    assert_eq!(r.across(&side("opening", 1)), (1110.0, 1110.0));
}

/// V51.7: sills and heads of two openings lie on the same planes, so their surfaces cannot tell them apart.
#[test]
fn openings_in_line_keep_names_of_their_own() {
    let mut r = Rig::new();
    let holes = vec![iid("opening"), iid("second")];
    r.edit(vec![
        Edit::Reshape { sheet: sid("plan"), id: iid("outline"), path: rectangle(p(0.0, 0.0), p(3000.0, 1450.0)) },
        add("second", rectangle(p(1910.0, 200.0), p(2890.0, 1380.0))),
        Edit::SetPart { id: pid("frame"), def: Definition { holes, ..frame() } },
    ]);
    let faces = &r.shape("frame").faces;
    assert!(faces.len() == 14 && faces.iter().all(|f| f.len() == 1), "{faces:?}");
    let sills = |r: &Rig| (r.across(&side("opening", 0)), r.across(&side("second", 0)));
    assert_eq!(sills(&r), ((110.0, 1090.0), (1910.0, 2890.0)));
    r.edit(vec![widen()]);
    assert_eq!(sills(&r), ((100.0, 1100.0), (1910.0, 2890.0)), "an edit moves the face its name stands for");
    r.undo();
    assert_eq!(sills(&r), ((110.0, 1090.0), (1910.0, 2890.0)));
    // Without the first opening, the second keeps its name.
    let holes = vec![iid("second")];
    r.edit(vec![Edit::SetPart { id: pid("frame"), def: Definition { holes, ..frame() } }]);
    assert_eq!(r.across(&side("second", 0)), (1910.0, 2890.0));
    assert_eq!(r.shape("frame").named(&side("opening", 0)).count(), 0);
}

#[test]
fn only_a_change_of_shape_builds_a_part_again() {
    let mut r = Rig::new();
    let small = Definition { name: "Panel".into(), holes: vec![], places: vec![].into(), ..frame() };
    assert_eq!(r.edit(vec![Edit::AddPart { id: pid("panel"), def: small }]), ["panel"]);
    assert_eq!(r.edit(vec![add("note", polyline(&[p(0.0, 0.0), p(5.0, 5.0)]))]), [""; 0]);
    let wall =
        Frame::Plane { origin: Point3::new(0.0, 0.0, 700.0), u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 0.0, 1.0) };
    let stood = Definition { name: "Window".into(), places: vec![wall].into(), ..frame() };
    assert_eq!(r.edit(vec![Edit::SetPart { id: pid("frame"), def: stood }]), [""; 0], "it only stands elsewhere");
    // Upright, the drawing's y goes up, and the depth comes towards whoever looks at the figure.
    let [Stood { at, .. }] = &r.part("frame").places[..] else { panic!("one place") };
    assert_eq!(at.transform_point(DVec3::new(10.0, 20.0, 90.0)), DVec3::new(10.0, -90.0, 720.0));
    assert_eq!(r.edit(vec![widen()]), ["frame"], "the panel has no opening");
    let deep = Definition { how: How::Depth(100.0), ..frame() };
    assert_eq!(r.edit(vec![Edit::SetPart { id: pid("frame"), def: deep }]), ["frame"]);
    assert!((r.shape("frame").measures.volume_mm3 / 56_000_000.0 - 1.0).abs() < 1e-14);
    assert_eq!(r.held.get(), 2);
    // A deleted part takes its shape with it.
    assert_eq!(r.edit(vec![Edit::DeletePart { id: pid("frame") }]), [""; 0]);
    assert_eq!((r.solids.parts().len(), r.held.get()), (1, 1));
    assert_eq!(r.undo(), ["frame"]);
}

/// The frame of `fixtures/modeling/frame-detail.json`: its top is an arc, and its values are the fixture's.
#[test]
fn an_arched_top_and_a_round_opening_follow_the_drawing() {
    let mut r = Rig::new();
    let top = Span::Arc { center: p(600.0, 325.0), to: p(0.0, 1450.0), ccw: true };
    let spans =
        [Span::Line { to: p(1200.0, 0.0) }, Span::Line { to: p(1200.0, 1450.0) }, top, Span::Line { to: p(0.0, 0.0) }];
    let arched = path::Path::new(p(0.0, 0.0), &spans, Tol::RESOLUTION).unwrap();
    let shape = |id: &str, path| Edit::Reshape { sheet: sid("plan"), id: iid(id), path };
    r.edit(vec![shape("outline", arched)]);
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-4, "{a} for {b}");
    let measured = |r: &Rig| r.shape("frame").measures;
    near(measured(&r).volume_mm3, 63_457_819.064_210);
    near(measured(&r).max[1], 1600.0);
    assert!(measured(&r).verified && r.across(&side("outline", 2)) == (0.0, 1200.0));
    r.edit(vec![widen()]);
    near(measured(&r).volume_mm3, 61_333_819.064_210);
    r.undo();
    near(measured(&r).volume_mm3, 63_457_819.064_210);
    // A cut shows the arc as an arc, with its radius.
    let cut = r.solids.section(&SectionPlane { origin: [0.0, 0.0, 45.0], normal: [0.0, 0.0, 1.0] }).unwrap();
    let radii: Vec<f64> = cut.loops.iter().flat_map(|l| &l.edges).filter_map(|e| e.kind.radius()).collect();
    assert!(cut.exact && radii.len() == 6 && radii.iter().all(|x| (x - 1275.0).abs() < 1e-9), "{radii:?}");

    let round = Circle::new(p(600.0, 700.0), 200.0, Tol::RESOLUTION).unwrap();
    r.edit(vec![shape("opening", path::Path::from_circle(round, Tol::RESOLUTION).unwrap())]);
    near(measured(&r).volume_mm3, 63_457_819.064_210 + 90.0 * (980.0 * 1180.0 - 40_000.0 * std::f64::consts::PI));
}

const OVAL: Way =
    Way::Ellipse { center: Point2::new(600.0, 700.0), long: Vec2::new(200.0, 0.0), ratio: 0.5, ccw: true };

/// Arcs stand for the ellipse; each half is still one face by name, and a view shows no line inside it.
#[test]
fn an_oval_opening_goes_through_a_part() {
    let mut r = Rig::new();
    let whole = r.shape("frame").measures.volume_mm3;
    let halves = [-1.0, 1.0].map(|way| Span::Free { way: OVAL, to: p(600.0 + 200.0 * way, 700.0) });
    let path = path::Path::new(p(800.0, 700.0), &halves, Tol::RESOLUTION).unwrap();
    r.edit(vec![Edit::Reshape { sheet: sid("plan"), id: iid("opening"), path }]);
    let shape = r.shape("frame");
    let holds = whole + 90.0 * (980.0 * 1180.0 - std::f64::consts::PI * 200.0 * 200.0 * 0.5);
    assert!((shape.measures.volume_mm3 - holds).abs() < 1e-6 * holds, "{}", shape.measures.volume_mm3);
    // The new outline's lines have names that the old one never had.
    for half in [4, 5] {
        assert!(shape.named(&side("opening", half)).count() > 4);
    }
    // The twelve edges of the slab, and the two rims: no upright where two arcs meet.
    let upright = |e: &&EdgeInfo| e.start[2] != e.end[2];
    assert_eq!(shape.edges.iter().filter(upright).count(), 4 + 2);
}

#[test]
fn a_part_without_a_shape_says_why_and_the_rest_stand() {
    let mut r = Rig::new();
    let panel = Definition { name: "Panel".into(), holes: vec![], ..frame() };
    r.edit(vec![Edit::AddPart { id: pid("panel"), def: panel }]);
    let shape = |id: &str, path| vec![Edit::Reshape { sheet: sid("plan"), id: iid(id), path }];
    for (edits, code, says) in [
        (vec![Edit::Delete { sheet: sid("plan"), id: iid("opening") }], "path_gone", "Frame: path opening is gone"),
        (
            shape("opening", polyline(&[p(110.0, 200.0), p(500.0, 200.0), p(500.0, 900.0)])),
            "path_open",
            "path opening is open",
        ),
        (
            shape("opening", rectangle(p(1300.0, 200.0), p(1400.0, 300.0))),
            "cut_not_inside",
            "hole opening is not inside",
        ),
        (shape("opening", rectangle(p(0.05, 200.0), p(500.0, 300.0))), "near_coincident_cut", "hole opening is 0.05"),
        (
            shape("opening", polyline(&[p(200.0, 500.0), p(900.0, 500.0), p(500.0, 500.0), p(200.0, 500.0)])),
            "self_intersection",
            "path opening",
        ),
        (
            shape(
                "opening",
                polyline(&[p(110.0, 200.0), p(1090.0, 1380.0), p(1090.0, 200.0), p(110.0, 1380.0), p(110.0, 200.0)]),
            ),
            "self_intersection",
            "path opening",
        ),
    ] {
        r.edit(edits);
        let (found, detail) = r.fault("frame");
        assert!(found == code && detail.contains(says), "{found}: {detail}");
        assert_eq!((r.shape("panel").measures.volume_mm3, r.held.get()), (156_600_000.0, 1), "{code}");
        assert_eq!(r.undo(), ["frame"], "{code}: one undo brings the solid back");
    }
    // Two holes may not overlap, nor lie one inside the other.
    let inside = ("inner", rectangle(p(500.0, 500.0), p(600.0, 600.0)));
    for (id, path) in [inside, ("across", rectangle(p(1000.0, 500.0), p(1150.0, 600.0)))] {
        for holes in [[iid("opening"), iid(id)], [iid(id), iid("opening")]] {
            let live = r.book.sheet(&sid("plan")).unwrap().item(&iid(id)).is_some_and(|i| !i.meta.deleted);
            let set = Edit::SetPart { id: pid("frame"), def: Definition { holes: holes.to_vec(), ..frame() } };
            r.edit(if live { vec![set] } else { vec![add(id, path.clone()), set] });
            assert_eq!(r.fault("frame").0, "openings_too_close", "{holes:?}");
        }
    }
    // Boxes that overlap settle nothing: a hole in the crook of another is clear of it.
    let crook =
        [p(110.0, 200.0), p(1090.0, 200.0), p(1090.0, 300.0), p(210.0, 300.0), p(210.0, 1380.0), p(110.0, 1380.0)];
    let crook = polyline(&[&crook[..], &crook[..1]].concat());
    let holes = vec![iid("opening"), iid("inner")];
    let both = Edit::SetPart { id: pid("frame"), def: Definition { holes, ..frame() } };
    r.edit(vec![
        Edit::RebuildPath { sheet: sid("plan"), id: iid("opening"), path: crook, kept: vec![None; 6], moved: vec![] },
        both,
    ]);
    assert_eq!(r.shape("frame").faces.len(), 2 + 4 + 6 + 4);
    r.undo();
    r.edit(vec![Edit::SetPart { id: pid("frame"), def: frame() }]);
    // Without the figure no part of it stands; an undo brings them all.
    assert_eq!(r.edit(vec![Edit::DeleteSheet { sheet: sid("plan") }]), ["frame", "panel"]);
    assert_eq!((r.fault("frame").0, r.fault("panel").0, r.held.get()), ("figure_gone", "figure_gone", 0));
    assert_eq!(r.undo(), ["frame", "panel"]);
}

/// Our kernel, counting the shapes made and not yet released.
struct Counted {
    kernel: SolidKernel,
    held: Rc<Cell<i32>>,
    blind: Rc<Cell<bool>>,
}

impl KernelAdapter for Counted {
    fn info(&self) -> BackendInfo {
        self.kernel.info()
    }
    fn prism(&mut self, profile: &Profile, base_z: f64, depth: PositiveDepthMm) -> Result<ShapeKey, KernelError> {
        self.extrude(profile, &[], base_z, depth)
    }
    fn extrude(
        &mut self,
        o: &Profile,
        h: &[Profile],
        base_z: f64,
        d: PositiveDepthMm,
    ) -> Result<ShapeKey, KernelError> {
        let made = self.kernel.extrude(o, h, base_z, d)?;
        self.held.set(self.held.get() + 1);
        Ok(made)
    }
    fn revolve(
        &mut self,
        o: &Profile,
        h: &[Profile],
        axis: [DVec2; 2],
        angle: Option<f64>,
    ) -> Result<ShapeKey, KernelError> {
        let made = self.kernel.revolve(o, h, axis, angle)?;
        self.held.set(self.held.get() + 1);
        Ok(made)
    }
    fn wind(
        &mut self,
        o: &Profile,
        h: &[Profile],
        axis: [DVec2; 2],
        angle: f64,
        rise: f64,
    ) -> Result<ShapeKey, KernelError> {
        let made = self.kernel.wind(o, h, axis, angle, rise)?;
        self.held.set(self.held.get() + 1);
        Ok(made)
    }
    fn carry(&mut self, o: &Profile, h: &[Profile], way: &[Segment], closed: bool) -> Result<ShapeKey, KernelError> {
        let made = self.kernel.carry(o, h, way, closed)?;
        self.held.set(self.held.get() + 1);
        Ok(made)
    }
    fn climb(
        &mut self,
        o: &Profile,
        h: &[Profile],
        way: &[Segment],
        heights: [f64; 2],
    ) -> Result<ShapeKey, KernelError> {
        let made = self.kernel.climb(o, h, way, heights)?;
        self.held.set(self.held.get() + 1);
        Ok(made)
    }
    fn loft(
        &mut self,
        o: &Profile,
        h: &[Profile],
        height: PositiveDepthMm,
        top: &Top,
    ) -> Result<ShapeKey, KernelError> {
        let made = self.kernel.loft(o, h, height, top)?;
        self.held.set(self.held.get() + 1);
        Ok(made)
    }
    fn roof(
        &mut self,
        o: &Profile,
        h: &[Profile],
        corners: &[[f64; 3]],
        faces: &[RoofFace],
    ) -> Result<ShapeKey, KernelError> {
        let made = self.kernel.roof(o, h, corners, faces)?;
        self.held.set(self.held.get() + 1);
        Ok(made)
    }
    fn ground(&mut self, cover: &Cover, bottom: f64) -> Result<ShapeKey, KernelError> {
        let made = self.kernel.ground(cover, bottom)?;
        self.held.set(self.held.get() + 1);
        Ok(made)
    }
    fn pipe(&mut self, o: &Profile, h: &[Profile], way: &Way3) -> Result<ShapeKey, KernelError> {
        let made = self.kernel.pipe(o, h, way)?;
        self.held.set(self.held.get() + 1);
        Ok(made)
    }
    fn release(&mut self, shape: ShapeKey) {
        self.held.set(self.held.get() - 1);
        self.kernel.release(shape);
    }
    fn cut(&mut self, target: ShapeKey, tool: ShapeKey) -> Result<ShapeKey, KernelError> {
        self.kernel.cut(target, tool)
    }
    fn combine(&mut self, target: ShapeKey, tool: ShapeKey, how: Combine) -> Result<Combined, KernelError> {
        let made = self.kernel.combine(target, tool, how)?;
        self.held.set(self.held.get() + 1);
        Ok(made)
    }
    fn place(&mut self, shape: ShapeKey, placement: &Placement) -> Result<ShapeKey, KernelError> {
        let made = self.kernel.place(shape, placement)?;
        self.held.set(self.held.get() + 1);
        Ok(made)
    }
    fn validate(&mut self, shape: ShapeKey) -> Result<Validity, KernelError> {
        self.kernel.validate(shape)
    }
    fn mass(&mut self, shape: ShapeKey) -> Result<MassProps, KernelError> {
        self.kernel.mass(shape)
    }
    fn bounds(&mut self, shape: ShapeKey) -> Result<Bounds, KernelError> {
        self.kernel.bounds(shape)
    }
    fn faces(&mut self, shape: ShapeKey) -> Result<Vec<FaceInfo>, KernelError> {
        self.kernel.faces(shape)
    }
    fn tessellate(&mut self, shape: ShapeKey, deflection: Deflection) -> Result<DisplayMesh, KernelError> {
        self.kernel.tessellate(shape, deflection)
    }
    fn edges(&mut self, shape: ShapeKey) -> Result<Vec<EdgeInfo>, KernelError> {
        self.kernel.edges(shape)
    }
    fn stand(&mut self, shapes: [(ShapeKey, Placement); 2]) -> Result<Standing, KernelError> {
        self.kernel.stand(shapes)
    }
    fn shell(&mut self, shape: ShapeKey, thick: f64, open: &[usize]) -> Result<Combined, KernelError> {
        let made = self.kernel.shell(shape, thick, open)?;
        self.held.set(self.held.get() + 1);
        Ok(made)
    }
    fn ease(&mut self, shape: ShapeKey, face: usize, how: Ease) -> Result<Eased, KernelError> {
        let made = self.kernel.ease(shape, face, how)?;
        self.held.set(self.held.get() + 1);
        Ok(made)
    }
    fn step(&mut self, title: &str, when: &str, parts: &[StepPart]) -> Result<String, KernelError> {
        self.kernel.step(title, when, parts)
    }
    fn seen(&mut self, shapes: &[Shown], view: &Placement) -> Result<Vec<SeenLine>, NotSeen> {
        if self.blind.get() {
            let why = KernelError::new(KernelErrorCode::Unsupported, "seen", "it cannot be drawn");
            return Err(NotSeen { of: Some(0), why });
        }
        self.kernel.seen(shapes, view)
    }

    fn section(&mut self, shape: ShapeKey, plane: &SectionPlane) -> Result<Vec<SectionLoop>, KernelError> {
        self.kernel.section(shape, plane)
    }
    fn write_step(&mut self, shape: ShapeKey, path: &file::Path, unit: LengthUnit) -> Result<StepWrite, KernelError> {
        self.kernel.write_step(shape, path, unit)
    }
    fn read_step(&mut self, path: &file::Path) -> Result<StepRead, KernelError> {
        self.kernel.read_step(path)
    }
}
