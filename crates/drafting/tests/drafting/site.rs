//! Site (4.16) by hand and by call: ground between heights over an outline, water up to a level in one, and what makes neither.

use crate::rig::framed::framed;
use crate::rig::{Rig, p};
use ludwig_book::about::Role;
use ludwig_book::json;
use ludwig_book::model::{Definition, How};
use ludwig_book::terrain::Terrain;
use ludwig_sketchbook::pad::Request;

/// The flat frame's figure: 1200 by 1450 with an opening in it.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","hidden":true}"#);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r
}

fn call(r: &mut Rig, id: &str, args: &str) -> Result<String, String> {
    let ask = Request { id: id.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    let said = r.pad.propose(ask).map(|p| p.summary(id, "frame")).map_err(|e| e.to_string())?;
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).map_err(|e| e.to_string())?;
    Ok(said)
}

fn parts(r: &Rig) -> Vec<Definition> {
    r.pad.book().parts.iter().filter(|p| !p.meta.deleted).map(|p| p.def.clone()).collect()
}

fn notice(r: &Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

fn ground(def: &Definition) -> Terrain {
    let How::Ground(ground) = &def.how else { panic!("{:?}", def.how) };
    ground.clone()
}

fn foot(def: &Definition) -> f64 {
    def.places.first().unwrap().pose.axes().unwrap().0.z
}

const SLOPE: &str = r#"{"outline":"outline","heights":[[0,0,0],[1200,0,0],[1200,1450,300],[0,1450,300]],"depth":800}"#;

#[test]
fn the_outline_is_picked_then_places_each_with_its_height() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"site"}"#);
    r.pick(p(0.0, 700.0));
    r.cmd(r#"{"do":"finish"}"#);
    assert!(parts(&r).is_empty() && notice(&r).contains("click a place first"), "{}", notice(&r));
    r.cmd(r#"{"do":"pick","tool":"site"}"#);
    r.pick(p(0.0, 700.0));
    // A height counts for the place before it, and for those that come until another is typed.
    for (x, y, high) in [(0.0, 0.0, None), (1200.0, 0.0, None), (1200.0, 1450.0, Some(300)), (0.0, 1450.0, None)] {
        r.pick(p(x, y));
        if let Some(high) = high {
            r.cmd(&format!(r#"{{"do":"typed","text":"{high}"}}"#));
        }
    }
    r.cmd(r#"{"do":"typed","text":"depth 800"}"#);
    r.cmd(r#"{"do":"finish"}"#);
    let made = parts(&r);
    assert_eq!(made.len(), 1, "{}", notice(&r));
    let corners = vec![(p(0.0, 0.0), 0.0), (p(1200.0, 0.0), 0.0), (p(1200.0, 1450.0), 300.0), (p(0.0, 1450.0), 300.0)];
    assert_eq!(ground(&made[0]), Terrain { heights: corners, depth: 800.0 });
    assert_eq!((made[0].about.role, made[0].holes.len()), (Some(Role::Ground), 0));
    // The same by call, in one step that Undo takes back.
    let mut typed = rig();
    call(&mut typed, "site", SLOPE).unwrap();
    assert_eq!(parts(&typed), made);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(parts(&r), []);
}

#[test]
fn ground_is_changed_by_a_call_and_by_picking_its_outline_again() {
    let mut r = rig();
    call(&mut r, "site", SLOPE).unwrap();
    let id = r.pad.book().parts.last().unwrap().id().0;
    call(&mut r, "site", &format!(r#"{{"part":"{id}","depth":900}}"#)).unwrap();
    assert_eq!((ground(&parts(&r)[0]).heights.len(), ground(&parts(&r)[0]).depth), (4, 900.0));
    // By hand it goes on from what it is: one place more, and one that has a height gets another.
    r.cmd(r#"{"do":"pick","tool":"site"}"#);
    r.pick(p(0.0, 700.0));
    r.pick(p(600.0, 1450.0));
    r.cmd(r#"{"do":"typed","text":"500"}"#);
    r.pick(p(0.0, 1450.0));
    r.cmd(r#"{"do":"finish"}"#);
    let all = parts(&r);
    assert_eq!(all.len(), 1, "{}", notice(&r));
    let heights: Vec<f64> = ground(&all[0]).heights.iter().map(|h| h.1).collect();
    assert_eq!(heights, [0.0, 0.0, 300.0, 500.0, 500.0]);
    let refused = call(&mut r, "extrude", &format!(r#"{{"part":"{id}","depth":35}}"#)).unwrap_err();
    assert!(refused.contains("`site` changes it"), "{refused}");
}

#[test]
fn water_stands_up_to_its_level() {
    let mut r = rig();
    call(&mut r, "site", r#"{"outline":"opening","level":-150,"depth":600,"name":"Pond"}"#).unwrap();
    let made = parts(&r);
    assert_eq!(
        (made[0].how.clone(), made[0].about.role, foot(&made[0])),
        (How::Depth(600.0), Some(Role::Water), -750.0)
    );
    // By hand, with Tab.
    let mut by_hand = rig();
    by_hand.cmd(r#"{"do":"pick","tool":"site"}"#);
    by_hand.cmd(r#"{"do":"typed","text":"water"}"#);
    by_hand.pick(p(100.0, 700.0));
    by_hand.cmd(r#"{"do":"typed","text":"-150"}"#);
    by_hand.cmd(r#"{"do":"finish"}"#);
    let water = parts(&by_hand);
    assert_eq!(water.len(), 1, "{}", notice(&by_hand));
    assert_eq!(
        (water[0].how.clone(), water[0].about.role, foot(&water[0])),
        (How::Depth(500.0), Some(Role::Water), -650.0)
    );
}

#[test]
fn what_makes_no_site_is_refused_by_reason() {
    let mut r = rig();
    for (args, why) in [
        (r#"{"outline":"outline"}"#, "say how high the ground lies"),
        (r#"{"outline":"outline","heights":[[0,0,0]],"level":9}"#, "give one of them"),
        (r#"{"outline":"outline","heights":[[0,0,0],[0,0,9]]}"#, "heights 1 and 2 differ at one place"),
        (r#"{"outline":"outline","heights":[[0,0,0]],"holes":["opening"]}"#, "holes"),
    ] {
        let said = call(&mut r, "site", args).unwrap_err();
        assert!(said.contains(why), "{args}: {said}");
    }
}
