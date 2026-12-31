//! List of parts (K2g): put on a page by a pick and by a call alike, moved by the same again, and taken off.

use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use ludwig_book::about::{About, Role};
use ludwig_book::edit::Edit;
use ludwig_book::facts::Question;
use ludwig_book::frame::Frame;
use ludwig_book::list::List;
use ludwig_book::model::{Anchor, Definition, How, ItemId, PartId, SheetId};
use ludwig_book::{Point2, Point3, json};
use ludwig_sketchbook::gesture::Phase;

/// The frame as a door, and a page in hand.
fn rig() -> (Rig, SheetId) {
    let mut r = framed();
    let def = Definition {
        name: "Frame".into(),
        of: sid("frame"),
        outline: ItemId("outline".into()),
        holes: vec![],
        how: How::Depth(90.0),
        places: vec![Frame::plan(Point3::default())].into(),
        with: vec![],
        finish: Default::default(),
        halves: vec![],
        about: About { role: Some(Role::Door), ..About::default() },
    };
    commit(&mut r, vec![Edit::AddPart { id: PartId("frame".into()), def }]);
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Paper 1"}"#);
    let page = r.pad.active_sheet().clone();
    r.cmd(&format!(r#"{{"do":"look","sheet":"{}","format":"A4"}}"#, page.0));
    let head = &r.pad.book().sheet(&page).unwrap().head;
    assert!(head.rect.is_some() && matches!(head.anchor, Anchor::Page { .. }));
    (r, page)
}

fn lists(r: &Rig, page: &SheetId) -> Vec<List> {
    r.pad.book().sheet(page).unwrap().head.lists.clone()
}

fn call(r: &mut Rig, args: &str) -> Result<String, String> {
    let made = r.pad.call("part_list", &json::parse(args).unwrap(), vec![]).map_err(|e| e.to_string())?;
    let (base, id, said) = (made.base, made.id.clone(), made.summary("List of parts", "Paper 1"));
    r.pad.commit_proposal(base, &id).map(|_| said).map_err(|e| e.to_string())
}

#[test]
fn a_pick_puts_all_parts_on_the_page_and_tab_those_of_one_role() {
    let (mut r, page) = rig();
    let at = Point2::new(60.0, 200.0);
    r.cmd(r#"{"do":"pick","tool":"part_list"}"#);
    r.ev(Phase::Move, r.pad.viewport().to_screen(at));
    let shown = r.pad.take_scene().draft.unwrap();
    assert!(lists(&r, &page).is_empty() && shown.parts.len() > 5, "it is seen before it is put down");
    assert_eq!(r.pad.chrome().status.choice, Some([0, 2]), "all parts, and doors");
    r.pick(at);
    let [List { of: Question(ref of), at: put }] = lists(&r, &page)[..] else { panic!() };
    assert!(of.is_empty());
    assert!(put.distance(at) < 1.0, "{put:?}");

    r.cmd(r#"{"do":"pick","tool":"part_list"}"#);
    r.cmd(r#"{"do":"cycle"}"#);
    r.pick(at);
    assert_eq!(lists(&r, &page).iter().map(|l| l.of.role()).collect::<Vec<_>>(), [None, Some(Role::Door)]);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(lists(&r, &page).len(), 1);
}

#[test]
fn a_call_puts_it_moves_it_and_takes_it_off() {
    let (mut r, page) = rig();
    let said = call(&mut r, r#"{"role":"door"}"#).unwrap();
    assert!(said.contains("lists the doors on the paper") && said.contains("it has one row"), "{said}");
    call(&mut r, r#"{"role":"door","at":[20,200]}"#).unwrap();
    let put = List { of: Some(Role::Door).into(), at: Point2::new(20.0, 200.0) };
    assert_eq!(lists(&r, &page), [put]);
    assert!(call(&mut r, r#"{"role":"stair","at":[20,100]}"#).unwrap().contains("no part yet"));
    let said = call(&mut r, r#"{"role":"door","remove":true}"#).unwrap();
    assert!(said.contains("takes the list of doors off the paper"), "{said}");
    assert_eq!(lists(&r, &page).len(), 1);
    // The settings of the sheet read what it can list, and what it does.
    let chrome = json::to_string(&r.pad.chrome());
    let can = r#""lists":[{"role":null,"name":"Parts","on":false},{"role":"door","name":"Doors","on":false},"#;
    let has = r#"{"role":"stair","name":"Stairs","on":true}]"#;
    assert!(chrome.contains(&format!("{can}{has}")), "{chrome}");

    // Any question lists its parts, and the line for the person says how the list is headed.
    let said = call(&mut r, r#"{"asks":{"role":"door","material":null},"at":[20,60]}"#).unwrap();
    assert!(said.contains("lists the doors on the paper") && said.contains("Doors: no material"), "{said}");
    let said = call(&mut r, r#"{"asks":{"props":[{"name":"Fire rating","to":"30 min"}]},"at":[20,40]}"#).unwrap();
    assert!(said.contains("Parts: Fire rating 30 min") && said.contains("no part yet"), "{said}");
    let both = call(&mut r, r#"{"role":"door","asks":{"material":null}}"#).unwrap_err();
    assert!(both.contains("the role is said in it"), "{both}");
    assert!(call(&mut r, r#"{"asks":{"colour":"red"}}"#).unwrap_err().contains("no part is asked for its `colour`"));

    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    assert!(call(&mut r, "{}").unwrap_err().contains("stands on paper"));
}

#[test]
fn the_hand_lists_the_parts_of_a_material_or_a_level_and_takes_any_list_off() {
    let (mut r, page) = rig();
    let run = |r: &mut Rig, row: &str, args: &str| {
        let made = r.pad.call(row, &json::parse(args).unwrap(), vec![]).unwrap();
        let (base, id) = (made.base, made.id.clone());
        r.pad.commit_proposal(base, &id).unwrap();
    };
    run(&mut r, "describe", r#"{"part":"frame","material":"LW-TIMBER"}"#);
    run(&mut r, "level", r#"{"name":"Ground floor","level":0}"#);
    r.cmd(r#"{"do":"pick","tool":"part_list"}"#);
    assert_eq!(r.pad.chrome().status.choice, Some([0, 0]));
    let mut heads = Vec::new();
    for i in 0..4 {
        r.pick(Point2::new(60.0, 200.0 - 20.0 * f64::from(i)));
        r.cmd(r#"{"do":"cycle"}"#);
        heads.push(ludwig_book::list::heading(r.pad.book(), &lists(&r, &page).last().unwrap().of));
    }
    let (timber, level) = (&heads[2], &heads[3]);
    assert!(timber.starts_with("Parts: ") && level == "Parts: Ground floor", "{heads:?}");
    // Each is a key of the sheet's settings, and so is a list only a call could ask for.
    run(&mut r, "part_list", r#"{"asks":{"name":"Frame"},"at":[20,40]}"#);
    let view = json::to_string(&r.pad.chrome());
    assert!(view.contains(r#""name":"Parts: Ground floor","on":true"#), "{view}");
    let own = r#"{"role":null,"asks":{"name":"Frame"},"name":"Parts: Frame","on":true}"#;
    assert!(view.contains(own), "{view}");
    r.cmd(&format!(
        r#"{{"do":"row","id":"part_list","sheet":"{}","args":{{"asks":{{"name":"Frame"}},"remove":true}}}}"#,
        page.0
    ));
    assert_eq!(lists(&r, &page).len(), 4);
}
