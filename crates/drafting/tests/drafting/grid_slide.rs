//! Lines of the grid moved on the drawing (DS6): a drag takes the line, Enter or M begins without one, a number is how far.

use crate::grid_leads::{call, part, solid, stands};
use crate::rig::Rig;
use crate::rig::framed::framed;
use crate::rig::line::talk;
use ludwig_book::Point2;
use ludwig_book::paint::{Geom, PICKED_LIT};
use ludwig_book::places::PlaceId;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::taps::Pointer;
use ludwig_sketchbook::tool::Shift;

/// Lines 1 to 3, 6000 apart, and A, B, 5000 apart, a post where 2 and B cross and a wall on 2, all bound, with Select in hand.
pub(crate) fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    call(&mut r, "grid", r#"{"steps_across":"2x6000","steps_up":"5000","binds":"all"}"#);
    solid(&mut r, "Post", [5800.0, 4800.0, 6200.0, 5200.0]);
    solid(&mut r, "Wall", [5900.0, 1000.0, 6100.0, 3000.0]);
    for (name, role) in [("Post", "column"), ("Wall", "wall")] {
        let id = part(&r, name).meta.id.clone();
        call(&mut r, "describe", &format!(r#"{{"part":"{id}","role":"{role}"}}"#));
    }
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r
}

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn ev(r: &mut Rig, phase: Phase, x: f64, y: f64) {
    r.ev(phase, r.pad.viewport().to_screen(p(x, y)));
}

pub(crate) fn places(r: &Rig) -> Vec<f64> {
    let def = &r.pad.book().live_grid().unwrap().def;
    def.across.iter().chain(&def.up).map(|l| l.place).collect()
}

pub(crate) fn shift(r: &Rig) -> Option<Shift> {
    r.pad.grid_now().map(|(_, shift)| shift.clone())
}

fn hand(r: &Rig) -> (&'static str, usize) {
    let chrome = r.pad.chrome();
    (chrome.current, chrome.status.grid_lines.len())
}

/// The line called 2, picked at a spot where nothing else lies.
fn two(r: &mut Rig) {
    r.pick(p(6000.0, 4000.0));
    assert_eq!(hand(r), ("select", 1));
}

#[test]
fn a_drag_moves_the_line_square_to_itself_with_what_stands_on_it() {
    let mut r = rig();
    ev(&mut r, Phase::Down, 6000.0, 4000.0);
    ev(&mut r, Phase::Move, 6500.0, 3900.0);
    ev(&mut r, Phase::Move, 7000.0, 3700.0);
    let now = shift(&r).unwrap();
    assert_eq!((now.by, now.along), (1000.0, [1, 1, 0]));
    let went = ["Post", "Wall"].map(|name| (part(&r, name).id(), PlaceId(0), [1000.0, 0.0, 0.0]));
    assert_eq!(now.went, went, "3D shows them there");
    let beside = now.beside.map(|b| b.unwrap().1);
    assert_eq!(beside, [7000.0, 5000.0]);
    let lit = r.take_draft().unwrap().into_iter().find(|part| part.colour == PICKED_LIT).unwrap();
    let Geom::Rings(rings) = lit.geom else { panic!("no ground under what goes along") };
    assert_eq!(rings.len(), 2);
    assert_eq!(places(&r)[1], 6000.0, "nothing is kept before it is let go");
    ev(&mut r, Phase::Up, 7000.0, 3700.0);
    assert_eq!(places(&r), [0.0, 7000.0, 12_000.0, 0.0, 5000.0]);
    assert_eq!((stands(&r, "Post"), stands(&r, "Wall")), (vec![[6800.0, 4800.0]], vec![[6900.0, 1000.0]]));
    assert_eq!((hand(&r), shift(&r)), (("select", 1), None), "it stays chosen");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((places(&r)[1], stands(&r, "Post")), (6000.0, vec![[5800.0, 4800.0]]), "one step");
}

#[test]
fn a_line_between_takes_the_way_up_and_catches_what_is_there() {
    let mut r = rig();
    // The wall ends at 3000: near enough, B stands there.
    r.drag(p(3000.0, 5000.0), p(6000.0, 3010.0));
    assert_eq!(places(&r)[3..], [0.0, 3000.0]);
}

#[test]
fn a_locked_line_stays_and_says_so() {
    let mut r = rig();
    call(&mut r, "grid", r#"{"grid_line":"2","held":true}"#);
    r.drag(p(6000.0, 4000.0), p(7000.0, 4000.0));
    assert_eq!(r.pad.chrome().notice.unwrap().text, "Line 2 is locked");
    assert_eq!((places(&r)[1], hand(&r)), (6000.0, ("select", 1)));
}

#[test]
fn a_line_does_not_land_on_another() {
    let mut r = rig();
    r.drag(p(6000.0, 4000.0), p(12_000.0, 4000.0));
    assert_eq!(r.pad.chrome().notice.unwrap().text, "a line of the grid is there");
    assert_eq!((places(&r)[1], hand(&r)), (6000.0, ("select", 1)));
}

#[test]
fn enter_begins_and_takes_the_place_and_esc_puts_it_back() {
    let mut r = rig();
    two(&mut r);
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!(hand(&r), ("move", 1));
    ev(&mut r, Phase::Move, 7000.0, 4000.0);
    assert_eq!(shift(&r).unwrap().by, 1000.0);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!((places(&r)[1], hand(&r)), (6000.0, ("select", 1)), "back where it was, and chosen");
    r.cmd(r#"{"do":"finish"}"#);
    ev(&mut r, Phase::Move, 5000.0, 4000.0);
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!((places(&r)[1], hand(&r)), (5000.0, ("select", 1)));
    // From the command line with nothing typed too.
    r.cmd(r#"{"do":"typed","text":""}"#);
    assert_eq!(hand(&r), ("move", 1));
    r.cmd(r#"{"do":"cancel"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(hand(&r), ("select", 0));
}

#[test]
fn an_arrow_key_is_one_round_step_the_way_the_line_can_go() {
    let mut r = rig();
    let arrow = |r: &mut Rig, way: &str| r.cmd(&format!(r#"{{"do":"arrow","way":{way}}}"#));
    arrow(&mut r, "[1,0]");
    assert_eq!((places(&r)[1], hand(&r)), (6000.0, ("select", 0)), "nothing is chosen");
    two(&mut r);
    let px = 1.0 / r.pad.viewport().px_per_unit;
    arrow(&mut r, "[1,0]");
    let step = places(&r)[1] - 6000.0;
    assert!(
        step >= px && step < 2.51 * px && [1.0, 2.0, 5.0, 10.0, 20.0, 50.0].contains(&step),
        "{step} mm at {px} mm a px"
    );
    assert_eq!(
        (stands(&r, "Post"), hand(&r)),
        (vec![[5800.0 + step, 4800.0]], ("select", 1)),
        "what stands on it goes along"
    );
    arrow(&mut r, "[0,1]");
    assert_eq!((places(&r)[1], hand(&r)), (6000.0 + step, ("select", 1)), "it goes no other way");
    arrow(&mut r, "[-1,0]");
    assert_eq!(places(&r)[1], 6000.0);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(places(&r)[1], 6000.0 + step, "each is a step of its own");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(places(&r)[1], 6000.0, "and an arrow for nothing is none");
    two(&mut r);
    call(&mut r, "grid", r#"{"grid_line":"2","held":true}"#);
    arrow(&mut r, "[1,0]");
    assert_eq!(r.pad.chrome().notice.unwrap().text, "Line 2 is locked");
    assert_eq!((places(&r)[1], hand(&r)), (6000.0, ("select", 1)));
}

#[test]
fn a_chosen_line_says_where_it_is() {
    let mut r = rig();
    // After these it says that Tab goes on to the whole grid.
    let said = |r: &Rig| talk(r).wants.split(" · 1 of").next().unwrap().to_string();
    two(&mut r);
    assert_eq!(
        said(&r),
        "Grid line 2, 6\u{2009}000 mm from line 1 · Enter or an arrow key moves it · Delete removes it"
    );
    call(&mut r, "grid", r#"{"grid_line":"2","held":true}"#);
    assert_eq!(said(&r), "Grid line 2, 6\u{2009}000 mm from line 1, locked · Delete removes it");
    r.cmd(r#"{"do":"cancel"}"#);
    r.pick(p(3000.0, 0.0));
    assert_eq!(
        said(&r).split(" · ").next(),
        Some("Grid line A, 5\u{2009}000 mm from line B"),
        "the first counts from the next"
    );
    r.mods.shift = true;
    r.pick(p(12_000.0, 4000.0));
    assert_eq!(said(&r), "Grid lines 3, A · Enter or an arrow key moves them · Delete removes them");
}

#[test]
fn a_number_is_how_far_the_way_the_pointer_has_it_go() {
    let mut r = rig();
    two(&mut r);
    r.cmd(r#"{"do":"run","id":"move"}"#);
    r.cmd(r#"{"do":"typed","text":"800"}"#);
    assert_eq!((places(&r)[1], hand(&r)), (6800.0, ("select", 1)));
    ev(&mut r, Phase::Down, 6800.0, 4000.0);
    ev(&mut r, Phase::Move, 6000.0, 4000.0);
    r.cmd(r#"{"do":"typed","text":"300"}"#);
    assert_eq!(places(&r)[1], 6500.0);
    ev(&mut r, Phase::Up, 6000.0, 4000.0);
    assert_eq!((places(&r)[1], hand(&r)), (6500.0, ("select", 1)), "letting go after it does nothing more");
}

#[test]
fn picked_lines_of_a_row_go_together_and_the_others_stay() {
    let mut r = rig();
    two(&mut r);
    r.mods.shift = true;
    r.pick(p(12_000.0, 4000.0));
    r.pick(p(3000.0, 0.0));
    r.mods.shift = false;
    r.drag(p(12_000.0, 4000.0), p(13_000.0, 4000.0));
    assert_eq!(places(&r), [0.0, 7000.0, 13_000.0, 0.0, 5000.0]);
}

#[test]
fn tab_leaves_what_stands_on_it() {
    let mut r = rig();
    two(&mut r);
    r.cmd(r#"{"do":"finish"}"#);
    ev(&mut r, Phase::Move, 7000.0, 4000.0);
    r.cmd(r#"{"do":"cycle"}"#);
    assert_eq!(shift(&r).unwrap().along, [0; 3]);
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!((places(&r)[1], stands(&r, "Post")), (7000.0, vec![[5800.0, 4800.0]]));
}

#[test]
fn a_finger_moves_only_a_line_that_is_picked() {
    let mut r = rig();
    r.pointer = Pointer::Touch;
    let drag = |r: &mut Rig| {
        r.finger(1, Phase::Down, r.pad.viewport().to_screen(p(6000.0, 4000.0)));
        r.finger(1, Phase::Move, r.pad.viewport().to_screen(p(6500.0, 4000.0)));
        r.finger(1, Phase::Move, r.pad.viewport().to_screen(p(7000.0, 4000.0)));
        r.finger(1, Phase::Up, r.pad.viewport().to_screen(p(7000.0, 4000.0)));
    };
    drag(&mut r);
    assert_eq!(places(&r)[1], 6000.0);
    r.cmd(r#"{"do":"cancel"}"#);
    two(&mut r);
    drag(&mut r);
    assert_eq!(places(&r)[1], 7000.0);
}

#[test]
fn the_command_before_a_drag_is_still_the_one_enter_starts_again() {
    let mut r = rig();
    r.cmd(r#"{"do":"run","id":"line"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    r.drag(p(6000.0, 4000.0), p(7000.0, 4000.0));
    r.cmd(r#"{"do":"cancel"}"#);
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!(hand(&r).0, "line");
    assert!(part(&r, "Post").def.places.len() == 1);
}
