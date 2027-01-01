//! Of a solid that stands in several places, the one picked in 3D goes alone (V215): moved, turned, copied or deleted, by hand
//! and by call. Without a place, all of them go.

use crate::rig::Rig;
use crate::rig::framed::{framed, sid};
use ludwig_book::hit::Shape;
use ludwig_book::json;
use ludwig_book::model::Part;
use ludwig_book::{Point2, Point3};
use ludwig_sketchbook::pad::Request;

pub(crate) fn propose(r: &mut Rig, row: &str, args: &str) -> Result<(), String> {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    r.pad.propose(ask).map(|_| ()).map_err(|e| e.to_string())
}

/// Runs the row and says what it told the person, and whether they are asked as for a deletion.
pub(crate) fn call(r: &mut Rig, row: &str, args: &str) -> (String, bool) {
    propose(r, row, args).unwrap();
    let p = r.pad.proposal().unwrap();
    let (said, deletes, id) = (p.summary(row, "Frame"), p.deletes(), p.id.clone());
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    (said, deletes)
}

pub(crate) fn part<'a>(r: &'a Rig, name: &str) -> &'a Part {
    r.pad.book().parts.iter().find(|p| !p.meta.deleted && p.def.name == name).unwrap()
}

/// Each place by its number, with the x and y of how far the middle there is from where it was drawn, at 3000, 0.
pub(crate) fn stands(r: &Rig, name: &str) -> Vec<(u32, i64, i64)> {
    let at = |p: Point3| (p.x.round() as i64 - 3000, p.y.round() as i64);
    let round = r.pad.book().sheet(&sid("frame")).unwrap().item(&part(r, name).def.outline).unwrap();
    let round = Shape::of(r.pad.book(), round).bounds().unwrap();
    let middle = round.min + (round.max - round.min) * 0.5;
    let places = part(r, name).def.places.iter();
    places.map(|p| (p.id.0, at(p.frame.to_world(middle).unwrap()))).map(|(n, (x, y))| (n, x, y)).collect()
}

