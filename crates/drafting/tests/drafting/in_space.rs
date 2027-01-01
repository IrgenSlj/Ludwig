//! Places taken in the 3D view alone (OC18b): the line of sight under the pointer meets the figure in hand, or a corner of a solid
//! says the place and how high it is. One of four posts is moved, lifted and copied there, and a bar drawn.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::json;
use ludwig_book::model::{Anchor, Body, How, Part};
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
    r.in_3d();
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
fn lines_picked_on_the_drawing_go_along_from_a_click_in_3d() {
    let mut r = posts();
    r.in_2d();
    run(&mut r, "select");
    r.pick(Point2::new(3050.0, 0.0));
    run(&mut r, "move");
    assert!(r.pad.chrome().aims, "{}", wants(&r));
    tap(&mut r, [5000.0, 5000.0, 0.0]);
    tap(&mut r, [5000.0, 5500.0, 0.0]);
    // Its outline has gone, and the solid follows it.
    let Body::Path(circle) = &r.sheet().item(&part(&r, "Post").def.outline).unwrap().body else { panic!("a circle") };
    assert_eq!(circle.path.start(), Point2::new(3050.0, 500.0));
}

/// Copy still holds its solid once a copy is made: what is begun then asks for its own, and is not handed the outline of that one.
#[test]
fn a_command_begun_while_copy_holds_a_solid_asks_for_its_own() {
    let mut r = posts();
    run(&mut r, "copy");
    take(&mut r, 3);
    tap(&mut r, [5000.0, 5000.0, 0.0]);
    tap(&mut r, [5000.0, 5500.0, 0.0]);
    run(&mut r, "move");
    assert!(!r.pad.chrome().aims, "{}", wants(&r));
    pick(&mut r, 1);
    assert!(wants(&r).starts_with("1 part ·"), "{}", wants(&r));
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
fn copies_go_on_in_3d_and_a_row_goes_up_as_far_again_each_time() {
    let mut r = posts();
    run(&mut r, "copy");
    take(&mut r, 3);
    corner(&mut r, [6000.0, 0.0, 0.0]);
    typed(&mut r, "copies 2");
    corner(&mut r, [6000.0, 0.0, 500.0]);
    corner(&mut r, [7000.0, 0.0, 0.0]);
    let new = |r: &Rig| stands(r).split_off(4);
    assert_eq!(new(&r), [[3000, 0, 500], [3000, 0, 1000], [4000, 0, 0]]);
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(new(&r), <[[i64; 3]; 0]>::default());
    corner(&mut r, [6000.0, 0.0, 500.0]);
    assert_eq!(new(&r), [[3000, 0, 500]], "the same point is still held");
    run(&mut r, "move");
    pick(&mut r, 1);
    assert!(wants(&r).starts_with("1 part ·"), "what Copy worked on is not picked for Move: {}", wants(&r));
}

#[test]
fn a_solid_turned_as_a_copy_leaves_the_first_where_it_is() {
    let mut r = posts();
    run(&mut r, "rotate");
    take(&mut r, 1);
    corner(&mut r, [4000.0, 0.0, 0.0]);
    typed(&mut r, "copy");
    typed(&mut r, "180");
    assert_eq!(stands(&r).len(), 5);
    assert_eq!(stands(&r)[..4], stands(&posts())[..]);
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
    assert_eq!(r.pad.space(), None);
    take(&mut r, 2);
    corner(&mut r, [2000.0, 0.0, 0.0]);
    sight(&mut r, [5000.0, 0.0, 500.0], true, false);
    let space = r.pad.space().unwrap();
    let went: Vec<_> = space.went.iter().map(|(_, place, by)| (place.0, by.map(|n| n.round() as i64))).collect();
    assert_eq!(went, [(2, [3000, 0, 500])], "the post itself goes along");
    assert!(space.edges.is_empty() && !space.copies);
    let high = space.was.iter().flatten().fold((f64::MAX, f64::MIN), |(low, high), p| (low.min(p.z), high.max(p.z)));
    assert_eq!(high, (0.0, 500.0), "its edges stay where it stands");
    assert_eq!(space.run, Some([Point3::new(2000.0, 0.0, 0.0), Point3::new(5000.0, 0.0, 500.0)]));
    let json = json::to_string(&space);
    assert!(json.contains(r#""run":[[2000.0,0.0,0.0],[5000.0,0.0,500.0]],"far":3041.38"#), "{json}");
    assert_eq!(stands(&r)[2], [2000, 0, 0], "nothing is kept yet");
    r.cmd(r#"{"do":"cancel"}"#);
    assert!(r.pad.space().is_none_or(|s| s.run.is_none()));
}

#[test]
fn what_turns_shows_its_edges_and_a_copy_leaves_no_dashes() {
    let mut r = posts();
    run(&mut r, "rotate");
    take(&mut r, 2);
    corner(&mut r, [2000.0, 0.0, 0.0]);
    sight(&mut r, [2000.0, 3000.0, 0.0], true, false);
    let space = r.pad.space().unwrap();
    assert!(space.went.is_empty() && !space.edges.is_empty());
    assert_eq!(space.edges.len(), space.was.len());
    assert!(!space.measured, "how far the pointer is says nothing of the turn");
    let mut r = posts();
    run(&mut r, "copy");
    take(&mut r, 2);
    corner(&mut r, [2000.0, 0.0, 0.0]);
    sight(&mut r, [2000.0, 3000.0, 0.0], true, false);
    let space = r.pad.space().unwrap();
    assert_eq!((space.went.len(), space.was.len(), space.copies), (1, 0, true));
}

#[test]
fn many_solids_go_without_dashes_where_they_stand() {
    let mut r = posts();
    let post = part(&r, "Post").id().0;
    call(&mut r, "array", &format!(r#"{{"part":"{post}","columns":1,"rows":20,"spacing":[0,9000]}}"#));
    assert_eq!(stands(&r).len(), 80);
    r.cmd(&format!(r#"{{"do":"parts","parts":[{{"part":"{post}"}}],"more":false}}"#));
    run(&mut r, "move");
    corner(&mut r, [2000.0, 0.0, 0.0]);
    sight(&mut r, [5000.0, 0.0, 0.0], true, false);
    let space = r.pad.space().unwrap();
    assert_eq!((space.went.len(), space.was.len()), (80, 0));
}

#[test]
fn a_move_in_the_model_says_how_far_it_went_and_along_what() {
    for (to, says) in [
        ([3200.0, 0.0, 0.0], "Moved 1\u{2009}200 mm along X"),
        ([2000.0, 0.0, 600.0], "Moved 600 mm up"),
        ([2300.0, 400.0, 0.0], "Moved 500 mm"),
    ] {
        let mut r = posts();
        run(&mut r, "move");
        take(&mut r, 2);
        corner(&mut r, [2000.0, 0.0, 0.0]);
        corner(&mut r, to);
        assert_eq!(notice(&mut r), says);
    }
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
    r.in_2d();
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
    assert!(wants(&r).starts_with("2 parts ·"), "picked again it is let go: {}", wants(&r));
    enter(&mut r);
    assert!(r.pad.chrome().aims && wants(&r).starts_with("Pick the origin"), "{}", wants(&r));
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
    assert!(r.pad.chrome().solids.is_empty());
    assert_eq!(r.pad.chrome().status.selected, 0);
    run(&mut r, "move");
    assert!(!r.pad.chrome().aims && wants(&r).starts_with("Pick"), "{}", wants(&r));
    pick(&mut r, 3);
    assert!(wants(&r).starts_with("1 part ·"), "{}", wants(&r));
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
    assert!(wants(&r).starts_with("2 parts ·"), "the one that is picked already stays: {}", wants(&r));
    enter(&mut r);
    corner(&mut r, [4000.0, 0.0, 0.0]);
    corner(&mut r, [4000.0, 0.0, 500.0]);
    assert_eq!(stands(&r)[4..], [[1000, 0, 1000], [2000, 0, 1000]]);
}

#[test]
fn p_brings_back_the_lines_of_the_command_before() {
    let mut r = posts();
    r.in_2d();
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
    assert!(wants(&r).starts_with("1 picked ·"), "{}", wants(&r));
}

fn typed(r: &mut Rig, text: &str) {
    r.cmd(&format!(r#"{{"do":"typed","text":"{text}"}}"#));
}

/// Move in hand with the second post, held at its corner in the plan, and L pressed so many times.
fn locked(times: usize) -> Rig {
    let mut r = posts();
    run(&mut r, "move");
    take(&mut r, 1);
    corner(&mut r, [4000.0, 0.0, 0.0]);
    (0..times).for_each(|_| run(&mut r, "lock_axis"));
    r
}

#[test]
fn l_holds_a_move_upright_then_along_x_then_along_y() {
    for (times, to) in [(1, [1000, 0, 767]), (2, [2200, 0, 0]), (3, [1000, 575, 0]), (4, [2200, 575, 0])] {
        let mut r = locked(times);
        // The line of sight passes the upright at 767, and comes down on the plan 575 behind.
        tap(&mut r, [5200.0, 200.0, 500.0]);
        let got = stands(&r)[1];
        assert!(got.iter().zip(to).all(|(a, b): (&i64, i64)| (a - b).abs() <= 1), "{times}: {got:?}, not {to:?}");
    }
}

/// Move in hand with the second post, held at its corner in the plan, and ortho on.
fn squared() -> Rig {
    let mut r = posts();
    run(&mut r, "ortho");
    run(&mut r, "move");
    take(&mut r, 1);
    corner(&mut r, [4000.0, 0.0, 0.0]);
    r
}

/// The pointer, or a tap, seen along `eye`, where the line of sight comes through this point.
fn seen(r: &mut Rig, eye: [f64; 3], [x, y, z]: [f64; 3], take: bool) {
    let long = eye.iter().map(|n| n * n).sum::<f64>().sqrt();
    let [a, b, c] = eye.map(|n| n / long);
    r.cmd(&format!(r#"{{"do":"sight","through":[{x},{y},{z}],"eye":[{a},{b},{c}],"mm_per_px":2,"take":{take}}}"#));
}

#[test]
fn ortho_in_3d_goes_along_the_way_that_shows_nearest() {
    // From the front left and above, a little beside each way.
    let eye = [-1.0, -1.2, 0.9];
    let ways = [
        ([4900.0, 40.0, 30.0], [900, 0, 0], "X"),
        ([4030.0, -800.0, 20.0], [0, -800, 0], "Y"),
        ([4030.0, 20.0, 700.0], [0, 0, 700], "Vertical"),
    ];
    for (at, by, name) in ways {
        let mut r = squared();
        seen(&mut r, eye, at, false);
        assert_eq!(r.pad.space().unwrap().held.unwrap().0, name, "it shows what it is held to");
        seen(&mut r, eye, at, true);
        let to = stands(&r)[1];
        assert!([to[0] - 1000, to[1], to[2]].iter().zip(by).all(|(a, b)| (a - b).abs() <= 60), "{name}: {to:?}");
        assert_eq!(by.iter().zip([to[0] - 1000, to[1], to[2]]).filter(|(_, n)| *n != 0).count(), 1, "{to:?}");
    }
}

#[test]
fn ortho_in_3d_never_goes_along_the_eye() {
    let mut r = squared();
    seen(&mut r, [0.0, 0.0, 1.0], [4100.0, 700.0, 0.0], true);
    assert_eq!(stands(&r)[1], [1000, 700, 0], "from above");
    let mut r = squared();
    seen(&mut r, [0.02, -1.0, 0.02], [4100.0, 0.0, 700.0], true);
    assert_eq!(stands(&r)[1], [1000, 0, 700], "from the front");
}

#[test]
fn under_ortho_a_corner_says_how_far_and_which_way_where_two_show_as_one() {
    let mut r = squared();
    corner(&mut r, [4000.0, 0.0, 500.0]);
    assert_eq!(stands(&r)[1], [1000, 0, 500], "up and to the back show as one from here");
    let mut r = squared();
    corner(&mut r, [6000.0, 0.0, 500.0]);
    assert_eq!(stands(&r)[1], [3000, 0, 0], "as far as that corner, and nothing up");
    let mut r = squared();
    tap(&mut r, [4000.0, 600.0, 0.0]);
    assert_eq!(stands(&r)[1], [1000, 600, 0], "in the free the one that shows longer");
}

#[test]
fn under_ortho_a_number_goes_the_way_that_shows() {
    let eye = [-1.0, -1.2, 0.9];
    for (at, to) in [([4900.0, 40.0, 30.0], [1250, 0, 0]), ([4030.0, 20.0, 700.0], [1000, 0, 250])] {
        let mut r = squared();
        seen(&mut r, eye, at, false);
        typed(&mut r, "250");
        assert_eq!(stands(&r)[1], to);
    }
    let mut r = squared();
    run(&mut r, "lock_vertical");
    seen(&mut r, eye, [4900.0, 40.0, 30.0], false);
    typed(&mut r, "250");
    assert_eq!(stands(&r)[1], [1000, 0, 250], "V goes before it");
}

#[test]
fn the_first_place_and_a_place_given_are_free_of_ortho_in_3d() {
    let mut r = squared();
    r.cmd(r#"{"do":"typed","text":"@300,400"}"#);
    assert_eq!(stands(&r)[1], [1300, 400, 0], "{}", notice(&mut r));
}

#[test]
fn a_corner_says_how_far_along_the_lock() {
    let mut r = locked(1);
    corner(&mut r, [6000.0, 0.0, 500.0]);
    assert_eq!(stands(&r)[1], [1000, 0, 500], "as high as that corner, and nothing aside");
}

#[test]
fn a_number_goes_along_the_lock_with_or_without_a_place() {
    let mut r = locked(1);
    typed(&mut r, "750");
    assert_eq!(stands(&r)[1], [1000, 0, 750]);
    let mut r = locked(1);
    sight(&mut r, [4000.0, 0.0, -100.0], false, false);
    typed(&mut r, "200");
    assert_eq!(stands(&r)[1], [1000, 0, -200], "the pointer says up or down");
    for (times, to) in [(1, [1000, 0, 300]), (2, [1300, 0, 0]), (3, [1000, 300, 0])] {
        let mut r = posts();
        run(&mut r, "move");
        take(&mut r, 1);
        (0..times).for_each(|_| run(&mut r, "lock_axis"));
        typed(&mut r, "300");
        assert_eq!(stands(&r)[1], to, "{times}");
    }
}

#[test]
fn l_is_the_locks_only_while_a_place_is_asked_for_and_the_hint_names_it() {
    let mut r = posts();
    let l = |r: &Rig| r.pad.chrome().keys.iter().find(|k| k.chord == "l").map(|k| k.id);
    run(&mut r, "move");
    assert_ne!(l(&r), Some("lock_axis"), "things are asked for");
    take(&mut r, 1);
    assert_eq!(l(&r), Some("lock_axis"));
    assert_eq!(wants(&r), "Pick the origin · H level · V upright");
    typed(&mut r, "l");
    assert_eq!(wants(&r), "Pick the origin · locked on Vertical · L the next way");
    corner(&mut r, [4000.0, 0.0, 0.0]);
    assert_eq!(wants(&r), "Locked on Vertical · L the next way · or type a length");
    corner(&mut r, [4000.0, 0.0, 500.0]);
    run(&mut r, "bar");
    assert!(!wants(&r).contains("Vertical"), "each command starts free: {}", wants(&r));
    corner(&mut r, [3000.0, 0.0, 500.0]);
    run(&mut r, "lock_axis");
    tap(&mut r, [3700.0, 0.0, 1500.0]);
    let bar = r.pad.book().parts.last().unwrap();
    assert!(matches!(bar.def.how, How::Depth(d) if (d - 1000.0).abs() < 1.0), "{:?}", bar.def.how);
}

#[test]
fn on_a_drawing_l_holds_up_and_down_then_level() {
    for (times, to) in [(1, [0.0, 900.0]), (2, [700.0, 0.0]), (3, [700.0, 900.0])] {
        let mut r = posts();
        r.in_2d();
        run(&mut r, "select");
        r.pick(Point2::new(3050.0, 0.0));
        run(&mut r, "move");
        let place =
            |r: &Rig| r.pad.book().sheets.iter().find(|s| s.id().0 == "frame").unwrap().live().last().unwrap().clone();
        let was = place(&r);
        r.pick(Point2::new(5000.0, 5000.0));
        (0..times).for_each(|_| run(&mut r, "lock_axis"));
        r.pick(Point2::new(5700.0, 5900.0));
        let start = |i: &ludwig_book::model::Item| crate::rig::path(i).start();
        let by = start(&place(&r)) - start(&was);
        // The places picked are the pixel's, a few mm off in this view.
        assert!((by.x - to[0]).abs() < 30.0 && (by.y - to[1]).abs() < 30.0, "{times}: {by:?}");
        assert!(times > 2 || by.x == 0.0 || by.y == 0.0, "nothing aside: {by:?}");
    }
}

#[test]
fn r_turns_a_solid_in_3d_from_one_corner_to_another() {
    let turned = |picks: &[[f64; 3]], refer: bool| {
        let mut r = posts();
        run(&mut r, "rotate");
        take(&mut r, 1);
        corner(&mut r, [4000.0, 0.0, 0.0]);
        if refer {
            run(&mut r, "reference");
        }
        picks.iter().for_each(|at| corner(&mut r, *at));
        r
    };
    // From the way back along x to the way along y is a quarter back; the one click says where x goes.
    let by_two = turned(&[[3000.0, 0.0, 0.0], [4000.0, 2000.0, 0.0]], true);
    let by_one = turned(&[[4000.0, -2000.0, 0.0]], false);
    assert_eq!(stands(&by_two), stands(&by_one));
    assert_ne!(stands(&by_two), stands(&posts()));
}

/// A window over these places of the post, as the page sends what lies in it.
fn window(r: &mut Rig, places: &[u32], more: bool) {
    let post = part(r, "Post").id().0;
    let all: Vec<String> = places.iter().map(|at| format!(r#"{{"part":"{post}","place":{at}}}"#)).collect();
    r.cmd(&format!(r#"{{"do":"parts","parts":[{}],"more":{more}}}"#, all.join(",")));
}

/// The places of the post that show as picked.
fn lit(r: &Rig) -> Vec<Option<u32>> {
    r.pad.chrome().solids.iter().map(|s| s.place).collect()
}

#[test]
fn a_window_before_the_command_hands_it_all_that_lies_in_it() {
    let mut r = posts();
    assert!(r.pad.chrome().windows, "nothing is in hand");
    window(&mut r, &[1, 2], false);
    assert_eq!(lit(&r), [Some(1), Some(2)]);
    run(&mut r, "move");
    assert!(r.pad.chrome().aims && !r.pad.chrome().windows, "straight to the points: {}", wants(&r));
    corner(&mut r, [5000.0, 0.0, 0.0]);
    corner(&mut r, [5000.0, 0.0, 500.0]);
    assert_eq!(stands(&r), [[0, 0, 0], [1000, 0, 500], [2000, 0, 500], [3000, 0, 0]]);
    assert_eq!(lit(&r), [], "done, it lets them go");
}

#[test]
fn a_window_takes_the_place_of_what_was_picked_and_with_shift_adds_to_it() {
    let mut r = posts();
    window(&mut r, &[0, 1], false);
    window(&mut r, &[1, 2], true);
    assert_eq!(lit(&r), [Some(0), Some(1), Some(2)]);
    let post = part(&r, "Post").id().0;
    r.cmd(&format!(r#"{{"do":"part","part":"{post}","place":1,"more":true}}"#));
    assert_eq!(lit(&r), [Some(0), Some(2)], "a click with Shift lets it go");
    window(&mut r, &[3], false);
    assert_eq!(lit(&r), [Some(3)]);
    window(&mut r, &[], false);
    assert_eq!(lit(&r), []);
}

#[test]
fn a_window_adds_to_what_a_command_asks_for_and_lets_none_go() {
    let mut r = posts();
    run(&mut r, "copy");
    assert!(r.pad.chrome().windows);
    pick(&mut r, 1);
    window(&mut r, &[1, 2], false);
    assert!(wants(&r).starts_with("2 parts ·"), "{}", wants(&r));
    assert_eq!(lit(&r), [Some(1), Some(2)]);
    window(&mut r, &[], false);
    assert_eq!(lit(&r), [Some(1), Some(2)], "an empty one changes nothing");
    enter(&mut r);
    assert!(r.pad.chrome().aims && !r.pad.chrome().windows);
}

#[test]
fn escape_ends_the_command_and_once_more_lets_the_solids_go() {
    let mut r = posts();
    window(&mut r, &[1, 2], false);
    run(&mut r, "move");
    corner(&mut r, [5000.0, 0.0, 0.0]);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!((r.pad.chrome().current, wants(&r)), ("select", String::new()));
    assert_eq!(lit(&r), [Some(1), Some(2)]);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(lit(&r), []);
}

#[test]
fn a_tool_of_the_drawing_in_hand_leaves_the_solids_to_a_window() {
    let mut r = posts();
    r.in_2d();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    r.in_3d();
    assert_eq!(r.pad.chrome().current, "select");
    assert!(r.pad.chrome().windows);
    window(&mut r, &[1, 2], false);
    window(&mut r, &[3], true);
    assert_eq!(lit(&r), [Some(1), Some(2), Some(3)]);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(lit(&r), []);
}

#[test]
fn a_finger_that_picks_solids_has_a_key_for_enter() {
    let mut r = posts();
    let post = part(&r, "Post").id().0;
    run(&mut r, "move");
    r.cmd(&format!(r#"{{"do":"parts","parts":[{{"part":"{post}","place":1}}],"touch":true}}"#));
    let taps: Vec<_> = r.pad.chrome().talk.taps.iter().map(|t| t.name.to_string()).collect();
    assert_eq!((wants(&r).as_str(), &taps[..]), ("1 part · touch more, or confirm", &["Confirm".to_owned()][..]));
    r.cmd(&format!(r#"{{"do":"part","part":"{post}","place":2,"touch":false}}"#));
    assert!(r.pad.chrome().talk.taps.is_empty(), "a mouse has the keyboard beside it");
}

/// A tap in the front view, which looks along y, or in the one from the right, which looks along x; near a corner or in the free.
fn level(r: &mut Rig, eye: [f64; 3], [x, y, z]: [f64; 3], caught: bool) {
    let at = if caught { format!(r#","at":[{x},{y},{z}]"#) } else { String::new() };
    r.cmd(&format!(
        r#"{{"do":"sight","through":[{x},{y},{z}],"eye":[{},{},{}],"mm_per_px":2{at},"take":true}}"#,
        eye[0], eye[1], eye[2]
    ));
}

const FRONT: [f64; 3] = [0.0, -1.0, 0.0];
const RIGHT: [f64; 3] = [1.0, 0.0, 0.0];

#[test]
fn from_the_front_or_the_side_it_moves_in_the_plane_of_the_view() {
    let mut r = posts();
    run(&mut r, "move");
    take(&mut r, 1);
    level(&mut r, FRONT, [1000.0, 0.0, 0.0], true);
    // In the free, far in front of the post: it goes right and up, and stays as deep as it was.
    level(&mut r, FRONT, [1300.0, -4000.0, 700.0], false);
    assert_eq!(stands(&r)[1], [1300, 0, 700], "{}", notice(&mut r));
    r.cmd(r#"{"do":"undo"}"#);
    // To a corner that stands deeper: beside it, and no deeper itself.
    run(&mut r, "move");
    take(&mut r, 1);
    level(&mut r, RIGHT, [1000.0, 0.0, 0.0], true);
    level(&mut r, RIGHT, [2000.0, 250.0, 2500.0], true);
    assert_eq!(stands(&r)[1], [1000, 250, 2500], "{}", notice(&mut r));
    r.cmd(r#"{"do":"undo"}"#);
    // Held in the free as well: only the way between the two places counts.
    run(&mut r, "copy");
    take(&mut r, 0);
    level(&mut r, FRONT, [5000.0, -4000.0, 100.0], false);
    level(&mut r, FRONT, [5000.0, -4000.0, 600.0], false);
    assert_eq!(stands(&r).last(), Some(&[0, 0, 500]), "{}", notice(&mut r));
}

#[test]
fn what_lies_in_the_figure_is_not_turned_from_its_edge() {
    let mut r = posts();
    run(&mut r, "rotate");
    take(&mut r, 1);
    level(&mut r, FRONT, [1300.0, -4000.0, 700.0], false);
    assert!(notice(&mut r).contains("from its edge"), "{}", notice(&mut r));
}

#[test]
fn a_line_that_points_at_the_eye_holds_no_place() {
    let mut r = posts();
    run(&mut r, "move");
    take(&mut r, 1);
    corner(&mut r, [1000.0, 0.0, 0.0]);
    run(&mut r, "lock_axis");
    level(&mut r, [0.0, 0.0, 1.0], [1300.0, 200.0, 0.0], false);
    assert!(notice(&mut r).contains("points at you"), "{}", notice(&mut r));
}

#[test]
fn undo_lets_the_last_of_several_solids_go_and_the_command_goes_on() {
    let mut r = posts();
    let was = stands(&r);
    run(&mut r, "move");
    pick(&mut r, 1);
    pick(&mut r, 0);
    assert_eq!(r.pad.chrome().solids.len(), 2);
    run(&mut r, "undo");
    assert_eq!((r.pad.chrome().solids.len(), stands(&r)), (1, was.clone()));
    enter(&mut r);
    corner(&mut r, [4000.0, 0.0, 0.0]);
    corner(&mut r, [4000.0, 0.0, 500.0]);
    assert_eq!(stands(&r).iter().zip(&was).filter(|(a, b)| a != b).count(), 1, "one was moved");
}

/// The steps of the window that chooses by what things are (G7b) pick solids in 3D.
#[test]
fn solids_are_chosen_by_what_they_are() {
    let mut r = posts();
    let post = part(&r, "Post").id().0;
    let args = format!(r#"{{"part":"{post}","place":2,"role":"column"}}"#);
    r.cmd(&format!(r#"{{"do":"row","id":"describe","sheet":"{}","args":{args}}}"#, r.pad.active_sheet().0));
    r.cmd(r#"{"do":"run","id":"choose"}"#);
    r.cmd(r#"{"do":"sift","steps":{"role":"column"}}"#);
    assert_eq!(lit(&r), [Some(2)]);
    window(&mut r, &[1, 2], false);
    r.cmd(r#"{"do":"sift","steps":{"role":"column"}}"#);
    assert_eq!(lit(&r), [Some(2)], "of the two that were picked");
    r.cmd(r#"{"do":"sift","steps":{}}"#);
    assert_eq!(lit(&r), [Some(1), Some(2)]);
}

#[test]
fn work_plane_opens_an_independent_figure_and_agrees_with_a_call() {
    let mut r = posts();
    let original = r.pad.active_sheet().clone();
    let before = r.pad.book().sheet(&original).unwrap().clone();
    let frame = r#"{"kind":"plane","origin":[90,40,30],"u":[0,1,0],"v":[0,0,1]}"#;
    run(&mut r, "work_plane");
    assert!(r.pad.chrome().aims);
    r.cmd(&format!(
        r#"{{"do":"sight","through":[90,40,30],"eye":[1,0,0],"mm_per_px":2,"take":true,"reference":{frame}}}"#
    ));
    let made = r.pad.active_sheet().clone();
    assert_ne!(made, original);
    assert_eq!(r.pad.chrome().prefs.mode.as_deref(), Some("design"));
    let anchor = r.pad.book().sheet(&made).unwrap().head.anchor.clone();
    assert_eq!(&before, r.pad.book().sheet(&original).unwrap());
    r.cmd(r#"{"do":"run","id":"undo"}"#);
    assert!(r.pad.book().sheet(&made).is_none_or(|s| s.head.meta.deleted));
    call(&mut r, "work_plane", &format!(r#"{{"name":"Jamb","frame":{frame}}}"#));
    assert_eq!(r.pad.book().sheets.last().unwrap().head.anchor, anchor);
}

/// A click in 3D for Work plane: what the 3D module found there goes with it.
fn refer(r: &mut Rig, more: &str) {
    r.cmd(&format!(r#"{{"do":"sight","through":[0,0,0],"eye":[0.6,0,0.8],"mm_per_px":2,"take":true{more}}}"#));
}

fn anchors(r: &Rig) -> Vec<Anchor> {
    r.pad.book().sheets.iter().filter(|s| !s.head.meta.deleted).map(|s| s.head.anchor.clone()).collect()
}

#[test]
fn each_way_of_a_work_plane_agrees_with_its_call_to_the_bit() {
    let face = r#"{"kind":"plane","origin":[90,40,30],"u":[0,1,0],"v":[0,0,1]}"#;
    let (a, b, c) = ("[10.1,20,30]", "[10.1,220,30]", "[10.1,60,130.3]");
    let at = |p: &str| format!(r#","at":{p}"#);
    let ways: [(&str, Vec<String>, String); 6] = [
        ("Face", vec![format!(r#","reference":{face}"#)], format!(r#""frame":{face}"#)),
        ("Edge", vec![format!(r#","reference":[{a},{b}]"#), at(c)], format!(r#""positions":[{a},{b},{c}]"#)),
        ("Points", vec![at(a), at(b), at(c)], format!(r#""positions":[{a},{b},{c}]"#)),
        ("X", vec![at(a)], format!(r#""positions":[{a}],"normal":"x""#)),
        ("Y", vec![at(a)], format!(r#""positions":[{a}],"normal":"y""#)),
        ("Z", vec![at(a)], format!(r#""positions":[{a}],"normal":"z""#)),
    ];
    for (n, (way, clicks, args)) in ways.iter().enumerate() {
        let mut r = posts();
        let before = anchors(&r).len();
        run(&mut r, "work_plane");
        (0..n).for_each(|_| r.cmd(r#"{"do":"cycle"}"#));
        for (i, click) in clicks.iter().enumerate() {
            assert_eq!(anchors(&r).len(), before, "{way}: nothing is made before its last pick, {i}");
            refer(&mut r, click);
        }
        let made = anchors(&r);
        assert_eq!(made.len(), before + 1, "{way}: {:?}", r.pad.chrome().notice.map(|n| n.text));
        call(&mut r, "work_plane", &format!(r#"{{"name":"By call",{args}}}"#));
        assert_eq!(anchors(&r).last(), made.last(), "{way}");
    }
}

#[test]
fn a_work_plane_that_cannot_be_is_refused_and_leaves_the_picks() {
    let mut r = posts();
    let before = anchors(&r);
    run(&mut r, "work_plane");
    let told = |r: &Rig| r.pad.chrome().notice.map(|n| n.text).unwrap_or_default();
    refer(&mut r, r#","reference":"Pick a flat face""#);
    assert_eq!(told(&r), "Pick a flat face");
    refer(&mut r, "");
    assert_eq!(told(&r), "Pick a reference in the current view");
    (0..2).for_each(|_| r.cmd(r#"{"do":"cycle"}"#));
    refer(&mut r, r#","at":[0,0,0]"#);
    refer(&mut r, r#","at":[0,0,0]"#);
    refer(&mut r, r#","at":[100,0,0]"#);
    refer(&mut r, r#","at":[300,0,0]"#);
    assert_eq!(told(&r), "Pick three distinct points away from one straight line");
    assert_eq!(anchors(&r), before);
    refer(&mut r, r#","at":[0,0,50]"#);
    assert_eq!(anchors(&r).len(), before.len() + 1, "the first two picks still hold");
    for args in [
        r#"{"name":"A","positions":[[0,0,0],[100,0,0],[300,0,0]]}"#,
        r#"{"name":"A","positions":[[0,0,0]]}"#,
        r#"{"name":"A","positions":[[0,0,0],[1,0,0],[0,1,0]],"normal":"x"}"#,
        r#"{"name":"A","positions":[[1e12,0,0]],"normal":"x"}"#,
        r#"{"name":" ","positions":[[0,0,0]],"normal":"x"}"#,
        r#"{"name":"A","frame":{"kind":"plane","origin":[0,0,0],"u":[1,0,0],"v":[1,0,0]}}"#,
        r#"{"name":"A","frame":{"kind":"camera","eye":[0,0,0],"forward":[0,1,0],"up":[0,0,1],"half_height":0.5}}"#,
        r#"{"name":"A"}"#,
    ] {
        let ask = Request { id: "work_plane".into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
        assert!(r.pad.propose(ask).is_err(), "{args}");
    }
}

/// Tab goes through the ways of a tool that works in 3D, and does nothing unseen to the drawing behind it at rest.
#[test]
fn tab_is_a_key_of_3d_only_with_a_tool_that_works_there() {
    let tab = |r: &Rig| r.pad.chrome().keys.iter().any(|k| k.chord.eq_ignore_ascii_case("tab"));
    let mut r = posts();
    assert!(!tab(&r), "at rest");
    for tool in ["work_plane", "rim", "shell", "move"] {
        run(&mut r, tool);
        assert!(tab(&r), "{tool}");
        run(&mut r, "select");
        assert!(!tab(&r), "after {tool}");
    }
}

#[test]
fn work_plane_keeps_the_chosen_marks_until_escape_or_a_change_of_way() {
    let mut r = posts();
    run(&mut r, "work_plane");
    r.cmd(r#"{"do":"cycle"}"#);
    refer(&mut r, r#","reference":[[5,0,20],[15,0,20]]"#);
    let a = Point3::new(5.0, 0.0, 20.0);
    let b = Point3::new(15.0, 0.0, 20.0);
    assert_eq!(r.pad.space().unwrap().edges, [[a, b]]);
    r.cmd(r#"{"do":"cycle"}"#);
    assert!(r.pad.space().is_none());
    refer(&mut r, r#","at":[5,0,20]"#);
    assert_eq!(r.pad.space().unwrap().picks, [a]);
    refer(&mut r, r#","at":[15,0,20]"#);
    assert_eq!(r.pad.space().unwrap().picks, [a, b]);
    refer(&mut r, r#","at":[25,0,20]"#);
    assert_eq!(r.pad.space().unwrap().picks, [a, b]);
    r.cmd(r#"{"do":"cancel"}"#);
    assert!(r.pad.space().is_none());
}

#[test]
fn work_plane_shows_the_face_only_in_the_scene_of_its_new_figure() {
    let mut r = posts();
    run(&mut r, "work_plane");
    r.pad.take_scene();
    let frame = r#"{"kind":"plane","origin":[90,40,30],"u":[0,1,0],"v":[0,0,1]}"#;
    let guide = "[[[17,23],[91,23]],[[91,23],[91,45]]]";
    refer(&mut r, &format!(r#","reference":{{"frame":{frame},"guide":{guide}}}"#));
    let delta = r.pad.take_scene();
    let line = delta
        .upserts
        .iter()
        .find(|up| up.parts.iter().any(|part| part.points().next() == Some(Point2::new(17.0, 23.0))))
        .expect("face outline");
    let handle = line.handle;
    assert!(r.pad.book().sheet(r.pad.active_sheet()).unwrap().items.is_empty());
    assert!(!r.pad.book().to_json().contains(guide));
    r.cmd(r#"{"do":"undo"}"#);
    assert!(r.pad.take_scene().removes.contains(&handle));
}

mod areas;
mod away;
mod both;
mod building;
mod drawn;
mod expected;
mod flat;
mod height;
mod lines;
mod panel;
mod pull;
mod scale;
mod transform;
mod turned;

/// V385: with a page open, on which no solid is made, a tool taken in 3D goes to a drawing by itself: on a phone the sheets are
/// far away, and every tap was refused.
#[test]
fn a_tool_taken_in_the_model_finds_a_drawing_where_a_page_is_open() {
    let mut r = posts();
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Page"}"#);
    let page = r.pad.active_sheet().clone();
    r.in_3d();
    let parts = r.pad.book().parts.len();
    run(&mut r, "box");
    assert_ne!(*r.pad.active_sheet(), page);
    for at in [[5000.0, 0.0, 0.0], [6000.0, 800.0, 0.0], [6000.0, 1700.0, 0.0]] {
        tap(&mut r, at);
    }
    assert_eq!(r.pad.book().parts.len(), parts + 1);

    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, page.0));
    r.in_3d();
    run(&mut r, "move");
    take(&mut r, 2);
    corner(&mut r, [2000.0, 0.0, 0.0]);
    tap(&mut r, [2000.0, 3000.0, 0.0]);
    assert_eq!(stands(&r)[2], [2000, 3000, 0]);
}

/// The same in 2D (2.11), for the tools that make a solid; what draws lines stays on the page.
#[test]
fn a_tool_for_solids_finds_a_drawing_from_a_page_in_2d() {
    let mut r = crate::rig::line::ludwig(ludwig_ops::modes::Mode::Design);
    for (tool, goes) in [("box", true), ("extrude", true), ("bar", true), ("line", false), ("rectangle", false)] {
        r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Page"}"#);
        let page = r.pad.active_sheet().clone();
        run(&mut r, tool);
        assert_eq!(*r.pad.active_sheet() != page, goes, "{tool}: {}", wants(&r));
    }
}

/// Beside 3D an empty page gives way to a drawing of the model, made if there is none, so that an outline becomes a solid at once
/// (V390); a page with something on it stays.
#[test]
fn an_empty_page_beside_the_solids_gives_way_to_a_drawing_of_the_model() {
    let mut r = crate::rig::line::ludwig(ludwig_ops::modes::Mode::Design);
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Page"}"#);
    let page = r.pad.active_sheet().clone();
    r.cmd(r#"{"do":"beside_solids"}"#);
    let plan = r.pad.active_sheet().clone();
    assert_ne!(plan, page, "one is made");
    assert!(ludwig_book::placed::stands(r.pad.book().sheet(&plan).unwrap()));

    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, page.0));
    r.cmd(r#"{"do":"beside_solids"}"#);
    assert_eq!(*r.pad.active_sheet(), plan, "the one that is there is taken");

    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, page.0));
    call(&mut r, "line", r#"{"refs":[[10,10],[60,10]]}"#);
    r.cmd(r#"{"do":"beside_solids"}"#);
    assert_eq!(*r.pad.active_sheet(), page, "a page that is drawn on stays");
}
