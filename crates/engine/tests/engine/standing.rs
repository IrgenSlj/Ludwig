//! The views that every project has (V395): seen from four sides, and cut through the middle. They stand by the solids that
//! are seen, whatever is drawn on them, until someone puts them elsewhere.

use crate::linked::{Rig, add, iid, p, pid, rectangle, sid};
use ludwig_book::Point3;
use ludwig_book::about::About;
use ludwig_book::edit::{Edit, History, Stamp, Views, commit, follower};
use ludwig_book::frame::Frame;
use ludwig_book::gone;
use ludwig_book::layer::{LayerDef, LayerId};
use ludwig_book::model::{Anchor, Body, Book, Definition, How, Path, Pen};
use ludwig_book::off::LeftOut;
use ludwig_book::placed::Seen;
use ludwig_book::section::{self, Asked, Shows, Side};
use ludwig_engine::solids::Solids;
use ludwig_kernel::SolidKernel;

fn block(name: &str, layer: Option<LayerId>) -> Edit {
    let def = Definition {
        name: name.into(),
        of: sid("plan"),
        outline: iid(name),
        holes: vec![],
        how: How::Depth(2500.0),
        places: vec![Frame::plan(Point3::ORIGIN)].into(),
        with: vec![],
        finish: Default::default(),
        halves: vec![],
        about: About { layer, ..Default::default() },
    };
    Edit::AddPart { id: pid(name), def }
}

fn stand(id: &str, seen: Seen, side: Side) -> [Edit; 2] {
    let frame = side.plane(seen, [Point3::ORIGIN; 2]);
    let view = Edit::AddView { id: sid(id), name: id.into(), frame, shows: Shows::new(seen) };
    [view, Edit::StandView { sheet: sid(id), side }]
}

fn drawn(on: &str, id: &str) -> Edit {
    let body = Body::Path(Path::new(rectangle(p(0.0, 0.0), p(100.0, 100.0)), 1.0));
    Edit::Add { sheet: sid(on), id: iid(id), pen: Pen::default(), layer: None, body }
}

/// It has no height, as in a file from before there were any.
fn before(on: &str, id: &str) -> Edit {
    Edit::Lift { sheet: sid(on), id: iid(id), high: None }
}

/// A house of 4 by 3 m, and a shed 10 m to the right of its left wall and 6 m behind the front, 1 m square, on a layer of its own.
fn rig() -> Rig {
    let mut r = Rig::new();
    let shed = LayerId("shed".into());
    r.edit(vec![
        Edit::DeletePart { id: pid("frame") },
        Edit::AddLayer { id: shed.clone(), def: LayerDef::new("Shed".into()) },
        add("house", rectangle(p(0.0, 0.0), p(4000.0, 3000.0))),
        add("shed", rectangle(p(10000.0, 6000.0), p(11000.0, 7000.0))),
    ]);
    r.edit(vec![block("house", None), block("shed", Some(shed))]);
    for (seen, kind) in [(Seen::Elevation, "to"), (Seen::Section, "through")] {
        let sides = [Side::Front, Side::Right, Side::Back, Side::Left];
        for side in sides.into_iter().take(if seen == Seen::Section { 2 } else { 4 }) {
            r.edit(stand(&format!("{kind} {side:?}"), seen, side).into());
        }
    }
    r.recut();
    r
}

fn origin(r: &Rig, id: &str) -> [f64; 3] {
    let Anchor::View { frame: Frame::Plane { origin, .. }, .. } = r.book.sheet(&sid(id)).unwrap().head.anchor else {
        panic!("{id} is no plane")
    };
    [origin.x, origin.y, origin.z]
}

fn hide(hidden: bool) -> Edit {
    Edit::SetLayer { id: LayerId("shed".into()), def: LayerDef { hidden, ..LayerDef::new("Shed".into()) } }
}

/// How many lines an engine made on it, cut and seen.
fn made(r: &Rig, id: &str) -> [usize; 2] {
    let of = |kind: &str| r.book.sheet(&sid(id)).unwrap().live().filter(|i| i.meta.id.starts_with(kind)).count();
    [of("cut/"), of("seen/")]
}

