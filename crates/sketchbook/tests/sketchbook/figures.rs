//! Figures beside pages (L3): a sheet in model mm and a page never lie on each other, so only the sheets of the one
//! worked on show, and each kind keeps its view.

use crate::rig::Rig;
use ludwig_book::model::{Anchor, SheetId};
use ludwig_book::{Point2, placed};
use ludwig_sketchbook::pad::Command;

/// How many papers the screen shows, `None` when they did not change.
fn papers(r: &mut Rig) -> Option<usize> {
    r.pad.take_scene().layers.map(|l| l.len())
}

fn select(r: &mut Rig, id: &SheetId) {
    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, id.0));
}

/// A page, then a figure made from the layers.
fn rig() -> (Rig, SheetId, SheetId) {
    let mut r = Rig::new();
    let page = r.pad.active_sheet().clone();
    r.cmd(r#"{"do":"new_figure","name":"Frame"}"#);
    let figure = r.pad.active_sheet().clone();
    (r, page, figure)
}

#[test]
fn only_the_sheets_that_lie_with_the_active_one_show() {
    let (mut r, page, figure) = rig();
    let sheet = r.pad.book().sheet(&figure).unwrap();
    assert!(placed::is_figure(sheet) && sheet.head.anchor.world_per_unit() == Some(1.0) && sheet.head.name == "Frame");
    assert_eq!(papers(&mut r), Some(1), "the figure alone, not over the page");
    // A trace on a figure lies on it; paper asked for there is a page, and joins the page.
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Over it"}"#);
    let trace = r.pad.active_sheet().clone();
    assert_eq!(r.pad.book().sheet(&trace).unwrap().head.anchor, r.pad.book().sheet(&figure).unwrap().head.anchor);
    assert_eq!(papers(&mut r), Some(2));
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Sheet 2"}"#);
    let second = r.pad.active_sheet().clone();
    assert_eq!(r.pad.book().sheet(&second).unwrap().head.anchor, Anchor::PAGE);
    assert_eq!(papers(&mut r), Some(2), "the two pages");

    // Removing the page worked on gives the sheet below: a figure's, so the figure and its trace show.
    r.cmd(&format!(r#"{{"do":"delete_sheet","sheet":"{}"}}"#, second.0));
    assert_eq!((papers(&mut r), r.pad.active_sheet()), (Some(2), &trace));
    // Undoing the trace, and then the figure, leaves the page.
    for _ in 0..4 {
        r.cmd(r#"{"do":"undo"}"#);
    }
    assert_eq!((papers(&mut r), r.pad.active_sheet()), (Some(1), &page));
}

#[test]
fn a_figure_above_does_not_cover_the_page() {
    let (mut r, page, _) = rig();
    select(&mut r, &page);
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    r.drag((300.0, 300.0), (400.0, 300.0));
    r.settle();
    assert_eq!(r.pad.book().sheet(&page).unwrap().live().count(), 1, "{:?}", r.pad.chrome().notice);
}

#[test]
fn each_kind_of_sheet_keeps_its_view() {
    let (mut r, page, figure) = rig();
    assert_eq!(r.pad.chrome().scale, Some(50.0), "a new figure opens at 1:50");
    assert_eq!(r.pad.viewport().centre, Point2::ORIGIN);
    r.wheel_pan(60.0);
    let on_figure = *r.pad.viewport();
    select(&mut r, &page);
    let on_page = *r.pad.viewport();
    assert!(on_page != on_figure && r.pad.chrome().zoom == 1.0, "{on_page:?}");
    // The window changes size meanwhile: the same place comes back, in the middle of the new window.
    r.cmd(r#"{"do":"resize","width":1000,"height":500}"#);
    select(&mut r, &figure);
    let back = r.pad.viewport();
    assert_eq!(
        (back.centre, back.px_per_unit, back.at),
        (on_figure.centre, on_figure.px_per_unit, Point2::new(500.0, 250.0))
    );
    // From sheet to sheet of one kind the view stays where it is.
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Over it"}"#);
    assert_eq!(r.pad.viewport().centre, on_figure.centre);
}

/// The first time a drawing is opened all that is on it is in sight; after that it is where it was left.
#[test]
fn a_drawing_opens_with_all_of_it_in_sight() {
    let (mut r, page, figure) = rig();
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    r.cmd(r#"{"do":"pan_view","dx":-90000,"dy":40000}"#);
    r.drag((100.0, 300.0), (500.0, 300.0));
    r.settle();
    let drawn = r.pad.viewport().to_sheet(Point2::new(300.0, 300.0));
    select(&mut r, &page);
    let (prefs, book) = (r.pad.chrome().prefs, r.pad.book().to_json());
    let mut next = Rig::new();
    next.pad.command(Command::Load { book }).unwrap();
    next.pad.command(Command::Prefs { prefs: Box::new(prefs) }).unwrap();
    assert_eq!(next.pad.active_sheet(), &page);
    select(&mut next, &figure);
    let view = *next.pad.viewport();
    let at = view.to_screen(drawn);
    assert!(at.distance(view.at) < 2.0, "{at:?} is in the middle, {:?}", view.at);
    next.wheel_pan(60.0);
    let left = *next.pad.viewport();
    select(&mut next, &page);
    select(&mut next, &figure);
    assert_eq!(*next.pad.viewport(), left);
}

#[test]
fn a_view_worked_on_is_never_under_another() {
    let (mut r, _, ground) = rig();
    r.cmd(r#"{"do":"new_figure","name":"First floor"}"#);
    let first = r.pad.active_sheet().clone();
    let shown = |r: &Rig| r.pad.book().shown(r.pad.active_sheet()).map(|s| s.head.name.clone()).collect::<Vec<_>>();
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Over the first"}"#);
    papers(&mut r);
    select(&mut r, &ground);
    assert_eq!((papers(&mut r), shown(&r)), (Some(1), vec!["Frame".into()]), "nor under a trace over the other");
    r.drag((100.0, 300.0), (300.0, 300.0));
    assert_eq!(r.pad.book().sheet(&ground).unwrap().live().count(), 1, "it is drawn on");
    // A trace lies on what shows, under the other view, and one undo takes it away.
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Over it"}"#);
    let trace = r.pad.active_sheet().clone();
    assert_eq!(shown(&r), ["Frame", "Over it"]);
    select(&mut r, &ground);
    assert_eq!(shown(&r), ["Frame", "Over it"]);
    select(&mut r, &first);
    assert_eq!(shown(&r), ["Frame", "Over it", "First floor", "Over the first"]);
    // One that is faded lets the view below show, so it stays.
    r.cmd(&format!(r#"{{"do":"sheet_state","sheet":"{}","opacity":0.5}}"#, first.0));
    select(&mut r, &ground);
    assert_eq!(shown(&r).len(), 4);
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert!(r.pad.book().sheet(&trace).is_none_or(|s| s.head.meta.deleted));
}
