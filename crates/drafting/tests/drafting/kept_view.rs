//! Views of the solids kept by call (W2a), by hand and by a program alike: by name, on whatever sheet is worked on.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::json;
use ludwig_sketchbook::pad::Request;

const STAND: &str = r#""stand":{"middle":[3000,2000,1600],"turn":240,"tilt":0,"height":9000,"perspective":true}"#;

fn propose(r: &mut Rig, args: &str) -> Result<String, String> {
    let ask = Request { id: "view".into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    let sheet = r.pad.active_sheet().0.clone();
    r.pad.propose(ask).map(|p| p.summary("view", &sheet)).map_err(|e| e.to_string())
}

fn call(r: &mut Rig, args: &str) -> String {
    let said = propose(r, args).unwrap();
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    said
}

fn names(r: &Rig) -> Vec<String> {
    r.pad.book().live_eyes().map(|e| e.def.name.clone()).collect()
}

#[test]
fn a_program_keeps_a_view_renames_moves_and_removes_it() {
    let mut r = framed();
    let said = call(&mut r, &format!(r#"{{"kept":"Street",{STAND}}}"#));
    assert!(said.contains("keeps the view Street"), "{said}");
    let stand = r.pad.book().eye_named("street", None).unwrap().def.stand;
    assert_eq!((stand.turn, stand.height, stand.perspective), (240.0, 9000.0, true));
    assert_eq!(propose(&mut r, &format!(r#"{{"kept":"street",{STAND}}}"#)), Err("the call makes nothing".into()));

    let said = call(&mut r, r#"{"kept":"street","name":"From the street"}"#);
    assert!(said.contains("changes the kept view From the street"), "{said}");
    assert_eq!(r.pad.book().eye_named("From the street", None).unwrap().def.stand, stand);
    call(&mut r, &format!(r#"{{"kept":"From the street",{}}}"#, STAND.replace("240", "60")));
    assert_eq!(r.pad.book().eye_named("From the street", None).unwrap().def.stand.turn, 60.0);
    let said = call(&mut r, r#"{"kept":"From the street","remove":true}"#);
    assert!(said.contains("removes a kept view"), "{said}");
    assert!(names(&r).is_empty());
}

#[test]
fn a_name_that_is_not_kept_is_said_with_those_that_are() {
    let mut r = framed();
    let none = "the call makes nothing: no view is kept as Roof (none is kept yet); `stand` keeps one";
    assert_eq!(propose(&mut r, r#"{"kept":"Roof","remove":true}"#), Err(none.into()));
    call(&mut r, &format!(r#"{{"kept":"Street",{STAND}}}"#));
    call(&mut r, &format!(r#"{{"kept":"Garden",{STAND}}}"#));
    let some = "the call makes nothing: no view is kept as Roof (kept: Street, Garden); `stand` keeps one";
    assert_eq!(propose(&mut r, r#"{"kept":"Roof","name":"Top"}"#), Err(some.into()));
    let alone = propose(&mut r, &format!(r#"{{"kept":"Street","remove":true,{STAND}}}"#));
    assert_eq!(alone, Err("the call makes nothing: `remove` is given alone with `kept`".into()));
    let taken = propose(&mut r, r#"{"kept":"Street","name":"garden"}"#).unwrap_err();
    assert!(taken.contains("another kept view has that name"), "{taken}");
}

/// By hand in 3D: the key sends the row, and one undo takes it back.
#[test]
fn by_hand_a_view_is_kept_in_3d_and_undone() {
    let mut r = framed();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    let sheet = r.pad.active_sheet().0.clone();
    r.cmd(&format!(r#"{{"do":"row","id":"view","sheet":"{sheet}","args":{{"kept":"View 1",{STAND}}}}}"#));
    assert_eq!(names(&r), ["View 1"]);
    r.cmd(r#"{"do":"undo"}"#);
    assert!(names(&r).is_empty());
}
