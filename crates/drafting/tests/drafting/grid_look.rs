//! The grid's look (G6, V231): the keys beside its key say how it is drawn, before it is laid and after.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::grid::shown;
use ludwig_book::model::{Body, Item, Sheet};
use ludwig_book::pen::{Colour, Dash};
use ludwig_book::{Point2, beside, figures, json, layer, paint};
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::Request;
use ludwig_sketchbook::tool::catalogue::Control;

const RED: Colour = Colour(0xc0_2020);

/// The tool in hand on an empty plan.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r.cmd(r#"{"do":"run","id":"grid"}"#);
    r
}

fn sheet<'a>(r: &'a Rig, id: &str) -> &'a Sheet {
    r.pad.book().sheets.iter().find(|s| s.head.meta.id == id).unwrap()
}

/// What a sheet draws of the grid.
fn made(r: &Rig, id: &str) -> Vec<Item> {
    let all = beside::items(r.pad.book(), sheet(r, id));
    all.into_iter().filter(|i| i.meta.id.starts_with("grid/")).collect()
}

/// A corner, and one more line 6000 to the right.
fn lay(r: &mut Rig) {
    r.pick(Point2::new(0.0, 0.0));
    r.ev(Phase::Move, r.pad.viewport().to_screen(Point2::new(2000.0, 300.0)));
    r.cmd(r#"{"do":"typed","text":"6000"}"#);
}

/// The look of the first line, of its circle and of its name: weight in hundredths of a mm, dash and colour.
fn look(r: &Rig, id: &str) -> [(u32, Dash, Option<Colour>); 3] {
    let (book, items) = (r.pad.book(), made(r, id));
    [0, 1, 2].map(|n| {
        let pen = book.pen(&items[n]);
        (layer::weight(pen), pen.dash, pen.colour)
    })
}

fn call(r: &mut Rig, args: &str) -> Result<String, String> {
    let ask = Request { id: "grid".into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    let said = r.pad.propose(ask).map(|p| (p.id.clone(), p.summary("grid", "frame"))).map_err(|e| e.to_string())?;
    r.pad.commit_proposal(r.pad.revision(), &said.0).map_err(|e| e.to_string())?;
    Ok(said.1)
}

#[test]
fn the_keys_beside_it_begin_with_the_grids_own_look() {
    let r = rig();
    assert_eq!(r.pad.chrome().controls, [Control::Size, Control::Dash, Control::Colour]);
    let pen = r.pad.style().pen;
    assert_eq!((layer::weight(pen), pen.dash, pen.colour), (13, Dash::DashDot, None));
}

#[test]
fn what_is_set_before_the_first_click_is_what_every_plan_and_3d_show() {
    let mut r = rig();
    r.cmd(r##"{"do":"style","dash":"dashed","colour":"#c02020"}"##);
    r.cmd(r#"{"do":"turn","to":12.0,"fine":false}"#);
    r.cmd(r#"{"do":"typed","text":"names 7"}"#);
    let weight = layer::weight(r.pad.style().pen);
    assert_ne!(weight, 13);
    lay(&mut r);
    for id in ["sill", "frame"] {
        let [line, round, name] = look(&r, id);
        assert_eq!(line, (weight, Dash::Dashed, Some(RED)), "{id}");
        assert_eq!(round, (weight, Dash::Solid, Some(RED)), "{id}");
        assert_eq!(name.2, Some(RED), "{id}");
    }
    let def = &r.pad.book().live_grid().unwrap().def;
    assert_eq!(def.look.names, Some(7.0));
    let (space, red) = (figures::loose(r.pad.book()), paint::colour(r.pad.style().pen));
    assert!(space.iter().filter(|l| l.colour == red).count() > 20, "3D has its colour");
    // The pen of the other commands is as it was.
    r.cmd(r#"{"do":"run","id":"line"}"#);
    assert_eq!((r.pad.style().pen.dash, r.pad.style().pen.colour), (Dash::Solid, None));
}

#[test]
fn with_the_grid_there_a_key_changes_it_and_shows_what_it_has() {
    let mut r = rig();
    lay(&mut r);
    let steps = r.pad.revision();
    r.cmd(r##"{"do":"style","colour":"#c02020"}"##);
    assert_eq!(look(&r, "sill")[0].2, Some(RED));
    assert_eq!(r.pad.revision(), steps + 1);
    r.cmd(r#"{"do":"style","dash":"dotted"}"#);
    assert_eq!(look(&r, "sill")[0], (13, Dash::Dotted, Some(RED)));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(look(&r, "sill")[0], (13, Dash::DashDot, Some(RED)));
    assert_eq!(r.pad.style().pen.dash, Dash::DashDot, "the keys go back with it");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(look(&r, "sill")[0].2, None);
}

#[test]
fn a_wheel_that_is_turned_is_one_undo_step() {
    let mut r = rig();
    lay(&mut r);
    for to in [6.0, 8.0, 10.0, 14.0] {
        r.cmd(&format!(r#"{{"do":"turn","to":{to},"fine":false}}"#));
    }
    assert!(look(&r, "sill")[0].0 > 13);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(look(&r, "sill")[0].0, 13);
    assert_eq!(r.pad.book().live_grid().unwrap().def.across.len(), 2, "the grid stays");
}

#[test]
fn a_size_dragged_on_the_paper_is_kept_too() {
    let mut r = rig();
    lay(&mut r);
    let was = r.pad.book().live_grid().unwrap().meta.version;
    r.mods.alt = true;
    r.ev(Phase::Down, Point2::new(400.0, 300.0));
    for x in [430.0, 480.0, 560.0] {
        r.ev(Phase::Move, Point2::new(x, 300.0));
    }
    r.ev(Phase::Up, Point2::new(560.0, 300.0));
    assert!(look(&r, "sill")[0].0 > 13);
    assert_eq!(r.pad.book().live_grid().unwrap().meta.version, was + 1, "one change");
}

#[test]
fn what_the_grid_does_not_say_is_its_layers() {
    let mut r = rig();
    lay(&mut r);
    r.cmd(r##"{"do":"style","colour":"#c02020"}"##);
    let layer = r.pad.book().layer_named(shown::LAYER, None).unwrap().id().0;
    r.cmd(&format!(r##"{{"do":"set_layer","layer":"{layer}","weight":35,"colour":"#2f62ab"}}"##));
    assert_eq!(look(&r, "sill")[0], (35, Dash::DashDot, Some(RED)));
}

#[test]
fn a_call_gives_the_same_and_the_file_keeps_it() {
    let mut r = framed();
    call(&mut r, r#"{"steps_across":"6000","steps_up":"5000"}"#).unwrap();
    let before = made(&r, "sill");
    call(&mut r, r##"{"weight":25,"dash":"solid","colour":"#c02020","name_height":5}"##).unwrap();
    let after = made(&r, "sill");
    assert_eq!(look(&r, "sill")[0], (25, Dash::Solid, Some(RED)));
    assert!(before.iter().zip(&after).all(|(a, b)| a.meta.nonce != b.meta.nonce), "each is another state");
    let high = |items: &[Item]| {
        let Body::Note(note) = &items[2].body else { panic!("a name") };
        note.em
    };
    assert!((high(&after) / high(&before) - 5.0 / 3.5).abs() < 1e-9);
    let why = call(&mut r, r#"{"name_height":0}"#).unwrap_err();
    assert!(why.contains("name_height") || why.contains("names"), "{why}");
    // The file keeps it.
    let text = json::to_string(r.pad.book().live_grid().unwrap());
    let read: ludwig_book::grid::Grid = json::from_str(&text).unwrap();
    assert_eq!(&read, r.pad.book().live_grid().unwrap());
}
