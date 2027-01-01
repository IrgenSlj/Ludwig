//! What stands is changed by calling its maker again (LC1): the same solid, with its places and all that is said of it; the same
//! dimension with another text, the same hatch in another material.

use crate::rig::Rig;
use crate::rig::framed::{framed, sid};
use ludwig_book::inspect::{self, Laid};
use ludwig_book::json::{self, Value};
use ludwig_book::model::{Body, How, Item, ItemId, Number, Part, WHOLE_TURN};
use ludwig_sketchbook::Point2;

/// The flat frame's figure, worked on, the empty one that lies over it hidden.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","hidden":true}"#);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r
}

/// A call as an agent makes it, and what the answer says beside the change.
fn call(r: &mut Rig, row: &str, args: &str) -> Result<String, String> {
    let made = r.pad.call(row, &json::parse(args).unwrap(), vec![]).map_err(|e| e.to_string())?;
    let (base, id, notes) = (made.base, made.id.clone(), made.notes.join(" "));
    r.pad.commit_proposal(base, &id).map_err(|e| e.to_string())?;
    Ok(notes)
}

/// The one solid there is.
fn one(r: &Rig) -> Part {
    let all: Vec<&Part> = r.pad.book().parts.iter().filter(|p| !p.meta.deleted).collect();
    assert_eq!(all.len(), 1);
    all[0].clone()
}

