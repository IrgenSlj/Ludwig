//! The arched frame of `fixtures/modeling/frame-detail.json`, drawn in a book, on the independent kernel: the book and
//! the engine add no error to the kernel's.
#![cfg(feature = "occt")]

use ludwig_book::edit::{Edit, History, Stamp, commit, undo};
use ludwig_book::frame::Frame;
use ludwig_book::model::{Anchor, Body, Book, Definition, How, ItemId, PartId, Path, Pen, SheetId, SheetKind};
use ludwig_book::refs::CurveRef;
use ludwig_book::{Point2, Point3, Vec3};
use ludwig_engine::section::{CutLoop, DimensionKind, Section};
use ludwig_engine::solids::{Face, Shape, Solids};
use ludwig_geometry::kernel::SectionPlane;
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};

const VOLUME_MM3: f64 = 63_457_819.064_21;
const EDITED_VOLUME_MM3: f64 = 61_333_819.064_21;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * b
}

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn plan() -> SheetId {
    SheetId("plan".into())
}

fn item(id: &str) -> ItemId {
    ItemId(id.into())
}

fn frame() -> PartId {
    PartId("frame".into())
}

/// An outline 1,450 to the springing with an arch 150 high over it; its sides are the bottom, right, arch and left.
fn arched(width: f64) -> path::Path {
    let (half, spring, rise) = (width / 2.0, 1450.0, 150.0);
    let radius = (half * half + rise * rise) / (2.0 * rise);
    let arch = Span::Arc { center: p(half, spring + rise - radius), to: p(0.0, spring), ccw: true };
    let line = |to| Span::Line { to };
    let sides = [line(p(width, 0.0)), line(p(width, spring)), arch, line(p(0.0, 0.0))];
    path::Path::new(p(0.0, 0.0), &sides, Tol::RESOLUTION).unwrap()
}

fn rectangle(a: Point2, b: Point2) -> path::Path {
    let sides = [p(b.x, a.y), b, p(a.x, b.y), a].map(|to| Span::Line { to });
    path::Path::new(a, &sides, Tol::RESOLUTION).unwrap()
}

fn flat(origin: Point3) -> Frame {
    Frame::plan(origin)
}

struct Rig {
    book: Book,
    history: History,
    solids: Solids,
    step: u32,
}

impl Rig {
    fn new(places: Vec<Frame>) -> Self {
        let solids = Solids::new(ludwig_geometry_occt::open().unwrap());
        let mut rig = Rig { book: Book::new("Frame"), history: History::default(), solids, step: 0 };
        let anchor = Anchor::View { view: "plan".into(), frame: flat(Point3::default()) };
        let add = |id: &str, path| {
            let body = Body::Path(Path::new(path, 1.0));
            Edit::Add { sheet: plan(), id: item(id), pen: Pen::default(), layer: None, body }
        };
        let (name, holes) = ("Frame".to_owned(), vec![item("opening")]);
        rig.edit(vec![
            Edit::AddSheet { id: plan(), name: "Plan".into(), kind: SheetKind::Paper, anchor },
            add("outline", arched(1200.0)),
            add("opening", rectangle(p(110.0, 200.0), p(1090.0, 1380.0))),
        ]);
        let def = Definition {
            name,
            of: plan(),
            outline: item("outline"),
            holes,
            how: How::Depth(90.0),
            places: places.into(),
            with: vec![],
            finish: Default::default(),
            halves: vec![],
            about: Default::default(),
        };
        rig.edit(vec![Edit::AddPart { id: frame(), def }]);
        rig
    }

    /// Three across and two up, as the fixture has them.
    fn six() -> Self {
        let at = |i: i32| flat(Point3::new(1350.0 * f64::from(i % 3), 1750.0 * f64::from(i / 3), 0.0));
        Self::new((0..6).map(at).collect())
    }

    fn stamp(&mut self) -> Stamp {
        self.step += 1;
        Stamp { nonce: self.step, at_ms: 0 }
    }

    fn edit(&mut self, edits: Vec<Edit>) {
        let stamp = self.stamp();
        commit(&mut self.book, &mut self.history, edits, stamp).unwrap();
        self.solids.follow(&self.book);
    }

    fn reshape(&mut self, id: &str, path: path::Path) {
        self.edit(vec![Edit::Reshape { sheet: plan(), id: item(id), path }]);
    }