#[test]
fn a_standing_view_goes_with_what_is_seen_of_the_solids() {
    let mut r = rig();
    assert_eq!(origin(&r, "to Front"), [0.0, -1000.0, 0.0]);
    assert_eq!(origin(&r, "to Back"), [0.0, 8000.0, 0.0]);
    assert_eq!(origin(&r, "to Left"), [-1000.0, 0.0, 0.0]);
    assert_eq!(origin(&r, "to Right"), [12000.0, 0.0, 0.0]);
    // Two cuts through the middle.
    assert_eq!(origin(&r, "through Front"), [0.0, 3500.0, 0.0]);
    assert_eq!(origin(&r, "through Right"), [5500.0, 0.0, 0.0]);
    assert_eq!(made(&r, "through Front")[0], 0, "between the house and the shed");
    assert!(made(&r, "to Front")[1] > 0 && made(&r, "to Front")[0] == 0);

    r.edit(vec![hide(true)]);
    assert!(r.recut());
    assert_eq!(origin(&r, "to Right"), [5000.0, 0.0, 0.0]);
    assert_eq!(origin(&r, "through Front"), [0.0, 1500.0, 0.0]);
    assert_eq!(made(&r, "through Front")[0], 1, "through the house");
    assert!(!r.recut(), "and then it is still");
}

#[test]
fn a_standing_view_that_was_drawn_on_before_there_were_heights_stays_where_it_is() {
    let mut r = rig();
    r.edit(vec![drawn("through Front", "note"), before("through Front", "note"), drawn("through Right", "note")]);
    r.edit(vec![hide(true)]);
    r.recut();
    assert_eq!(origin(&r, "through Front"), [0.0, 3500.0, 0.0], "drawn on");
    assert_eq!(origin(&r, "to Back"), [0.0, 4000.0, 0.0], "the others go on");
    assert_eq!(origin(&r, "through Right"), [2000.0, 0.0, 0.0], "drawn on or not");

    r.edit(vec![Edit::Delete { sheet: sid("through Front"), id: iid("note") }]);
    r.recut();
    assert_eq!(origin(&r, "through Front"), [0.0, 1500.0, 0.0], "bare again, it goes with them");
}

/// How high the seen lines of a solid lie over the zero of a view, each height once, and whether each line has one.
fn heights(r: &Rig, id: &str, of: &str) -> (Vec<f64>, bool) {
    let sheet = r.book.sheet(&sid(id)).unwrap();
    let lines = sheet.live().filter(|i| i.meta.id.starts_with(&format!("seen/{of}/")));
    let all: Vec<_> = lines.map(|i| section::height(sheet, i)).collect();
    let mut said: Vec<f64> = all.iter().flatten().copied().collect();
    ludwig_math::sorted::sort_by(&mut said, f64::total_cmp);
    said.dedup();
    (said, all.iter().all(Option::is_some))
}

/// From the front the house is at 0 and the shed 6 m behind it, wherever the view stands to see them all.
#[test]
fn a_line_of_a_view_lies_as_deep_as_what_it_is_of() {
    let mut r = rig();
    assert_eq!(heights(&r, "to Front", "house"), (vec![0.0], true));
    assert_eq!(heights(&r, "to Front", "shed"), (vec![-6000.0], true));
    assert_eq!(heights(&r, "to Back", "shed"), (vec![7000.0], true));
    assert_eq!(heights(&r, "to Left", "house"), (vec![0.0], true));
    assert_eq!(heights(&r, "to Right", "house"), (vec![4000.0], true));
    r.edit(vec![hide(true)]);
    assert!(r.recut());
    assert_eq!(heights(&r, "to Right", "house"), (vec![4000.0], true), "the view came nearer, the house did not");

    let right = r.book.sheet(&sid("to Right")).unwrap();
    let line = right.live().find(|i| section::is_cut(right, i)).unwrap().meta.id.clone();
    let lift = Edit::Lift { sheet: sid("to Right"), id: iid(&line), high: Some(1.0) };
    assert!(r.refused(lift).contains("follows its parts"));
}

