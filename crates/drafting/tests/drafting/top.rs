//! A new project opens on Top, the view from above that every project has, and what a plan takes it takes (2.52).

use crate::rig::Rig;
use ludwig_book::Point3;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::{Anchor, Sheet};
use ludwig_book::part::Part;
use ludwig_book::placed::{Seen, seen_as};
use ludwig_book::section::Side;
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::gesture::{Button, Mods};
use ludwig_sketchbook::pad::{Command, Config, Pad};
use ludwig_sketchbook::taps::Pointer;
use ludwig_sketchbook::tool::catalogue::Catalogue;

/// A new project in Ludwig, with nothing drawn.
pub(super) fn new() -> Rig {
    let catalogue = Catalogue::with(&ENTRIES);
    let mut pad = Pad::new(Config { project: "new".into(), seed: 7, epoch_ms: 1.0e12, catalogue });
    pad.command(Command::Resize { width: 800.0, height: 600.0, from: None }).unwrap();
    let mut r = Rig { pad, t: 1000.0, mods: Mods::default(), button: Button::Primary, pointer: Pointer::Mouse };
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r
}

pub(super) fn call(r: &mut Rig, id: &str, args: &str) -> Result<(), String> {
    let made = r.pad.call(id, &json::parse(args).unwrap(), vec![]).map_err(|why| why.to_string())?;
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).map(drop).map_err(|why| why.to_string())
}

fn told(s: &Sheet) -> (&str, Option<Side>, Option<Seen>) {
    (&s.head.name, s.head.stands, seen_as(s))
}

#[test]
fn a_new_project_opens_on_top_and_has_no_drawing() {
    let mut r = new();
    assert_eq!(r.pad.book().sheets.len(), 1);
    assert_eq!(told(r.sheet()), ("Top", Some(Side::Top), Some(Seen::Plan)));
    assert!(matches!(r.sheet().head.anchor, Anchor::View { frame, .. } if frame == Frame::plan(Point3::ORIGIN)));
    assert!(!r.pad.chrome().can_undo, "it was there from the start");
    assert!(call(&mut r, "view", r#"{"standing":"top"}"#).unwrap_err().contains("it is there already: Top"));
    // The first drawing of one's own is the first.
    r.cmd(r#"{"do":"new_figure","name":""}"#);
    assert_eq!(told(r.sheet()), ("Drawing 1", None, Some(Seen::Plan)));
}

/// A project of views alone is opened on Top again, whichever was made last, and one with a drawing of one's own on that.
#[test]
fn a_project_of_views_opens_on_top_again() {
    let mut r = new();
    for side in ["front", "section_right"] {
        call(&mut r, "view", &format!(r#"{{"standing":"{side}"}}"#)).unwrap();
    }
    let again = |r: &mut Rig| {
        let book = r.pad.book().to_json();
        r.pad.command(Command::Load { book }).unwrap();
        r.sheet().head.name.clone()
    };
    assert_eq!(again(&mut r), "Top");
    r.cmd(r#"{"do":"new_figure","name":"Site"}"#);
    call(&mut r, "view", r#"{"standing":"left"}"#).unwrap();
    assert_eq!(again(&mut r), "Site");
}

/// It lies on the ground: a solid that is drawn there stands on it, and a cut that is drawn there is upright.
#[test]
fn what_a_plan_takes_top_takes() {
    let mut r = new();
    for (row, args) in [
        ("box", r#"{"corners":[[0,0],[4000,3000]],"height":2500}"#),
        ("stair", r#"{"from":[0,9000],"to":[1200,9000],"degrees":-720,"wide":1200,"storey":3000}"#),
        ("line", r#"{"refs":[[0,0],[2000,0]]}"#),
        ("floor_plan", r#"{"level":1200}"#),
        ("section", r#"{"from":[-1000,1500],"to":[5000,1500]}"#),
    ] {
        r.cmd(r#"{"do":"select","sheet":"sheet-1"}"#);
        call(&mut r, row, args).map_err(|why| format!("{row}: {why}")).unwrap();
    }
    let stands = |p: &Part| (p.def.of.0 == "sheet-1").then(|| p.def.places[0].pose.axes().unwrap().0.z);
    let feet: Vec<f64> = r.pad.book().parts.iter().filter_map(stands).collect();
    // The steps of the stair are one solid at many places: the first is as high as one step.
    assert!(feet.len() == 2 && feet[0] == 0.0 && feet[1] > 0.0 && feet[1] < 200.0, "{feet:?}");
    let sheets: Vec<_> = r.pad.book().sheets.iter().map(told).collect();
    let own = |seen| sheets.iter().filter(|s| s.1.is_none() && s.2 == Some(seen)).count();
    assert_eq!((own(Seen::Plan), own(Seen::Section)), (1, 1), "{sheets:?}");
}

/// It lies still while it is drawn on, and is as it was left when one comes back: a view from the side shows all there is each time.
#[test]
fn top_stays_still_under_the_hand() {
    let mut r = new();
    r.cmd(r#"{"do":"pan_view","dx":-900,"dy":400}"#);
    let view = *r.pad.viewport();
    call(&mut r, "line", r#"{"refs":[[0,0],[2000,0]]}"#).unwrap();
    call(&mut r, "box", r#"{"corners":[[0,0],[40000,3000]],"height":2500}"#).unwrap();
    assert_eq!(*r.pad.viewport(), view);
    call(&mut r, "view", r#"{"standing":"front"}"#).unwrap();
    r.cmd(r#"{"do":"select","sheet":"sheet-1"}"#);
    assert_eq!(*r.pad.viewport(), view);
}