    fn undo(&mut self) {
        let stamp = self.stamp();
        assert!(undo(&mut self.book, &mut self.history, stamp));
        self.solids.follow(&self.book);
    }

    fn shape(&self) -> &Shape {
        &self.solids.part(&frame()).unwrap().as_ref().unwrap().shape
    }

    fn cut(&mut self, origin: [f64; 3], normal: [f64; 3]) -> Section {
        self.solids.section(&SectionPlane { origin, normal }).unwrap()
    }

    /// Whether every corner of the one face that a side of a path swept lies at this x.
    fn stands_at(&self, id: &str, span: usize, x: f64) -> bool {
        let (shape, face) = (self.shape(), Face::Side(CurveRef { item: item(id), span }));
        let found: Vec<usize> = shape.named(&face).collect();
        let [i] = found[..] else { panic!("one face is {face:?}, not {found:?}") };
        let mesh = &shape.mesh;
        let end = mesh.face_starts.get(i + 1).map_or(mesh.triangles.len(), |t| *t as usize);
        let triangles = &mesh.triangles[mesh.face_starts[i] as usize..end];
        assert!(!triangles.is_empty());
        triangles.iter().flatten().all(|&v| (f64::from(mesh.positions[v as usize][0]) - x).abs() < 1e-3)
    }
}

fn near(got: &[f64], expected: &[f64]) -> bool {
    got.len() == expected.len() && got.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-9)
}

fn sizes(cut: &Section, kind: DimensionKind) -> Vec<f64> {
    let mut v: Vec<f64> = cut.dimensions.iter().filter(|d| d.kind == kind).map(|d| d.value_mm).collect();
    ludwig_math::sorted::sort_by(&mut v, f64::total_cmp);
    v
}

#[test]
fn frame_detail_is_exact_through_the_book() {
    let mut r = Rig::six();
    let m = r.shape().measures;
    assert!(close(m.volume_mm3, VOLUME_MM3) && m.verified, "{m:?}");
    let corners = m.min.iter().chain(&m.max).zip([0.0, 0.0, 0.0, 1200.0, 1600.0, 90.0]);
    assert!(corners.into_iter().all(|(m, e)| (m - e).abs() < 0.01), "bounds within 0.01 mm: {m:?}");
    r.shape().mesh.check().unwrap();
    assert_eq!((r.shape().mesh.edges.len(), r.shape().diagnostics.len()), (24, 0));

    r.reshape("opening", rectangle(p(100.0, 200.0), p(1100.0, 1380.0)));
    assert!(close(r.shape().measures.volume_mm3, EDITED_VOLUME_MM3), "{:?}", r.shape().measures);
    // Within the reject band of the outline: no solid, by name, and an undo brings it back.
    r.reshape("opening", rectangle(p(0.05, 200.0), p(1100.0, 1380.0)));
    assert_eq!(r.solids.part(&frame()).unwrap().as_ref().err().unwrap().code, "near_coincident_cut");
    r.undo();
    assert!(close(r.shape().measures.volume_mm3, EDITED_VOLUME_MM3));
    r.undo();
    assert!(close(r.shape().measures.volume_mm3, VOLUME_MM3));
}