fn frame(r: &mut Rig) -> Part {
    call(r, "extrude", r#"{"outline":"outline","depth":90,"name":"Frame","origins":[[0,0,0],[0,0,500]]}"#).unwrap();
    one(r)
}

#[test]
fn a_depth_said_again_changes_the_solid_it_names_and_nothing_else_of_it() {
    let mut r = rig();
    let was = frame(&mut r);
    call(&mut r, "extrude", &format!(r#"{{"part":"{}","depth":120}}"#, was.meta.id)).unwrap();
    let now = one(&r);
    assert_eq!(now.meta.id, was.meta.id);
    let mut def = was.def.clone();
    def.how = How::Depth(120.0);
    assert_eq!(now.def, def);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(one(&r).def, was.def);
}

#[test]
fn it_takes_another_outline_or_other_holes() {
    let mut r = rig();
    let was = frame(&mut r);
    let id = &was.meta.id;
    call(&mut r, "extrude", &format!(r#"{{"part":"{id}","holes":[]}}"#)).unwrap();
    assert_eq!((one(&r).def.holes, one(&r).def.how), (vec![], How::Depth(90.0)));
    // The holes of another outline are the ones that lie in that.
    call(&mut r, "extrude", &format!(r#"{{"part":"{id}","outline":"opening"}}"#)).unwrap();
    assert_eq!((one(&r).def.outline, one(&r).def.holes), (ItemId("opening".into()), vec![]));
    call(&mut r, "extrude", &format!(r#"{{"part":"{id}","outline":"outline"}}"#)).unwrap();
    assert_eq!(one(&r).def, was.def);
}

#[test]
fn a_turned_solid_takes_another_angle_and_keeps_its_line() {
    let mut r = rig();
    let args = r#"{"outline":"outline","axis":{"item":"outline","span":0},"degrees":90}"#;
    call(&mut r, "revolve", args).unwrap();
    let was = one(&r);
    call(&mut r, "revolve", &format!(r#"{{"part":"{}","degrees":-180}}"#, was.meta.id)).unwrap();
    let (How::Turn(before), How::Turn(after)) = (was.def.how, one(&r).def.how) else { panic!("turned") };
    assert_eq!((after.about, after.degrees), (before.about, -180.0));
    // Another line, and the angle stays.
    call(&mut r, "revolve", &format!(r#"{{"part":"{}","axis":{{"item":"outline","span":1}}}}"#, was.meta.id)).unwrap();
    let How::Turn(last) = one(&r).def.how else { panic!("turned") };
    assert_eq!((last.about.span, last.degrees), (1, -180.0));
    assert_ne!(last.degrees, WHOLE_TURN);
}

/// Sets a row of the properties window, as typing in its field does.
fn typed(r: &mut Rig, field: &str, to: &str) {
    let told = json::parse(&json::to_string(&r.pad.chosen(true, false).unwrap())).unwrap();
    let rows = told.get("rows").and_then(Value::as_array).unwrap();
    let row = rows.iter().find(|row| row.get("field").and_then(Value::as_str) == Some(field)).unwrap();
    let id = row.get("run").and_then(Value::as_str).unwrap();
    let part = |of: &Value| of.get("part").and_then(Value::as_str).unwrap().to_owned();
    let all = row.get("to").and_then(Value::as_array).unwrap().iter().map(part);
    let args: Vec<_> = all.map(|part| format!(r#"{{"part":"{part}","{field}":{to}}}"#)).collect();
    r.cmd(&format!(r#"{{"do":"row","id":"{id}","sheet":"frame","args":[{}]}}"#, args.join(",")));
}

/// What stands is changed where it is picked (1.7): the properties window makes the call an agent makes, for each of them.
#[test]
fn the_size_of_a_picked_solid_is_set_in_its_window_as_its_call_sets_it() {
    let (mut hand, mut agent) = (rig(), rig());
    let id = frame(&mut hand).meta.id;
    let part = frame(&mut agent).meta.id;
    hand.cmd(&format!(r#"{{"do":"part","part":"{id}","place":1}}"#));
    typed(&mut hand, "depth", "120.5");
    call(&mut agent, "extrude", &format!(r#"{{"part":"{part}","depth":120.5}}"#)).unwrap();
    assert_eq!(one(&hand).def, one(&agent).def);
    assert_eq!(one(&hand).def.how, How::Depth(120.5));

    let (mut hand, mut agent) = (rig(), rig());
    let args = r#"{"outline":"outline","axis":{"item":"outline","span":0},"degrees":90}"#;
    call(&mut hand, "revolve", args).unwrap();
    call(&mut agent, "revolve", args).unwrap();
    let (id, part) = (one(&hand).meta.id, one(&agent).meta.id);
    hand.cmd(&format!(r#"{{"do":"part","part":"{id}","place":0}}"#));
    typed(&mut hand, "degrees", "-180");
    call(&mut agent, "revolve", &format!(r#"{{"part":"{part}","degrees":-180}}"#)).unwrap();
    assert_eq!(one(&hand).def, one(&agent).def);
}

#[test]
fn what_its_maker_does_not_change_is_refused_with_the_way_that_does() {
    let mut r = rig();
    let id = frame(&mut r).meta.id;
    for (row, args, why) in [
        ("extrude", format!(r#"{{"part":"{id}","depth":90,"name":"Post"}}"#), "describe"),
        ("extrude", format!(r#"{{"part":"{id}","origins":[]}}"#), "one place at least"),
        ("extrude", format!(r#"{{"part":"{id}"}}"#), "depth"),
        ("extrude", format!(r#"{{"part":"{id}","depth":0}}"#), "above zero"),
        ("extrude", r#"{"part":"no","depth":10}"#.into(), "no part"),
        ("extrude", r#"{"depth":10}"#.into(), "outline"),
        ("revolve", format!(r#"{{"part":"{id}","degrees":90}}"#), "extrude"),
    ] {
        let said = call(&mut r, row, &args).unwrap_err();
        assert!(said.contains(why), "{args}: {said}");
    }
    assert_eq!(one(&r).def.how, How::Depth(90.0));
}

#[test]
fn a_second_solid_of_one_outline_is_told_how_the_first_is_changed() {
    let mut r = rig();
    let id = frame(&mut r).meta.id;
    let said = call(&mut r, "extrude", r#"{"outline":"outline","depth":40}"#).unwrap();
    assert!(said.contains(&id) && said.contains("Frame"), "{said}");
}

#[test]
fn the_hand_gives_an_outline_that_has_a_solid_its_new_depth() {
    let mut r = rig();
    let was = frame(&mut r);
    r.cmd(r#"{"do":"pick","tool":"extrude"}"#);
    r.pick(Point2::new(1200.0, 700.0));
    r.cmd(r#"{"do":"typed","text":"150"}"#);
    let now = one(&r);
    assert_eq!((now.meta.id, now.def.how), (was.meta.id, How::Depth(150.0)));
    assert_eq!((now.def.places, now.def.name), (was.def.places, was.def.name));
    let said = r.pad.chrome().notice.map(|n| n.text).unwrap_or_default();
    assert!(said.contains("Frame"), "{said}");
    assert_eq!(r.pad.book().sheet(&sid("frame")).unwrap().live().count(), 2);
}

/// The last thing drawn on the frame's figure.
fn last(r: &Rig) -> Item {
    r.pad.book().sheet(&sid("frame")).unwrap().live().last().unwrap().clone()
}

/// What an agent reads of it.
fn told(r: &Rig, id: &str) -> String {
    let book = r.pad.book();
    json::to_string(&Laid::of(book, inspect::item(book, "frame", id).unwrap().item.0))
}

#[test]
fn a_dimension_says_something_else_and_stays_where_it_is() {
    let mut r = rig();
    call(&mut r, "dimension", r#"{"a":[0,0],"b":[1200,0],"line":[0,-300]}"#).unwrap();
    let was = last(&r);
    assert!(told(&r, &was.meta.id).contains(r#""text":"1200""#), "{}", told(&r, &was.meta.id));
    call(&mut r, "dimension", &format!(r#"{{"item":"{}","text":"about 1.2 m"}}"#, was.meta.id)).unwrap();
    let now = last(&r);
    let (Body::Dimension(before), Body::Dimension(after)) = (was.body, now.body) else { panic!("dimensions") };
    assert_eq!((now.meta.id, after.text), (was.meta.id, "about 1.2 m".to_owned()));
    assert_eq!((after.a, after.b, after.at, after.number), (before.a, before.b, before.at, Number::Typed));
}

#[test]
fn a_hatch_takes_another_material_as_if_it_were_laid_in_that() {
    let mut r = rig();
    call(&mut r, "hatch", r#"{"at":[50,700],"material":"LW-CONCRETE"}"#).unwrap();
    let was = last(&r);
    assert!(told(&r, &was.meta.id).contains(r#""material":"LW-CONCRETE""#), "{}", told(&r, &was.meta.id));
    call(&mut r, "hatch", &format!(r#"{{"item":"{}","material":"LW-TIMBER"}}"#, was.meta.id)).unwrap();
    let now = last(&r);
    let mut fresh = rig();
    call(&mut fresh, "hatch", r#"{"at":[50,700],"material":"LW-TIMBER"}"#).unwrap();
    assert_eq!(now.meta.id, was.meta.id);
    assert_eq!(now.body, last(&fresh).body);
}

#[test]
fn an_item_that_its_row_does_not_make_is_refused() {
    let mut r = rig();
    call(&mut r, "dimension", r#"{"a":[0,0],"b":[1200,0],"line":[0,-300]}"#).unwrap();
    let id = last(&r).meta.id;
    for (row, args, why) in [
        ("dimension", r#"{"item":"outline","text":"1 m"}"#.to_owned(), "no dimension"),
        ("dimension", format!(r#"{{"item":"{id}"}}"#), "text"),
        ("dimension", format!(r#"{{"item":"{id}","text":"1 m","a":[0,0]}}"#), "item"),
        ("hatch", format!(r#"{{"item":"{id}","material":"LW-CONCRETE"}}"#), "no hatch"),
        ("hatch", r#"{"item":"outline","material":"LW-CONCRETE","at":[1,1]}"#.to_owned(), "item"),
        ("hatch", r#"{"material":"LW-CONCRETE"}"#.to_owned(), "at"),
    ] {
        let said = call(&mut r, row, &args).unwrap_err();
        assert!(said.contains(why), "{args}: {said}");
    }
}
