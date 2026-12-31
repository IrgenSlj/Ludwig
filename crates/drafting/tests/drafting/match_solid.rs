//! Match on a solid (V402): the second gets the material, the colour and the layer of the first, by hand and in one call.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::json;

fn call(r: &mut Rig, id: &str, args: &str) -> Result<(), String> {
    let made = r.pad.call(id, &json::parse(args).unwrap(), vec![]).map_err(|e| e.to_string())?;
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).map(|_| ()).map_err(|e| e.to_string())
}

/// Three solids; the first is of oak, brown, on Doors.
fn rig() -> (Rig, Vec<String>) {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    let had = r.pad.book().parts.len();
    for name in ["Leaf", "Side", "Side"] {
        let args = format!(r#"{{"outline":"outline","depth":90,"holes":[],"name":"{name}"}}"#);
        call(&mut r, "extrude", &args).unwrap();
    }
    let ids: Vec<String> = r.pad.book().parts[had..].iter().map(|p| p.id().0).collect();
    let args = r##"{"part":"ID","material":"Oak","colour":"#aa5522","layer":"Doors"}"##.replace("ID", &ids[0]);
    call(&mut r, "describe", &args).unwrap();
    (r, ids)
}

/// What each of these says of its look: the material, the colour and the layer.
fn looks(r: &Rig, ids: &[String]) -> Vec<String> {
    let part = |id: &String| r.pad.book().parts.iter().find(|p| p.meta.id == *id).unwrap();
    let said = |id| &part(id).def.about;
    ids.iter().map(|id| format!("{:?} {:?} {:?}", said(id).material, said(id).colour, said(id).layer)).collect()
}

fn click(r: &mut Rig, id: &str) {
    r.cmd(&format!(r#"{{"do":"part","part":"{id}","place":0}}"#));
}

#[test]
fn a_solid_clicked_takes_the_material_colour_and_layer_of_the_first() {
    let (mut r, ids) = rig();
    let before = looks(&r, &ids);
    assert_ne!(before[0], before[1]);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    r.cmd(r#"{"do":"run","id":"match"}"#);
    assert!(r.pad.chrome().talk.wants.contains("solid"), "{}", r.pad.chrome().talk.wants);
    click(&mut r, &ids[0]);
    assert_eq!(looks(&r, &ids), before, "the first click only takes");
    click(&mut r, &ids[1]);
    let now = looks(&r, &ids);
    assert_eq!((&now[1], &now[2]), (&before[0], &before[2]));
    let revision = r.pad.revision();
    click(&mut r, &ids[1]);
    assert_eq!(r.pad.revision(), revision, "one that has the look already does not change");
    click(&mut r, &ids[2]);
    assert_eq!(looks(&r, &ids), vec![before[0].clone(); 3], "it goes on till Escape");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(looks(&r, &ids)[2], before[2], "one undo for each");
}

#[test]
fn the_one_solid_that_is_picked_before_gives_its_look() {
    let (mut r, ids) = rig();
    let before = looks(&r, &ids);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    click(&mut r, &ids[0]);
    r.cmd(r#"{"do":"run","id":"match"}"#);
    click(&mut r, &ids[2]);
    assert_eq!(looks(&r, &ids)[2], before[0]);
}

#[test]
fn one_call_gives_it_to_several_by_id_or_by_name() {
    let (mut r, ids) = rig();
    let before = looks(&r, &ids);
    call(&mut r, "match", &r#"{"like":"ID","parts":["Side"]}"#.replace("ID", &ids[0])).unwrap();
    assert_eq!(looks(&r, &ids), vec![before[0].clone(); 3]);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(looks(&r, &ids), before);
    let none = call(&mut r, "match", &r#"{"like":"ID","parts":["Roof"]}"#.replace("ID", &ids[0]));
    assert_eq!(none, Err("the call makes nothing: no solid Roof".into()));
}
