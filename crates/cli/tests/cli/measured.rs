//! A solid measured (V336): its volume and surface by hand, by call and from the formula, with our own engine. Lengths, angles
//! and areas on the drawing: `drafting/tests/drafting/measure.rs`.

use crate::bench::{act, call, click, drag, pad, part, wall};
use ludwig_book::json;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Pad;
use ludwig_sketchbook::tool::catalogue::Quantity;

fn wants(pad: &Pad) -> String {
    pad.chrome().talk.wants.into_owned()
}

fn read(pad: &mut Pad, part: &str) -> Result<Vec<(&'static str, Quantity)>, String> {
    let args = json::parse(&format!(r#"{{"part":"{part}"}}"#)).unwrap();
    let read = pad.measure("measure", &args).map_err(|e| e.to_string())?;
    Ok(read.into_iter().map(|m| (m.name, m.value)).collect())
}

#[test]
fn a_solid_by_hand_by_call_and_from_the_formula() {
    let mut pad = pad(true);
    let wall = wall(&mut pad);
    let told = read(&mut pad, &wall).unwrap();
    let [("volume", Quantity::Real(volume, 3)), ("surface", Quantity::Real(surface, 2))] = told[..] else {
        panic!("{told:?}")
    };
    let formula = 2.0 * (4000.0 * 200.0 + 4000.0 * 2700.0 + 200.0 * 2700.0);
    assert!((volume - 4000.0 * 200.0 * 2700.0).abs() < 1e-3, "{volume}");
    assert!((surface - formula).abs() < 1e-3, "{surface}");

    act(&mut pad, r#"{"do":"program","program":"ludwig"}"#);
    act(&mut pad, r#"{"do":"in_view","space":true}"#);
    act(&mut pad, r#"{"do":"mode","mode":"3d"}"#);
    act(&mut pad, r#"{"do":"run","id":"measure"}"#);
    act(&mut pad, r#"{"do":"cycle"}"#);
    act(&mut pad, r#"{"do":"cycle"}"#);
    assert_eq!(wants(&pad), "Pick a solid to read its volume");
    assert!(!pad.chrome().aims, "a click picks a solid");
    let revision = pad.revision();
    act(&mut pad, &format!(r#"{{"do":"part","part":"{wall}","place":0}}"#));
    assert!(wants(&pad).starts_with("Volume 2.160 m³ · surface 24.28 m² · "), "{}", wants(&pad));
    assert_eq!(pad.revision(), revision, "a reading keeps nothing");
}

/// On the drawing the outline of a solid says its volume too.
#[test]
fn an_outline_on_the_drawing_says_the_volume_of_its_solid() {
    let mut pad = pad(true);
    wall(&mut pad);
    act(&mut pad, r#"{"do":"program","program":"ludwig"}"#);
    act(&mut pad, r#"{"do":"mode","mode":"design"}"#);
    act(&mut pad, r#"{"do":"run","id":"measure"}"#);
    act(&mut pad, r#"{"do":"cycle"}"#);
    act(&mut pad, r#"{"do":"cycle"}"#);
    click(&mut pad, Point2::new(2000.0, 0.0));
    let said = "Length 8\u{2009}400 mm · area 0.80 m² · volume 2.160 m³ · surface 24.28 m² · ";
    assert!(wants(&pad).starts_with(said), "{}", wants(&pad));
}

/// Every place of a solid that is picked before the command counts.
#[test]
fn solids_picked_before_are_read_together() {
    let mut pad = pad(true);
    let wall = wall(&mut pad);
    call(&mut pad, "array", &format!(r#"{{"part":"{wall}","columns":1,"rows":3,"spacing":[0,3000]}}"#));
    act(&mut pad, r#"{"do":"program","program":"ludwig"}"#);
    act(&mut pad, r#"{"do":"in_view","space":true}"#);
    act(&mut pad, r#"{"do":"mode","mode":"3d"}"#);
    act(&mut pad, &format!(r#"{{"do":"part","part":"{wall}","place":0}}"#));
    act(&mut pad, &format!(r#"{{"do":"part","part":"{wall}","place":2,"more":true}}"#));
    act(&mut pad, r#"{"do":"run","id":"measure"}"#);
    assert!(wants(&pad).starts_with("What was selected: volume 4.320 m³ · surface 48.56 m² · "), "{}", wants(&pad));
}

/// So does a line that is picked with them, in one selection (2.23).
#[test]
fn a_line_and_a_solid_picked_together_are_both_read() {
    let mut pad = pad(true);
    let wall = wall(&mut pad);
    call(&mut pad, "line", r#"{"refs":[[0,5000],[3000,5000]]}"#);
    act(&mut pad, r#"{"do":"program","program":"ludwig"}"#);
    act(&mut pad, r#"{"do":"mode","mode":"design"}"#);
    act(&mut pad, r#"{"do":"run","id":"select"}"#);
    click(&mut pad, Point2::new(1000.0, 5000.0));
    act(&mut pad, &format!(r#"{{"do":"part","part":"{wall}","more":true}}"#));
    act(&mut pad, r#"{"do":"run","id":"measure"}"#);
    let said = "What was selected: length 3\u{2009}000 mm · volume 2.160 m³ · surface 24.28 m² · ";
    assert!(wants(&pad).starts_with(said), "{}", wants(&pad));
}

/// A part that stands three times is three times as much, by its name, by its outline and picked whole; one place is one.
#[test]
fn a_part_in_several_places_reads_the_same_by_hand_and_by_call() {
    let mut pad = pad(true);
    let wall = wall(&mut pad);
    call(&mut pad, "array", &format!(r#"{{"part":"{wall}","columns":1,"rows":3,"spacing":[0,3000]}}"#));
    let volume = |pad: &mut Pad, args: &str| match pad.measure("measure", &json::parse(args).unwrap()).unwrap()[0].value
    {
        Quantity::Real(n, 3) => n,
        other => panic!("{other:?}"),
    };
    assert_eq!(volume(&mut pad, &format!(r#"{{"part":"{wall}"}}"#)), 6.48e9);
    assert_eq!(volume(&mut pad, &format!(r#"{{"part":"{wall}","place":1}}"#)), 2.16e9);
    let none = json::parse(&format!(r#"{{"part":"{wall}","place":9}}"#)).unwrap();
    assert!(pad.measure("measure", &none).is_err());
    act(&mut pad, r#"{"do":"program","program":"ludwig"}"#);
    act(&mut pad, r#"{"do":"mode","mode":"design"}"#);
    act(&mut pad, r#"{"do":"run","id":"measure"}"#);
    act(&mut pad, r#"{"do":"cycle"}"#);
    act(&mut pad, r#"{"do":"cycle"}"#);
    click(&mut pad, Point2::new(2000.0, 0.0));
    assert!(wants(&pad).contains("volume 6.480 m³"), "{}", wants(&pad));
}

/// A wall and the window that is cut out of it, selected together: what is left of the wall, for the window is no more solid.
#[test]
fn a_cutter_adds_nothing_to_the_wall_it_cuts() {
    let mut pad = pad(true);
    let wall = wall(&mut pad);
    call(&mut pad, "rectangle", r#"{"corners":[[1000,-50],[2000,250]]}"#);
    let lines: Vec<String> = pad.book().sheets.last().unwrap().live().map(|i| i.meta.id.clone()).collect();
    let outline = lines.last().unwrap();
    call(&mut pad, "extrude", &format!(r#"{{"outline":"{outline}","depth":1200,"holes":[],"name":"Window"}}"#));
    let window = part(&pad).meta.id.clone();
    call(&mut pad, "subtract", &format!(r#"{{"part":"{wall}","with":["{window}"]}}"#));
    act(&mut pad, r#"{"do":"program","program":"ludwig"}"#);
    act(&mut pad, r#"{"do":"mode","mode":"design"}"#);
    act(&mut pad, r#"{"do":"pick","tool":"select"}"#);
    drag(&mut pad, Point2::new(-300.0, -300.0), Point2::new(4300.0, 500.0));
    act(&mut pad, r#"{"do":"run","id":"measure"}"#);
    assert!(wants(&pad).contains("volume 1.920 m³"), "{}", wants(&pad));
}

#[test]
fn without_an_engine_it_says_that_it_is_loading() {
    let mut pad = pad(false);
    let wall = wall(&mut pad);
    let why = read(&mut pad, &wall).unwrap_err();
    assert!(why.contains("still loading"), "{why}");
}
