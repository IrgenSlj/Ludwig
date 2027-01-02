//! Union, Subtract and Intersect (K2c): a part made with another, by hand on their outlines and by call alike.

use crate::rig::Rig;
use crate::rig::framed::{framed, sid};
use crate::rig::p;
use ludwig_book::json;
use ludwig_book::model::{By, Definition, PartId, With};
use ludwig_book::paint::SELECT;
use ludwig_sketchbook::pad::Request;

fn propose(r: &mut Rig, row: &str, args: &str) -> Result<String, String> {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    r.pad.propose(ask).map(|p| p.summary(row, "frame")).map_err(|e| e.to_string())
}

fn call(r: &mut Rig, row: &str, args: &str) -> String {
    let said = propose(r, row, args).unwrap();
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    said
}

fn parts(r: &Rig) -> Vec<(PartId, Definition)> {
    r.pad.book().parts.iter().filter(|p| !p.meta.deleted).map(|p| (p.id(), p.def.clone())).collect()
}

/// A leaf, the whole outline, and a pane of glass in it, two parts of one figure.
fn rig() -> (Rig, PartId, PartId) {
    let mut r = framed();
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","hidden":true}"#);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut r, "extrude", r#"{"outline":"outline","depth":90,"holes":[],"name":"Leaf"}"#);
    call(&mut r, "extrude", r#"{"outline":"opening","depth":40,"name":"Glass"}"#);
    let [leaf, glass] = [0, 1].map(|i| parts(&r)[i].0.clone());
    assert_eq!(parts(&r)[0].1.of, sid("frame"));
    (r, leaf, glass)
}

fn with(r: &Rig) -> Vec<With> {
    parts(r)[0].1.with.clone()
}

fn notice(r: &Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

#[test]
fn the_hand_and_the_call_take_one_part_out_of_another_in_one_step() {
    let (mut r, leaf, glass) = rig();
    let cut = vec![With { by: By::Cut, part: glass.clone(), kept: false }];
    let said = call(&mut r, "subtract", &format!(r#"{{"part":"{}","with":["{}"]}}"#, leaf.0, glass.0));
    assert!(said.contains("takes Glass out of Leaf") && said.contains("changes the solid Leaf"), "{said}");
    assert_eq!(with(&r), cut);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(with(&r), []);

    r.cmd(r#"{"do":"pick","tool":"subtract"}"#);
    let step = |r: &Rig| r.pad.chrome().status.choice.map_or(0, |c| c[0]);
    assert_eq!(step(&r), 0);
    r.pick(p(1200.0, 700.0));
    assert_eq!((step(&r), with(&r)), (1, vec![]), "the first pick is the part to change");
    let marked = r.take_draft().unwrap_or_default();
    assert!(marked.iter().any(|part| part.colour == SELECT), "and is marked, as 3D marks it: {marked:?}");
    r.pick(p(1200.0, 700.0));
    assert!(notice(&r).contains("another part"), "{}", notice(&r));
    r.pick(p(1090.0, 700.0));
    assert_eq!((step(&r), with(&r)), (1, cut.clone()), "more can be taken out of it");
    r.pick(p(1090.0, 700.0));
    assert_eq!((step(&r), with(&r)), (1, vec![]), "the same again puts it back");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(with(&r), cut);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(with(&r), []);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!((r.pad.chrome().tool, step(&r)), ("select", 0), "Escape ends it as any operator");
}

/// The other places may stand in other solids, so both the answer and the words at the pointer say which one counts.
#[test]
fn a_cut_of_a_solid_in_several_places_says_that_the_first_counts() {
    let (mut r, leaf, glass) = rig();
    let cut = format!(r#"{{"part":"{}","with":["{}"]}}"#, leaf.0, glass.0);
    let said = propose(&mut r, "subtract", &cut).unwrap();
    assert!(!said.contains("first place"), "one place needs no word: {said}");
    call(&mut r, "array", &format!(r#"{{"part":"{}","columns":3,"rows":1,"spacing":[3000,0]}}"#, leaf.0));
    let said = propose(&mut r, "subtract", &cut).unwrap();
    assert!(said.contains("as Leaf stands at its first place, and all its 3 places show the same"), "{said}");

    r.cmd(r#"{"do":"pick","tool":"subtract"}"#);
    r.pick(p(1200.0, 700.0));
    let hint = r.pad.chrome().talk.wants;
    assert!(hint.contains("Leaf (the first of its 3 places counts for all)"), "{hint}");
}

#[test]
fn another_way_takes_the_place_of_the_one_before_and_apart_ends_it() {
    let (mut r, leaf, glass) = rig();
    let args = format!(r#"{{"part":"{}","with":["{}"]}}"#, leaf.0, glass.0);
    for (row, by) in [("union", By::Join), ("subtract", By::Cut), ("intersect", By::Common)] {
        call(&mut r, row, &args);
        assert_eq!(with(&r), [With { by, part: glass.clone(), kept: false }]);
    }
    assert_eq!(propose(&mut r, "intersect", &args), Err("the call makes nothing".into()));
    let off = args.replace('}', r#","apart":true}"#);
    assert!(call(&mut r, "union", &off).contains("parts Glass from Leaf"));
    assert_eq!(with(&r), []);
    assert!(propose(&mut r, "union", &off).unwrap_err().contains("Leaf is not made with Glass"));
}

/// A cut of a building: the column stays where it is and in sight, and the beam goes its own way (3.21 c).
#[test]
fn a_cut_can_keep_what_cuts_it_and_the_two_go_their_own_ways() {
    let (mut r, leaf, glass) = rig();
    let args = format!(r#"{{"part":"{}","with":["{}"]}}"#, leaf.0, glass.0);
    // A solid goes with the lines it is made of.
    let place = |r: &Rig| {
        json::to_string(&r.pad.book().sheet(&sid("frame")).unwrap().item(&parts(r)[1].1.outline).unwrap().meta)
    };
    for (kept, args) in [(false, args.clone()), (true, args.replace('}', r#","stays":true}"#))] {
        call(&mut r, "subtract", &args);
        assert_eq!(with(&r), [With { by: By::Cut, part: glass.clone(), kept }]);
        let was = place(&r);
        call(&mut r, "move", &format!(r#"{{"parts":["{}"],"base":[0,0],"target":[500,0]}}"#, leaf.0));
        assert_eq!(place(&r) == was, kept, "what is used up goes along, what is kept stays");
    }
    call(&mut r, "union", &args.replace('}', r#","stays":true}"#));
    assert!(!with(&r)[0].kept, "what is joined is used up");
}

#[test]
fn a_cut_is_undone_without_naming_what_made_it() {
    let (mut r, leaf, glass) = rig();
    call(&mut r, "subtract", &format!(r#"{{"part":"{}","with":["{}"]}}"#, leaf.0, glass.0));
    let off = format!(r#"{{"part":"{}","apart":true}}"#, leaf.0);
    assert!(propose(&mut r, "union", &off).unwrap_err().contains("not made with any"), "it was cut, not joined");
    assert!(call(&mut r, "subtract", &off).contains("parts Glass from Leaf"));
    assert_eq!(with(&r), []);
}

#[test]
fn what_cannot_be_made_is_refused_by_name() {
    let (mut r, leaf, glass) = rig();
    let ask = |of: &str, with: &str| format!(r#"{{"part":"{of}","with":[{with}]}}"#);
    let quoted = |id: &PartId| format!(r#""{}""#, id.0);
    for (args, why) in [
        (ask("none", &quoted(&glass)), "Leaf"),
        (ask(&leaf.0, r#""none""#), "no part none"),
        (ask(&leaf.0, &quoted(&leaf)), "with itself"),
        (ask(&leaf.0, ""), "at least one"),
    ] {
        let said = propose(&mut r, "subtract", &args).unwrap_err();
        assert!(said.contains(why), "{said}");
    }
    r.cmd(r#"{"do":"pick","tool":"union"}"#);
    r.pick(p(-600.0, 700.0));
    assert!(notice(&r).contains("outline of a part"), "{}", notice(&r));
    assert_eq!(with(&r), []);
}

/// A door drawn along the edge of its wall: the edge they share means the wall first, then the door.
#[test]
fn where_two_outlines_run_together_the_second_pick_is_the_other_part() {
    let (mut r, leaf, _) = rig();
    call(&mut r, "extrude", r#"{"outline":"outline","depth":10,"holes":[],"name":"Panel"}"#);
    r.cmd(r#"{"do":"pick","tool":"subtract"}"#);
    r.pick(p(1200.0, 700.0));
    r.pick(p(1200.0, 700.0));
    assert_eq!(with(&r), [], "the last made is picked first");
    assert_eq!(parts(&r)[2].1.with, [With { by: By::Cut, part: leaf, kept: false }], "{}", notice(&r));
}

/// In 3D a part is picked by any face: the page says which. The tool that was in hand on the drawing is there again.
#[test]
fn a_part_is_picked_in_3d_and_the_tool_of_the_drawing_comes_back() {
    let (mut r, leaf, glass) = rig();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.in_2d();
    r.cmd(r#"{"do":"pick","tool":"polyline"}"#);
    let part = |id: &PartId| format!(r#"{{"do":"part","part":"{}"}}"#, id.0);
    r.in_3d();
    r.cmd(&part(&leaf));
    assert_eq!(with(&r), [], "a drawing's tool takes no part");
    r.cmd(r#"{"do":"pick","tool":"subtract"}"#);
    r.cmd(&part(&leaf));
    r.cmd(r#"{"do":"part","part":"none"}"#);
    r.cmd(&part(&leaf));
    assert!(notice(&r).contains("another part"), "{}", notice(&r));
    r.cmd(&part(&glass));
    assert_eq!(with(&r), [With { by: By::Cut, part: glass, kept: false }], "{}", notice(&r));
    r.cmd(r#"{"do":"cancel"}"#);
    r.in_2d();
    assert_eq!(r.pad.chrome().tool, "polyline");
}
