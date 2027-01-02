//! What was selected before a command is what it works on (V219): it goes straight on to its places or numbers, or says why it
//! cannot. No command drops it in silence.

use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use crate::rig::line::{tools, typed};
use crate::rig::p;
use ludwig_book::edit::Edit;
use ludwig_book::json;
use ludwig_book::model::{Body, How, ItemId, Part, Path};
use ludwig_drafting::refs::TOL;
use ludwig_ops::modes::Mode;
use ludwig_plane::path::{Path as PlanePath, Span};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Request;
use std::collections::BTreeSet;

fn path(points: &[Point2]) -> Body {
    let spans: Vec<Span> = points[1..].iter().map(|to| Span::Line { to: *to }).collect();
    Body::Path(Path::new(PlanePath::new(points[0], &spans, TOL).unwrap(), 1.0))
}

fn rectangle(a: Point2, b: Point2) -> Body {
    path(&[a, p(b.x, a.y), b, p(a.x, b.y), a])
}

/// A figure with a frame, its opening, a wing across the frame's right side, a tower clear of them, and a line at the left.
fn rig() -> Rig {
    let mut r = framed();
    let pen = r.pad.style().pen;
    let add =
        |(id, body): (&str, Body)| Edit::Add { sheet: sid("frame"), id: ItemId(id.into()), pen, layer: None, body };
    let more = [
        ("wing", rectangle(p(1150.0, 0.0), p(2000.0, 150.0))),
        ("tower", rectangle(p(2500.0, 0.0), p(3000.0, 500.0))),
        ("axis", path(&[p(-500.0, 0.0), p(-500.0, 1000.0)])),
    ];
    commit(&mut r, more.map(add).into());
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.in_2d();
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r
}

