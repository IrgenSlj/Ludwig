//! Several rows in one call (G4): all of them are one step or none is, and a later row names what an earlier one made.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::json;
use ludwig_sketchbook::pad::{Proposal, Steps};

fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r
}

fn propose<'a>(r: &'a mut Rig, call: &str) -> Result<&'a Proposal, String> {
    let steps: Steps = json::from_str(call).unwrap();
    r.pad.propose_steps(&steps).map_err(|e| e.to_string())
}

fn commit(r: &mut Rig) {
    let (base, id) = r.pad.proposal().map(|p| (p.base, p.id.clone())).unwrap();
    r.pad.commit_proposal(base, &id).unwrap();
}

const PLATE: &str = r#"{"id":"rectangle","args":{"corners":[[0,0],[400,300]]},"checks":[{"item":0,"length":1400}],"then":[
    {"id":"circle","args":{"center":[200,150],"radius":50}},
    {"id":"extrude","args":{"outline":"step:0","holes":["step:1"],"depth":20,"name":"Plate"}},
    {"id":"array","args":{"part":"step:2","columns":3,"rows":1,"spacing":[500,0]}},
    {"id":"describe","args":{"part":"step:2","role":"slab"}}]}"#;

#[test]
fn a_solid_is_drawn_made_repeated_and_described_in_one_step_with_one_undo() {
    let mut r = rig();
    let before = r.pad.book().to_json();
    let p = propose(&mut r, PLATE).unwrap();
    assert!(p.ok() && !p.deletes());
    assert_eq!((p.made().count(), p.parts().count()), (2, 1));
    assert_eq!(r.pad.book().to_json(), before, "a proposal is dry");
    commit(&mut r);
    let part = r.pad.book().parts.last().unwrap();
    assert_eq!((&*part.def.name, part.def.places.len(), part.def.holes.len()), ("Plate", 3, 1));
    assert!(part.def.about.role.is_some());
    let made = r.pad.book().parts.len();
    r.cmd(r#"{"do":"undo"}"#);
    let left = r.pad.book().parts.iter().filter(|p| !p.meta.deleted).count();
    assert_eq!(left, made - 1, "one undo has all of it back");
    let live = |r: &Rig| r.pad.book().sheets.iter().map(|s| s.live().count()).sum::<usize>();
    assert_eq!(live(&r), live(&rig()));
}

#[test]
fn a_figure_is_made_and_drawn_on_in_one_step() {
    let mut r = rig();
    let open = r.pad.active_sheet().clone();
    let call = r#"{"id":"new_figure","args":{"name":"Roof"},"then":[
        {"id":"rectangle","args":{"corners":[[0,0],[10,10]]},"sheet":"step:0"},
        {"id":"extrude","args":{"outline":"step:1","depth":5},"sheet":"step:0"}]}"#;
    propose(&mut r, call).unwrap();
    commit(&mut r);
    let book = r.pad.book();
    let roof = book.sheets.iter().find(|s| s.head.name == "Roof").unwrap();
    assert_eq!((roof.live().count(), &book.parts.last().unwrap().def.of), (1, &roof.id()));
    assert_eq!(r.pad.active_sheet(), &open, "the sheet that is open stays open");
}

#[test]
fn the_line_for_the_person_tells_of_a_new_figure_drawn_on_a_layer() {
    let mut r = rig();
    r.cmd(r#"{"do":"new_layer","name":"Walls"}"#);
    let call = r#"{"id":"new_figure","args":{"name":"Roof"},"then":[
        {"id":"rectangle","args":{"corners":[[0,0],[10,10]]},"sheet":"step:0","layer":"Walls"}]}"#;
    let said = propose(&mut r, call).unwrap().summary("new_figure, rectangle", "frame");
    assert!(said.contains("the drawing Roof with 1 item on the layer Walls"), "{said}");
}

