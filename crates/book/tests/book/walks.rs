//! Walks (4.5): a kept view that goes along a drawn line or through other views, in the file, checked and carried to the 3D side.

use ludwig_book::edit::{Edit, EditError, History, Stamp, commit};
use ludwig_book::eye::{EyeDef, EyeId, Stand};
use ludwig_book::frame::Frame;
use ludwig_book::model::{Anchor, Body, Book, ItemId, Path, Pen, SheetId, SheetKind};
use ludwig_book::section::Side;
use ludwig_book::walk::{Rail, Walk};
use ludwig_book::{Point2, Point3, Vec3};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};

struct Rig(Book, History, u32);

impl Rig {
    fn commit(&mut self, edits: Vec<Edit>) -> Result<(), EditError> {
        self.2 += 1;
        commit(&mut self.0, &mut self.1, edits, Stamp { nonce: self.2, at_ms: 0 }).map(|_| ())
    }

    fn refused(&mut self, walk: Walk) -> String {
        self.commit(vec![Edit::AddEye { id: eid("no"), def: goes("No", walk) }]).unwrap_err().to_string()
    }
}

fn eid(id: &str) -> EyeId {
    EyeId(id.into())
}

fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}

fn iid(id: &str) -> ItemId {
    ItemId(id.into())
}

fn stand() -> Stand {
    Stand::new(Point3::new(0.0, 0.0, 1600.0), [180.0, 0.0], 3000.0, true)
}

fn goes(name: &str, walk: Walk) -> EyeDef {
    EyeDef { walk: Some(walk), ..EyeDef::new(name, stand()) }
}

const ZERO: Point2 = Point2::ORIGIN;

fn line(on: &str, id: &str) -> Edit {
    let to = [Span::Line { to: Point2::new(5000.0, 0.0) }];
    let body = Body::Path(Path::new(path::Path::new(ZERO, &to, Tol::RESOLUTION).unwrap(), 1.0));
    Edit::Add { sheet: sid(on), id: iid(id), pen: Pen::default(), layer: None, body }
}

/// A plan and a sheet of paper, each with a line, and two kept views.
fn rig() -> Rig {
    let mut r = Rig(Book::new("Walks"), History::default(), 0);
    let sheet = |id: &str, anchor| Edit::AddSheet { id: sid(id), name: id.into(), kind: SheetKind::Paper, anchor };
    let plan = Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::new(0.0, 0.0, 3000.0)) };
    r.commit(vec![sheet("plan", plan), sheet("page", Anchor::PAGE), line("plan", "way"), line("page", "way")]).unwrap();
    let view = |id: &str| Edit::AddEye { id: eid(id), def: EyeDef::new(id, stand()) };
    r.commit(vec![view("a"), view("b")]).unwrap();
    r
}

