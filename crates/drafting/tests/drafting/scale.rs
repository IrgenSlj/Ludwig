//! Lines scaled along one axis of their figure (1.3a, T11): by hand, a way at a Tab, and by a call with a number for each axis.

use crate::rig::Rig;
use crate::rig::framed::{commit, sid};
use crate::rig::line::{answer, ludwig, talk, typed};
use ludwig_book::Point2;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::{Anchor, Body, Item, SheetKind};
use ludwig_ops::modes::Mode;
use ludwig_plane::curve::Curve;
use ludwig_sketchbook::pad::Request;
use ludwig_sketchbook::tool::talk::Val;

fn propose(r: &mut Rig, row: &str, args: &str) -> Result<(), String> {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    r.pad.propose(ask).map(|_| ()).map_err(|e| e.to_string())
}

/// Calls a row and gives the newest item.
fn call(r: &mut Rig, row: &str, args: &str) -> Item {
    propose(r, row, args).unwrap_or_else(|why| panic!("{row} {args}: {why}"));
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    items(r).pop().unwrap()
}

fn items(r: &Rig) -> Vec<Item> {
    r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().cloned().collect()
}

fn item(r: &Rig, id: &str) -> Item {
    items(r).into_iter().find(|i| i.meta.id == id).unwrap()
}

/// The start of each curve of a path, and whether that is a piece of an ellipse.
fn curves(item: &Item) -> Vec<([f64; 2], bool)> {
    let Body::Path(p) = &item.body else { panic!("a path") };
    let tidy = |n: f64| (n * 1e6).round() / 1e6 + 0.0;
    let start = |c: &Curve| item.place.apply(c.at(0.0));
    p.path.curves().iter().map(|c| ([tidy(start(c).x), tidy(start(c).y)], matches!(c, Curve::Free(_)))).collect()
}

/// A round of 100 about 300, 200, which is selected.
fn round() -> (Rig, String) {
    let mut r = ludwig(Mode::Design);
    let anchor = Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) };
    commit(&mut r, vec![Edit::AddSheet { id: sid("new"), name: "New".into(), kind: SheetKind::Paper, anchor }]);
    r.cmd(r#"{"do":"select","sheet":"new"}"#);
    let id = call(&mut r, "circle", r#"{"center":[300,200],"radius":100}"#).meta.id;
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r.pick(Point2::new(400.0, 200.0));
    assert_eq!(r.pad.chrome().status.selected, 1);
    r.cmd(r#"{"do":"pick","tool":"scale"}"#);
    (r, id)
}

fn way(r: &Rig) -> &'static str {
    let sizes = talk(r).settings.into_iter().find(|s| s.name == "Sizes").unwrap();
    let Val::Way(on, ways) = sizes.value else { panic!("a way") };
    assert_eq!(ways.len(), 3, "a line has no height");
    ways[on]
}

fn tab(r: &mut Rig) {
    r.cmd(r#"{"do":"cycle"}"#);
}

#[test]
fn a_circle_scaled_along_one_axis_is_an_ellipse_by_hand_and_by_call() {
    for (tabs, name, factor, wide, high) in
        [(0, "All ways", "3", 3.0, 3.0), (1, "Along X", "[3,1]", 3.0, 1.0), (2, "Along Y", "[1,3]", 1.0, 3.0)]
    {
        let (mut hand, id) = round();
        (0..tabs).for_each(|_| tab(&mut hand));
        assert_eq!(way(&hand), name);
        typed(&mut hand, "0,0");
        typed(&mut hand, "3");
        let (mut called, same) = round();
        call(&mut called, "scale", &format!(r#"{{"items":["{same}"],"base":[0,0],"factor":{factor}}}"#));
        let made = item(&hand, &id);
        assert_eq!(made.body, item(&called, &same).body, "{name}");
        let round = curves(&made);
        // An ellipse starts at an end of its long axis.
        let first = if high > wide { [300.0, 300.0 * high] } else { [400.0 * wide, 200.0 * high] };
        assert_eq!(round[0], (first, tabs > 0), "{name}: {round:?}");
        assert_eq!(round.len(), 2, "a circle too is told by its halves");
        // Back along the same axis it is a circle again.
        let back = factor.replace('3', "0.3333333333333333");
        call(&mut called, "scale", &format!(r#"{{"items":["{same}"],"base":[0,0],"factor":{back}}}"#));
        let Body::Path(again) = item(&called, &same).body else { panic!("a path") };
        let circle = again.path.circle().unwrap();
        assert!((circle.radius() - 100.0).abs() < 1e-9 && circle.center().distance(Point2::new(300.0, 200.0)) < 1e-9);
        hand.cmd(r#"{"do":"undo"}"#);
        assert_eq!(curves(&item(&hand, &id))[0], ([400.0, 200.0], false));
    }
}

#[test]
fn a_reference_counts_along_the_axis_alone() {
    // From 0,0 a point at 400, 200 goes to 1000, 900: along X that is 2.5 times.
    let (mut r, id) = round();
    tab(&mut r);
    for at in ["0,0", "400,200", "1000,900"] {
        typed(&mut r, at);
    }
    assert_eq!(curves(&item(&r, &id))[0], ([1000.0, 200.0], true), "{}", answer(&r));
    // Its distance typed, and then the one it becomes.
    let (mut r, id) = round();
    tab(&mut r);
    tab(&mut r);
    for at in ["0,0", "r", "50", "100"] {
        typed(&mut r, at);
    }
    assert_eq!(curves(&item(&r, &id))[0], ([300.0, 600.0], true), "{}", answer(&r));
    // A reference that has nothing along the axis is none, and Tab lets go of one.
    let (mut r, id) = round();
    for at in ["0,0", "400,0"] {
        typed(&mut r, at);
    }
    let said = talk(&r).wants;
    tab(&mut r);
    assert_eq!(talk(&r).wants, said, "along X it still counts");
    tab(&mut r);
    assert_ne!(talk(&r).wants, said, "along Y it is asked for again");
    typed(&mut r, "400,200");
    typed(&mut r, "0,300");
    assert_eq!(curves(&item(&r, &id))[0], ([300.0, 450.0], true), "{}", answer(&r));
}

#[test]
fn a_copy_leaves_the_circle_and_what_keeps_its_shape_refuses() {
    let (mut r, id) = round();
    tab(&mut r);
    typed(&mut r, "0,0");
    r.cmd(r#"{"do":"run","id":"close","key":"c"}"#);
    typed(&mut r, "2");
    assert_eq!(curves(&item(&r, &id))[0], ([400.0, 200.0], false));
    assert_eq!(curves(items(&r).last().unwrap())[0], ([800.0, 200.0], true));
    // A line on its side keeps its place to the bit.
    let line = call(&mut r, "line", r#"{"refs":[[0.1,0.7],[0.3,0.9]]}"#);
    let args = format!(r#"{{"items":["{}"],"base":[0.2,0.4],"factor":[7,1]}}"#, line.meta.id);
    call(&mut r, "scale", &args);
    let Body::Path(p) = &item(&r, &line.meta.id).body else { panic!("a path") };
    assert_eq!([p.path.start().y, p.path.end().y], [0.7, 0.9]);
}