#[test]
fn what_the_page_sends_the_engine_says_that_a_view_stays() {
    let mut r = rig();
    let side = |r: &Rig| r.book.of_parts().sheet(&sid("through Front")).unwrap().head.stands;
    assert_eq!(side(&r), Some(Side::Front));
    r.edit(vec![drawn("through Front", "note")]);
    assert_eq!(side(&r), Some(Side::Front));
    r.edit(vec![before("through Front", "note")]);
    assert_eq!(side(&r), None);
}

/// The boxes of a solid's own lines on a view, the least and the greatest x and y.
fn box_of(r: &Rig, id: &str, of: &str) -> [f64; 4] {
    let sheet = r.book.sheet(&sid(id)).unwrap();
    let mut all = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for item in sheet.live().filter(|i| i.meta.id.starts_with(&format!("seen/{of}/"))) {
        let Body::Path(path) = &item.body else { panic!("{item:?}") };
        for at in std::iter::once(path.path.start()).chain(path.path.spans().map(|s| s.to())) {
            all = [all[0].min(at.x), all[1].min(at.y), all[2].max(at.x), all[3].max(at.y)];
        }
    }
    all
}

/// Top sees all solids from above, however high they are and whatever lies over it, and its drawing stays on the ground: so what is drawn
/// there lies at 0, and a height is the model's own.
#[test]
fn top_looks_down_on_all_solids_and_its_drawing_stays_on_the_ground() {
    let mut r = rig();
    let frame = Side::Top.first(Seen::Plan);
    assert_eq!(frame, Frame::plan(Point3::ORIGIN));
    let top = Edit::AddView { id: sid("top"), name: "Top".into(), frame, shows: Shows::new(Seen::Plan) };
    r.edit(vec![top, Edit::StandView { sheet: sid("top"), side: Side::Top }]);
    assert!(r.recut());
    assert_eq!(made(&r, "top"), [0, 8], "two boxes from above, nothing of them is cut");
    assert_eq!(heights(&r, "top", "house"), (vec![2500.0], true), "its upper side");
    assert_eq!(box_of(&r, "top", "house"), [0.0, 0.0, 4000.0, 3000.0]);

    // Raised by 900, and one that hangs under the ground.
    let mut def = r.book.part(&pid("house")).unwrap().def.clone();
    def.places = vec![Frame::plan(Point3::new(0.0, 0.0, 900.0))].into();
    let mut low = r.book.part(&pid("shed")).unwrap().def.clone();
    low.places = vec![Frame::plan(Point3::new(0.0, 0.0, -9000.0))].into();
    r.edit(vec![Edit::SetPart { id: pid("house"), def }, Edit::SetPart { id: pid("shed"), def: low }]);
    assert!(r.recut());
    assert_eq!(heights(&r, "top", "house"), (vec![3400.0], true));
    assert_eq!(heights(&r, "top", "shed"), (vec![-6500.0], true));
    assert_eq!(origin(&r, "top"), [0.0; 3]);

    r.edit(vec![drawn("top", "note"), before("top", "note")]);
    assert!(!r.recut(), "what is drawn there holds nothing up");
    assert_eq!(made(&r, "top"), [0, 8]);
    assert_eq!(r.book.of_parts().sheet(&sid("top")).unwrap().head.stands, Some(Side::Top));
}

