//! Neon and LEDs by hand and by call (A3).

use crate::paper::drag;
use crate::pieces::{call, rig};
use crate::rig::Rig;
use crate::rig::p;
use ludwig_book::light::{Glow, Light};
use ludwig_book::model::{Body, Item};
use ludwig_sketchbook::Point2;

fn items(r: &Rig) -> Vec<Item> {
    r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().cloned().collect()
}

fn tap(r: &mut Rig, at: Point2) {
    drag(r, &[at, at]);
}

fn colour(glow: Glow) -> Option<ludwig_book::pen::Colour> {
    Some(glow.colour())
}

#[test]
fn a_call_bends_a_tube_and_another_puts_it_out() {
    let mut r = rig();
    call(&mut r, "neon", r#"{"refs":[[0,0],[100,60],[250,0]],"glow":"pink"}"#).unwrap();
    let tube = &items(&r)[0];
    assert_eq!((tube.light, tube.colour), (Some(Light::Neon), colour(Glow::Pink)));
    let id = tube.meta.id.clone();
    let on = |more: &str| format!(r#"{{"item":"{id}"{more}}}"#);
    call(&mut r, "leds", &on(r#","glow":"cool_white","apart":true"#)).unwrap();
    assert_eq!((items(&r)[0].light, items(&r)[0].colour), (Some(Light::Lamps), colour(Glow::Cool)));
    let again = call(&mut r, "leds", &on(r#","glow":"cool_white","apart":true"#)).unwrap_err();
    assert!(again.contains("already"), "{again}");
    call(&mut r, "neon", &on(r#","off":true"#)).unwrap();
    assert_eq!((items(&r)[0].light, items(&r)[0].colour), (None, colour(Glow::Cool)));
    for (args, why) in [
        (on(r#","off":true"#), "no light"),
        (r#"{"item":"nothing"}"#.into(), "no line"),
        (r#"{}"#.into(), "refs"),
        (r#"{"refs":[[0,0],[9,0]],"glow":"beige"}"#.into(), "beige"),
    ] {
        let said = call(&mut r, "neon", &args).unwrap_err();
        assert!(said.contains(why), "{args}: {said}");
    }
}

#[test]
fn a_hand_draws_a_tube_and_a_tap_is_the_switch() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"neon"}"#);
    drag(&mut r, &[p(0.0, 0.0), p(60.0, 40.0), p(120.0, 0.0)]);
    let all = items(&r);
    let Body::Path(path) = &all[0].body else { panic!() };
    assert_eq!((all.len(), all[0].light, path.path.closed()), (1, Some(Light::Neon), false));
    assert!(path.path.curves().len() < 12, "a smooth tube, not the hand's every step");
    let on = path.path.curves()[0].at(0.5);
    tap(&mut r, on);
    assert_eq!(items(&r)[0].light, None, "put out");
    r.cmd(r#"{"do":"style","glow":"blue"}"#);
    r.cmd(r#"{"do":"pick","tool":"leds"}"#);
    r.cmd(r#"{"do":"cycle"}"#);
    tap(&mut r, on);
    assert_eq!((items(&r)[0].light, items(&r)[0].colour), (Some(Light::Lamps), colour(Glow::Blue)));
    assert_eq!(items(&r).len(), 1);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(items(&r)[0].light, None);
}

#[test]
fn a_line_that_comes_round_is_a_ring_of_light() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"neon"}"#);
    drag(&mut r, &[p(0.0, 0.0), p(80.0, 0.0), p(80.0, 80.0), p(0.0, 80.0), p(0.0, 2.0)]);
    let Body::Path(path) = &items(&r)[0].body else { panic!() };
    assert!(path.path.closed());
}

#[test]
fn a_piece_cut_off_keeps_its_light() {
    let mut r = rig();
    call(&mut r, "polyline", r#"{"refs":[[0,0],[200,0]]}"#).unwrap();
    let id = items(&r)[0].meta.id.clone();
    call(&mut r, "neon", &format!(r#"{{"item":"{id}","glow":"gold"}}"#)).unwrap();
    call(&mut r, "break", &format!(r#"{{"item":"{id}","at":[100,0]}}"#)).unwrap();
    let all = items(&r);
    assert_eq!(all.len(), 2);
    assert!(all.iter().all(|i| i.light == Some(Light::Neon) && i.colour == colour(Glow::Gold)));
}

#[test]
fn typed_letters_are_ink_and_take_no_light_and_no_beam() {
    let mut r = rig();
    call(&mut r, "typewriter", r#"{"start":[0,0],"text":"Dear Sir"}"#).unwrap();
    let id = items(&r)[0].meta.id.clone();
    for (row, more) in [("neon", ""), ("leds", ""), ("laser", r#","job":"cut""#)] {
        let said = call(&mut r, row, &format!(r#"{{"item":"{id}"{more}}}"#)).unwrap_err();
        assert!(said.contains(&id), "{row}: {said}");
        r.cmd(&format!(r#"{{"do":"pick","tool":"{row}"}}"#));
        tap(&mut r, p(1.0, 1.0));
        let typed = &items(&r)[0];
        assert_eq!((typed.light, typed.burn), (None, None), "{row}, by hand");
    }
}
