//! Circle hatch and window hatch (H8): every closed region the circle sweeps over, or the window takes, is hatched
//! whole with its holes kept, one undo step a gesture.

use crate::rig::Rig;
use ludwig_book::model::{Body, Hatch, Item};
use ludwig_sketchbook::tool::catalogue::Control;

fn live(r: &Rig) -> Vec<Item> {
    r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().cloned().collect()
}

fn hatches(r: &Rig) -> Vec<Hatch> {
    live(r)
        .into_iter()
        .filter_map(|i| match i.body {
            Body::Hatch(h) => Some(h),
            _ => None,
        })
        .collect()
}

fn vertex(r: &mut Rig, x: f64, y: f64) {
    r.click(x, y);
    r.settle();
}

fn square(r: &mut Rig, x: f64, y: f64, s: f64) {
    vertex(r, x, y);
    vertex(r, x + s, y);
    vertex(r, x + s, y + s);
    for _ in 0..3 {
        r.click(x, y + s);
    }
    r.settle();
}

/// A large square with a small one inside it, and a square apart: three regions, the large one with a hole.
fn plan() -> Rig {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    square(&mut r, 100.0, 100.0, 300.0);
    square(&mut r, 200.0, 200.0, 50.0);
    square(&mut r, 500.0, 100.0, 100.0);
    assert_eq!(live(&r).len(), 3);
    r
}

#[test]
fn the_circle_hatches_every_region_it_sweeps_over_with_its_holes_in_one_step() {
    let mut r = plan();
    r.cmd(r#"{"do":"pick","tool":"circle_hatch"}"#);
    r.drag((150.0, 150.0), (550.0, 150.0));
    let laid = hatches(&r);
    assert_eq!(laid.len(), 2, "the large square and the square apart; the small one is out of reach");
    assert_eq!(laid.iter().map(|h| h.holes.len()).sum::<usize>(), 1, "the small square is cut out of the large");
    r.cmd(r#"{"do":"undo"}"#);
    assert!(hatches(&r).is_empty(), "one gesture, one undo step");
    // Through the small square: it is hatched too, and the regions tile.
    r.drag((150.0, 225.0), (550.0, 150.0));
    assert_eq!(hatches(&r).len(), 3);
}

#[test]
fn a_tap_of_the_circle_off_every_region_hatches_nothing() {
    let mut r = plan();
    r.cmd(r#"{"do":"pick","tool":"circle_hatch"}"#);
    vertex(&mut r, 700.0, 500.0);
    assert!(hatches(&r).is_empty());
    // Within the circle's reach of an edge counts, from outside too.
    vertex(&mut r, 610.0, 150.0);
    assert_eq!(hatches(&r).len(), 1);
}

#[test]
fn the_window_dragged_right_takes_regions_inside_it_and_left_those_it_touches() {
    let mut r = plan();
    r.cmd(r#"{"do":"pick","tool":"window_hatch"}"#);
    r.drag((90.0, 90.0), (410.0, 410.0));
    let laid = hatches(&r);
    assert_eq!(laid.len(), 2, "the large square and the small one inside; not the square apart");
    r.cmd(r#"{"do":"undo"}"#);
    // Right to left over the large square's edge and into the square apart, clear of the small one.
    r.drag((560.0, 150.0), (350.0, 180.0));
    let laid = hatches(&r);
    assert_eq!(laid.len(), 2);
    assert_eq!(laid.iter().map(|h| h.holes.len()).sum::<usize>(), 1);
    // A window inside the small square's hole touches only the small square.
    r.cmd(r#"{"do":"undo"}"#);
    r.drag((240.0, 210.0), (210.0, 240.0));
    let laid = hatches(&r);
    assert_eq!(laid.len(), 1);
    assert!(laid[0].holes.is_empty());
}

#[test]
fn a_hatched_region_is_one_region_still() {
    let mut r = plan();
    r.cmd(r#"{"do":"pick","tool":"window_hatch"}"#);
    r.drag((490.0, 90.0), (610.0, 210.0));
    r.drag((490.0, 90.0), (610.0, 210.0));
    assert_eq!(hatches(&r).len(), 2, "a hatch's ring is its line's: the square is one region, hatched once a gesture");
}

#[test]
fn the_circle_hatch_reads_the_radius_and_the_hatch_values() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"circle_hatch"}"#);
    let c = r.pad.chrome();
    assert_eq!(c.group, Some("hatch"));
    assert!(c.controls.contains(&Control::Radius) && c.controls.contains(&Control::Pattern));
    assert_eq!(c.wheel.map(|w| w.control), Some(Control::Radius), "the wheel and [ ] size the circle");
    r.cmd(r#"{"do":"pick","tool":"window_hatch"}"#);
    let c = r.pad.chrome();
    assert!(!c.controls.contains(&Control::Radius) && c.controls.contains(&Control::Outline));
}

/// A ring, a wall seen from above, with two faces in its hole that share the hole's edge and each other's.
fn wall_top() -> Rig {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    square(&mut r, 100.0, 100.0, 400.0);
    square(&mut r, 150.0, 150.0, 300.0);
    square(&mut r, 150.0, 150.0, 150.0);
    square(&mut r, 300.0, 300.0, 150.0);
    assert_eq!(live(&r).len(), 4);
    r
}

#[test]
fn a_ring_is_hatched_whole_when_the_faces_in_its_hole_share_its_edge() {
    let mut r = wall_top();
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    vertex(&mut r, 125.0, 300.0);
    let laid = hatches(&r);
    assert_eq!(laid.len(), 1, "the tap keeps the ring's hatch");
    assert_eq!(laid[0].holes.len(), 1, "the ring has one hole, and what lies in the hole is no other");
}

#[test]
fn a_hole_that_is_hatched_already_is_cut_out_once() {
    let mut r = plan();
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    vertex(&mut r, 225.0, 225.0);
    vertex(&mut r, 150.0, 150.0);
    let laid = hatches(&r);
    assert_eq!(laid.len(), 2);
    assert_eq!(laid.iter().map(|h| h.holes.len()).max(), Some(1), "the square and its hatch are one hole");
}

/// Comment R14: a fill, a thing apart from its outline, slid off it when it was dragged.
#[test]
fn a_fill_and_its_outline_go_together_whichever_is_dragged() {
    let mut r = plan();
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    vertex(&mut r, 550.0, 150.0);
    assert_eq!(hatches(&r).len(), 1);
    let at = |r: &Rig| -> Vec<_> { live(r).iter().map(|i| i.place.t).collect() };
    let rest = at(&r);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.click(550.0, 150.0);
    assert_eq!(r.pad.chrome().status.selected, 1, "what is picked is picked alone");
    r.drag((550.0, 150.0), (590.0, 150.0));
    let gone = |r: &Rig| at(r).iter().zip(&rest).filter(|(a, b)| (**a - **b).length() > 1.0).count();
    assert_eq!(gone(&r), 2, "the fill, and the outline round it");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(gone(&r), 0, "one step");
}