#[test]
fn a_walk_is_kept_in_the_file_and_only_what_is_unusual_of_it() {
    let mut r = rig();
    assert!(!r.0.to_json().contains("walk"), "a view that stands still keeps its bytes");
    let by = Rail::Line { on: sid("plan"), line: iid("way"), eye: 1200.0, back: true };
    let all = [
        ("In", Walk::along(sid("plan"), iid("way")), r#""walk":{"on":"plan","line":"way"}"#),
        ("Back", Walk { by, pace: 2.0 }, r#""walk":{"on":"plan","line":"way","eye":1200.0,"back":true,"pace":2.0}"#),
        ("Round", Walk::through(vec![eid("a"), eid("b"), eid("a")]), r#""walk":{"through":["a","b","a"]}"#),
    ];
    for (name, walk, said) in all {
        r.commit(vec![Edit::AddEye { id: eid(name), def: goes(name, walk) }]).unwrap();
        let text = r.0.to_json();
        assert!(text.contains(said), "{said} in {text}");
        assert_eq!(Book::from_json(&text).unwrap(), r.0);
    }
    // Its line goes to the 3D side, on its plane, and no other.
    let least = r.0.of_parts();
    let (_, at) = least.walked(&sid("plan"), &iid("way")).unwrap();
    assert_eq!(at(Point2::new(5000.0, 0.0)), Point3::new(5000.0, 0.0, 3000.0));
    assert_eq!(least.sheets.len(), 1);
}

/// A line that was moved up is walked up there (2.43), on the 3D side too, which gets the line alone.
#[test]
fn a_walk_goes_as_high_as_its_line_lies() {
    let mut r = rig();
    let from = |r: &Rig, on: &str| [&r.0, &r.0.of_parts()].map(|b| b.walked(&sid(on), &iid("way")).unwrap().1(ZERO));
    let walk = |on: &str| Edit::AddEye { id: eid(on), def: goes(on, Walk::along(sid(on), iid("way"))) };
    r.commit(vec![walk("plan"), Edit::Lift { sheet: sid("plan"), id: iid("way"), high: Some(500.0) }]).unwrap();
    assert_eq!(from(&r, "plan"), [Point3::new(0.0, 0.0, 3500.0); 2], "over the plane of its drawing");

    // A view that every project has stands before the solids, and heights on it are measured from 0,0,0.
    let frame = Frame::Plane {
        origin: Point3::new(0.0, -1500.0, 0.0),
        u: Vec3::new(1.0, 0.0, 0.0),
        v: Vec3::new(0.0, 0.0, 1.0),
    };
    let anchor = Anchor::View { view: "front".into(), frame };
    let front = Edit::AddSheet { id: sid("front"), name: "front".into(), kind: SheetKind::Paper, anchor };
    r.commit(vec![front, Edit::StandView { sheet: sid("front"), side: Side::Front }]).unwrap();
    r.commit(vec![line("front", "way"), walk("front")]).unwrap();
    assert_eq!(from(&r, "front"), [Point3::ORIGIN; 2]);
    // One that says no height keeps the view where it is; the other still lies where it did.
    r.commit(vec![line("front", "old"), Edit::Lift { sheet: sid("front"), id: iid("old"), high: None }]).unwrap();
    assert_eq!(from(&r, "front"), [Point3::ORIGIN; 2]);
    r.commit(vec![Edit::Lift { sheet: sid("front"), id: iid("way"), high: None }]).unwrap();
    assert_eq!(from(&r, "front"), [Point3::new(0.0, -1500.0, 0.0); 2]);
}

#[test]
fn a_walk_goes_along_what_is_there_and_outlives_it() {
    let mut r = rig();
    let along = |on: &str, line: &str| Walk::along(sid(on), iid(line));
    assert_eq!(r.refused(along("plan", "gone")), "no item `gone`");
    assert_eq!(r.refused(along("none", "way")), "no sheet `none`");
    assert!(r.refused(along("page", "way")).contains("on a plan or another plane"));
    assert!(r.refused(Walk::through(vec![eid("a")])).contains("2 to 200"));
    assert_eq!(r.refused(Walk::through(vec![eid("a"), eid("x")])), "no kept view `x`");
    assert!(r.refused(Walk { pace: 0.0, ..along("plan", "way") }).contains("0.05 to 100"));
    let low = Rail::Line { on: sid("plan"), line: iid("way"), eye: f64::NAN, back: false };
    assert!(r.refused(Walk { by: low, pace: 1.0 }).contains("0 or more"));
    let flat = EyeDef { stand: Stand { perspective: false, ..stand() }, ..goes("No", along("plan", "way")) };
    let flat = r.commit(vec![Edit::AddEye { id: eid("no"), def: flat }]).unwrap_err();
    assert!(flat.to_string().contains("in perspective"));

    r.commit(vec![Edit::AddEye { id: eid("in"), def: goes("In", along("plan", "way")) }]).unwrap();
    assert!(r.refused(Walk::through(vec![eid("a"), eid("in")])).contains("not through a walk"));
    // Line and views can go; the walk is still there, and can be called otherwise.
    r.commit(vec![Edit::AddEye { id: eid("two"), def: goes("Two", Walk::through(vec![eid("a"), eid("b")])) }]).unwrap();
    r.commit(vec![Edit::Delete { sheet: sid("plan"), id: iid("way") }, Edit::DeleteEye { id: eid("b") }]).unwrap();
    assert!(r.0.walked(&sid("plan"), &iid("way")).is_none());
    r.commit(vec![Edit::SetEye { id: eid("in"), def: goes("Out", along("plan", "way")) }]).unwrap();
    r.commit(vec![Edit::SetEye { id: eid("two"), def: goes("Three", Walk::through(vec![eid("b"), eid("a")])) }])
        .unwrap();
    assert_eq!(Book::from_json(&r.0.to_json()).unwrap(), r.0);
}
