//! Stretch and Align (F2): the corners in a window go, their walls follow; two points onto two others.

use crate::pieces::{call, dimension, paths, rig};
use crate::rig::p;
use ludwig_book::Point2;
use ludwig_book::model::Body;
use ludwig_plane::path::Path;

fn corners(path: &Path) -> Vec<Point2> {
    path.curves().iter().map(|c| c.ends().unwrap().0).collect()
}

#[test]
fn a_room_grows_by_its_end_wall_and_its_dimension_reads_the_new_length() {
    let mut r = rig();
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[100,60]]}"#).unwrap();
    call(&mut r, "circle", r#"{"center":[90,30],"radius":5}"#).unwrap();
    call(&mut r, "circle", r#"{"center":[50,30],"radius":5}"#).unwrap();
    call(&mut r, "text", r#"{"text":"Bay","height":2.5,"start":[82,45]}"#).unwrap();
    let id = paths(&r)[0].0.clone();
    let end = |t: u8| format!(r#"{{"on":"end","curve":{{"item":"{id}"}},"t":{t}}}"#);
    call(&mut r, "dimension", &format!(r#"{{"a":{},"b":{},"line":[50,-20]}}"#, end(0), end(1))).unwrap();
    let note = |r: &crate::rig::Rig| {
        let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
        sheet.live().find(|i| matches!(i.body, Body::Note(_))).unwrap().place.t
    };
    let was = note(&r);
    call(&mut r, "stretch", r#"{"corners":[[110,-10],[80,70]],"base":[0,0],"target":[20,0]}"#).unwrap();
    let all = paths(&r);
    assert_eq!(corners(&all[0].1), [p(0.0, 0.0), p(120.0, 0.0), p(120.0, 60.0), p(0.0, 60.0)]);
    let centre = |i: usize| all[i].1.circle().unwrap().center();
    assert_eq!((centre(1), centre(2)), (p(110.0, 30.0), p(50.0, 30.0)), "what lies in the window moves");
    assert_eq!((note(&r) - was).x, 20.0);
    let d = dimension(&r);
    assert_eq!((d.a, d.b, d.unresolved), (p(0.0, 0.0), p(120.0, 0.0), false));
    let why = call(&mut r, "stretch", r#"{"corners":[[30,10],[35,20]],"base":[0,0],"target":[20,0]}"#).unwrap_err();
    assert!(why.contains("no corner and no end"), "{why}");
}

#[test]
fn by_hand_a_window_is_dragged_and_then_two_points_picked() {
    let mut r = rig();
    call(&mut r, "polyline", r#"{"refs":[[0,0],[100,0],[100,60]]}"#).unwrap();
    // An end to go to: a pick away from any lies on a pixel.
    call(&mut r, "line", r#"{"refs":[[150,0],[150,-40]]}"#).unwrap();
    r.cmd(r#"{"do":"pick","tool":"stretch"}"#);
    r.drag(p(110.0, 70.0), p(90.0, -10.0));
    assert_eq!(r.pad.chrome().status.choice, Some([2, 4]));
    r.pick(p(100.0, 0.0));
    r.pick(p(150.0, 0.0));
    assert_eq!(corners(&paths(&r)[0].1), [p(0.0, 0.0), p(150.0, 0.0)]);
    assert_eq!(paths(&r)[0].1.end(), p(150.0, 60.0));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(paths(&r)[0].1.end(), p(100.0, 60.0), "one step");
}

#[test]
fn two_points_go_onto_two_others_turned_and_when_asked_to_size() {
    let mut r = rig();
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[40,20]]}"#).unwrap();
    let id = paths(&r)[0].0.clone();
    let align =
        |fit: bool| format!(r#"{{"items":["{id}"],"points":[[0,0],[40,0]],"onto":[[100,100],[100,180]],"fit":{fit}}}"#);
    call(&mut r, "align", &align(false)).unwrap();
    assert_eq!(corners(&paths(&r)[0].1), [p(100.0, 100.0), p(100.0, 140.0), p(80.0, 140.0), p(80.0, 100.0)]);
    r.cmd(r#"{"do":"undo"}"#);
    call(&mut r, "align", &align(true)).unwrap();
    assert_eq!(corners(&paths(&r)[0].1), [p(100.0, 100.0), p(100.0, 180.0), p(60.0, 180.0), p(60.0, 100.0)]);
    r.cmd(r#"{"do":"undo"}"#);
    let same = align(false).replace("[100,180]", "[100,100]");
    assert!(call(&mut r, "align", &same).unwrap_err().contains("two distinct points"));
    call(&mut r, "line", r#"{"refs":[[100,100],[100,150]]}"#).unwrap();
    // By hand, on what is selected: from, onto, from, onto.
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.drag(p(-10.0, -10.0), p(50.0, 30.0));
    r.cmd(r#"{"do":"run","id":"align"}"#);
    for at in [p(0.0, 0.0), p(100.0, 100.0), p(40.0, 0.0), p(100.0, 150.0)] {
        r.pick(at);
    }
    let made = corners(&paths(&r)[0].1);
    assert!(made[1].distance(p(100.0, 140.0)) < 1e-9, "{made:?}");
}