fn run(r: &mut Rig, id: &str) {
    r.cmd(&format!(r#"{{"do":"run","id":"{id}"}}"#));
}

fn measure(r: &mut Rig, n: f64) {
    r.cmd(&format!(r#"{{"do":"text","text":"{n}"}}"#));
    enter(r);
}

fn enter(r: &mut Rig) {
    r.cmd(r#"{"do":"finish"}"#);
}

fn notice(r: &Rig) -> Option<String> {
    r.pad.chrome().notice.map(|n| n.text)
}

fn parts(r: &Rig) -> Vec<&Part> {
    r.pad.book().parts.iter().filter(|p| !p.meta.deleted).collect()
}

/// What is there: each thing on the sheet and each part, with how many are one with it.
fn there(r: &Rig) -> Vec<(String, usize)> {
    let items = r.drawn().iter().map(|i| (i.meta.id.clone(), 0)).collect::<Vec<_>>();
    items.into_iter().chain(parts(r).iter().map(|p| (p.meta.id.clone(), 1 + p.def.with.len()))).collect()
}

fn undone(r: &mut Rig, before: &[(String, usize)]) {
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(there(r), before, "one undo takes all of it back");
}

const ALL: [Point2; 2] = [Point2::new(-700.0, 1600.0), Point2::new(3200.0, -200.0)];
const TOWER: [Point2; 2] = [Point2::new(2300.0, 700.0), Point2::new(3200.0, -200.0)];

/// What draws something new, or only shows or moves the page: it has no use for what is selected, and nothing to say of it.
const DRAWS: &str = "line construction_line circle arc ellipse spiral smooth_curve rectangle polygon polyline cut_paper scissors \
    screen_print laser neon leds typewriter dimension leader level_mark text place_view part_list place_block section \
    elevation floor_plan grid bar types stair panel box cylinder cone sphere ring helix free pan pencil pen ink brush marker chalk pastel charcoal ink_wash coffee watercolour spray oil acrylic knife hair bristle tape stencil eraser circle_eraser window_eraser compass sticky edit_paper \
    work_plane move_drawing recipe";

#[test]
fn every_command_works_on_what_was_selected_or_says_why_not() {
    let mut silent = BTreeSet::new();
    for (_, e) in tools().into_iter().filter(|(mode, _)| *mode != Mode::Sketch) {
        let mut r = rig();
        r.drag(ALL[0], ALL[1]);
        let was = r.pad.chrome();
        assert_eq!(was.status.selected, 5);
        run(&mut r, e.id);
        let now = r.pad.chrome();
        // Restore waits for nothing: where nothing was taken apart it says so and is put down.
        assert_eq!(now.current, if e.id == "restore" { "select" } else { e.id });
        let told = now.notice.map(|n| n.seq) != was.notice.map(|n| n.seq) || now.talk.wants.contains("selected");
        if now.status.selected == 0 && !now.can_undo && !told {
            silent.insert(e.id);
        }
    }
    let draws: BTreeSet<&str> = DRAWS.split_whitespace().collect();
    assert_eq!(silent, draws);
}

#[test]
fn extrude_makes_one_part_of_each_outline_selected_with_its_holes() {
    let mut r = rig();
    r.drag(ALL[0], ALL[1]);
    let before = there(&r);
    run(&mut r, "extrude");
    measure(&mut r, 3000.0);
    let made: Vec<_> = parts(&r).iter().map(|p| (p.def.name.clone(), p.def.outline.0.clone())).collect();
    let of = |n: usize, id: &str| (format!("Part {n}"), id.to_owned());
    assert_eq!(made, [of(1, "outline"), of(2, "wing"), of(3, "tower")], "the opening is a hole, the line is none");
    assert_eq!(parts(&r)[0].def.holes, [ItemId("opening".into())]);
    assert!(parts(&r).iter().all(|p| p.def.how == How::Depth(3000.0)));
    assert_eq!(notice(&r).as_deref(), Some("3 parts are made: they show in 3D"));
    undone(&mut r, &before);
}

#[test]
fn extrude_takes_its_depth_from_one_place_to_another() {
    let mut r = rig();
    r.drag(TOWER[0], TOWER[1]);
    run(&mut r, "extrude");
    r.tap(p(2200.0, 1000.0));
    assert!(parts(&r).is_empty(), "the first place is where it is measured from");
    r.tap(p(2200.0, 1500.0));
    let [part] = parts(&r)[..] else { panic!("one part") };
    let How::Depth(depth) = part.def.how else { panic!("a depth") };
    assert!((depth - 500.0).abs() <= 10.0, "{depth}");
}

#[test]
fn revolve_turns_what_was_selected_about_the_line_picked() {
    let mut r = rig();
    r.drag(TOWER[0], TOWER[1]);
    run(&mut r, "revolve");
    r.tap(p(-500.0, 400.0));
    let [part] = parts(&r)[..] else { panic!("one part") };
    assert_eq!(part.def.outline.0, "tower");
}

#[test]
fn hatch_and_combine_are_made_by_enter() {
    let mut r = rig();
    r.drag(ALL[0], ALL[1]);
    let before = there(&r);
    let items = r.drawn().len();
    run(&mut r, "hatch");
    assert_eq!(there(&r), before, "nothing is laid before Enter");
    enter(&mut r);
    assert_eq!(r.drawn().len(), items + 3);
    undone(&mut r, &before);

    let mut r = rig();
    r.drag(p(-100.0, 1600.0), p(2200.0, -200.0));
    let before = there(&r);
    run(&mut r, "combine");
    enter(&mut r);
    let left: Vec<String> = r.drawn().iter().map(|i| i.meta.id.clone()).collect();
    assert!(left.contains(&"outline".into()) && !left.contains(&"wing".into()), "{left:?}");
    undone(&mut r, &before);
}

#[test]
fn area_adds_up_what_was_selected() {
    let mut r = rig();
    r.drag(TOWER[0], TOWER[1]);
    run(&mut r, "area");
    let says = r.pad.chrome().talk.wants;
    assert!(says.starts_with("What was selected: 0.25 m²"), "{says}");
}

/// S6: the sign at the place goes with the next move, so what was read stays in the command line as well.
#[test]
fn an_area_read_by_a_press_stays_in_the_command_line() {
    let mut r = rig();
    run(&mut r, "area");
    r.tap(p(2750.0, 250.0));
    let read = r.pad.chrome().line.said.last().map(|s| s.text.clone()).unwrap_or_default();
    assert!(read.ends_with("m²"), "{read}");
    let lines = |r: &Rig| r.pad.chrome().line.said.iter().filter(|s| s.text.contains("m²")).count();
    let before = lines(&r);
    typed(&mut r, "2750,250");
    assert_eq!(lines(&r), before + 1, "typed, it is said once: {:?}", r.pad.chrome().line.said);
}

#[test]
fn one_path_goes_straight_to_its_side_its_break_or_its_parts() {
    let mut r = rig();
    r.drag(TOWER[0], TOWER[1]);
    run(&mut r, "offset");
    assert_eq!(r.pad.chrome().talk.wants, "Pick the side to offset to");
    let items = r.drawn().len();
    r.tap(p(2750.0, 250.0));
    assert_eq!(r.drawn().len(), items + 1);

    let mut r = rig();
    r.drag(p(-700.0, 1200.0), p(-300.0, -200.0));
    run(&mut r, "break");
    let items = r.drawn().len();
    r.tap(p(-500.0, 500.0));
    assert_eq!(r.drawn().len(), items + 1, "two lines of one");

    let mut r = rig();
    r.drag(p(-700.0, 1200.0), p(-300.0, -200.0));
    run(&mut r, "equal_parts");
    enter(&mut r);
    let Some(item) = r.drawn().into_iter().find(|i| i.meta.id == "axis") else { panic!("it is still there") };
    assert_eq!(crate::rig::path(&item).spans().count(), 2);
}

/// Three parts, of the frame, the wing and the tower.
fn built() -> Rig {
    let mut r = rig();
    r.drag(ALL[0], ALL[1]);
    run(&mut r, "extrude");
    measure(&mut r, 3000.0);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r
}

#[test]
fn a_part_is_selected_by_its_outline() {
    let mut r = built();
    r.drag(ALL[0], ALL[1]);
    let before = there(&r);
    run(&mut r, "union");
    assert_eq!(parts(&r)[0].def.with.len(), 2, "the first is one with the two others");
    undone(&mut r, &before);

    let mut r = built();
    r.drag(ALL[0], ALL[1]);
    run(&mut r, "subtract");
    assert_eq!(notice(&r).as_deref(), Some("pick the part to change first, then each other one"));

    let mut r = built();
    r.drag(TOWER[0], TOWER[1]);
    run(&mut r, "shell");
    enter(&mut r);
    let hollow: Vec<bool> = parts(&r).iter().map(|p| p.def.finish != Default::default()).collect();
    assert_eq!(hollow, [false, false, true]);

    let mut r = built();
    r.drag(TOWER[0], TOWER[1]);
    run(&mut r, "delete_solid");
    assert_eq!(parts(&r).len(), 2);
}

/// Three parts in 3D with nothing in hand; the tower stands in three places.
pub fn in_space() -> Rig {
    let mut r = built();
    let tower = parts(&r)[2].meta.id.clone();
    let args = json::parse(&format!(r#"{{"part":"{tower}","columns":3,"rows":1,"spacing":[1000,0]}}"#)).unwrap();
    let ask = Request { id: "array".into(), args, checks: vec![], layer: None };
    r.pad.propose(ask).unwrap();
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    r.in_3d();
    r
}

/// Picks the n-th part, at one of its places, beside those that are picked.
pub fn pick(r: &mut Rig, n: usize, place: usize) {
    let part = parts(r)[n];
    let (id, place) = (part.meta.id.clone(), part.def.places.get(place).unwrap().id.0);
    r.cmd(&format!(r#"{{"do":"part","part":"{id}","place":{place},"more":true}}"#));
}

#[test]
fn solids_picked_in_space_go_to_the_command_that_starts() {
    let mut r = in_space();
    pick(&mut r, 0, 0);
    pick(&mut r, 1, 0);
    let before = there(&r);
    run(&mut r, "union");
    assert_eq!(parts(&r)[0].def.with.len(), 1);
    undone(&mut r, &before);

    let mut r = in_space();
    pick(&mut r, 0, 0);
    run(&mut r, "subtract");
    pick(&mut r, 1, 0);
    assert_eq!(parts(&r)[0].def.with.len(), 1, "the one picked before is the one that changes");

    let mut r = in_space();
    pick(&mut r, 0, 0);
    pick(&mut r, 1, 0);
    run(&mut r, "shell");
    enter(&mut r);
    let hollow: Vec<bool> = parts(&r).iter().map(|p| p.def.finish != Default::default()).collect();
    assert_eq!(hollow, [true, true, false]);

    let mut r = in_space();
    pick(&mut r, 0, 0);
    pick(&mut r, 1, 0);
    run(&mut r, "split");
    assert_eq!(notice(&r).as_deref(), Some("one part is split at a time: pick it"));
}

#[test]
fn delete_takes_just_the_places_that_were_picked() {
    let mut r = in_space();
    pick(&mut r, 1, 0);
    pick(&mut r, 2, 0);
    pick(&mut r, 2, 2);
    let last = parts(&r)[2].def.places.get(1).unwrap().id;
    let before = there(&r);
    run(&mut r, "delete_solid");
    let left: Vec<_> = parts(&r).iter().map(|p| (p.def.name.clone(), p.def.places.len())).collect();
    assert_eq!(left, [("Part 1".to_owned(), 1), ("Part 3".to_owned(), 1)]);
    assert_eq!(parts(&r)[1].def.places.first().unwrap().id, last);
    undone(&mut r, &before);
    assert_eq!(parts(&r)[2].def.places.len(), 3);
}
