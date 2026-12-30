//! Views of the solids kept by call (W2a), by hand and by a program alike: by name, on whatever sheet is worked on.

use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use ludwig_book::Point3;
use ludwig_book::dress::{Dress, Style};
use ludwig_book::edit::Edit;
use ludwig_book::facts::Fact;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::layer::{LayerDef, LayerId};
use ludwig_book::model::Book;
use ludwig_book::placed::Seen;
use ludwig_book::section::{HIDDEN_LAYER, Shows, upright, views};
use ludwig_sketchbook::Point2;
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
    // What the solids look like there, which stays when the view is moved.
    call(&mut r, r#"{"kept":"From the street","dress":{"style":"element","by":"material"}}"#);
    call(&mut r, &format!(r#"{{"kept":"From the street",{STAND}}}"#));
    let dress = r.pad.book().eye_named("From the street", None).unwrap().def.dress.clone();
    assert_eq!(dress, Dress { style: Style::Element, by: Fact::Material, figures: false });
    let said = call(&mut r, r#"{"kept":"From the street","remove":true}"#);
    assert!(said.contains("removes a kept view"), "{said}");
    assert!(names(&r).is_empty());
}

/// The order of the kept views is the order of the show: `nth` says where one comes, a new one too.
#[test]
fn a_program_sorts_the_kept_views() {
    let mut r = framed();
    for name in ["A", "B", "C"] {
        call(&mut r, &format!(r#"{{"kept":"{name}",{STAND}}}"#));
    }
    let said = call(&mut r, r#"{"kept":"C","nth":1}"#);
    assert!(said.contains("sorts the kept views"), "{said}");
    assert_eq!(names(&r), ["C", "A", "B"]);
    call(&mut r, r#"{"kept":"C","nth":2,"name":"D"}"#);
    assert_eq!(names(&r), ["A", "D", "B"], "with another name in one step");
    call(&mut r, r#"{"kept":"A","nth":99}"#);
    assert_eq!(names(&r), ["D", "B", "A"], "past the end it is the last");
    call(&mut r, &format!(r#"{{"kept":"E","nth":2,{STAND}}}"#));
    assert_eq!(names(&r), ["D", "E", "B", "A"]);
    assert_eq!(propose(&mut r, r#"{"kept":"E","nth":2}"#), Err("the call makes nothing".into()));
    assert!(propose(&mut r, r#"{"kept":"E","nth":0}"#).is_err());
    assert!(propose(&mut r, r#"{"kept":"E","nth":1,"remove":true}"#).is_err());
}

/// A kept view is a camera: its lens, its upright lines, its format and the layers it leaves out, each as told and each apart.
#[test]
fn a_program_sets_the_lens_the_format_and_what_is_left_out() {
    let mut r = framed();
    call(&mut r, &format!(r#"{{"kept":"Street",{STAND}}}"#));
    let kept = |r: &Rig| r.pad.book().eye_named("Street", None).unwrap().def.clone();
    assert_eq!((kept(&r).stand.lens, kept(&r).stand.upright, kept(&r).stand.format), (28.0, false, None));
    let camera = STAND.replace(r#""tilt":0"#, r#""tilt":20,"lens":24,"upright":true,"format":[3,2]"#);
    call(&mut r, &format!(r#"{{"kept":"Street",{camera}}}"#));
    assert_eq!((kept(&r).stand.lens, kept(&r).stand.upright, kept(&r).stand.format), (24.0, true, Some([3.0, 2.0])));

    let roof = LayerId("roof".into());
    commit(&mut r, vec![Edit::AddLayer { id: roof.clone(), def: LayerDef::new("Roof".into()) }]);
    call(&mut r, r#"{"kept":"Street","without":["ROOF"]}"#);
    assert_eq!((kept(&r).without, kept(&r).stand.lens), (vec![roof.clone()], 24.0));
    call(&mut r, r#"{"kept":"Street","dress":{"style":"lines"}}"#);
    assert_eq!(kept(&r).without, [roof], "it stays when something else is set");
    call(&mut r, r#"{"kept":"Street","without":[]}"#);
    assert!(kept(&r).without.is_empty());

    let refused = |r: &mut Rig, args: &str| propose(r, args).unwrap_err();
    let why = refused(&mut r, r#"{"kept":"Street","without":["Nowhere"]}"#);
    assert!(why.contains("no layer is called Nowhere (there: Roof)"), "{why}");
    let why = refused(&mut r, &format!(r#"{{"kept":"Street",{}}}"#, camera.replace(r#""tilt":20"#, r#""tilt":80"#)));
    assert!(why.contains("at most 60 degrees"), "{why}");
    let why = refused(&mut r, r#"{"kept":"Street","remove":true,"without":[]}"#);
    assert!(why.contains("given alone"), "{why}");
}

/// What its colours would go by is kept beside a style that has none, for when it is coloured again.
#[test]
fn what_the_colours_go_by_outlives_another_style_and_the_file() {
    let mut r = framed();
    call(&mut r, &format!(r#"{{"kept":"Street",{STAND}}}"#));
    call(&mut r, r#"{"kept":"Street","dress":{"style":"paper","by":"material"}}"#);
    let saved = r.pad.book().to_json();
    let opened = Book::from_json(&saved).unwrap();
    assert_eq!(opened.eye_named("Street", None).unwrap().def.dress.by, Fact::Material);
    assert_eq!(opened.to_json(), saved);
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

/// Its key opens the window of the scenes where there is 3D, which has their names in order.
#[test]
fn its_key_opens_the_window_of_the_scenes() {
    let mut r = framed();
    for name in ["A", "B"] {
        call(&mut r, &format!(r#"{{"kept":"{name}","nth":1,{STAND}}}"#));
    }
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    for (mode, there) in [("sketch", false), ("design", true), ("3d", true)] {
        r.cmd(&format!(r#"{{"do":"mode","mode":"{mode}"}}"#));
        assert!(!there || r.pad.chrome().keys.iter().any(|k| k.chord == "primary+6" && k.id == "view"), "{mode}");
        r.cmd(r#"{"do":"run","id":"view"}"#);
        assert_eq!(r.pad.chrome().scenes, there.then(|| vec!["B".into(), "A".into()]), "{mode}");
        if there {
            r.cmd(r#"{"do":"run","id":"view"}"#);
        }
        assert_eq!(r.pad.chrome().scenes, None);
    }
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

/// A view of the solids is in hand, one that shows only its cut or is an elevation.
fn view(seen: Seen) -> Rig {
    let mut r = framed();
    let ends = [Point2::new(0.0, 700.0), Point2::new(1200.0, 700.0)];
    let frame = upright(&Frame::plan(Point3::default()), ends[0], ends[1]).unwrap();
    let shows = Shows { seen, beyond: seen == Seen::Elevation, hidden: false };
    commit(&mut r, vec![Edit::AddView { id: sid("view"), name: "Section 1".into(), frame, shows }]);
    r.cmd(r#"{"do":"select","sheet":"view"}"#);
    r
}

fn shown(r: &Rig) -> [bool; 2] {
    let (.., shows) = views(r.pad.book()).next().unwrap();
    [shows.beyond, shows.hidden]
}

fn layers(r: &Rig) -> usize {
    r.pad.book().live_layers().filter(|l| l.def.name == HIDDEN_LAYER).count()
}

#[test]
fn what_a_section_shows_is_switched_in_it() {
    let mut r = view(Seen::Section);
    let said = call(&mut r, r#"{"beyond":true}"#);
    assert!(said.contains("shows what lies beyond the cut"), "{said}");
    assert_eq!((shown(&r), layers(&r)), ([true, false], 0));
    let said = call(&mut r, r#"{"hidden_lines":true}"#);
    assert!(said.contains("shows hidden lines"), "{said}");
    assert_eq!((shown(&r), layers(&r)), ([true, true], 1), "they have a layer of their own");
    assert_eq!(propose(&mut r, r#"{"hidden_lines":true}"#), Err("the call makes nothing".into()));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((shown(&r), layers(&r)), ([true, false], 0), "one undo takes both back");
    // Hidden lines lie beyond the cut: they come with it, and go with it.
    call(&mut r, r#"{"beyond":false}"#);
    call(&mut r, r#"{"hidden_lines":true}"#);
    assert_eq!(shown(&r), [true, true]);
    call(&mut r, r#"{"beyond":false}"#);
    assert_eq!(shown(&r), [false, false]);
}

#[test]
fn what_no_view_can_show_is_refused_by_reason() {
    let refused = |r: &mut Rig, args: &str| propose(r, args).unwrap_err();
    let mut r = view(Seen::Elevation);
    let why = refused(&mut r, r#"{"beyond":false}"#);
    assert!(why.contains("an elevation is what lies beyond its line"), "{why}");
    let why = refused(&mut r, r#"{"beyond":false,"hidden_lines":true}"#);
    assert!(why.contains("hidden lines lie beyond the cut"), "{why}");
    let why = refused(&mut r, r#"{"kept":"Street","beyond":true}"#);
    assert!(why.contains("given without `kept`"), "{why}");
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    let why = refused(&mut r, r#"{"beyond":true}"#);
    assert!(why.contains("open a section, an elevation or a floor plan"), "{why}");
}

/// The page reads which switches a view has from the pad.
#[test]
fn the_page_is_told_what_a_view_shows() {
    let told = |r: &Rig, id: &str| {
        let all = json::parse(&json::to_string(&r.pad.chrome())).unwrap();
        let is = |s: &&json::Value| s.get("id").and_then(|i| i.as_str()) == Some(id);
        all.get("sheets").unwrap().as_array().unwrap().iter().find(is).unwrap().get("shows").cloned()
    };
    let switches = |of: &str| Some(json::parse(of).unwrap());
    let section = view(Seen::Section);
    assert_eq!(told(&section, "view"), switches(r#"{"beyond":false,"hidden":false}"#));
    assert_eq!(told(&section, "frame"), None, "what is drawn by hand has none");
    assert_eq!(told(&view(Seen::Elevation), "view"), switches(r#"{"hidden":false}"#));
}
