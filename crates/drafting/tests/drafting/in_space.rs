//! Places taken in the 3D view alone (OC18b): the line of sight under the pointer meets the figure in hand, or a corner of a solid
//! says the place and how high it is. One of four posts is moved, lifted and copied there, and a bar drawn.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::json;
use ludwig_book::model::{How, Part};
use ludwig_book::{Point2, Point3};
use ludwig_sketchbook::pad::Request;

fn call(r: &mut Rig, row: &str, args: &str) {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    r.pad.propose(ask).unwrap();
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
}

fn part<'a>(r: &'a Rig, name: &str) -> &'a Part {
    r.pad.book().parts.iter().find(|p| !p.meta.deleted && p.def.name == name).unwrap()
}

/// Where the figure's zero stands at each place of the posts, whole mm.
fn stands(r: &Rig) -> Vec<[i64; 3]> {
    let at = |p: Point3| [p.x, p.y, p.z].map(|n| n.round() as i64);
    part(r, "Post").def.places.iter().map(|p| at(p.frame.to_world(Point2::new(0.0, 0.0)).unwrap())).collect()
}

/// Four posts 1000 apart that are one solid, 500 tall, seen in 3D.
fn posts() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut r, "circle", r#"{"center":[3000,0],"radius":50}"#);
    let round =
        r.pad.book().sheets.iter().find(|s| s.id().0 == "frame").unwrap().live().last().unwrap().meta.id.clone();
    call(&mut r, "extrude", &format!(r#"{{"outline":"{round}","depth":500,"holes":[],"name":"Post"}}"#));
    let post = part(&r, "Post").id().0;
    call(&mut r, "array", &format!(r#"{{"part":"{post}","columns":4,"rows":1,"spacing":[1000,0]}}"#));
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    r
}

fn run(r: &mut Rig, id: &str) {
    r.cmd(&format!(r#"{{"do":"run","id":"{id}"}}"#));
}

fn pick(r: &mut Rig, place: u32) {
    let post = part(r, "Post").id().0;
    r.cmd(&format!(r#"{{"do":"part","part":"{post}","place":{place}}}"#));
}

/// Picks the solid at this place, and Enter: no more are asked for.
fn take(r: &mut Rig, place: u32) {
    pick(r, place);
    enter(r);
}

fn enter(r: &mut Rig) {
    r.cmd(r#"{"do":"finish"}"#);
}

/// The pointer over the view from high at the south, aslant, where the line of sight comes through this point.
fn sight(r: &mut Rig, through: [f64; 3], caught: bool, take: bool) {
    let [x, y, z] = through;
    let at = if caught { format!(r#","at":[{x},{y},{z}]"#) } else { String::new() };
    r.cmd(&format!(
        r#"{{"do":"sight","through":[{x},{y},{z}],"eye":[0,-0.6,0.8],"away":9000,"mm_per_px":2{at},"take":{take}}}"#
    ));
}

/// A tap in the free, at a point of the line of sight there.
fn tap(r: &mut Rig, through: [f64; 3]) {
    sight(r, through, false, true);
}

/// A tap near a corner of a solid.
fn corner(r: &mut Rig, at: [f64; 3]) {
    sight(r, at, true, true);
}

fn notice(r: &mut Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

#[test]
fn one_post_moves_where_the_view_says() {
    let mut r = posts();
    run(&mut r, "move");
    assert!(!r.pad.chrome().aims, "what to move is picked first");
    take(&mut r, 2);
    assert!(r.pad.chrome().aims);
    tap(&mut r, [5000.0, 5000.0, 0.0]);
    // A point 400 over the plan, seen along (0, -0.6, 0.8): the line comes down 300 further to the back.
    tap(&mut r, [5000.0, 5200.0, 400.0]);
    assert_eq!(stands(&r), [[0, 0, 0], [1000, 0, 0], [2000, 500, 0], [3000, 0, 0]]);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stands(&r)[2], [2000, 0, 0]);
}

#[test]
fn with_only_lines_picked_on_the_drawing_a_click_in_3d_says_which_solid() {
    let mut r = posts();
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    run(&mut r, "select");
    r.pick(Point2::new(3050.0, 0.0));
    run(&mut r, "move");
    assert!(!r.pad.chrome().aims);
    pick(&mut r, 1);
    assert!(wants(&r).starts_with("1 picked"), "{}", wants(&r));
    enter(&mut r);
    assert!(r.pad.chrome().aims);
}

#[test]
fn from_corner_to_corner_it_is_lifted() {
    let mut r = posts();
    run(&mut r, "move");
    take(&mut r, 1);
    corner(&mut r, [4000.0, 0.0, 0.0]);
    corner(&mut r, [4000.0, 0.0, 500.0]);
    assert_eq!(stands(&r), [[0, 0, 0], [1000, 0, 500], [2000, 0, 0], [3000, 0, 0]], "straight up, and it alone");
}

#[test]
fn from_a_corner_on_it_goes_on_at_that_height() {
    let mut r = posts();
    run(&mut r, "move");
    take(&mut r, 1);
    corner(&mut r, [4000.0, 0.0, 500.0]);
    tap(&mut r, [4000.0, 700.0, 500.0]);
    assert_eq!(stands(&r)[1], [1000, 700, 0]);
}

#[test]
fn a_copy_goes_up_too_and_is_one_more_place_of_the_same() {
    let mut r = posts();
    run(&mut r, "copy");
    take(&mut r, 3);
    corner(&mut r, [6000.0, 0.0, 0.0]);
    corner(&mut r, [6000.0, 0.0, 500.0]);
    assert_eq!(stands(&r), [[0, 0, 0], [1000, 0, 0], [2000, 0, 0], [3000, 0, 0], [3000, 0, 500]]);
}

#[test]
fn a_bar_runs_between_two_places_of_the_view() {
    let mut r = posts();
    run(&mut r, "bar");
    assert!(r.pad.chrome().aims);
    corner(&mut r, [3000.0, 0.0, 500.0]);
    corner(&mut r, [4000.0, 0.0, 500.0]);
    let bar = r.pad.book().parts.last().unwrap();
    assert!(matches!(bar.def.how, How::Depth(d) if (d - 1000.0).abs() < 1e-6), "{:?}", bar.def.how);
    let start = bar.def.places.first().unwrap().frame.to_world(Point2::new(3000.0, 0.0)).unwrap();
    assert!((start - Point3::new(3000.0, 0.0, 500.0)).length() < 1e-6, "{start:?}");
    assert_eq!(stands(&r), [[0, 0, 0], [1000, 0, 0], [2000, 0, 0], [3000, 0, 0]]);
}

#[test]
fn a_bar_with_both_ends_in_one_place_stands() {
    let mut r = posts();
    run(&mut r, "bar");
    tap(&mut r, [500.0, 500.0, 0.0]);
    tap(&mut r, [500.0, 500.0, 0.0]);
    let bar = r.pad.book().parts.last().unwrap();
    assert!(matches!(bar.def.how, How::Depth(d) if (d - 3000.0).abs() < 1e-6), "{:?}", bar.def.how);
}

#[test]
fn what_goes_shows_in_the_model_before_it_is_kept() {
    let mut r = posts();
    run(&mut r, "move");
    assert!(r.pad.space().is_empty());
    take(&mut r, 2);
    corner(&mut r, [5000.0, 0.0, 0.0]);
    sight(&mut r, [5000.0, 0.0, 500.0], true, false);
    let high = |r: &Rig| {
        let all = r.pad.space().iter().flat_map(|p| p.ends);
        all.fold((f64::MAX, f64::MIN), |(low, high), p| (low.min(p.z), high.max(p.z)))
    };
    // The post from 500 to 1000 up, and the way there from the plan.
    assert_eq!(high(&r), (0.0, 1000.0));
    assert_eq!(stands(&r)[2], [2000, 0, 0], "nothing is kept yet");
    r.cmd(r#"{"do":"cancel"}"#);
    assert!(r.pad.space().is_empty() || high(&r) == (0.0, 500.0), "{:?}", high(&r));
}

#[test]
fn a_figure_seen_from_its_edge_takes_no_place_and_says_so() {
    let mut r = posts();
    run(&mut r, "bar");
    let flat = r#"{"do":"sight","through":[0,0,10],"eye":[0,-1,0],"mm_per_px":2,"take":true}"#;
    r.cmd(flat);
    assert!(notice(&mut r).contains("from its edge"), "{}", notice(&mut r));
    // What lies behind the eye is not seen either.
    r.cmd(r#"{"do":"sight","through":[0,0,-90],"eye":[0,-0.6,0.8],"away":100,"mm_per_px":2,"take":true}"#);
    assert_eq!(r.pad.book().parts.iter().filter(|p| !p.meta.deleted).count(), 1);
}

#[test]
fn a_drawing_says_nothing_of_a_height() {
    let mut r = posts();
    run(&mut r, "move");
    take(&mut r, 2);
    corner(&mut r, [5000.0, 0.0, 500.0]);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    run(&mut r, "move");
    pick(&mut r, 2);
    r.pick(Point2::new(5000.0, 5000.0));
    r.pick(Point2::new(5000.0, 5500.0));
    assert_eq!(stands(&r)[2], [2000, 500, 0]);
}

fn wants(r: &Rig) -> String {
    r.pad.chrome().talk.wants.into_owned()
}

#[test]
fn solids_are_picked_until_enter_and_only_then_a_click_is_a_place() {
    let mut r = posts();
    run(&mut r, "move");
    for place in [1, 2, 0, 0] {
        pick(&mut r, place);
        assert!(!r.pad.chrome().aims, "a click picks one more");
    }
    assert!(wants(&r).starts_with("2 picked"), "picked again it is let go: {}", wants(&r));
    enter(&mut r);
    assert!(r.pad.chrome().aims && wants(&r).contains("hold it by"), "{}", wants(&r));
    corner(&mut r, [4000.0, 0.0, 0.0]);
    corner(&mut r, [4000.0, 0.0, 500.0]);
    assert_eq!(stands(&r), [[0, 0, 0], [1000, 0, 500], [2000, 0, 500], [3000, 0, 0]]);
}

#[test]
fn a_solid_picked_before_the_command_goes_straight_to_the_places() {
    let mut r = posts();
    pick(&mut r, 2);
    run(&mut r, "move");
    assert!(r.pad.chrome().aims);
    corner(&mut r, [5000.0, 0.0, 0.0]);
    corner(&mut r, [5000.0, 0.0, 500.0]);
    assert_eq!(stands(&r)[2], [2000, 0, 500]);
    // Done, it lets the solid go, and selects no line in its place: the next command asks.
    assert!(!r.pad.chrome().solid);
    assert_eq!(r.pad.chrome().status.selected, 0);
    run(&mut r, "move");
    assert!(!r.pad.chrome().aims && wants(&r).starts_with("Pick"), "{}", wants(&r));
    pick(&mut r, 3);
    assert!(wants(&r).starts_with("1 picked"), "{}", wants(&r));
}

#[test]
fn p_brings_back_the_solids_of_the_command_before() {
    let mut r = posts();
    let p = |r: &Rig| r.pad.chrome().keys.iter().find(|k| k.chord == "p").map(|k| k.id);
    run(&mut r, "move");
    assert_eq!(p(&r), Some("previous"));
    run(&mut r, "previous");
    assert!(notice(&mut r).contains("nothing was picked before"), "{}", notice(&mut r));
    pick(&mut r, 1);
    take(&mut r, 2);
    assert_ne!(p(&r), Some("previous"), "only while things are asked for");
    corner(&mut r, [4000.0, 0.0, 0.0]);
    corner(&mut r, [4000.0, 0.0, 500.0]);
    run(&mut r, "copy");
    assert!(wants(&r).ends_with("P the last ones"), "{}", wants(&r));
    pick(&mut r, 1);
    r.cmd(r#"{"do":"typed","text":"p"}"#);
    assert!(wants(&r).starts_with("2 picked"), "the one that is picked already stays: {}", wants(&r));
    enter(&mut r);
    corner(&mut r, [4000.0, 0.0, 0.0]);
    corner(&mut r, [4000.0, 0.0, 500.0]);
    assert_eq!(stands(&r)[4..], [[1000, 0, 1000], [2000, 0, 1000]]);
}

#[test]
fn p_brings_back_the_lines_of_the_command_before() {
    let mut r = posts();
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    run(&mut r, "select");
    r.pick(Point2::new(3050.0, 0.0));
    assert_eq!(r.pad.chrome().status.selected, 1);
    run(&mut r, "move");
    r.pick(Point2::new(3000.0, 0.0));
    r.pick(Point2::new(3000.0, 900.0));
    run(&mut r, "select");
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(r.pad.chrome().status.selected, 0);
    run(&mut r, "rotate");
    run(&mut r, "previous");
    assert!(wants(&r).starts_with("1 picked"), "{}", wants(&r));
}
