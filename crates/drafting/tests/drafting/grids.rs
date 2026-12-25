//! More than one grid in a project (G8): each with its own corner, turn and look; a call and a click name the one they mean.

use crate::grid_leads::{ask, call, solid, stands};
use crate::rig::Rig;
use crate::rig::framed::{framed, sid};
use ludwig_book::Point2;
use ludwig_book::beside;
use ludwig_book::grid::Binds;
use ludwig_book::json;
use ludwig_book::model::Book;
use ludwig_sketchbook::gesture::Phase;

/// Two grids side by side, the second turned a quarter: 1 to 3 and A, B from 0,0; 1, 2 and A, B from 2000,0.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    call(&mut r, "grid", r#"{"steps_across":"400 300","steps_up":"500"}"#);
    let second = r#"{"grid":"Annex","corner":[2000,0],"turned":90,"steps_across":"400","steps_up":"600"}"#;
    call(&mut r, "grid", second);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.cmd(r#"{"do":"run","id":"zoom_all"}"#);
    r
}

/// Each grid as its name and how many lines it has across and up.
fn all(r: &Rig) -> Vec<(String, usize, usize)> {
    r.pad.book().live_grids().map(|g| (g.def.name.clone(), g.def.across.len(), g.def.up.len())).collect()
}

fn told(r: &Rig) -> String {
    json::to_string(&r.pad.chosen(false, false).expect("something is chosen"))
}

