//! Delete solid (X9): a part goes by a pick or by a call, its figure stays, and what was made with it lets go of it. An outline that
//! is deleted takes its solid with it (OC11d).

use crate::rig::Rig;
use crate::rig::framed::{framed, sid};
use ludwig_book::json;
use ludwig_book::model::{Part, PartId};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Request;

fn propose(r: &mut Rig, row: &str, args: &str) -> Result<(), String> {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    r.pad.propose(ask).map(|_| ()).map_err(|e| e.to_string())
}

fn call(r: &mut Rig, row: &str, args: &str) {
    propose(r, row, args).unwrap();
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
}

fn part<'a>(r: &'a Rig, id: &str) -> &'a Part {
    r.pad.book().part(&PartId(id.into())).unwrap()
}

/// A leaf 1200 wide with a round post beside it, and the leaf cut by the post.
fn rig() -> (Rig, String, String) {
    let mut r = framed();
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","hidden":true}"#);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut r, "extrude", r#"{"outline":"outline","depth":90,"holes":[],"name":"Leaf"}"#);
    call(&mut r, "circle", r#"{"center":[2000,0],"radius":300}"#);
    let round = r.pad.book().sheet(&sid("frame")).unwrap().live().last().unwrap().meta.id.clone();
    call(&mut r, "extrude", &format!(r#"{{"outline":"{round}","depth":500,"name":"Post"}}"#));
    let ids: Vec<String> = r.pad.book().parts.iter().map(|p| p.meta.id.clone()).collect();
    let [leaf, post] = &ids[ids.len() - 2..] else { panic!("two parts") };
    call(&mut r, "subtract", &format!(r#"{{"part":"{leaf}","with":["{post}"]}}"#));
    (r, leaf.clone(), post.clone())
}

/// The post is gone, the leaf is made without it, and one undo has both back.
fn gone_and_back(r: &mut Rig, leaf: &str, post: &str) {
    assert!(part(r, post).meta.deleted && !part(r, leaf).meta.deleted);
    assert_eq!(part(r, leaf).def.with, []);
    let outline = &part(r, post).def.outline;
    assert!(!r.pad.book().sheet(&sid("frame")).unwrap().item(outline).unwrap().meta.deleted, "its figure stays");
    r.cmd(r#"{"do":"undo"}"#);
    assert!(!part(r, post).meta.deleted);
    assert_eq!(part(r, leaf).def.with.len(), 1);
}

#[test]
fn by_call_it_says_what_it_deletes_and_what_was_made_with_it() {
    let (mut r, leaf, post) = rig();
    assert!(propose(&mut r, "delete_solid", r#"{"part":"none"}"#).unwrap_err().contains("no part none"));
    propose(&mut r, "delete_solid", &format!(r#"{{"part":"{post}"}}"#)).unwrap();
    let p = r.pad.proposal().unwrap();
    let (said, id) = (p.summary("Delete solid", "Frame"), p.id.clone());
    assert!(p.deletes());
    assert!(said.contains("removes a solid") && said.contains("makes Leaf without Post"), "{said}");
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    gone_and_back(&mut r, &leaf, &post);
}

#[test]
fn by_hand_each_pick_deletes_one_in_2d_and_in_3d() {
    let (mut r, leaf, post) = rig();
    r.cmd(r#"{"do":"pick","tool":"delete_solid"}"#);
    r.pick(Point2::new(2300.0, 0.0));
    gone_and_back(&mut r, &leaf, &post);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.in_3d();
    r.cmd(r#"{"do":"run","id":"delete_solid"}"#);
    r.cmd(&format!(r#"{{"do":"part","part":"{post}"}}"#));
    gone_and_back(&mut r, &leaf, &post);
}

/// V398: a hand hears why nothing was done, where a tool of 3D went to, and nothing that it sees.
#[test]
fn in_3d_each_message_says_what_a_hand_does_not_see() {
    let (mut r, ..) = rig();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.in_3d();
    let said = |r: &Rig| r.pad.chrome().notice.map(|n| n.text).unwrap_or_default();
    r.cmd(r#"{"do":"run","id":"move"}"#);
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!(said(&r), "Nothing was picked for Move");
    r.cmd(r#"{"do":"typed","text":"box 9000,9000 1000 1000 1000"}"#);
    assert!(said(&r).ends_with(" is made"), "{}", said(&r));
    r.cmd(r#"{"do":"run","id":"stair"}"#);
    assert!(said(&r).ends_with(" is made"), "it stays in the view: {}", said(&r));
    assert_eq!((r.pad.chrome().current, r.pad.chrome().in_space), ("stair", true));
    r.cmd(r#"{"do":"run","id":"cut_paper"}"#);
    assert!(said(&r).starts_with("Cut paper works on the paper: "), "{}", said(&r));
}

/// V398: the key deletes the solid that is picked, as it does a line; with none it does nothing.
#[test]
fn the_delete_key_takes_the_solid_that_is_picked_in_3d() {
    let (mut r, leaf, post) = rig();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.in_3d();
    for key in ["delete", "backspace"] {
        r.cmd(&format!(r#"{{"do":"run","id":"delete","key":"{key}"}}"#));
        assert_eq!(r.pad.chrome().current, "select", "{key} with nothing picked");
        r.cmd(&format!(r#"{{"do":"part","part":"{post}"}}"#));
        let id = r.pad.chrome().keys.into_iter().find(|k| k.chord == key).map(|k| k.id);
        assert_eq!(id, Some("delete"), "3D has the key once a solid is picked");
        r.cmd(&format!(r#"{{"do":"run","id":"delete","key":"{key}"}}"#));
        gone_and_back(&mut r, &leaf, &post);
        assert_eq!(r.pad.chrome().current, "select", "{key}");
    }
}

/// The round outline of the post.
fn round(r: &Rig, post: &str) -> String {
    part(r, post).def.outline.0.clone()
}

/// The post went with its outline, the leaf is made without it, and one undo has all of it back.
fn went_with_its_outline(r: &mut Rig, leaf: &str, post: &str) {
    assert!(part(r, post).meta.deleted, "no solid is left without a body");
    assert!(!part(r, leaf).meta.deleted);
    assert_eq!(part(r, leaf).def.with, []);
    r.cmd(r#"{"do":"undo"}"#);
    assert!(!part(r, post).meta.deleted);
    assert_eq!(part(r, leaf).def.with.len(), 1);
}

#[test]
fn an_outline_deleted_by_call_takes_its_solid_with_it_and_says_so() {
    let (mut r, leaf, post) = rig();
    let round = round(&r, &post);
    propose(&mut r, "delete", &format!(r#"{{"items":["{round}"]}}"#)).unwrap();
    let p = r.pad.proposal().unwrap();
    let (said, id) = (p.summary("Delete", "Frame"), p.id.clone());
    assert!(p.deletes());
    assert!(said.contains("its solid goes too: Post"), "{said}");
    assert!(!said.contains("changes the solid Post"), "what goes is not changed: {said}");
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    went_with_its_outline(&mut r, &leaf, &post);
}

#[test]
fn an_outline_deleted_by_hand_takes_its_solid_with_it() {
    let (mut r, leaf, post) = rig();
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.pick(Point2::new(2300.0, 0.0));
    r.cmd(r#"{"do":"delete"}"#);
    went_with_its_outline(&mut r, &leaf, &post);
}

#[test]
fn a_hole_deleted_leaves_the_solid() {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut r, "circle", r#"{"center":[0,0],"radius":50}"#);
    let hole = r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().last().unwrap().meta.id.clone();
    call(&mut r, "extrude", &format!(r#"{{"outline":"outline","depth":90,"holes":["{hole}"],"name":"Leaf"}}"#));
    let leaf = r.pad.book().parts.last().unwrap().meta.id.clone();
    call(&mut r, "delete", &format!(r#"{{"items":["{hole}"]}}"#));
    assert!(!part(&r, &leaf).meta.deleted);
}
