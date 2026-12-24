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
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Sheet 1"}"#);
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
    let (base, id, said) = (made.base, made.id.clone(), made.summary("List of parts", "Sheet 1"));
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
    assert!(said.contains("lists the doors on the page") && said.contains("it has one row"), "{said}");
    call(&mut r, r#"{"role":"door","at":[20,200]}"#).unwrap();
    let put = List { of: Some(Role::Door).into(), at: Point2::new(20.0, 200.0) };
    assert_eq!(lists(&r, &page), [put]);
    assert!(call(&mut r, r#"{"role":"stair","at":[20,100]}"#).unwrap().contains("no part yet"));
    let said = call(&mut r, r#"{"role":"door","remove":true}"#).unwrap();
    assert!(said.contains("takes the list of doors off the page"), "{said}");
    assert_eq!(lists(&r, &page).len(), 1);
    // The settings of the sheet read what it can list, and what it does.
    let chrome = json::to_string(&r.pad.chrome());
    assert!(
        chrome
            .contains(r#""lists":[{"role":null,"name":"Parts","on":false},{"role":"door","name":"Doors","on":false}]"#)
    );

    // Any question lists its parts, and the line for the person says how the list is headed.
    let said = call(&mut r, r#"{"asks":{"role":"door","material":null},"at":[20,60]}"#).unwrap();
    assert!(said.contains("lists the doors on the page") && said.contains("Doors: no material"), "{said}");
    let said = call(&mut r, r#"{"asks":{"props":[{"name":"Fire rating","to":"30 min"}]},"at":[20,40]}"#).unwrap();
    assert!(said.contains("Parts: Fire rating 30 min") && said.contains("no part yet"), "{said}");
    let both = call(&mut r, r#"{"role":"door","asks":{"material":null}}"#).unwrap_err();
    assert!(both.contains("the role is said in it"), "{both}");
    assert!(call(&mut r, r#"{"asks":{"colour":"red"}}"#).unwrap_err().contains("no part is asked for its `colour`"));

    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    assert!(call(&mut r, "{}").unwrap_err().contains("stands on paper"));
}
