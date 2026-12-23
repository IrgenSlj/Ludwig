//! Break, Join and Equal parts (F2): a path cut at a point or without a piece, put together again, and given corners at even
//! parts; what was measured on it stays measured.

use crate::rig::Rig;
use ludwig_book::Point2;
use ludwig_book::json;
use ludwig_book::model::{Anchor, Body, Dimension};
use ludwig_drafting::ENTRIES;
use ludwig_plane::curve::Curve;
use ludwig_plane::path::Path;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::tool::catalogue::Catalogue;

pub fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// An empty page at 1:50.
pub fn rig() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    let mut book = r.pad.book().clone();
    for sheet in &mut book.sheets {
        sheet.head.anchor = Anchor::Page { scale: Some(50.0) };
        sheet.items.clear();
    }
    r.pad.command(Command::Load { book: book.to_json() }).unwrap();
    r
}

pub fn call(r: &mut Rig, id: &str, args: &str) -> Result<(), String> {
    let made = r.pad.call(id, &json::parse(args).unwrap(), vec![]).map_err(|e| e.to_string())?;
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).map(|_| ()).map_err(|e| e.to_string())
}

/// The sheet's paths, each with its id, in their order.
pub fn paths(r: &Rig) -> Vec<(String, Path)> {
    let of = |i: &ludwig_book::model::Item| match &i.body {
        Body::Path(path) => Some((i.meta.id.clone(), path.path.clone())),
        _ => None,
    };
    r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().filter_map(of).collect()
}

pub fn dimension(r: &Rig) -> Dimension {
    let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
    let found = sheet.live().find_map(|i| if let Body::Dimension(d) = &i.body { Some(d.clone()) } else { None });
    found.expect("a dimension")
}

