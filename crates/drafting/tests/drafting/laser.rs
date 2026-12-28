//! The laser by hand and by call (A6): a tap is the switch, a hand's line is burnt, a closed shape is engraved.

use crate::paper::drag;
use crate::pieces::{call, rig};
use crate::rig::Rig;
use crate::rig::p;
use ludwig_book::burn::Burn;
use ludwig_book::hatch::area;
use ludwig_book::model::{Body, Item};
use ludwig_book::pen::Size;

fn items(r: &Rig) -> Vec<Item> {
    r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().cloned().collect()
}

fn burns(r: &Rig) -> Vec<Option<Burn>> {
    items(r).iter().map(|i| i.burn).collect()
}

#[test]
fn a_tap_cuts_a_line_scores_it_and_lets_it_be() {
    let mut r = rig();
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[80,50]]}"#).unwrap();
    let was = items(&r)[0].clone();
    r.cmd(r#"{"do":"mode","mode":"art"}"#);
    r.cmd(r#"{"do":"pick","tool":"laser"}"#);
    assert_eq!(r.pad.chrome().status.choice, Some([0, 3]));
    r.pick(p(20.0, 0.0));
    assert_eq!(burns(&r), [Some(Burn::Cut)]);
    r.cmd(r#"{"do":"cycle"}"#);
    r.pick(p(50.0, 0.0));
    assert_eq!(burns(&r), [Some(Burn::Score)]);
    r.pick(p(30.0, 0.0));
    let now = &items(&r)[0];
    assert_eq!((now.burn, now.colour, now.medium, &now.body), (None, was.colour, was.medium, &was.body), "as it was");
}

#[test]
fn a_closed_shape_is_engraved_from_within_and_its_edge_by_itself() {
    let mut r = rig();
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[80,50]]}"#).unwrap();
    r.cmd(r#"{"do":"mode","mode":"art"}"#);
    r.cmd(r#"{"do":"pick","tool":"laser"}"#);
    // A cut in the middle of nothing says what it wants.
    r.pick(p(40.0, 25.0));
    assert!(r.pad.chrome().notice.unwrap().text.starts_with("tap a line"));
    r.cmd(r#"{"do":"cycle"}"#);
    r.cmd(r#"{"do":"cycle"}"#);
    r.pick(p(40.0, 25.0));
    let all = items(&r);
    assert_eq!(burns(&r), [None, Some(Burn::Engrave)]);
    let Body::Hatch(floor) = &all[1].body else { panic!("an area") };
    assert!((area(floor) - 4_000.0).abs() < 1e-6);
    // Another tap in it switches that area, and lays no second one.
    r.pick(p(45.0, 25.0));
    assert_eq!(burns(&r), [None, None]);
}

#[test]
fn a_hand_draws_a_cut_and_an_engraving_that_comes_round_is_an_area() {
    let mut r = rig();
    r.cmd(r#"{"do":"mode","mode":"art"}"#);
    r.cmd(r#"{"do":"pick","tool":"laser"}"#);
    drag(&mut r, &[p(0.0, 0.0), p(60.0, 40.0), p(120.0, 0.0)]);
    assert!(matches!(&items(&r)[0].body, Body::Path(path) if !path.path.closed()));
    r.cmd(r#"{"do":"cycle"}"#);
    r.cmd(r#"{"do":"cycle"}"#);
    drag(&mut r, &[p(-60.0, 0.0), p(-20.0, 0.0), p(-20.0, 40.0), p(-60.0, 40.0), p(-60.0, 1.0)]);
    assert!(matches!(&items(&r)[1].body, Body::Hatch(_)));
    assert_eq!(burns(&r), [Some(Burn::Cut), Some(Burn::Engrave)]);
}

#[test]
fn a_call_gives_every_job_and_takes_it_off() {
    let mut r = rig();
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[80,50]]}"#).unwrap();
    let id = items(&r)[0].meta.id.clone();
    let on = |more: &str| format!(r#"{{"item":"{id}"{more}}}"#);
    call(&mut r, "laser", &on("")).unwrap();
    assert_eq!(burns(&r), [Some(Burn::Cut)]);
    assert!(call(&mut r, "laser", &on("")).unwrap_err().contains("already"));
    call(&mut r, "laser", &on(r#","off":true"#)).unwrap();
    assert!(call(&mut r, "laser", &on(r#","off":true"#)).unwrap_err().contains("no beam"));
    call(&mut r, "laser", r#"{"at":[40,25],"job":"engrave","engraving":"deep"}"#).unwrap();
    call(&mut r, "laser", r#"{"refs":[[0,60],[40,80],[80,60]],"job":"score"}"#).unwrap();
    let all = items(&r);
    assert_eq!(burns(&r), [None, Some(Burn::Engrave), Some(Burn::Score)]);
    assert_eq!(all[1].size, Size::BOLD);
    let floor = all[1].meta.id.clone();
    for (args, why) in [
        (format!(r#"{{"item":"{floor}","job":"cut"}}"#), "nothing on this sheet to cut"),
        (r#"{"at":[-90,-90],"job":"engrave"}"#.into(), "no closed shape"),
        (r#"{"at":[40,25],"job":"cut"}"#.into(), "give the item"),
        (r#"{"refs":[[0,0],[9,9]],"engraving":"abyss"}"#.into(), "abyss"),
    ] {
        let said = call(&mut r, "laser", &args).unwrap_err();
        assert!(said.contains(why), "{args}: {said}");
    }
}