#[test]
fn one_refused_step_leaves_nothing_and_says_which_it_was() {
    let mut r = rig();
    let before = r.pad.book().to_json();
    let line = r#"{"id":"line","args":{"refs":[[0,0],[100,0]]}"#;
    for (then, why) in [
        (r#"{"id":"circle","args":{"center":[0,0],"radius":-1}}"#, "step 1, circle"),
        (r#"{"id":"extrude","args":{"outline":"step:1","depth":5}}"#, "no earlier step"),
        (r#"{"id":"extrude","args":{"outline":"step:0.4","depth":5}}"#, "makes 1 of them"),
        (r#"{"id":"extrude","args":{"outline":"step:first","depth":5}}"#, "step:first is no closed path"),
        (r#"{"id":"line","args":{"refs":[[0,0],[9,0]]},"sheet":"sill"}"#, "names a figure of an earlier step"),
        (r#"{"id":"undo","args":{}}"#, "a call of its own"),
        (r#"{"id":"area","args":{"at":[1,1]}}"#, "measure it"),
        (r#"{"id":"nothing","args":{}}"#, "nothing"),
    ] {
        let said = propose(&mut r, &format!(r#"{line},"then":[{then}]}}"#)).unwrap_err();
        assert!(said.contains(why), "{said}");
        assert!(r.pad.proposal().is_none());
        assert_eq!(r.pad.book().to_json(), before);
    }
}

/// An agent that hides four of five layers may name one that is hidden already: the other rows are no worse for it.
#[test]
fn a_step_with_nothing_to_change_is_passed_over_and_told() {
    let mut r = rig();
    let walls = r#"{"id":"layer","args":{"layer":"Walls"}}"#;
    let line = r#"{"id":"line","args":{"refs":[[0,0],[100,0]]},"layer":"Walls"}"#;
    let said = propose(&mut r, &format!(r#"{{"id":"layer","args":{{"layer":"Walls"}},"then":[{walls},{line}]}}"#));
    assert!(said.unwrap().summary("layer", "frame").contains("step 1, layer: nothing to change"));
    commit(&mut r);

    // A later row that names what it made is told that it made nothing; a call of such rows alone makes nothing.
    let named = r#"{"id":"extrude","args":{"outline":"step:0","depth":5}}"#;
    for (then, why) in [(named, "makes 0 of them"), (walls, "makes nothing")] {
        let call = format!(r#"{{"id":"layer","args":{{"layer":"Walls"}},"then":[{then}]}}"#);
        assert!(propose(&mut r, &call).unwrap_err().contains(why), "{then}");
    }
}

#[test]
fn words_that_look_like_a_name_stay_as_they_are() {
    let mut r = rig();
    let call = r#"{"id":"text","args":{"text":"step:0","middle":[10,10],"height":3.5},"then":[
        {"id":"text","args":{"text":"step:0","middle":[90,10],"height":3.5}}]}"#;
    propose(&mut r, call).unwrap();
    commit(&mut r);
    assert_eq!(r.pad.book().to_json().matches(r#""step:0""#).count(), 2);
}

#[test]
fn a_deletion_is_seen_whatever_is_drawn_beside_it() {
    let mut r = rig();
    let line = r#"{"id":"line","args":{"refs":[[0,0],[100,0]]}"#;
    let gone = r#"{"id":"delete","args":{"items":["opening"]}}"#;
    assert!(propose(&mut r, &format!(r#"{line},"then":[{gone}]}}"#)).unwrap().deletes());
    assert!(!propose(&mut r, &format!("{line}}}")).unwrap().deletes());
    // What it drew itself is nothing of the project's.
    let own = r#"{"id":"delete","args":{"items":["step:0"]}}"#;
    assert!(!propose(&mut r, &format!(r#"{line},"then":[{line}}},{own}]}}"#)).unwrap().deletes());
    assert!(propose(&mut r, &format!(r#"{line},"then":[{own},{gone}]}}"#)).unwrap().deletes());
}

#[test]
fn a_check_measures_a_line_as_the_last_step_leaves_it() {
    let mut r = rig();
    let call = |length: f64| {
        format!(
            r#"{{"id":"line","args":{{"refs":[[0,0],[100,0]]}},"checks":[{{"item":0,"length":{length}}}],
            "then":[{{"id":"line","args":{{"refs":[[60,-50],[60,50]]}}}},
            {{"id":"trim","args":{{"pick":{{"curve":{{"item":"step:0"}},"near":[90,0]}},"boundaries":[{{"item":"step:1"}}]}}}}]}}"#
        )
    };
    let made = propose(&mut r, &call(60.0)).map(|p| (p.ok(), p.verdicts[0].is));
    assert_eq!(made, Ok((true, Some(60.0))));
    assert!(!propose(&mut r, &call(100.0)).unwrap().ok());
}
