//! Lines of the building's grid picked on the drawing (DS6): a click takes one, the next one there all of them, Shift adds and
//! takes away, Delete removes what is picked.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::Point2;
use ludwig_sketchbook::gesture::Mods;

/// Lines 1 to 3, at 0, 400 and 700, and A, B, at 0 and 500, with Select in hand.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    grid(&mut r, r#"{"steps_across":"400 300","steps_up":"500"}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r
}

fn grid(r: &mut Rig, args: &str) {
    r.cmd(&format!(r#"{{"do":"row","id":"grid","sheet":"sill","args":{args}}}"#));
}

fn click(r: &mut Rig, x: f64, y: f64) {
    r.pick(Point2::new(x, y));
}

fn shift(r: &mut Rig, x: f64, y: f64) {
    r.mods = Mods { shift: true, ..Mods::default() };
    click(r, x, y);
    r.mods = Mods::default();
}

/// The names of the lines that are picked, `all` for the whole grid.
fn picked(r: &Rig) -> String {
    let status = r.pad.chrome().status;
    let Some(grid) = status.grid.and_then(|id| r.pad.book().grid(&id).cloned()) else { return "none".into() };
    if status.grid_lines.is_empty() {
        return "all".into();
    }
    let lines = grid.def.across.iter().chain(&grid.def.up).filter(|l| status.grid_lines.contains(&l.key));
    lines.map(|l| l.name.as_str()).collect::<Vec<_>>().join(" ")
}

fn names(r: &Rig) -> String {
    let def = &r.pad.book().live_grid().unwrap().def;
    def.across.iter().chain(&def.up).map(|l| l.name.as_str()).collect::<Vec<_>>().join(" ")
}

#[test]
fn a_click_takes_the_line_and_the_next_one_there_the_grid() {
    let mut r = rig();
    click(&mut r, 700.0, 250.0);
    assert_eq!(picked(&r), "3");
    click(&mut r, 700.0, 250.0);
    assert_eq!(picked(&r), "all");
    click(&mut r, 200.0, 500.0);
    assert_eq!(picked(&r), "B", "another line takes its place");
    click(&mut r, 200.0, 250.0);
    assert_eq!(picked(&r), "none");
}

#[test]
fn where_two_lines_cross_each_is_picked_in_turn() {
    let mut r = rig();
    let turn = [(); 4].map(|()| {
        click(&mut r, 700.0, 500.0);
        picked(&r)
    });
    assert_eq!(turn, ["3", "B", "all", "3"]);
}

#[test]
fn shift_adds_a_line_or_takes_it_away() {
    let mut r = rig();
    shift(&mut r, 700.0, 250.0);
    shift(&mut r, 0.0, 250.0);
    assert_eq!(picked(&r), "1 3");
    shift(&mut r, 700.0, 250.0);
    assert_eq!(picked(&r), "1");
    shift(&mut r, 0.0, 250.0);
    assert_eq!(picked(&r), "none");
    for (x, y) in [(0.0, 250.0), (400.0, 250.0), (700.0, 250.0), (200.0, 0.0), (200.0, 500.0)] {
        shift(&mut r, x, y);
    }
    assert_eq!(picked(&r), "all", "every line is the grid");
    shift(&mut r, 400.0, 250.0);
    assert_eq!(picked(&r), "1 3 A B");
}

#[test]
fn delete_removes_the_lines_and_one_undo_brings_them_back() {
    let mut r = rig();
    click(&mut r, 400.0, 250.0);
    shift(&mut r, 200.0, 500.0);
    r.cmd(r#"{"do":"delete"}"#);
    assert_eq!((names(&r), picked(&r)), ("1 3 A".into(), "none".into()));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(names(&r), "1 2 3 A B");
}

#[test]
fn a_locked_line_is_picked_but_not_removed() {
    let mut r = rig();
    grid(&mut r, r#"{"grid_line":"2","held":true}"#);
    click(&mut r, 400.0, 250.0);
    assert_eq!(picked(&r), "2");
    r.cmd(r#"{"do":"delete"}"#);
    assert_eq!(names(&r), "1 2 3 A B");
    assert_eq!(r.pad.chrome().notice.unwrap().text, "Line 2 is locked");
}
