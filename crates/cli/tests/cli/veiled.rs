//! A line that is drawn on a view behind a solid is hidden there, as in 3D, and dashed where the view shows hidden lines (2.41). Front looks
//! along y, and a line that is drawn on it lies on the plane through 0,0,0 unless it is said how deep.

use crate::bench::{act, call, pad};
use ludwig_book::cache::Derived;
use ludwig_book::dxf::dxf;
use ludwig_book::edit::{self, Edit, History, Stamp};
use ludwig_book::hit::{Shape, Take, lasso};
use ludwig_book::model::{Body, Guide, Item, ItemId, Pressure, Sample, Sheet, Stroke};
use ludwig_book::pen::{Medium, Pen};
use ludwig_book::{Point2, across, placed};
use ludwig_sketchbook::pad::{Command, Pad};

/// A pad on Front, with a box of 2000 by 1000 by 1500 from 1000 on, so far along y.
fn front(y: f64) -> Pad {
    let mut pad = pad(true);
    let to = y + 1000.0;
    call(&mut pad, "box", &format!(r#"{{"corners":[[1000,{y}],[3000,{to}]],"height":1500}}"#));
    call(&mut pad, "view", r#"{"standing":"front"}"#);
    let sheet = pad.book().sheets.iter().find(|s| s.head.name == "Front").unwrap().id().0;
    act(&mut pad, &format!(r#"{{"do":"select","sheet":"{sheet}"}}"#));
    pad
}

fn sheet(pad: &Pad) -> &Sheet {
    pad.book().sheets.iter().find(|s| s.head.name == "Front").unwrap()
}

/// What was drawn last on Front.
fn last(pad: &Pad) -> &Item {
    sheet(pad).live().rfind(|i| !i.meta.id.starts_with("seen/") && matches!(i.body, Body::Path(_))).unwrap()
}

fn away(pad: &Pad) -> Vec<[f64; 2]> {
    let round = |t: f64| (t * 1e6).round() / 1e6;
    last(pad).veil.iter().flat_map(|veil| &veil.away).map(|s| s.map(round)).collect()
}

/// How many pieces it is drawn in.
fn pieces(pad: &Pad) -> usize {
    Derived::of(pad.book(), last(pad)).parts.len()
}

const LINE: &str = r#"{"refs":[[0,500],[4000,500]]}"#;

#[test]
fn a_line_behind_a_solid_is_hidden_and_one_before_it_is_not() {
    let mut behind = front(-2000.0);
    call(&mut behind, "line", LINE);
    assert_eq!(away(&behind), [[0.25, 0.75]]);
    assert_eq!(pieces(&behind), 2);
    let mut before = front(1000.0);
    call(&mut before, "line", LINE);
    assert!(last(&before).veil.is_none());
    assert_eq!(pieces(&before), 1);
}

#[test]
fn hidden_lines_are_dashed_where_the_view_shows_them() {
    let mut pad = front(-2000.0);
    call(&mut pad, "line", LINE);
    call(&mut pad, "view", r#"{"hidden_lines":true}"#);
    assert!(last(&pad).veil.as_ref().unwrap().broken);
    assert_eq!(pieces(&pad), 3);
    call(&mut pad, "view", r#"{"hidden_lines":false}"#);
    assert_eq!(pieces(&pad), 2);
}

#[test]
fn a_circle_round_a_solid_stays_and_one_within_it_goes() {
    let mut pad = front(-2000.0);
    call(&mut pad, "circle", r#"{"center":[2000,750],"radius":3000}"#);
    assert!(away(&pad).is_empty());
    call(&mut pad, "circle", r#"{"center":[2000,750],"radius":300}"#);
    assert_eq!(away(&pad), [[0.0, 2.0]]);
    assert_eq!(pieces(&pad), 0);
}

#[test]
fn it_follows_the_solid_and_undo_and_is_not_saved() {
    let mut pad = front(-2000.0);
    call(&mut pad, "line", LINE);
    let saved = pad.book().to_json();
    assert!(!saved.contains("veil"));
    let solid = crate::bench::part(&pad).meta.id.clone();
    call(&mut pad, "delete_solid", &format!(r#"{{"parts":["{solid}"]}}"#));
    assert!(away(&pad).is_empty());
    act(&mut pad, r#"{"do":"undo"}"#);
    assert_eq!(away(&pad), [[0.25, 0.75]]);
}

/// A hand, a window and a file have what is drawn of it.
#[test]
fn what_is_hidden_is_not_reached_and_not_in_a_file() {
    let mut pad = front(-2000.0);
    let lines = |pad: &Pad| {
        let bytes = dxf(pad.book(), sheet(pad)).unwrap().bytes;
        String::from_utf8(bytes).unwrap().matches("\nLWPOLYLINE").count()
    };
    let before = lines(&pad);
    call(&mut pad, "line", LINE);
    assert_eq!(lines(&pad), before + 2);
    let id = &last(&pad).meta.id;
    let at = |x: f64| placed::at(pad.book(), sheet(&pad), Point2::new(x, 500.0), 5.0).map(|i| &i.meta.id);
    assert_eq!(at(500.0), Some(id));
    assert_ne!(at(2000.0), Some(id));
    let round = |x: f64| {
        let ring = [(-50.0, -50.0), (50.0, -50.0), (50.0, 50.0), (-50.0, 50.0)];
        let ring = ring.map(|(dx, dy)| Point2::new(x + dx, 500.0 + dy));
        lasso(pad.book(), sheet(&pad), &ring, Take::Touch).iter().any(|i| i.meta.id == *id)
    };
    assert!(round(500.0) && !round(2000.0));
}

/// A line of Top is seen on Front edge on: it goes behind the box where its own depth has it do so.
#[test]
fn a_line_that_goes_away_from_the_eye_is_hidden_from_where_it_is_behind() {
    let mut pad = pad(true);
    call(&mut pad, "view", r#"{"standing":"top"}"#);
    call(&mut pad, "view", r#"{"standing":"front"}"#);
    let of = |pad: &Pad, name: &str| pad.book().sheets.iter().find(|s| s.head.name == name).unwrap().id().0;
    let top = of(&pad, "Top");
    act(&mut pad, &format!(r#"{{"do":"select","sheet":"{top}"}}"#));
    call(&mut pad, "box", r#"{"corners":[[1000,-2000],[3000,-1000]],"level":-500,"height":1500}"#);
    // It comes to the box's front where x is 2000, and is before it on the left.
    call(&mut pad, "line", r#"{"refs":[[0,-4000],[4000,0]]}"#);
    let front = sheet(&pad);
    let seen = front.live().find(|i| across::is_line(front, i) && matches!(i.body, Body::Path(_))).expect("it is seen");
    let away = &seen.veil.as_ref().expect("a part of it is behind").away;
    assert_eq!(away.iter().map(|s| s.map(|t| (t * 1e6).round() / 1e6)).collect::<Vec<_>>(), [[0.5, 0.75]]);
}

#[test]
fn a_freehand_line_is_hidden_too() {
    let mut pad = front(-2000.0);
    let front = sheet(&pad).id();
    let sample = |i: u32| Sample {
        at: Point2::new(f64::from(i) * 100.0, 500.0 + f64::from(i % 2)),
        pressure: 0.5,
        tilt_deg: 0.0,
        t_ms: f64::from(i) * 8.0,
        toward_deg: 0.0,
    };
    let stroke = Stroke {
        pressure: Pressure::Device,
        scale: 10.0,
        samples: (0..=40).map(sample).collect(),
        guide: Guide::Hand,
        turns: Vec::new(),
        edge_ink: None,
        stabilization: None,
        began: None,
        kept: Vec::new(),
    };
    let pen = Pen { medium: Medium::Pencil, ..Pen::default() };
    let (id, mut book) = (ItemId("free".into()), pad.book().clone());
    let add = Edit::Add { sheet: front.clone(), id: id.clone(), pen, layer: None, body: Body::Stroke(stroke) };
    edit::commit(&mut book, &mut History::default(), vec![add], Stamp { nonce: 1, at_ms: 2 }).unwrap();
    pad.command(Command::Load { book: book.to_json() }).unwrap();
    let item = sheet(&pad).item(&id).unwrap();
    let drawn = Derived::of(pad.book(), item);
    let Shape::Stretches(left) = &drawn.shape else { panic!("{:?}", drawn.shape) };
    assert_eq!(left.len(), 2, "{:?}", item.veil);
    assert!(left.iter().flat_map(|kept| &kept.nodes).all(|n| !(1100.0..2900.0).contains(&n.at.x)));
    assert!(drawn.bounds.unwrap().max.x > 3900.0);
}
