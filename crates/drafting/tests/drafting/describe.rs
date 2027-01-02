//! Describe (K2e): what a part is called, what it is and what is known of it, by call.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::about::{Role, Said};
use ludwig_book::json;
use ludwig_book::list::{heading, kinds};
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

/// 19 parts of a house had no role that fitted: its plates and bolts, its blades against the sun, its trees and its pumps (8.7).
#[test]
fn what_joins_shades_grows_and_runs_says_so_and_is_listed_as_that() {
    let mut r = rig();
    let id = leaf(&r).0;
    for (role, called, listed, system) in [
        ("plate", "a plate", "Plates", Some("Structure")),
        ("fastener", "a fastener", "Fasteners", Some("Structure")),
        ("shading", "sun shading", "Sun shading", Some("Facade")),
        ("plant", "a plant", "Plants", None),
        ("sanitary", "sanitary ware", "Sanitary", Some("Services")),
        ("machine", "a machine", "Machines", Some("Services")),
    ] {
        let said = call(&mut r, "describe", &format!(r#"{{"part":"{id}","role":"{role}","layer":"On {role}"}}"#));
        assert!(said.contains(&format!("Leaf is {called}")), "{said}");
        let (book, def) = (r.pad.book(), leaf(&r).1);
        assert!(book.to_json().contains(&format!(r#""role":"{role}""#)), "{role}");
        let headings: Vec<String> = kinds(book).iter().map(|of| heading(book, of)).collect();
        assert!(headings.iter().any(|h| h == listed), "{listed}: {headings:?}");
        let on = book.layer(def.about.layer.as_ref().unwrap()).unwrap();
        assert_eq!(on.def.system.as_deref(), system, "{role}"); // the site is a system only of a project that has one
    }
}

/// A model of thirty layers of ground took thirty rows to be given one colour.
#[test]
fn many_solids_are_described_in_one_row_by_id_or_by_the_name_they_share() {
    let mut r = rig();
    for _ in 0..2 {
        call(&mut r, "extrude", r#"{"outline":"outline","depth":90,"holes":[],"name":"Leaf"}"#);
    }
    call(&mut r, "extrude", r#"{"outline":"outline","depth":90,"holes":[],"name":"Frame"}"#);
    let said = call(&mut r, "describe", r##"{"parts":["Leaf"],"role":"door","layer":"Doors","colour":"#aa5522"}"##);
    for part in ["each of the 3 is a door", "each of the 3 lies on Doors", "each of the 3 is #aa5522"] {
        assert!(said.contains(part), "{said}");
    }
    let book = r.pad.book();
    let doors = book.layer_named("Doors", None).expect("made once").id();
    let all: Vec<_> = book.parts.iter().map(|p| (&*p.def.name, p.def.about.role, p.def.about.layer.clone())).collect();
    let leaf = ("Leaf", Some(Role::Door), Some(doors));
    assert_eq!(all, [leaf.clone(), leaf.clone(), leaf, ("Frame", None, None)]);
    let ids: Vec<String> = book.parts.iter().skip(2).map(|p| p.meta.id.clone()).collect();

    let one = propose(&mut r, "describe", r#"{"parts":["Leaf"],"place":0,"number":"1"}"#).unwrap_err();
    assert!(one.contains("place"), "{one}");

    // Those that are so already stay as they are; one of them alone is told by its name.
    let said = call(&mut r, "describe", &format!(r#"{{"parts":["{}","{}"],"role":"door"}}"#, ids[0], ids[1]));
    assert!(said.contains("each of the 2 is a door"), "{said}");
    let again = format!(r#"{{"parts":["{}"],"role":"door"}}"#, ids[1]);
    assert_eq!(propose(&mut r, "describe", &again), Err("the call makes nothing".into()));
    let said = call(&mut r, "describe", r#"{"parts":["Frame"],"name":"Lining"}"#);
    assert!(said.contains("calls Frame Lining"), "{said}");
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
    for (args, why) in [
        (r#"{"role":"door"}"#.to_owned(), "`part`"),
        (format!(r#"{{"part":"{id}","parts":["{id}"],"role":"door"}}"#), "`part` or `parts`"),
        (r#"{"parts":["Lid"],"role":"door"}"#.to_owned(), "no solid Lid"),
    ] {
        let said = propose(&mut r, "describe", &args).unwrap_err();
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

/// Three columns of one record: what is said without a place is said of all of them.
fn columns() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    let origins = "[[0,0,0],[3000,0,0],[0,0,2800]]";
    let args = r#"{"outline":"outline","depth":90,"holes":[],"name":"Column","origins":AT}"#.replace("AT", origins);
    call(&mut r, "extrude", &args);
    r
}

#[test]
fn a_part_gets_a_number_a_material_a_layer_and_a_level_and_one_place_what_is_its_own() {
    let mut r = columns();
    let id = leaf(&r).0;
    let say = |r: &mut Rig, more: &str| call(r, "describe", &format!(r#"{{"part":"{id}",{more}}}"#));
    call(&mut r, "level", r#"{"name":"Ground","level":0}"#);
    call(&mut r, "level", r#"{"name":"First","level":2800}"#);
    let said = say(&mut r, r#""number":"C","role":"column","material":"LW-CONCRETE","layer":"Structure""#);
    for part in ["Column has the number C", "is a column", "is of LW-CONCRETE", "lies on Structure"] {
        assert!(said.contains(part), "{said}");
    }
    let said = say(
        &mut r,
        r#""place":1,"number":"C2","material":"LW-METAL","on_level":"first","about":[{"name":"Rating","to":"R 30"}]"#,
    );
    assert!(said.contains("Column, place 2, has the number C2"), "{said}");
    let found = |r: &Rig, question: &str| -> Vec<u32> {
        let book = r.pad.book();
        let found = book.asked(&json::from_str(question).unwrap());
        found.into_iter().flat_map(|(_, at)| at).map(|p| p.0).collect()
    };
    assert_eq!(
        found(&r, r#"{"material":"LW-CONCRETE","layer":"structure"}"#),
        Vec::<u32>::new(),
        "a name is as written"
    );
    assert_eq!(found(&r, r#"{"material":"LW-CONCRETE","layer":"Structure"}"#), [0, 2]);
    assert_eq!(found(&r, r#"{"role":"column","level":"First"}"#), [1, 2]);
    assert_eq!(found(&r, r#"{"number":"C2","props":{"Rating":"R 30"}}"#), [1]);

    // Null takes the place's own away, and it is as its part again.
    say(&mut r, r#""place":1,"number":null,"material":null,"on_level":null"#);
    assert_eq!(found(&r, r#"{"number":"C","material":"LW-CONCRETE","level":"Ground"}"#), [0, 1]);
    let book = r.pad.book();
    assert_eq!(book.live_layers().filter(|l| l.def.name == "Structure").count(), 1);
}

#[test]
fn a_value_is_read_as_it_is_typed_by_a_program_too() {
    let mut r = rig();
    let id = leaf(&r).0;
    let args = r#"{"part":"ID","about":[{"name":"Time","to":"30 min"},{"name":"U","to":{"value":0.18,"unit":"W/m²K"}},{"name":"Glazed","to":"yes"}]}"#;
    let said = call(&mut r, "describe", &args.replace("ID", &id));
    assert!(said.contains("Time: 30 min") && said.contains("U: 0.18 W/m²K"), "{said}");
    let props = leaf(&r).1.about.props;
    assert_eq!(props.get("Time").map(Said::shown).as_deref(), Some("30 min"));
    assert!(matches!(props.get("Time"), Some(Said::Measure(_))) && matches!(props.get("U"), Some(Said::Measure(_))));
    assert_eq!(props.get("Glazed"), Some(&Said::Yes(true)));
}

#[test]
fn a_place_a_level_or_a_material_that_is_not_there_is_told() {
    let mut r = columns();
    let id = leaf(&r).0;
    call(&mut r, "level", r#"{"name":"Ground","level":0}"#);
    for (more, why) in [
        (r#""place":7,"number":"C""#, "no place 7"),
        (r#""place":1,"name":"Post""#, "called as its part"),
        (r#""on_level":"Roof""#, "Ground"),
        (r#""material":"LW-JELLY""#, "LW-JELLY"),
        (r#""number":" ""#, "number"),
    ] {
        let said = propose(&mut r, "describe", &format!(r#"{{"part":"{id}",{more}}}"#)).unwrap_err();
        assert!(said.contains(why), "{said}");
    }
}

#[test]
fn a_level_is_named_moved_and_removed_by_its_name() {
    let mut r = framed();
    assert!(call(&mut r, "level", r#"{"name":"First","level":2800}"#).contains("names the level First"));
    call(&mut r, "level", r#"{"name":"first","level":2900}"#);
    call(&mut r, "level", r#"{"name":"First","rename":"Upper"}"#);
    let levels = |r: &Rig| r.pad.book().live_levels().map(|l| (l.def.name.clone(), l.def.height)).collect::<Vec<_>>();
    assert_eq!(levels(&r), [("Upper".to_owned(), 2900.0)]);
    let said = propose(&mut r, "level", r#"{"name":"Roof"}"#).unwrap_err();
    assert!(said.contains("Upper") && said.contains("level"), "{said}");
    call(&mut r, "level", r#"{"name":"Upper","remove":true}"#);
    assert_eq!(levels(&r), []);
}

#[test]
fn front_door_black_is_one_call() {
    let mut r = rig();
    let (id, before) = leaf(&r);
    let args = r##"{"part":"ID","colour":"#1e1e1e"}"##.replace("ID", &id);
    assert!(call(&mut r, "describe", &args).contains("Leaf is #1e1e1e"));
    let text = r.pad.book().to_json();
    assert!(text.contains(r##""colour":"#1e1e1e""##), "{text}");
    let wrong = args.replace("#1e1e1e", "black");
    assert!(propose(&mut r, "describe", &wrong).unwrap_err().contains("#rrggbb"));
    let none = args.replace("#1e1e1e", "medium");
    assert!(call(&mut r, "describe", &none).contains("Leaf has the colour of its view"));
    assert_eq!(leaf(&r).1, before);
}