/// Four posts 1000 apart that are one solid, each with a notch, which is taken out where the first one stands.
pub(crate) fn posts() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    for (radius, name) in [(50, "Post"), (20, "Notch")] {
        call(&mut r, "circle", &format!(r#"{{"center":[3000,0],"radius":{radius}}}"#));
        let round =
            r.pad.book().sheets.iter().find(|s| s.id().0 == "frame").unwrap().live().last().unwrap().meta.id.clone();
        call(&mut r, "extrude", &format!(r#"{{"outline":"{round}","depth":500,"holes":[],"name":"{name}"}}"#));
    }
    let [post, notch] = ["Post", "Notch"].map(|n| part(&r, n).id().0);
    call(&mut r, "subtract", &format!(r#"{{"part":"{post}","with":["{notch}"]}}"#));
    call(&mut r, "array", &format!(r#"{{"part":"{post}","columns":4,"rows":1,"spacing":[1000,0]}}"#));
    assert_eq!(stands(&r, "Post"), [(0, 0, 0), (1, 1000, 0), (2, 2000, 0), (3, 3000, 0)]);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r
}

/// A face of the post at this place is picked in 3D.
fn pick(r: &mut Rig, place: u32) {
    let post = part(r, "Post").id().0;
    r.cmd(&format!(r#"{{"do":"part","part":"{post}","place":{place}}}"#));
}

/// The points of a motion of 500 up the sheet.
fn up(r: &mut Rig) {
    r.pick(Point2::new(5000.0, 5000.0));
    r.pick(Point2::new(5000.0, 5500.0));
}

/// No more solids are picked: the next click is a place.
fn enough(r: &mut Rig) {
    r.cmd(r#"{"do":"finish"}"#);
}

fn run(r: &mut Rig, id: &str) {
    r.cmd(&format!(r#"{{"do":"run","id":"{id}"}}"#));
}

#[test]
fn the_post_that_was_picked_moves_alone() {
    let mut r = posts();
    run(&mut r, "move");
    pick(&mut r, 2);
    enough(&mut r);
    up(&mut r);
    assert_eq!(stands(&r, "Post"), [(0, 0, 0), (1, 1000, 0), (2, 2000, 500), (3, 3000, 0)]);
    assert_eq!(stands(&r, "Notch"), [(0, 0, 0)], "it shapes them where the first stands");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stands(&r, "Post")[2], (2, 2000, 0));
}

#[test]
fn two_go_together_and_one_picked_again_stays() {
    let mut r = posts();
    run(&mut r, "move");
    for place in [1, 2, 3, 2] {
        pick(&mut r, place);
    }
    enough(&mut r);
    up(&mut r);
    assert_eq!(stands(&r, "Post"), [(0, 0, 0), (1, 1000, 500), (2, 2000, 0), (3, 3000, 500)]);
}

#[test]
fn the_first_one_takes_along_what_all_of_them_are_cut_by() {
    let mut r = posts();
    run(&mut r, "move");
    pick(&mut r, 0);
    enough(&mut r);
    up(&mut r);
    assert_eq!(stands(&r, "Post"), [(0, 0, 500), (1, 1000, 0), (2, 2000, 0), (3, 3000, 0)]);
    assert_eq!(stands(&r, "Notch"), [(0, 0, 500)]);
}

#[test]
fn a_copy_of_one_is_one_more_of_the_same() {
    let mut r = posts();
    run(&mut r, "copy");
    pick(&mut r, 1);
    enough(&mut r);
    up(&mut r);
    assert_eq!(stands(&r, "Post"), [(0, 0, 0), (1, 1000, 0), (2, 2000, 0), (3, 3000, 0), (4, 1000, 500)]);
    assert_eq!(r.pad.book().parts.iter().filter(|p| !p.meta.deleted).count(), 2);
}

#[test]
fn a_solid_that_was_in_hand_whole_narrows_to_the_place_picked() {
    let mut r = posts();
    let post = part(&r, "Post").id().0;
    run(&mut r, "move");
    r.cmd(&format!(r#"{{"do":"part","part":"{post}"}}"#));
    pick(&mut r, 3);
    enough(&mut r);
    up(&mut r);
    assert_eq!(stands(&r, "Post"), [(0, 0, 0), (1, 1000, 0), (2, 2000, 0), (3, 3000, 500)]);
}

#[test]
fn delete_solid_takes_the_one_that_was_picked_and_the_last_one_with_the_solid() {
    let mut r = posts();
    run(&mut r, "delete_solid");
    pick(&mut r, 1);
    assert_eq!(stands(&r, "Post"), [(0, 0, 0), (2, 2000, 0), (3, 3000, 0)]);
    // The next one is the first now, and what they are cut by stands there.
    pick(&mut r, 0);
    assert_eq!(stands(&r, "Post"), [(2, 2000, 0), (3, 3000, 0)]);
    assert_eq!(stands(&r, "Notch"), [(0, 2000, 0)]);
    pick(&mut r, 2);
    pick(&mut r, 3);
    assert!(r.pad.book().parts.iter().all(|p| p.meta.deleted || p.def.name == "Notch"));
}

#[test]
fn a_call_names_the_place() {
    let mut r = posts();
    let (said, _) = call(&mut r, "move", r#"{"parts":["Post"],"place":2,"base":[0,0],"target":[0,500]}"#);
    assert!(said.contains("moves 1 of the 4 places of Post"), "{said}");
    call(&mut r, "copy", r#"{"parts":["Post"],"place":3,"base":[0,0],"target":[0,900]}"#);
    assert_eq!(stands(&r, "Post"), [(0, 0, 0), (1, 1000, 0), (2, 2000, 500), (3, 3000, 0), (4, 3000, 900)]);
    // Turned without a base, it turns about its own middle, which stays.
    call(&mut r, "rotate", r#"{"parts":["Post"],"place":1,"degrees":180}"#);
    assert_eq!(stands(&r, "Post")[1], (1, 1000, 0));
    let (said, deletes) = call(&mut r, "delete_solid", r#"{"parts":["Post"],"place":4}"#);
    assert!(said.contains("removes 1 of the 5 places of Post") && deletes, "{said}");
    call(&mut r, "move", r#"{"parts":["Post"],"base":[0,0],"target":[0,1]}"#);
    assert_eq!(stands(&r, "Post"), [(0, 0, 1), (1, 1000, 1), (2, 2000, 501), (3, 3000, 1)], "without a place all go");
    for (args, why) in [
        (r#"{"parts":["Post"],"place":4,"base":[0,0],"target":[1,0]}"#, "its places: 0, 1, 2, 3"),
        (r#"{"parts":["Post","Notch"],"place":1,"base":[0,0],"target":[1,0]}"#, "one solid"),
        (r#"{"items":["outline"],"place":1,"base":[0,0],"target":[1,0]}"#, "`parts`"),
    ] {
        let said = propose(&mut r, "move", args).unwrap_err();
        assert!(said.contains(why), "{args}: {said}");
    }
}
