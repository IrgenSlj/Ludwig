//! Walks (4.5): a kept view that goes along a drawn line or through other views, in the file, checked and carried to the 3D side.

use ludwig_book::Point2;
use ludwig_book::Point3;
use ludwig_book::edit::{Edit, EditError, History, Stamp, commit};
use ludwig_book::eye::{EyeDef, EyeId, Stand};
use ludwig_book::frame::Frame;
use ludwig_book::model::{Anchor, Body, Book, ItemId, Path, Pen, SheetId, SheetKind};
use ludwig_book::walk::{Rail, Walk};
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

/// A plan and a sheet of paper, each with a line, and two kept views.
fn rig() -> Rig {
    let mut r = Rig(Book::new("Walks"), History::default(), 0);
    let sheet = |id: &str, anchor| Edit::AddSheet { id: sid(id), name: id.into(), kind: SheetKind::Paper, anchor };
    let line = |on: &str| {
        let to = [Span::Line { to: Point2::new(5000.0, 0.0) }];
        let line = path::Path::new(Point2::ORIGIN, &to, Tol::RESOLUTION).unwrap();
        Edit::Add {
            sheet: sid(on),
            id: iid("way"),
            pen: Pen::default(),
            layer: None,
            body: Body::Path(Path::new(line, 1.0)),
        }
    };
    let plan = Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::new(0.0, 0.0, 3000.0)) };
    r.commit(vec![sheet("plan", plan), sheet("page", Anchor::PAGE), line("plan"), line("page")]).unwrap();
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
