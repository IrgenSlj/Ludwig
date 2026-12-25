//! The building's grid by hand (A3, V228): its corner by a click, then line by line, as far as is typed or where a click falls.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::Point2;
use ludwig_book::grid::{GridDef, GridLine};
use ludwig_book::json;
use ludwig_sketchbook::gesture::Phase;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// The tool in hand on an empty plan.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r.cmd(r#"{"do":"run","id":"grid"}"#);
    r
}

fn point(r: &mut Rig, at: Point2) {
    r.ev(Phase::Move, r.pad.viewport().to_screen(at));
}

fn typed(r: &mut Rig, text: &str) {
    r.cmd(&format!(r#"{{"do":"typed","text":"{text}"}}"#));
}

fn def(r: &Rig) -> &GridDef {
    &r.pad.book().live_grid().expect("a grid").def
}

fn row(lines: &[GridLine]) -> Vec<(&str, f64)> {
    lines.iter().map(|l| (&*l.name, l.place)).collect()
}

#[test]
fn a_corner_is_clicked_and_the_steps_are_typed_to_the_right_and_up() {
    let mut r = rig();
    r.pick(p(0.0, 0.0));
    let corner = {
        assert!(r.pad.book().live_grid().is_none(), "a corner alone is no grid");
        point(&mut r, p(2000.0, 300.0));
        assert!(!r.pad.take_scene().draft.unwrap().parts.is_empty(), "seen before it is made");
        typed(&mut r, "6000");
        def(&r).corner
    };
    assert!(corner.distance(p(0.0, 0.0)) < 60.0, "{corner:?}");
    typed(&mut r, "4500");
    point(&mut r, p(corner.x + 10_500.0, corner.y + 2000.0));
    typed(&mut r, "5000");
    assert_eq!(row(&def(&r).across), [("1", 0.0), ("2", 6000.0), ("3", 10_500.0)]);
    assert_eq!(row(&def(&r).up), [("A", 0.0), ("B", 5000.0)]);
    // Each is one step of undo, and the hand goes on from what is left.
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((def(&r).across.len(), def(&r).up.len()), (3, 1));
    point(&mut r, p(corner.x + 10_500.0, corner.y + 2000.0));
    typed(&mut r, "3000");
    assert_eq!(row(&def(&r).up), [("A", 0.0), ("B", 3000.0)]);
}

#[test]
fn many_equal_steps_are_one_number_and_one_undo() {
    let mut r = rig();
    r.pick(p(0.0, 0.0));
    typed(&mut r, "times 4");
    point(&mut r, p(2000.0, 300.0));
    typed(&mut r, "6000");
    let places: Vec<f64> = def(&r).across.iter().map(|l| l.place).collect();
    assert_eq!(places, [0.0, 6000.0, 12_000.0, 18_000.0, 24_000.0]);
    r.cmd(r#"{"do":"undo"}"#);
    assert!(r.pad.book().live_grid().is_none());
}

#[test]
fn a_click_sets_a_line_where_it_falls_and_between_two_that_are_there() {
    let mut r = rig();
    r.pick(p(0.0, 0.0));
    r.pick(p(2000.0, 200.0));
    let at = def(&r).across[1].place;
    assert!((at - 2000.0).abs() < 60.0, "{at}");
    // The next one between them has the next free name; the row stays in order.
    r.pick(p(1000.0, 200.0));
    let names: Vec<&str> = def(&r).across.iter().map(|l| &*l.name).collect();
    assert_eq!(names, ["1", "3", "2"]);
    // On a line that is there nothing is made.
    r.pick(p(at, 600.0));
    assert_eq!(def(&r).across.len(), 3);
}

#[test]
fn a_new_grid_is_turned_by_a_number_and_its_lines_go_with_it() {
    let mut r = rig();
    typed(&mut r, "turned 90");
    r.pick(p(0.0, 0.0));
    let corner = p(26.0, 20.0);
    // Its right is up on the sheet now.
    point(&mut r, p(corner.x, corner.y + 2000.0));
    typed(&mut r, "6000");
    let def = def(&r);
    assert_eq!((def.turned, def.across.len(), def.up.len()), (90.0, 2, 1));
    assert_eq!(def.across[1].place, 6000.0);
}

/// The pointer says once which way, and a step typed while it rests goes on so, however near the last line then is (V240).
#[test]
fn steps_go_on_the_same_way_while_the_pointer_rests() {
    let mut r = rig();
    r.pick(p(0.0, 0.0));
    point(&mut r, p(7000.0, 4000.0));
    for _ in 0..3 {
        typed(&mut r, "6000");
    }
    assert_eq!(row(&def(&r).across), [("1", 0.0), ("2", 6000.0), ("3", 12_000.0), ("4", 18_000.0)]);
    assert_eq!(def(&r).up.len(), 1);
    // A click is a step too: what is typed after it goes on from there.
    point(&mut r, p(17_000.0, 5000.0));
    r.pick(p(17_000.0, 5000.0));
    typed(&mut r, "2500");
    let up = &def(&r).up;
    assert!(up.len() == 3 && (up[2].place - up[1].place - 2500.0).abs() < 1e-6, "{up:?}");
}

#[test]
fn several_steps_are_typed_in_one_go() {
    for (text, wanted) in [
        ("6000,6000,4500", vec![0.0, 6000.0, 12_000.0, 16_500.0]),
        ("6000,4500", vec![0.0, 6000.0, 10_500.0]),
        ("3x6000", vec![0.0, 6000.0, 12_000.0, 18_000.0]),
        ("2x6000,3000", vec![0.0, 6000.0, 12_000.0, 15_000.0]),
    ] {
        let mut r = rig();
        r.pick(p(0.0, 0.0));
        point(&mut r, p(2000.0, 300.0));
        typed(&mut r, text);
        assert_eq!(def(&r).across.iter().map(|l| l.place).collect::<Vec<_>>(), wanted, "{text}");
        r.cmd(r#"{"do":"undo"}"#);
        assert!(r.pad.book().live_grid().is_none(), "one step");
    }
    let mut r = rig();
    // The corner is a place, and what goes nowhere says how steps are written.
    typed(&mut r, "0,0");
    point(&mut r, p(2000.0, 300.0));
    typed(&mut r, "6000,0");
    assert!(r.pad.book().live_grid().is_none());
    assert!(json::to_string(&r.pad.chrome()).contains("write steps in mm"));
    typed(&mut r, "6000");
    assert_eq!(def(&r).corner, p(0.0, 0.0));
}

#[test]
fn its_key_is_lit_while_it_runs() {
    let mut r = rig();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    r.cmd(r#"{"do":"run","id":"grid"}"#);
    let lit: Vec<_> = r.pad.chrome().groups.iter().filter(|g| g.on).map(|g| (g.id, g.last)).collect();
    assert_eq!(lit, [("solids", "grid")]);
}