#[test]
fn sections_are_exact_and_dimensioned_once_per_distinct_cut() {
    let mut r = Rig::six();
    // Mid-depth: every place shows the arched outline and the opening, and one is dimensioned.
    let z = r.cut([0.0, 0.0, 45.0], [0.0, 0.0, 1.0]);
    assert!(z.exact && z.loops.len() == 12);
    assert!(near(&sizes(&z, DimensionKind::Radius), &[1275.0]), "{:?}", z.dimensions);
    assert!(near(&sizes(&z, DimensionKind::Length), &[980.0, 1180.0, 1200.0, 1450.0]), "{:?}", z.dimensions);
    // Through the crown of the first column: bottom rail 200 and head 220, 90 deep, two rows.
    let x = r.cut([600.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
    assert_eq!(x.loops.len(), 4);
    assert!(near(&sizes(&x, DimensionKind::Length), &[90.0, 90.0, 200.0, 220.0]), "{:?}", x.dimensions);
    let mut ys = x.loops.iter().flat_map(|l| &l.edges).flat_map(|e| &e.points).map(|q| q[1]);
    assert!(ys.any(|y| (y - (1750.0 + 1600.0)).abs() < 1e-9), "the second row's crown is at 3350");
    assert!(r.cut([5000.0, 0.0, 0.0], [1.0, 0.0, 0.0]).loops.is_empty());
}

/// Each face goes by one curve of the figure, through edits and undo, on a kernel that does not say what made a face.
#[test]
fn faces_keep_their_curves_through_edits() {
    let mut r = Rig::six();
    let unique = |r: &Rig| {
        let faces = &r.shape().faces;
        assert!(faces.len() == 10 && faces.iter().all(|f| f.len() == 1), "{faces:?}");
        assert!(faces.iter().enumerate().all(|(i, f)| !faces[..i].contains(f)), "{faces:?}");
    };
    unique(&r);
    assert!(r.stands_at("outline", 1, 1200.0) && r.stands_at("opening", 3, 110.0));
    r.reshape("outline", arched(1300.0));
    r.reshape("opening", rectangle(p(150.0, 200.0), p(1090.0, 1380.0)));
    unique(&r);
    assert!(r.stands_at("outline", 1, 1300.0) && r.stands_at("opening", 3, 150.0));
    r.undo();
    r.undo();
    unique(&r);
    assert!(r.stands_at("outline", 1, 1200.0) && r.stands_at("opening", 3, 110.0));
}

/// A place's cut is its own, whatever was cut before it. Each place here is close to another: moved off the plane by
/// half a thousandth, tilted by 0.00004 rad (0.048 mm across its width), turned half round, turned over, or moved along
/// the plane. Cut together, in any order, each must equal its cut alone and lie on the plane.
#[test]
fn a_place_near_another_is_cut_on_the_plane_and_not_borrowed() {
    let (sin, cos) = 0.000_04_f64.sin_cos();
    let at = |o: [f64; 3], u: [f64; 3], v: [f64; 3]| Frame::Plane {
        origin: Point3::new(o[0], o[1], o[2]),
        u: Vec3::new(u[0], u[1], u[2]),
        v: Vec3::new(v[0], v[1], v[2]),
    };
    let places = [
        flat(Point3::default()),
        flat(Point3::new(0.0, 0.0, 0.0005)),
        at([0.0; 3], [cos, 0.0, sin], [0.0, 1.0, 0.0]),
        at([0.0, 0.0, 90.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        at([-50.0, 1600.0, 0.0], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
        flat(Point3::new(1350.0, 1750.0, 0.0)),
    ];
    let cut =
        |which: &[usize]| Rig::new(which.iter().map(|&i| places[i]).collect()).cut([0.0, 0.0, 45.0], [0.0, 0.0, 1.0]);
    let points = |l: &CutLoop| -> Vec<[f64; 3]> { l.edges.iter().flat_map(|e| e.points.clone()).collect() };
    let alone: Vec<Section> = (0..places.len()).map(|i| cut(&[i])).collect();
    for order in [[0, 1, 2, 3, 4, 5], [5, 4, 3, 2, 1, 0], [2, 0, 4, 1, 5, 3]] {
        let all = cut(&order);
        // The tilted plane cuts the arch in an ellipse, which has no radius to report: that view is not exact.
        assert!(!all.exact, "{order:?}");
        assert_eq!(all.loops.len(), 2 * order.len());
        for (n, &i) in order.iter().enumerate() {
            let own: Vec<&CutLoop> = all.loops.iter().filter(|l| l.place.0 as usize == n).collect();
            assert_eq!(own.len(), alone[i].loops.len());
            for (a, b) in own.iter().zip(&alone[i].loops) {
                assert!(a.closed && b.closed);
                let (a, b) = (points(a), points(b));
                assert_eq!(a.len(), b.len());
                for (s, t) in a.iter().zip(&b) {
                    assert!((s[2] - 45.0).abs() <= 1e-6, "place {i} in {order:?} is off the plane: {s:?}");
                    assert!((0..3).all(|k| (s[k] - t[k]).abs() <= 1e-6), "place {i} in {order:?}: {s:?}, alone {t:?}");
                }
            }
        }
        // The place turned half round and the one moved along the plane meet the part on the very same plane as the
        // first: they share its cut and go without dimensions of their own.
        let own_dimensions: usize = alone[..4].iter().map(|c| c.dimensions.len()).sum();
        assert_eq!(all.dimensions.len(), own_dimensions, "{order:?}");
    }
    assert!(cut(&[0, 1, 3, 4, 5]).exact, "without the tilted place every edge is a line or an arc");
}
