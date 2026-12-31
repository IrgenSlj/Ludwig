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

/// A page with nothing on it but two old outlines, in 3D or not, and how many lines the book has on all its sheets.
fn page() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r
}

fn lines(r: &Rig) -> usize {
    r.pad.book().sheets.iter().filter(|s| !s.head.meta.deleted).map(|s| s.live().count()).sum()
}

fn solids(r: &Rig) -> usize {
    r.pad.book().parts.iter().filter(|p| !p.meta.deleted).count()
}

fn last(r: &Rig) -> String {
    r.pad.book().parts.last().unwrap().meta.id.clone()
}

/// What makes a solid by a command of its own, and how it is called.
const OWN: [(&str, &str); 12] = [
    ("box", r#"{"corners":[[0,9000],[500,9500]],"height":500}"#),
    ("cylinder", r#"{"center":[4000,0],"radius":200,"height":2700}"#),
    ("cone", r#"{"center":[0,0],"radius":300,"height":900}"#),
    ("sphere", r#"{"center":[0,0],"radius":300}"#),
    ("ring", r#"{"center":[0,0],"radius":300,"tube":40}"#),
    ("helix", r#"{"center":[6000,0],"radius":300,"height":900,"turns":2.5,"tube":20,"ccw":false}"#),
    ("bar", r#"{"radius":40,"lines":[[[0,0,0],[1000,0,3000]]]}"#),
    ("bar", r#"{"radius":40,"wall":5,"lines":[[[0,0,0],[0,0,3000]]]}"#),
    ("types", r#"{"base":[0,0],"target":[4000,0]}"#),
    ("types", r#"{"element":"slab","base":[0,0],"target":[4000,3000]}"#),
    ("types", r#"{"element":"column","base":[0,0]}"#),
    ("stair", r#"{"from":[0,9000],"to":[1200,9000],"degrees":-720,"wide":1200,"storey":3000}"#),
];

/// V415: what a command drew for its solid goes with the solid, by a call and by the key in 3D, also once the solid was moved
/// and the book was saved and opened again; one undo has all of it back.
#[test]
fn a_solid_takes_the_outline_along_that_its_command_drew() {
    for (row, args) in OWN {
        let mut r = page();
        let was = (solids(&r), lines(&r));
        call(&mut r, row, args);
        let made = (solids(&r), lines(&r));
        assert!(made.0 > was.0, "{row}");
        let ids: Vec<String> = r.pad.book().parts.iter().map(|p| format!("\"{}\"", p.meta.id)).collect();
        let all = ids.join(",");
        call(&mut r, "move", &format!(r#"{{"parts":[{all}],"base":[0,0],"target":[100,0]}}"#));
        let saved = r.pad.book().to_json();
        r.pad.command(ludwig_sketchbook::pad::Command::Load { book: saved }).unwrap();
        r.cmd(r#"{"do":"select","sheet":"sill"}"#);
        call(&mut r, "delete_solid", &format!(r#"{{"parts":[{all}]}}"#));
        assert_eq!((solids(&r), lines(&r)), was, "{row}, by a call");
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!((solids(&r), lines(&r)), made, "{row}, one undo");
        r.in_3d();
        for id in ids {
            if r.pad.book().parts.iter().any(|p| id.contains(&p.meta.id) && !p.meta.deleted) {
                r.cmd(&format!(r#"{{"do":"part","part":{id}}}"#));
                r.cmd(r#"{"do":"run","id":"delete","key":"delete"}"#);
            }
        }
        assert_eq!((solids(&r), lines(&r)), was, "{row}, by the key");
    }
}

/// An outline that was there before its solid stays, and so does one that another solid stands on, until that goes too.
#[test]
fn an_outline_stays_that_was_drawn_or_that_another_solid_stands_on() {
    let mut r = page();
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[500,500]]}"#);
    let outline = r.pad.book().sheet(&sid("sill")).unwrap().live().last().unwrap().meta.id.clone();
    let drawn = lines(&r);
    call(&mut r, "extrude", &format!(r#"{{"outline":"{outline}","depth":90}}"#));
    let args = format!(r#"{{"part":"{}"}}"#, last(&r));
    call(&mut r, "delete_solid", &args);
    assert_eq!((solids(&r), lines(&r)), (0, drawn), "it was drawn by hand");

    call(&mut r, "box", r#"{"corners":[[0,9000],[500,9500]],"height":500}"#);
    let first = last(&r);
    call(&mut r, "copy", &format!(r#"{{"parts":["{first}"],"base":[0,0],"target":[2000,0]}}"#));
    let second = last(&r);
    assert_ne!(first, second);
    call(&mut r, "delete_solid", &format!(r#"{{"part":"{first}"}}"#));
    assert_eq!(part(&r, &second).def.places.iter().count(), 1);
    call(&mut r, "delete_solid", &format!(r#"{{"part":"{second}"}}"#));
    assert_eq!((solids(&r), lines(&r)), (0, drawn), "the last one takes it along");
}

/// V424: what a Subtract, a Union or an Intersect used up goes with the result, by a call, by the key and by its outline; what
/// another solid is still made with stays. One undo brings back the result, not what it was made from.
#[test]
fn what_a_result_used_up_goes_along_with_it() {
    let two = |row: &str| {
        let mut r = page();
        let was = lines(&r);
        call(&mut r, "box", r#"{"corners":[[0,0],[1000,1000]],"height":500}"#);
        let of = last(&r);
        call(&mut r, "box", r#"{"corners":[[500,500],[1500,1500]],"height":900}"#);
        let used = last(&r);
        call(&mut r, row, &format!(r#"{{"part":"{of}","with":["{used}"]}}"#));
        (r, of, used, was)
    };
    for row in ["subtract", "union", "intersect"] {
        let (mut r, of, used, was) = two(row);
        propose(&mut r, "delete_solid", &format!(r#"{{"part":"{of}"}}"#)).unwrap();
        let p = r.pad.proposal().unwrap();
        let (said, id) = (p.summary("Delete solid", "Sill"), p.id.clone());
        assert!(said.contains("removes 2 solids") && said.contains("Box 2 goes along"), "{said}");
        r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
        assert_eq!((solids(&r), lines(&r)), (0, was), "{row}");
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(solids(&r), 2, "{row}");
        assert_eq!(part(&r, &of).def.with[0].part.0, used, "{row}: the result is back");

        r.in_3d();
        r.cmd(&format!(r#"{{"do":"part","part":"{of}"}}"#));
        r.cmd(r#"{"do":"run","id":"delete","key":"delete"}"#);
        assert_eq!((solids(&r), lines(&r)), (0, was), "{row}, by the key");
        r.cmd(r#"{"do":"undo"}"#);
        let outline = part(&r, &of).def.outline.0.clone();
        call(&mut r, "delete", &format!(r#"{{"items":["{outline}"]}}"#));
        assert_eq!((solids(&r), lines(&r)), (0, was), "{row}, by its outline");
    }

    let (mut r, of, used, _) = two("subtract");
    call(&mut r, "box", r#"{"corners":[[900,900],[2000,2000]],"height":300}"#);
    let other = last(&r);
    call(&mut r, "subtract", &format!(r#"{{"part":"{other}","with":["{used}"]}}"#));
    call(&mut r, "delete_solid", &format!(r#"{{"part":"{of}"}}"#));
    assert!(!part(&r, &used).meta.deleted, "another is made with it");
    call(&mut r, "delete_solid", &format!(r#"{{"part":"{other}"}}"#));
    assert_eq!(solids(&r), 0);
}

/// Its outline and the solid itself, picked together, go in one step.
#[test]
fn an_outline_and_its_solid_picked_together_go_in_one_step() {
    let mut r = page();
    let was = lines(&r);
    call(&mut r, "box", r#"{"corners":[[0,9000],[500,9500]],"height":500}"#);
    for by in ["delete", "delete_solid"] {
        r.in_3d();
        r.cmd(r#"{"do":"run","id":"select_all"}"#);
        r.cmd(&format!(r#"{{"do":"run","id":"{by}"}}"#));
        assert_eq!((solids(&r), lines(&r)), (0, was), "{by}");
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!((solids(&r), lines(&r)), (1, was + 1), "{by}, one undo");
    }
}

/// A book saved before the lines were noted: what was made in one step with its solid is known by that, while neither was changed.
#[test]
fn in_an_older_book_the_outline_is_known_by_the_step_that_made_it() {
    let mut r = page();
    call(&mut r, "rectangle", r#"{"corners":[[0,0],[500,500]]}"#);
    let outline = r.pad.book().sheet(&sid("sill")).unwrap().live().last().unwrap().meta.id.clone();
    call(&mut r, "extrude", &format!(r#"{{"outline":"{outline}","depth":90}}"#));
    let was = (solids(&r), lines(&r));
    call(&mut r, "box", r#"{"corners":[[0,9000],[500,9500]],"height":500}"#);
    let own = r.pad.book().parts.last().unwrap().own.clone();
    let now = r.pad.book().to_json();
    let noted = format!(r#","own":["{}"]"#, own[0].0);
    assert_eq!(now.matches(&noted).count(), 1);
    r.pad.command(ludwig_sketchbook::pad::Command::Load { book: now.replace(&noted, "") }).unwrap();
    assert_eq!(r.pad.book().to_json(), now, "it is noted from now on");
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    let args = format!(r#"{{"part":"{}"}}"#, last(&r));
    call(&mut r, "delete_solid", &args);
    assert_eq!((solids(&r), lines(&r)), was);
}

/// A locked layer keeps its lines, and that does not keep the solid.
#[test]
fn an_outline_on_a_locked_layer_stays_and_its_solid_goes() {
    let mut r = page();
    call(&mut r, "box", r#"{"corners":[[0,9000],[500,9500]],"height":500}"#);
    let (id, was) = (last(&r), lines(&r));
    let outline = part(&r, &id).def.outline.0.clone();
    call(&mut r, "layer", &format!(r#"{{"layer":"Kept","items":["{outline}"]}}"#));
    call(&mut r, "layer", r#"{"layer":"Kept","locked":true}"#);
    call(&mut r, "delete_solid", &format!(r#"{{"part":"{id}"}}"#));
    assert_eq!((solids(&r), lines(&r)), (0, was));
}
