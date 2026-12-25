//! The drawing and 3D show one and the same model (V224, V227): what is moved or copied in one of them stands there in the other.

use crate::rig::Rig;
use crate::rig::framed::{framed, sid};
use ludwig_book::model::Part;
use ludwig_book::{Point2, Point3, beside, json};
use ludwig_math::sorted::sort_by;
use ludwig_sketchbook::pad::Request;

fn call(r: &mut Rig, row: &str, args: &str) {
    r.pad.propose(Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None }).unwrap();
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
}

fn post(r: &Rig) -> &Part {
    r.pad.book().parts.iter().find(|p| !p.meta.deleted && p.def.name == "Post").unwrap()
}

/// A round post at 3000, 0 that stands so many times, 1000 apart, 500 tall, seen in 3D.
fn posts(times: u32) -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut r, "circle", r#"{"center":[3000,0],"radius":50}"#);
    let round = r.sheet().live().last().unwrap().meta.id.clone();
    call(&mut r, "extrude", &format!(r#"{{"outline":"{round}","depth":500,"holes":[],"name":"Post"}}"#));
    if times > 1 {
        let id = post(&r).id().0;
        call(&mut r, "array", &format!(r#"{{"part":"{id}","columns":{times},"rows":1,"spacing":[1000,0]}}"#));
    }
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    r
}

fn whole(p: Point2) -> [i64; 2] {
    [p.x.round() as i64, p.y.round() as i64]
}

fn sorted(mut all: Vec<[i64; 2]>) -> Vec<[i64; 2]> {
    sort_by(&mut all, |a, b| a.cmp(b));
    all
}

/// The middles of the circles that the figure draws: its own, and those that follow from the solid.
fn drawn(r: &Rig) -> Vec<[i64; 2]> {
    let book = r.pad.book();
    let sheet = book.sheet(&sid("frame")).unwrap();
    let round = post(r).def.outline.clone();
    let own = sheet.item(&round).unwrap().clone();
    let all = std::iter::once(own).chain(beside::items(book, sheet));
    let middle = |i: ludwig_book::model::Item| {
        let b = ludwig_book::hit::Shape::of(book, &i).bounds().unwrap();
        whole(b.min + (b.max - b.min) * 0.5)
    };
    sorted(all.map(middle).collect())
}

/// Where the posts stand in the model, seen from above.
fn stands(r: &Rig) -> Vec<[i64; 2]> {
    let round = r.pad.book().sheet(&sid("frame")).unwrap().item(&post(r).def.outline).unwrap().clone();
    let b = ludwig_book::hit::Shape::of(r.pad.book(), &round).bounds().unwrap();
    let middle = b.min + (b.max - b.min) * 0.5;
    let at = |p: Point3| whole(Point2::new(p.x, p.y));
    sorted(post(r).def.places.iter().map(|p| at(p.frame.to_world(middle).unwrap())).collect())
}

/// Takes the command by hand in 3D for one post, from the middle of its foot to a place on the ground.
fn by_hand(r: &mut Rig, command: &str, place: u32, from: [f64; 3], to: [f64; 3]) {
    r.cmd(&format!(r#"{{"do":"run","id":"{command}"}}"#));
    let id = post(r).id().0;
    r.cmd(&format!(r#"{{"do":"part","part":"{id}","place":{place}}}"#));
    r.cmd(r#"{"do":"finish"}"#);
    for [x, y, z] in [from, to] {
        r.cmd(&format!(
            r#"{{"do":"sight","through":[{x},{y},{z}],"eye":[0,-0.6,0.8],"away":9000,"mm_per_px":2,"at":[{x},{y},{z}],"take":true}}"#
        ));
    }
}

#[test]
fn every_place_where_a_post_stands_is_in_the_plan() {
    let r = posts(4);
    assert_eq!(drawn(&r), [[3000, 0], [4000, 0], [5000, 0], [6000, 0]]);
    assert_eq!(drawn(&r), stands(&r));
}

#[test]
fn a_post_moved_in_space_is_moved_in_the_plan() {
    let mut r = posts(1);
    by_hand(&mut r, "move", 0, [3000.0, 0.0, 0.0], [3000.0, 700.0, 0.0]);
    assert_eq!(stands(&r), [[3000, 700]]);
    assert_eq!(drawn(&r), [[3000, 700]], "its own line, and nothing where it was");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((stands(&r), drawn(&r)), (vec![[3000, 0]], vec![[3000, 0]]));
}

#[test]
fn one_of_several_that_is_moved_leaves_no_line_behind() {
    for place in 0..3 {
        let mut r = posts(3);
        let x = 3000.0 + 1000.0 * f64::from(place);
        by_hand(&mut r, "move", place, [x, 0.0, 0.0], [x, 700.0, 0.0]);
        assert_eq!(stands(&r).len(), 3);
        assert_eq!(drawn(&r), stands(&r), "place {place}");
    }
}

#[test]
fn a_solid_that_moves_from_under_its_copy_leaves_no_line_behind() {
    let mut r = posts(1);
    let id = post(&r).id().0;
    call(&mut r, "copy", &format!(r#"{{"parts":["{id}"],"base":[0,0],"target":[0,5000]}}"#));
    assert_eq!(drawn(&r), [[3000, 0], [3000, 5000]]);
    by_hand(&mut r, "move", 0, [3000.0, 0.0, 0.0], [3000.0, 700.0, 0.0]);
    assert_eq!((stands(&r), drawn(&r)), (vec![[3000, 700]], vec![[3000, 700], [3000, 5000]]));
}

#[test]
fn a_locked_line_stays_and_the_plan_shows_the_post_all_the_same() {
    let mut r = posts(1);
    let round = post(&r).def.outline.0.clone();
    call(&mut r, "layer", &format!(r#"{{"layer":"Posts","items":["{round}"]}}"#));
    call(&mut r, "layer", r#"{"layer":"Posts","locked":true}"#);
    by_hand(&mut r, "move", 0, [3000.0, 0.0, 0.0], [3000.0, 700.0, 0.0]);
    assert_eq!((stands(&r), drawn(&r)), (vec![[3000, 700]], vec![[3000, 0], [3000, 700]]));
}

#[test]
fn a_copy_in_space_is_in_the_plan_and_one_that_goes_up_is_there_once() {
    let mut r = posts(1);
    by_hand(&mut r, "copy", 0, [3000.0, 0.0, 0.0], [3000.0, 700.0, 0.0]);
    assert_eq!(drawn(&r), [[3000, 0], [3000, 700]]);
    let mut r = posts(1);
    by_hand(&mut r, "copy", 0, [3000.0, 0.0, 0.0], [3000.0, 0.0, 500.0]);
    assert_eq!(drawn(&r), [[3000, 0]], "it stands on the other");
}

#[test]
fn posts_on_a_hidden_layer_are_in_neither() {
    let mut r = posts(3);
    let round = post(&r).def.outline.0.clone();
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    call(&mut r, "layer", &format!(r#"{{"layer":"Posts","items":["{round}"]}}"#));
    let seen = |r: &Rig| {
        let book = r.pad.book();
        let post = post(r);
        let plan = beside::items(book, book.sheet(&sid("frame")).unwrap()).len();
        (plan, post.def.places.iter().filter(|p| !post.hidden(book, p)).count())
    };
    assert_eq!(seen(&r), (2, 3));
    call(&mut r, "layer", r#"{"layer":"Posts","hidden":true}"#);
    assert_eq!(seen(&r), (0, 0));
}
