//! Delete solid (X9): a part goes by a pick or by a call, its figure stays, and what was made with it lets go of it.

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
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    r.cmd(r#"{"do":"run","id":"delete_solid"}"#);
    r.cmd(&format!(r#"{{"do":"part","part":"{post}"}}"#));
    gone_and_back(&mut r, &leaf, &post);
}