/// A wall from (0, 0) to (100, 0) and, when asked, a dimension from its start to its end.
fn wall(measured: bool) -> (Rig, String) {
    let mut r = rig();
    call(&mut r, "line", r#"{"refs":[[0,0],[100,0]]}"#).unwrap();
    let id = paths(&r)[0].0.clone();
    if measured {
        let end = |t: u8| format!(r#"{{"on":"end","curve":{{"item":"{id}"}},"t":{t}}}"#);
        call(&mut r, "dimension", &format!(r#"{{"a":{},"b":{},"line":[50,-20]}}"#, end(0), end(1))).unwrap();
    }
    (r, id)
}

fn ends(path: &Path) -> (Point2, Point2) {
    (path.start(), path.end())
}

#[test]
fn a_wall_broken_and_joined_again_is_the_wall_it_was_and_its_dimension_holds() {
    let (mut r, id) = wall(true);
    let whole = dimension(&r);
    call(&mut r, "break", &format!(r#"{{"item":"{id}","at":[40,0]}}"#)).unwrap();
    let two = paths(&r);
    assert_eq!(
        two.iter().map(|(_, q)| ends(q)).collect::<Vec<_>>(),
        [(p(0.0, 0.0), p(40.0, 0.0)), (p(40.0, 0.0), p(100.0, 0.0))]
    );
    let d = dimension(&r);
    assert!(d.a == whole.a && d.b == whole.b && !d.unresolved, "{d:?}");
    assert!(
        d.on[0].as_ref().unwrap().curves()[0].item.0 == id && d.on[1].as_ref().unwrap().curves()[0].item.0 == two[1].0
    );
    call(&mut r, "join", &format!(r#"{{"items":["{id}","{}"]}}"#, two[1].0)).unwrap();
    let one = paths(&r);
    assert!(one.len() == 1 && one[0].0 == id && one[0].1.curves().len() == 1, "no corner where it was broken: {one:?}");
    let d = dimension(&r);
    assert!(d.a == whole.a && d.b == whole.b && !d.unresolved, "{d:?}");
    // It follows the wall still.
    call(&mut r, "move", &format!(r#"{{"items":["{id}"],"base":[0,0],"target":[0,30]}}"#)).unwrap();
    let d = dimension(&r);
    assert_eq!((d.a, d.b, d.unresolved), (p(0.0, 30.0), p(100.0, 30.0), false));
}

#[test]
fn a_piece_taken_out_leaves_the_rest_and_a_closed_path_opens_the_shorter_way() {
    let (mut r, id) = wall(false);
    call(&mut r, "break", &format!(r#"{{"item":"{id}","at":[70,0],"to":[40,0]}}"#)).unwrap();
    assert_eq!(
        paths(&r).iter().map(|(_, q)| ends(q)).collect::<Vec<_>>(),
        [(p(0.0, 0.0), p(40.0, 0.0)), (p(70.0, 0.0), p(100.0, 0.0))]
    );
    call(&mut r, "rectangle", r#"{"corners":[[200,0],[300,50]]}"#).unwrap();
    let room = paths(&r)[2].0.clone();
    let why = call(&mut r, "break", &format!(r#"{{"item":"{room}","at":[250,0]}}"#)).unwrap_err();
    assert!(why.contains("two places"), "{why}");
    for (at, to) in [("[220,0]", "[280,0]"), ("[280,0]", "[220,0]")] {
        call(&mut r, "break", &format!(r#"{{"item":"{room}","at":{at},"to":{to}}}"#)).unwrap();
        let open = &paths(&r)[2].1;
        let long: f64 = open.curves().iter().map(Curve::length).sum();
        assert!(!open.closed() && (long - 240.0).abs() < 1e-9, "{long}");
        r.cmd(r#"{"do":"undo"}"#);
    }
    call(&mut r, "circle", r#"{"center":[0,200],"radius":10}"#).unwrap();
    let ring = paths(&r)[3].0.clone();
    call(&mut r, "break", &format!(r#"{{"item":"{ring}","at":[0,210],"to":[10,200]}}"#)).unwrap();
    let open = &paths(&r)[3].1;
    assert!((open.curves()[0].length() - 15.0 * std::f64::consts::PI).abs() < 1e-9, "three quarters are left");
    for (at, said) in [("[100,40]", "on the path"), ("[0,0]", "between the ends")] {
        let why = call(&mut r, "break", &format!(r#"{{"item":"{id}","at":{at}}}"#)).unwrap_err();
        assert!(why.contains(said), "{why}");
    }
}

#[test]
fn an_ellipse_opened_and_broken_is_joined_to_one_curve() {
    let mut r = rig();
    call(&mut r, "ellipse", r#"{"center":[0,0],"axis_ends":[[50,0]],"half_width":30}"#).unwrap();
    let id = paths(&r)[0].0.clone();
    // The shorter way goes: from the right end to the top.
    call(&mut r, "break", &format!(r#"{{"item":"{id}","at":[50,0],"to":[0,30]}}"#)).unwrap();
    let open = paths(&r)[0].1.clone();
    call(&mut r, "break", &format!(r#"{{"item":"{id}","at":[0,-30]}}"#)).unwrap();
    let two = paths(&r);
    assert_eq!(two.len(), 2);
    call(&mut r, "join", &format!(r#"{{"items":["{id}","{}"]}}"#, two[1].0)).unwrap();
    let one = paths(&r);
    let long = |q: &Path| q.curves().iter().map(Curve::length).sum::<f64>();
    assert!(one.len() == 1 && (long(&one[0].1) - long(&open)).abs() < 1e-6, "{one:?}");
    assert_eq!(one[0].1.curves().len(), open.curves().len(), "no corner where it was broken");
}

#[test]
fn lines_drawn_any_way_round_join_to_one_outline() {
    let mut r = rig();
    for refs in ["[[0,0],[100,0]]", "[[100,50],[100,0]]", "[[0,50],[0,0]]", "[[100,50],[0,50]]"] {
        call(&mut r, "line", &format!(r#"{{"refs":{refs}}}"#)).unwrap();
    }
    let ids: Vec<String> = paths(&r).into_iter().map(|(id, _)| id).collect();
    // What is measured on a line that is run backwards stays on its own end.
    let end = |t: u8| format!(r#"{{"on":"end","curve":{{"item":"{}"}},"t":{t}}}"#, ids[1]);
    call(&mut r, "dimension", &format!(r#"{{"a":{},"b":{},"line":[120,25]}}"#, end(0), end(1))).unwrap();
    let named = |ids: &[String]| ids.iter().map(|i| format!("\"{i}\"")).collect::<Vec<_>>().join(",");
    call(&mut r, "join", &format!(r#"{{"items":[{}]}}"#, named(&ids))).unwrap();
    let all = paths(&r);
    assert!(all.len() == 1 && all[0].0 == ids[0] && all[0].1.closed() && all[0].1.curves().len() == 4, "{all:?}");
    let d = dimension(&r);
    assert_eq!((d.a, d.b, d.unresolved), (p(100.0, 50.0), p(100.0, 0.0), false));
    // Undone, they are four lines again.
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(paths(&r).len(), 4);
    call(&mut r, "line", r#"{"refs":[[100,0],[200,0]]}"#).unwrap();
    call(&mut r, "line", r#"{"refs":[[500,0],[600,0]]}"#).unwrap();
    let more: Vec<String> = paths(&r).into_iter().map(|(id, _)| id).collect();
    for (items, said) in [
        (&more[..5], "more than two"),
        (&[more[0].clone(), more[5].clone()][..], "do not meet"),
        (&more[..1], "two lines"),
    ] {
        let why = call(&mut r, "join", &format!(r#"{{"items":[{}]}}"#, named(items))).unwrap_err();
        assert!(why.contains(said), "{why}");
    }
}

#[test]
fn even_parts_put_corners_on_the_path_and_nothing_moves() {
    let (mut r, id) = wall(true);
    let whole = dimension(&r);
    call(&mut r, "equal_parts", &format!(r#"{{"item":"{id}","count":4}}"#)).unwrap();
    let made = paths(&r);
    let corners: Vec<Point2> = made[0].1.curves().iter().map(|c| c.ends().unwrap().1).collect();
    assert_eq!(corners, [p(25.0, 0.0), p(50.0, 0.0), p(75.0, 0.0), p(100.0, 0.0)]);
    let d = dimension(&r);
    assert!(made.len() == 1 && d.a == whole.a && d.b == whole.b && !d.unresolved, "{d:?}");
    for count in ["1", "1001"] {
        let why = call(&mut r, "equal_parts", &format!(r#"{{"item":"{id}","count":{count}}}"#)).unwrap_err();
        assert!(why.contains("2 to 1000"), "{why}");
    }
}

#[test]
fn by_hand_a_path_is_picked_then_broken_where_another_crosses_it() {
    let mut r = rig();
    call(&mut r, "line", r#"{"refs":[[0,20],[100,20]]}"#).unwrap();
    call(&mut r, "construction_line", r#"{"from":[40,0],"degrees":90}"#).unwrap();
    r.cmd(r#"{"do":"pick","tool":"break"}"#);
    r.pick(p(80.0, 20.0));
    assert_eq!(r.pad.chrome().status.selected, 1);
    r.ev(Phase::Move, r.pad.viewport().to_screen(p(40.5, 20.4)));
    assert!(!r.pad.take_scene().draft.unwrap().parts.is_empty(), "seen before it is made");
    r.pick(p(40.5, 20.4));
    let two = paths(&r);
    assert!(two.len() == 2 && two[0].1.end().distance(p(40.0, 20.0)) < 1e-9, "{two:?}");
    // Tab: a piece between two picks.
    r.cmd(r#"{"do":"cycle"}"#);
    for at in [p(90.0, 20.0), p(60.0, 20.0), p(80.0, 20.0)] {
        r.pick(at);
    }
    assert_eq!(paths(&r).len(), 3);
    // Joined from the selection, and Select is in hand again.
    let mut r = rig();
    call(&mut r, "polyline", r#"{"refs":[[20,20],[60,20],[60,60]]}"#).unwrap();
    call(&mut r, "line", r#"{"refs":[[60,60],[20,60]]}"#).unwrap();
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.drag(p(70.0, 70.0), p(10.0, 10.0));
    assert_eq!(r.pad.chrome().status.selected, 2);
    r.cmd(r#"{"do":"run","id":"join"}"#);
    let one = paths(&r);
    assert!(one.len() == 1 && one[0].1.curves().len() == 3, "{one:?}");
    assert_eq!((r.pad.chrome().tool, r.pad.chrome().status.selected), ("select", 1));
}
