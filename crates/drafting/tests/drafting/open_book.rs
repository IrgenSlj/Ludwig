//! A book that is opened shows its work (FH3): the framing its sheet keeps, else all of it in the middle; and one that keeps
//! a view of its solids called Home opens in 3D.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::json;
use ludwig_book::model::Book;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::{Command, Request};

const STAND: &str = r#""stand":{"middle":[3000,2000,1600],"turn":240,"tilt":0,"height":9000,"perspective":true}"#;

fn ludwig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r
}

fn call(r: &mut Rig, id: &str, args: &str) {
    let ask = Request { id: id.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    r.pad.propose(ask).unwrap();
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
}

fn mode(r: &Rig) -> &'static str {
    r.pad.chrome().modes.iter().find(|m| m.on).unwrap().id
}

fn opened(book: String) -> Rig {
    let mut r = ludwig();
    r.pad.command(Command::Open { book }).unwrap();
    r
}

#[test]
fn a_book_opens_with_all_of_its_sheet_in_the_middle() {
    let mut r = ludwig();
    r.cmd(r#"{"do":"new_figure","name":"Far"}"#);
    call(&mut r, "rectangle", r#"{"corners":[[100000,50000],[120000,58000]]}"#);
    let mut again = opened(r.pad.book().to_json());
    let view = *again.pad.viewport();
    assert!((view.centre - Point2::new(110000.0, 54000.0)).length() < 1e-6, "{view:?}");
    let shown = again.pad.chrome().zoom;
    again.cmd(r#"{"do":"run","id":"zoom_selection"}"#);
    assert_eq!(again.pad.chrome().zoom, shown, "as Show all does");
    assert_eq!(mode(&again), "design");
}

#[test]
fn a_kept_framing_is_the_one_it_opens_on() {
    let mut r = ludwig();
    r.cmd(r#"{"do":"new_figure","name":"Far"}"#);
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[2000,1000]]}"#);
    let mut book = Book::from_json(&r.pad.book().to_json()).unwrap();
    let kept = ludwig_book::view::Home {
        centre: Point2::new(500.0, 250.0),
        mm_per_unit: 0.1,
        turn: ludwig_sketchbook::Vec2::new(1.0, 0.0),
    };
    book.sheets.last_mut().unwrap().head.home = Some(kept);
    let view = opened(book.to_json()).pad.viewport().centre;
    assert_eq!(view, kept.centre);
}

#[test]
fn a_book_with_a_view_called_home_opens_in_3d() {
    let mut r = ludwig();
    call(&mut r, "view", &format!(r#"{{"kept":"Street",{STAND}}}"#));
    assert_eq!(mode(&opened(r.pad.book().to_json())), "design", "any other view is there to be picked");
    call(&mut r, "view", &format!(r#"{{"kept":"home",{STAND}}}"#));
    let book = r.pad.book().to_json();
    assert_eq!(mode(&opened(book.clone())), "3d");
    let mut pad = framed();
    pad.cmd(r#"{"do":"program","program":"pad"}"#);
    pad.pad.command(Command::Open { book }).unwrap();
    assert_ne!(mode(&pad), "3d", "the pad has no 3D");
}

#[test]
fn a_book_that_does_not_open_leaves_what_was_there() {
    let mut r = ludwig();
    let (book, view) = (r.pad.book().to_json(), r.pad.view());
    assert!(r.pad.command(Command::Open { book: "{".into() }).is_err());
    assert_eq!((r.pad.book().to_json(), r.pad.view()), (book, view));
}

/// S1 of the test of 30 December: what is kept of the settings comes after the drawing is open, and sent a page without a size back
/// to actual size, on an empty part of it.
#[test]
fn a_page_with_a_view_on_it_opens_with_all_of_it_when_the_settings_come_after() {
    let mut r = ludwig();
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Page"}"#);
    let page = r.pad.active_sheet().clone();
    r.cmd(r#"{"do":"pick","tool":"place_view"}"#);
    r.pick(Point2::new(4000.0, -6000.0));
    let mut book = Book::from_json(&r.pad.book().to_json()).unwrap();
    book.sheets.iter_mut().find(|s| s.id() == page).unwrap().head.rect = None;
    let mut again = opened(book.to_json());
    let sheet = json::to_string(&page.0);
    again.cmd(&format!(r#"{{"do":"select","sheet":{sheet}}}"#));
    let prefs = json::to_string(&again.pad.chrome().prefs);
    again.cmd(&format!(r#"{{"do":"prefs","prefs":{prefs}}}"#));
    let view = again.pad.viewport().centre;
    assert!(view.distance(Point2::new(4000.0, -6000.0)) < 1000.0, "{view:?}");
}
