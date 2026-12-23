//! Describe (K2e): what a part is called, what it is and what is known of it, by call.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::about::{Role, Said};
use ludwig_book::json;
use ludwig_book::model::Definition;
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

fn leaf(r: &Rig) -> (String, Definition) {
    let part = &r.pad.book().parts[0];
    (part.id().0, part.def.clone())
}

fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut r, "extrude", r#"{"outline":"outline","depth":90,"holes":[],"name":"Leaf"}"#);
    r
}

#[test]
fn a_part_is_named_given_a_role_and_properties_and_one_undo_takes_them_back() {
    let mut r = rig();
    let (id, before) = leaf(&r);
    let args = r#"{"part":"ID","name":"Oak leaf","role":"door","about":[{"name":"Fire rating","to":"EI 30"},{"name":"U","to":1.1},{"name":"Glazed","to":false}]}"#;
    let said = call(&mut r, "describe", &args.replace("ID", &id));
    for part in ["calls Leaf Oak leaf", "Oak leaf is a door", "Fire rating: EI 30", "U: 1.1", "Glazed: no"] {
        assert!(said.contains(part), "{said}");
    }
    let def = leaf(&r).1;
    assert_eq!((def.name.as_str(), def.about.role), ("Oak leaf", Some(Role::Door)));
    assert_eq!(def.about.props.get("U"), Some(&Said::Number(1.1)));
    let text = r.pad.book().to_json();
    assert!(text.contains(r#""role":"door","props":{"Fire rating":"EI 30","U":1.1,"Glazed":false}"#), "{text}");

    // Those not listed stay, null takes one away.
    let less = r#"{"part":"ID","role":null,"about":[{"name":"U","to":null}]}"#.replace("ID", &id);
    call(&mut r, "describe", &less);
    let def = leaf(&r).1;
    assert_eq!((def.about.role, def.about.props.0.len()), (None, 2));
    assert_eq!(propose(&mut r, "describe", &less), Err("the call makes nothing".into()));
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(leaf(&r).1, before);
}

#[test]
fn what_says_nothing_is_refused() {
    let mut r = rig();
    let id = leaf(&r).0;
    for (more, why) in [
        (r#""name":" ""#, "needs a name"),
        (r#""about":[{"name":"","to":1}]"#, "property needs a name"),
        (r#""about":[{"name":"U","to":""}]"#, "says something"),
        (r#""role":"chimney""#, "chimney"),
    ] {
        let said = propose(&mut r, "describe", &format!(r#"{{"part":"{id}",{more}}}"#)).unwrap_err();
        assert!(said.contains(why), "{said}");
    }
}

/// A wall drawn on the layer of walls is a wall when it is made.
#[test]
fn a_new_part_is_what_the_layer_of_its_outline_says() {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut r, "layer", r#"{"layer":"Leaves","kind":"door","items":["outline"]}"#);
    call(&mut r, "extrude", r#"{"outline":"outline","depth":90,"holes":[]}"#);
    assert_eq!(leaf(&r).1.about.role, Some(Role::Door));
}