#[test]
fn a_second_grid_is_laid_by_a_name_of_its_own_and_both_are_drawn() {
    let mut r = rig();
    assert_eq!(all(&r), [("Grid".into(), 3, 2), ("Annex".into(), 2, 2)]);
    let book = r.pad.book();
    assert_eq!(&Book::from_json(&book.to_json()).unwrap(), book);
    // Three marks a line, and no two with one id.
    let drawn = beside::of_figure(book, book.sheet(&sid("sill")).unwrap(), None);
    let ids: std::collections::BTreeSet<&str> = drawn.iter().map(|i| &*i.meta.id).collect();
    assert_eq!((drawn.len(), ids.len()), (27, 27));
    // Another look is that of one.
    call(&mut r, "grid", r##"{"grid":"annex","colour":"#c02020"}"##);
    let looks: Vec<bool> = r.pad.book().live_grids().map(|g| g.def.look.colour.is_some()).collect();
    assert_eq!(looks, [false, true]);
}

#[test]
fn a_call_says_which_one_it_means() {
    let mut r = rig();
    for args in [r#"{"steps_up":"700"}"#, r#"{"grid_line":"2","stands":500}"#, r#"{"remove":true}"#] {
        let why = ask(&mut r, "grid", args).unwrap_err();
        assert!(why.contains("several grids") && why.contains("Grid, Annex"), "{why}");
    }
    let why = ask(&mut r, "grid", r#"{"grid":"Barn","turned":10}"#).unwrap_err();
    assert!(why.contains("no grid is called Barn"), "{why}");
    assert!(ask(&mut r, "grid", r#"{"grid":"Annex","rename":"grid"}"#).unwrap_err().contains("another grid"));
    call(&mut r, "grid", r#"{"grid":"Annex","rename":"Barn"}"#);
    call(&mut r, "grid", r#"{"grid":"Barn","row":"up","after":100}"#);
    // What goes along is one rule for the building.
    call(&mut r, "grid", r#"{"grid":"Barn","binds":"all"}"#);
    assert_eq!(all(&r), [("Grid".into(), 3, 2), ("Barn".into(), 2, 3)]);
    assert!(r.pad.book().live_grids().all(|g| g.def.binds == Binds::All));
    call(&mut r, "grid", r#"{"grid":"Grid","remove":true}"#);
    // The one that is left needs no name, whatever it is called.
    call(&mut r, "grid", r#"{"steps_across":"900"}"#);
    assert_eq!(all(&r), [("Barn".into(), 2, 3)]);
}

#[test]
fn a_click_takes_the_grid_whose_line_it_is_on_and_its_window_names_it() {
    let mut r = rig();
    r.pick(Point2::new(400.0, 250.0));
    let first = told(&r);
    assert!(first.contains(r#""title":"Grid""#) && first.contains(r#""to":[{"grid":"Grid"}]"#), "{first}");
    // The annex runs to the left of its corner: its line 2 lies level at 400.
    r.pick(Point2::new(1700.0, 400.0));
    let second = told(&r);
    assert!(second.contains(r#""title":"Annex""#) && second.contains(r#""to":[{"grid":"Annex"}]"#), "{second}");
    let table = |r: &Rig, which| ludwig_book::json::to_string(&r.pad.grid_table(which));
    assert!(table(&r, 0).contains(r#""grids":["Grid","Annex"]"#) && table(&r, 0).contains(r#""name":"Annex""#));
    assert!(table(&r, 1).contains(r#""name":"Grid""#), "or the one that is asked for");
    r.pick(Point2::new(1200.0, 250.0));
    assert!(r.pad.chosen(false, false).is_none());
    // A lone one is named in no call.
    call(&mut r, "grid", r#"{"grid":"Annex","remove":true}"#);
    r.pick(Point2::new(400.0, 250.0));
    assert!(!told(&r).contains(r#""grid":"Grid""#));
}

#[test]
fn what_stands_on_a_line_goes_with_its_own_grid() {
    let mut r = rig();
    call(&mut r, "grid", r#"{"grid":"Grid","binds":"all"}"#);
    solid(&mut r, "Post", [350.0, 450.0, 450.0, 550.0]);
    solid(&mut r, "Pier", [1950.0, 350.0, 2050.0, 450.0]);
    call(&mut r, "grid", r#"{"grid":"Annex","grid_line":"2","stands":450}"#);
    assert_eq!((stands(&r, "Post"), stands(&r, "Pier")), (vec![[350.0, 450.0]], vec![[1950.0, 400.0]]));
    call(&mut r, "grid", r#"{"grid":"Grid","corner":[100,0]}"#);
    assert_eq!((stands(&r, "Post"), stands(&r, "Pier")), (vec![[450.0, 450.0]], vec![[1950.0, 400.0]]));
    // On every crossing of the grid it is nearest to: four of the annex.
    let id = crate::grid_leads::part(&r, "Pier").meta.id.clone();
    call(&mut r, "array", &format!(r#"{{"part":"{id}","crossings":true}}"#));
    let at = stands(&r, "Pier");
    assert!(at.len() == 4 && at.iter().all(|p| p[0] > 1000.0), "{at:?}");
}

#[test]
fn the_hand_goes_on_with_one_and_lays_another() {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r.cmd(r#"{"do":"run","id":"grid"}"#);
    let typed = |r: &mut Rig, text: &str| r.cmd(&format!(r#"{{"do":"typed","text":"{text}"}}"#));
    let point = |r: &mut Rig, x: f64, y: f64| r.ev(Phase::Move, r.pad.viewport().to_screen(Point2::new(x, y)));
    r.pick(Point2::new(0.0, 0.0));
    point(&mut r, 300.0, 20.0);
    typed(&mut r, "400");
    assert_eq!(all(&r), [("Grid".into(), 2, 1)]);
    typed(&mut r, "new grid");
    r.pick(Point2::new(1000.0, 0.0));
    point(&mut r, 1300.0, 20.0);
    typed(&mut r, "500");
    assert_eq!(all(&r), [("Grid".into(), 2, 1), ("Grid 2".into(), 2, 1)]);
    // It goes on with the one just laid, and a click on a line of the other takes that one.
    point(&mut r, 1900.0, 20.0);
    typed(&mut r, "600");
    assert_eq!(all(&r)[1].1, 3);
    let shown = |r: &Rig| {
        ludwig_book::grid::shown::lines(r.pad.book(), r.sheet(), &r.pad.book().live_grid().unwrap().id(), &[])
    };
    let end = shown(&r).into_iter().flatten().find(|p| (p.x - 400.0).abs() < 60.0).unwrap();
    r.pick(end);
    point(&mut r, 700.0, end.y);
    typed(&mut r, "50");
    let places: Vec<f64> = r.pad.book().live_grids().map(|g| g.def.across[1].place).collect();
    assert_eq!(places, [450.0, 500.0]);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(all(&r).len(), 2);
}
