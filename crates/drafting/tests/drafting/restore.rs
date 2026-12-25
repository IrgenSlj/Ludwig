//! Restore (V232, G10): what was taken apart is whole again from its pieces as they lie now, and what no longer fits is named.

use crate::grid_leads::{ask, call};
use crate::rig::Rig;
use crate::rig::framed::{framed, sid};
use ludwig_book::grid::{GridDef, GridLine};
use ludwig_book::model::{Body, Item};

fn grid() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    call(&mut r, "grid", r##"{"steps_across":"4000 3000","steps_up":"5000","binds":"all","colour":"#c02020"}"##);
    r
}

fn def(r: &Rig) -> GridDef {
    r.pad.book().live_grid().expect("a grid").def.clone()
}

fn row(lines: &[GridLine]) -> Vec<(&str, f64)> {
    lines.iter().map(|l| (&*l.name, l.place)).collect()
}

/// The pieces on the sheet in hand: line, circle and name of 1, 2, 3, A and B.
fn pieces(r: &Rig) -> Vec<Item> {
    r.pad.book().sheet(&sid("sill")).unwrap().live().filter(|i| i.tied.is_some()).cloned().collect()
}

fn id(r: &Rig, n: usize) -> String {
    pieces(r)[n].meta.id.clone()
}

fn restore(r: &mut Rig, piece: &str) -> String {
    call(r, "restore", &format!(r#"{{"items":["{piece}"]}}"#)).join(" ")
}

#[test]
fn an_exploded_grid_comes_back_as_it_was() {
    let mut r = grid();
    let was = def(&r);
    call(&mut r, "take_apart", r#"{"grid":"Grid"}"#);
    let one = id(&r, 4);
    let said = restore(&mut r, &one);
    assert_eq!(def(&r), was, "its names, places, look and what goes along");
    assert_eq!(said, "Grid is whole again");
    let tied = |s: &ludwig_book::model::Sheet| s.live().any(|i| i.tied.is_some());
    assert!(!r.pad.book().sheets.iter().any(tied), "no piece is left on any figure");
    r.cmd(r#"{"do":"undo"}"#);
    assert!(r.pad.book().live_grid().is_none() && pieces(&r).len() == 15);
}

#[test]
fn a_moved_line_comes_back_at_its_new_place_and_a_deleted_one_not() {
    let mut r = grid();
    call(&mut r, "take_apart", r#"{"grid":"Grid"}"#);
    let (two, three, b) = (id(&r, 3), id(&r, 6), id(&r, 12));
    // One line of a group is moved by itself once the group is dissolved: what they were is still known.
    call(&mut r, "ungroup", &format!(r#"{{"items":["{two}"]}}"#));
    call(&mut r, "move", &format!(r#"{{"items":["{two}"],"base":[0,0],"target":[500,0]}}"#));
    call(&mut r, "delete", &format!(r#"{{"items":["{three}"]}}"#));
    let said = restore(&mut r, &b);
    assert_eq!(row(&def(&r).across), [("1", 0.0), ("2", 4500.0)]);
    assert_eq!(row(&def(&r).up), [("A", 0.0), ("B", 5000.0)]);
    assert!(said.contains("2 went from 4000 to 4500") && said.contains("3 is left out"), "{said}");
}

#[test]
fn a_deleted_grid_comes_back_by_its_name() {
    let mut r = grid();
    let was = def(&r);
    call(&mut r, "grid", r#"{"remove":true}"#);
    assert!(ask(&mut r, "restore", r#"{"grid":"Barn"}"#).unwrap_err().contains("no grid called Barn"));
    call(&mut r, "restore", r#"{"grid":"grid"}"#);
    assert_eq!(def(&r), was);
}

#[test]
fn a_turned_line_stays_and_its_line_is_where_it_was() {
    let mut r = grid();
    call(&mut r, "take_apart", r#"{"grid":"Grid"}"#);
    let (two, name) = (id(&r, 3), id(&r, 2));
    call(&mut r, "ungroup", &format!(r#"{{"items":["{two}"]}}"#));
    call(&mut r, "rotate", &format!(r#"{{"items":["{two}"],"base":[0,0],"degrees":10}}"#));
    call(&mut r, "text", &format!(r#"{{"item":"{name}","text":"X"}}"#));
    let said = restore(&mut r, &two);
    assert_eq!(row(&def(&r).across), [("X", 0.0), ("2", 4000.0), ("3", 7000.0)]);
    assert!(said.contains("1 is X now") && said.contains("2 is where it was"), "{said}");
    assert!(r.drawn().iter().any(|i| i.meta.id == two), "the turned line is a plain one");
    // All of it deleted, it comes back by its name as it was.
    r.cmd(r#"{"do":"undo"}"#);
    let all: Vec<String> = r.drawn().iter().map(|i| i.meta.id.clone()).collect();
    call(&mut r, "delete", &format!(r#"{{"items":["{}"]}}"#, all.join(r#"",""#)));
    call(&mut r, "restore", r#"{"grid":"Grid"}"#);
    assert_eq!((def(&r).across.len(), def(&r).up.len()), (3, 2));
}

/// The second kind of thing, by the same module: a copy of a block.
#[test]
fn a_copy_of_a_block_comes_back_and_what_changed_stays() {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    let line = |r: &mut Rig, refs: &str| {
        call(r, "line", &format!(r#"{{"refs":{refs}}}"#));
        r.drawn().last().unwrap().meta.id.clone()
    };
    let all: Vec<String> =
        ["[[0,0],[0,900]]", "[[0,900],[900,900]]", "[[900,900],[900,0]]"].map(|s| line(&mut r, s)).into();
    call(&mut r, "make_block", &format!(r#"{{"items":["{}"],"base":[0,0],"name":"Frame"}}"#, all.join(r#"",""#)));
    let copy = r.drawn().last().unwrap().clone();
    call(&mut r, "take_apart", &format!(r#"{{"item":"{}"}}"#, copy.meta.id));
    let made: Vec<String> = r.drawn().iter().rev().take(3).map(|i| i.meta.id.clone()).collect();
    call(&mut r, "delete", &format!(r#"{{"items":["{}"]}}"#, made[1]));
    let said = restore(&mut r, &made[0]);
    let back = r.drawn().last().unwrap().clone();
    assert!(matches!(&back.body, Body::View(v) if v.copy) && back.body == copy.body && back.place == copy.place);
    assert!(said.contains("Frame again") && said.contains("1 that had changed or gone"), "{said}");
    assert!(made.iter().all(|id| r.drawn().iter().all(|i| i.meta.id != *id)), "its lines are the copy's again");
}
