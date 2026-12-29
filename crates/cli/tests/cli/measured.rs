//! A solid measured (V336): its volume and surface by hand, by call and from the formula, with our own engine. Lengths, angles
//! and areas on the drawing: `drafting/tests/drafting/measure.rs`.

use ludwig_book::json;
use ludwig_book::model::Part;
use ludwig_kernel::SolidKernel;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::{Phase, PointerInput};
use ludwig_sketchbook::pad::{Command, Config, Pad, Request};
use ludwig_sketchbook::taps::Pointer;
use ludwig_sketchbook::tool::catalogue::{Catalogue, Quantity};

fn pad(engine: bool) -> Pad {
    let catalogue = Catalogue::with(&ludwig_drafting::ENTRIES);
    let mut pad = Pad::new(Config { project: String::new(), seed: 7, epoch_ms: 1.7e12, catalogue });
    if engine {
        pad.follow_with(ludwig_engine::cut::follower(Box::new(SolidKernel::default())));
    }
    pad.command(Command::Resize { width: 800.0, height: 600.0, from: None }).unwrap();
    call(&mut pad, "new_figure", r#"{"name":"Shop"}"#);
    let figure = pad.book().sheets.last().unwrap().id().0;
    pad.command(Command::Select { sheet: figure }).unwrap();
    pad
}

fn call(pad: &mut Pad, row: &str, args: &str) {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    pad.propose(ask).unwrap();
    let id = pad.proposal().unwrap().id.clone();
    pad.commit_proposal(pad.revision(), &id).unwrap();
}

fn part(pad: &Pad) -> &Part {
    pad.book().parts.iter().rfind(|p| !p.meta.deleted).unwrap()
}

/// A wall of 4000 by 200 by 2700 mm.
fn wall(pad: &mut Pad) -> String {
    call(pad, "rectangle", r#"{"corners":[[0,0],[4000,200]]}"#);
    let outline = pad.book().sheets.last().unwrap().live().last().unwrap().meta.id.clone();
    call(pad, "extrude", &format!(r#"{{"outline":"{outline}","depth":2700,"holes":[],"name":"Wall"}}"#));
    part(pad).meta.id.clone()
}

fn act(pad: &mut Pad, command: &str) {
    pad.command(json::from_str(command).unwrap()).unwrap();
}

fn click(pad: &mut Pad, at: Point2) {
    let at = pad.viewport().to_screen(at);
    for (t_ms, phase) in [(16.0, Phase::Move), (32.0, Phase::Down), (48.0, Phase::Up)] {
        pad.handle(&PointerInput {
            phase,
            pointer: Pointer::Mouse,
            id: 1,
            button: Default::default(),
            at,
            pressure: 0.5,
            tilt_deg: 0.0,
            t_ms,
            mods: Default::default(),
            clicks: 0,
            resting: Default::default(),
        });
    }
    pad.tick(1000.0);
}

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
    act(&mut pad, r#"{"do":"mode","mode":"3d"}"#);
    act(&mut pad, &format!(r#"{{"do":"part","part":"{wall}","place":0}}"#));
    act(&mut pad, &format!(r#"{{"do":"part","part":"{wall}","place":2,"more":true}}"#));
    act(&mut pad, r#"{"do":"run","id":"measure"}"#);
    assert!(wants(&pad).starts_with("What was selected: volume 4.320 m³ · surface 48.56 m² · "), "{}", wants(&pad));
}

#[test]
fn without_an_engine_it_says_that_it_is_loading() {
    let mut pad = pad(false);
    let wall = wall(&mut pad);
    let why = read(&mut pad, &wall).unwrap_err();
    assert!(why.contains("still loading"), "{why}");
}
