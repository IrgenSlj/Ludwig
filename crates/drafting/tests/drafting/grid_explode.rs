//! Explode of a grid (G9): it becomes plain lines and names on every plan that shows it, a group on each, and ends.

use crate::grid_leads::{ask, call, solid, stands};
use crate::rig::Rig;
use crate::rig::framed::{framed, sid};
use ludwig_book::Point2;
use ludwig_book::beside;
use ludwig_book::cache::Derived;
use ludwig_book::json;
use ludwig_book::model::{Body, Book, Item, SheetId};
use ludwig_sketchbook::pad::Request;

/// Two plans, three lines across and two up, and a post on a crossing that goes along.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    call(&mut r, "grid", r##"{"steps_across":"400 300","steps_up":"500","binds":"all","colour":"#c02020"}"##);
    solid(&mut r, "Post", [350.0, 450.0, 450.0, 550.0]);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.cmd(r#"{"do":"run","id":"zoom_all"}"#);
    r
}

/// The box round each mark, its thickness and its colour, whatever its id.
fn seen(book: &Book, items: &[Item]) -> Vec<String> {
    let one = |i: &Item| {
        let b = Derived::of(book, i).bounds.unwrap();
        let ink = book.ink(i);
        format!("{:.2} {:.2} {:.2} {:.2} {:?} {:?}", b.min.x, b.min.y, b.max.x, b.max.y, ink.pen, i.dash)
    };
    items.iter().map(one).collect()
}

fn shown(book: &Book, sheet: &SheetId) -> Vec<Item> {
    beside::of_figure(book, book.sheet(sheet).unwrap(), None)
}

fn grouped(book: &Book, sheet: &SheetId) -> Vec<Item> {
    book.sheet(sheet).unwrap().live().filter(|i| i.tied.is_some()).cloned().collect()
}

#[test]
fn the_pieces_lie_where_the_grid_showed_them_on_every_figure() {
    let mut r = rig();
    let ids: Vec<SheetId> = r.pad.book().sheets.iter().map(|s| s.id()).collect();
    let before = r.pad.book().clone();
    let said = call(&mut r, "take_apart", r#"{"grid":"grid"}"#).join(" ");
    let mut figures = 0;
    for id in &ids {
        let (was, now) = (shown(&before, id), grouped(r.pad.book(), id));
        assert_eq!(seen(&before, &was), seen(r.pad.book(), &now), "{id:?}");
        figures += usize::from(!was.is_empty());
        // One group, so one pick takes them all.
        assert!(now.iter().all(|i| i.tied == now[0].tied));
        assert!(shown(r.pad.book(), id).is_empty(), "the grid is no more");
    }
    let names = grouped(r.pad.book(), &sid("sill"));
    assert_eq!(names.iter().filter(|i| matches!(i.body, Body::Note(_))).count(), 5);
    assert!(said.contains(&format!("{figures} figure")) && said.contains("nothing goes along"), "{said}");
    assert!(r.pad.book().live_grid().is_none());
    assert_eq!(stands(&r, "Post"), [[350.0, 450.0]]);
    r.cmd(r#"{"do":"undo"}"#);
    assert!(r.pad.book().live_grid().is_some() && ids.iter().all(|id| grouped(r.pad.book(), id).is_empty()));
}

#[test]
fn of_two_only_the_named_one_goes() {
    let mut r = rig();
    call(&mut r, "grid", r#"{"grid":"Annex","corner":[2000,0],"steps_across":"400","steps_up":"600"}"#);
    call(&mut r, "take_apart", r#"{"grid":"Annex"}"#);
    let left: Vec<&str> = r.pad.book().live_grids().map(|g| &*g.def.name).collect();
    assert_eq!(left, ["Grid"]);
    assert_eq!(grouped(r.pad.book(), &sid("sill")).len(), 4 * 3);
    assert!(ask(&mut r, "take_apart", r#"{"grid":"Barn"}"#).unwrap_err().contains("no grid is called Barn"));
    assert!(ask(&mut r, "take_apart", r#"{"grid":"Grid","item":"x"}"#).unwrap_err().contains("say one"));
}

/// It writes on every figure, so the person is asked first, wherever it is called.
#[test]
fn it_counts_as_a_deletion_and_a_hidden_grid_stays_hidden() {
    let mut r = rig();
    let args = json::parse(r#"{"grid":"Grid"}"#).unwrap();
    let asked = Request { id: "take_apart".into(), args, checks: vec![], layer: None };
    assert!(r.pad.propose(asked).unwrap().deletes());
    call(&mut r, "layer", r#"{"layer":"Grid","hidden":true}"#);
    call(&mut r, "take_apart", r#"{"grid":"Grid"}"#);
    let book = r.pad.book();
    let layer = book.layer_named("Grid", None).unwrap();
    let pieces = grouped(book, &sid("sill"));
    assert!(layer.def.hidden && !pieces.is_empty());
    assert!(pieces.iter().all(|i| book.ink(i).layer == Some(layer.id())), "on its layer");
}

#[test]
fn by_hand_the_first_pick_tells_and_the_second_does_it() {
    let mut r = rig();
    r.cmd(r#"{"do":"run","id":"take_apart"}"#);
    r.pick(Point2::new(400.0, 200.0));
    let wants = |r: &Rig| r.pad.chrome().talk.wants.to_string();
    assert!(r.pad.book().live_grid().is_some() && wants(&r).contains("nothing goes along"), "{}", wants(&r));
    r.pick(Point2::new(200.0, 0.0));
    assert!(r.pad.book().live_grid().is_none());
    r.cmd(r#"{"do":"undo"}"#);
    // One that was chosen before waits for a yes at once.
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.pick(Point2::new(400.0, 200.0));
    r.cmd(r#"{"do":"run","id":"take_apart"}"#);
    assert!(wants(&r).contains("nothing goes along"), "{}", wants(&r));
    r.cmd(r#"{"do":"finish"}"#);
    assert!(r.pad.book().live_grid().is_none());
}
