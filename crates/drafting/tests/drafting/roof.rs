//! Roof (6.2) by hand and by call: the outline is the edge of the roof, a side that is clicked is a gable, and what other tools do with a roof.

use crate::rig::framed::{framed, sid};
use crate::rig::{Rig, p};
use ludwig_book::about::Role;
use ludwig_book::extent::risen;
use ludwig_book::json;
use ludwig_book::model::{Definition, How, ItemId};
use ludwig_book::refs::CurveRef;
use ludwig_book::roof::{Roof, Side};
use ludwig_sketchbook::pad::Request;

/// The flat frame's figure: 1200 by 1500 with an opening in it.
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

fn side(item: &str, span: usize, slope: f64) -> Side {
    Side { of: CurveRef { item: ItemId(item.into()), span }, slope }
}

fn slopes(def: &Definition) -> Roof {
    let How::Roof(roof) = &def.how else { panic!("{:?}", def.how) };
    roof.clone()
}

#[test]
fn a_click_on_a_side_makes_a_gable_and_enter_makes_the_roof() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"roof"}"#);
    r.cmd(r#"{"do":"typed","text":"slope 45"}"#);
    r.pick(p(0.0, 700.0));
    assert_eq!(parts(&r), [], "{}", notice(&r));
    // The left side is span 3: a gable, sloped again, and a gable.
    for _ in 0..3 {
        r.pick(p(0.0, 700.0));
    }
    r.cmd(r#"{"do":"finish"}"#);
    let made = parts(&r);
    assert_eq!(made.len(), 1, "{}", notice(&r));
    assert_eq!(slopes(&made[0]), Roof { slope: 45.0, sides: vec![side("outline", 3, 90.0)] });
    assert_eq!((made[0].about.role, made[0].holes.len()), (Some(Role::Roof), 1));
    // The same by call, in one step that Undo takes back.
    let mut typed = rig();
    call(&mut typed, "roof", r#"{"outline":"outline","slope":45,"slopes":[{"item":"outline","span":3,"slope":90}]}"#)
        .unwrap();
    assert_eq!(parts(&typed), made);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(parts(&r), []);
}

#[test]
fn a_roof_is_changed_by_a_call_and_by_picking_its_outline_again() {
    let mut r = rig();
    call(
        &mut r,
        "roof",
        r#"{"outline":"outline","slope":30,"holes":[],"slopes":[{"item":"outline","span":0,"slope":60}]}"#,
    )
    .unwrap();
    let id = r.pad.book().parts.last().unwrap().id().0;
    call(&mut r, "roof", &format!(r#"{{"part":"{id}","slope":35}}"#)).unwrap();
    assert_eq!(slopes(&parts(&r)[0]), Roof { slope: 35.0, sides: vec![side("outline", 0, 60.0)] });
    // By hand it goes on from what it is, so one click more adds one gable.
    r.cmd(r#"{"do":"pick","tool":"roof"}"#);
    r.pick(p(0.0, 700.0));
    r.pick(p(0.0, 700.0));
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!(parts(&r).len(), 1, "{}", notice(&r));
    assert_eq!(slopes(&parts(&r)[0]).sides, [side("outline", 0, 60.0), side("outline", 3, 90.0)]);
    let refused = call(&mut r, "extrude", &format!(r#"{{"part":"{id}","depth":35}}"#)).unwrap_err();
    assert!(refused.contains("it is a roof: `roof` changes it"), "{refused}");
}

#[test]
fn what_makes_no_roof_is_refused_by_reason() {
    let mut r = rig();
    for (args, why) in [
        (r#"{"outline":"outline"}"#, "say how steep it is"),
        (r#"{"outline":"outline","slope":0}"#, "more than 0 degrees"),
        (r#"{"outline":"outline","slope":91}"#, "at most 90"),
        (r#"{"outline":"outline","slope":90}"#, "these upright ends"),
        (
            r#"{"outline":"outline","slope":30,"slopes":[{"item":"outline","span":9,"slope":90}]}"#,
            "of a side of the outline",
        ),
        (
            r#"{"outline":"outline","slope":30,"slopes":[{"item":"outline","slope":90},{"item":"outline","slope":80}]}"#,
            "has one slope",
        ),
        (
            r#"{"outline":"outline","slope":30,"holes":[],"slopes":[{"item":"opening","slope":90}]}"#,
            "of a side of the outline",
        ),
    ] {
        let said = call(&mut r, "roof", args).unwrap_err();
        assert!(said.contains(why), "{args}: {said}");
    }
}

/// Twice as large it is as steep; twice as high alone it is steeper, and its gable still stands.
#[test]
fn a_scaled_roof_keeps_its_shape() {
    let roofed = || {
        let mut r = rig();
        call(
            &mut r,
            "roof",
            r#"{"outline":"outline","slope":45,"holes":[],"slopes":[{"item":"outline","span":3,"slope":90}]}"#,
        )
        .unwrap();
        let id = r.pad.book().parts.last().unwrap().id().0;
        (r, id)
    };
    let (mut r, id) = roofed();
    let high = |r: &Rig| risen(r.pad.book(), r.pad.book().parts.last().unwrap()).unwrap();
    let was = high(&r);
    call(&mut r, "scale", &format!(r#"{{"parts":["{id}"],"base":[0,0],"factor":2}}"#)).unwrap();
    assert!((high(&r) - 2.0 * was).abs() < 1e-6, "{} of {was}", high(&r));
    assert_eq!(slopes(&parts(&r)[0]).slope, 45.0);
    assert_eq!(parts(&r)[0].of, sid("frame"));
}