/// On Top a solid is there by its own lines, and the outline it was made from is neither seen nor picked, as in 3D. Without those lines
/// it is all there is of the solid, and stays in sight.
#[test]
fn on_top_a_solid_stands_for_its_outline() {
    let mut r = rig();
    let frame = Side::Top.first(Seen::Plan);
    let top = Edit::AddView { id: sid("top"), name: "Top".into(), frame, shows: Shows::new(Seen::Plan) };
    r.edit(vec![
        top,
        Edit::StandView { sheet: sid("top"), side: Side::Top },
        drawn("top", "outline"),
        drawn("top", "line"),
    ]);
    let Edit::AddPart { def, .. } = block("post", None) else { unreachable!() };
    let def = Definition { of: sid("top"), outline: iid("outline"), ..def };
    let stood = |r: &Rig, id: &str| {
        let item = r.book.sheet(&sid("top")).unwrap().item(&iid(id)).unwrap();
        assert!([r.book.hides(LeftOut::default(), item), r.book.passes(LeftOut::default(), item)] == [item.stood; 2]);
        item.stood
    };
    r.edit(vec![Edit::AddPart { id: pid("post"), def: def.clone() }]);
    assert!(!stood(&r, "outline"), "no engine has drawn it yet");
    assert!(r.recut());
    assert!(stood(&r, "outline") && !stood(&r, "line"));
    assert!(r.book.to_json().contains("outline") && !r.book.to_json().contains("stood"));
    assert_eq!(Book::from_json(&r.book.to_json()).unwrap(), r.book);

    // Out of sight by its layer it is gone whole, and back again with it.
    let on = |layer: Option<LayerId>| {
        let about = About { layer, ..Default::default() };
        Edit::SetPart { id: pid("post"), def: Definition { about, ..def.clone() } }
    };
    r.edit(vec![on(Some(LayerId("shed".into()))), hide(true)]);
    r.recut();
    assert!(stood(&r, "outline"));
    r.edit(vec![on(None)]);
    r.recut();
    assert!(stood(&r, "outline"));
    // The line is the person's again when the solid goes alone.
    r.edit(vec![Edit::DeletePart { id: pid("post") }]);
    assert!(!stood(&r, "outline"));
}

/// A section or an elevation that a person made is theirs: it stays where it was put, and can be moved and deleted.
#[test]
fn a_view_of_ones_own_stays_where_it_is_put() {
    let mut r = rig();
    let [own, _] = stand("own", Seen::Section, Side::Left);
    r.edit(vec![own, hide(true)]);
    r.recut();
    assert_eq!(origin(&r, "own"), [0.0, 0.0, 0.0], "the others went with the solids");
    let elsewhere = Side::Left.plane(Seen::Section, [Point3::new(500.0, 0.0, 0.0); 2]);
    r.edit(vec![Edit::PlaceSheet { sheet: sid("own"), frame: elsewhere }]);
    r.recut();
    assert_eq!(origin(&r, "own"), [500.0, 0.0, 0.0]);
    assert!(gone::drawing(&r.book, &sid("own")).is_ok());
    assert!(
        r.refused(Edit::PlaceSheet { sheet: sid("through Right"), frame: elsewhere }).contains("every project has")
    );
}

/// A window asks for the drawings one by one as they are opened, a program for all of them at each change: the book is the same in the end.
#[test]
fn views_that_are_cut_one_by_one_are_those_that_are_cut_at_once() {
    let solids = || {
        let mut solids = Solids::new(Box::new(SolidKernel::default()));
        follower(move |book: &Book, asked: Option<&Asked>| {
            solids.follow(book);
            Some(solids.built(book, asked))
        })
    };
    let r = rig();
    let ids: Vec<_> = section::views(&r.book).map(|(sheet, ..)| sheet.id()).collect();
    let mut books = [r.book.clone(), r.book];
    let mut hosts = [solids(), solids()];
    let mut history = History::default();
    for (n, hidden) in [(1, true), (2, false)] {
        let at = |nonce: u32| Stamp { nonce: 100 * n + nonce, at_ms: 0 };
        for book in &mut books {
            commit(book, &mut history, vec![hide(hidden)], at(0)).unwrap();
        }
        let [all, some] = &mut books;
        assert!(hosts[0].follow(all, None, Views::All, at(1)).solids, "they stand elsewhere");
        let first = hosts[1].follow(some, None, Views::These(&ids[1..2], None), at(1));
        assert!(first.solids && !first.more);
        let stand = |book: &Book| -> Vec<Anchor> { book.sheets.iter().map(|s| s.head.anchor.clone()).collect() };
        assert_eq!(stand(some), stand(all), "each stands where it does, cut or not");
        let mut goes = 1;
        while hosts[1].follow(some, None, Views::These(&ids, Some(1)), at(2)).more {
            goes += 1;
            assert!(goes < 500, "each go brings them further");
        }
        assert!(goes >= ids.len() - 1, "{goes}: no more than one is done in a go of so little work");
        let drawn = |book: &Book| -> Vec<(String, Body)> {
            book.sheets.iter().flat_map(|s| s.live()).map(|i| (i.meta.id.clone(), i.body.clone())).collect()
        };
        assert_eq!(drawn(some), drawn(all));
    }
}
