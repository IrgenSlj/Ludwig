//! The look a page prints in by call (P1) and by hand (P2): made, given lines, kept for other pages and taken back, and its proposal
//! says all of it. The drawing is never recoloured.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::json;
use ludwig_book::layer::Kind;
use ludwig_book::manner::Manner;
use ludwig_book::pen::Colour;
use ludwig_book::prints::{Base, But, Of, PrintDef};
use ludwig_sketchbook::pad::Request;

fn propose(r: &mut Rig, id: &str, args: &str) -> Result<String, String> {
    let ask = Request { id: id.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    let sheet = r.pad.active_sheet().0.clone();
    r.pad.propose(ask).map(|p| p.summary(id, &sheet)).map_err(|e| e.to_string())
}

fn call(r: &mut Rig, id: &str, args: &str) -> String {
    let said = propose(r, id, args).unwrap();
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    said
}

fn print(r: &mut Rig, args: &str) -> String {
    call(r, "print_look", args)
}

/// What the page prints in.
fn look(r: &Rig) -> Option<PrintDef> {
    r.pad.book().print_on(r.pad.active_sheet()).map(|p| p.def.clone())
}

fn page() -> Rig {
    let mut r = framed();
    call(&mut r, "layer", r#"{"layer":"Fire"}"#);
    r
}

#[test]
fn a_page_is_given_a_look_line_by_line() {
    let mut r = page();
    assert_eq!(look(&r), None);
    let said = print(&mut r, r#"{"look":"Fire plan"}"#);
    assert_eq!(
        said,
        "print_look on sheet-1: makes the print look Fire plan, prints the sheet in that look; Fire plan prints in black; no checks."
    );
    // Without a name it is the page's own.
    let but = r##"{"but":[{"layer":"fire","colour":"#c02020"},{"kind":"window","colour":"drawn"}]}"##;
    let said = print(&mut r, but);
    assert!(said.contains("Fire plan prints in black, but Fire in #c02020, the kind window as drawn; no"), "{said}");
    assert_eq!(propose(&mut r, "print_look", but), Err("the call makes nothing".into()));
    let said = print(&mut r, r#"{"but":[{"layer":"Fire","colour":null}],"rest":"grey","name":"Plan"}"#);
    assert!(said.contains("changes the print look Plan"), "{said}");
    let but = vec![But { of: Of::Kind(Kind::Window), colour: None }];
    assert_eq!(look(&r), Some(PrintDef { name: "Plan".into(), base: Base::Grey, manner: None, but }));
    print(&mut r, r##"{"but":[{"kind":"window","colour":"#00a0c0"}]}"##);
    assert_eq!(look(&r).unwrap().but[0].colour, Some(Colour(0x00_a0c0)), "one line a kind");
}

#[test]
fn a_look_serves_many_pages_and_goes_when_none_has_it() {
    let mut r = page();
    print(&mut r, r#"{"look":"Plan"}"#);
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Two"}"#);
    let said = print(&mut r, r#"{"look":"plan"}"#);
    assert!(said.contains("prints the sheet in that look; Plan prints in black"), "{said}");
    assert_eq!(r.pad.book().live_prints().filter(|p| p.def.name == "Plan").count(), 1);
    let said = propose(&mut r, "print_look", r#"{"rest":"grey"}"#).unwrap();
    assert!(said.contains("shows on 1 other sheet"), "{said}");
    let why = propose(&mut r, "print_look", r#"{"look":"Plan","remove":true}"#).unwrap_err();
    assert!(why.contains("a sheet prints in this look"), "{why}");
    let said = print(&mut r, r#"{"look":null}"#);
    assert!(said.contains("prints the sheet as drawn"), "{said}");
    assert_eq!(look(&r), None);
}

#[test]
fn a_new_page_of_ludwigs_prints_in_black() {
    let mut r = page();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    for name in ["Two", "Three"] {
        r.cmd(&format!(r#"{{"do":"new_sheet","kind":"paper","name":"{name}"}}"#));
        let black = PrintDef { name: "Black".into(), base: Base::Black, manner: None, but: vec![] };
        assert_eq!(look(&r), Some(black));
    }
    assert_eq!(r.pad.book().prints.len(), 1, "one look for both");
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(r.pad.book().live_prints().count(), 0, "it goes back with the page it came with");
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Trace"}"#);
    assert_eq!(look(&r), None, "a trace is to draw on");
}

#[test]
fn a_call_is_refused_with_what_would_help() {
    let mut r = page();
    print(&mut r, r#"{"look":"Other"}"#);
    print(&mut r, r#"{"look":"Plan"}"#);
    for (args, part) in [
        (r#"{"but":[{"layer":"Roof","colour":null}]}"#, "no layer is called Roof"),
        (r#"{"but":[{"layer":"Fire"}]}"#, "colour"),
        (r#"{"but":[{"layer":"Fire","kind":"wall","colour":null}]}"#, "names a `layer` or a `kind`"),
        (r#"{"but":[{"layer":"Fire","colour":"red"}]}"#, "#rrggbb, drawn, or null"),
        (r#"{"name":"other"}"#, "another print look has that name"),
        (r#"{"look":null,"rest":"grey"}"#, "given alone"),
        (r#"{"look":"None","remove":true}"#, "no print look is called None"),
        (r#"{"rest":"blue"}"#, "rest"),
    ] {
        let why = propose(&mut r, "print_look", args).unwrap_err();
        assert!(why.contains(part), "{args}: {why}");
    }
    print(&mut r, r#"{"look":null}"#);
    let why = propose(&mut r, "print_look", r#"{"rest":"grey"}"#).unwrap_err();
    assert!(why.contains("the name of the look"), "{why}");
}

/// The first look and what a touch says, as the sheet's settings read them.
fn prints(r: &Rig) -> (String, String) {
    let view = r.pad.chrome().prints.unwrap();
    let list = json::to_string(&view);
    (list, view.touched.map(|t| t.said).unwrap_or_default())
}

/// What the settings of the page send, whichever sheet is drawn on.
fn set(r: &mut Rig, args: &str) {
    r.cmd(&format!(r#"{{"do":"row","id":"print_look","sheet":"sheet-1","args":{args}}}"#));
}

#[test]
fn the_settings_give_a_page_a_look_and_its_lines() {
    let mut r = page();
    set(&mut r, r#"{"look":"Grey"}"#);
    assert_eq!(look(&r).unwrap().base, Base::Grey);
    set(&mut r, r#"{"look":"Black"}"#);
    assert_eq!(look(&r).unwrap().base, Base::Black);
    set(&mut r, r##"{"but":[{"kind":"window","colour":"#00a0c0"}]}"##);
    assert!(
        prints(&r).0.contains(r##"{"kind":"window","colour":"#00a0c0","name":"Every window"}"##),
        "{:?}",
        prints(&r)
    );
    // A new look begins as the page's own is; the Black that others print in stays.
    set(&mut r, r#"{"look":"Look 1"}"#);
    let own = look(&r).unwrap();
    assert_eq!((own.name.as_str(), own.but.len(), r.pad.book().live_prints().count()), ("Look 1", 1, 3));
    set(&mut r, r#"{"look":null}"#);
    assert_eq!(look(&r), None);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(look(&r), Some(own));
    // The settings of a page that is not the one drawn on, and a line whose layer is gone.
    let fire = r.pad.book().layer_named("Fire", None).unwrap().meta.id.clone();
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Over it"}"#);
    set(&mut r, &format!(r##"{{"but":[{{"layer":"{fire}","colour":"#c02020"}}]}}"##));
    r.cmd(&format!(r#"{{"do":"delete_layer","layer":"{fire}"}}"#));
    let lines = |r: &Rig| {
        r.pad
            .book()
            .sheet(&ludwig_book::model::SheetId("sheet-1".into()))
            .unwrap()
            .head
            .print
            .as_ref()
            .and_then(|p| r.pad.book().print(p))
            .unwrap()
            .def
            .but
            .len()
    };
    assert_eq!((lines(&r), look(&r)), (2, None));
    set(&mut r, &format!(r#"{{"but":[{{"layer":"{fire}","colour":null}}]}}"#));
    assert_eq!(lines(&r), 1);
    let revision = r.pad.revision();
    set(&mut r, r#"{"rest":"grey"}"#);
    set(&mut r, r#"{"rest":"black"}"#);
    set(&mut r, r#"{"rest":"black"}"#);
    assert_eq!(r.pad.revision(), revision + 2, "nothing to change is no step");
}

/// A press goes through a view to the line it shows, and what is said names the line of the look that decides.
#[test]
fn a_touch_says_how_a_thing_prints_and_why() {
    let mut r = framed();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    let figure = r.pad.active_sheet().0.clone();
    call(&mut r, "layer", r##"{"layer":"Glass","kind":"window","colour":"#00a0c0"}"##);
    call(&mut r, "line", r#"{"refs":[[0,0],[2000,0]]}"#);
    call(&mut r, "line", r#"{"refs":[[0,1000],[2000,1000]]}"#);
    let glass = r.pad.book().sheet(&ludwig_book::model::SheetId(figure.clone())).unwrap().items[0].meta.id.clone();
    call(&mut r, "layer", &format!(r#"{{"layer":"Glass","items":["{glass}"]}}"#));
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Page"}"#);
    let page = r.pad.active_sheet().0.clone();
    call(&mut r, "place_view", &format!(r#"{{"figure":"{figure}","scale":50,"middle":[0,0]}}"#));
    // The view's middle is (0, 0) on the page, so the glass lies 10 mm below it.
    let touch = |r: &mut Rig, y: f64| {
        let [k, _, _, down, x, top] = r.pad.view();
        r.cmd(&format!(r#"{{"do":"touch_print","x":{:?},"y":{:?}}}"#, x + 5.0 * k, top + y * down));
        prints(r).1
    };
    assert_eq!(touch(&mut r, -10.0), "Glass prints in black, as the rest does");
    print(&mut r, r#"{"but":[{"kind":"window","colour":"drawn"}]}"#);
    assert_eq!(prints(&r).1, "Glass prints as drawn, by the line Every window");
    print(&mut r, r##"{"but":[{"layer":"Glass","colour":"#112233"}]}"##);
    assert_eq!(prints(&r).1, "Glass prints in a colour of its own, by its own line");
    print(&mut r, r#"{"look":null}"#);
    assert_eq!(prints(&r).1, "Glass prints as drawn, as all of the sheet does");
    r.cmd(r#"{"do":"select","sheet":"sheet-1"}"#);
    assert_eq!(prints(&r).1, "", "it was asked on another page");
    r.cmd(&format!(r#"{{"do":"select","sheet":"{page}"}}"#));
    let said = |r: &Rig| r.pad.chrome().notice.map(|n| n.text).unwrap_or_default();
    assert_eq!(touch(&mut r, 10.0), "", "a line on no layer");
    assert!(said(&r).contains("on no layer"), "{}", said(&r));
    assert_eq!(touch(&mut r, 0.0), "");
    assert!(said(&r).contains("nothing lies there"), "{}", said(&r));
    // A view of the right end alone: the glass goes on past its edge, where nothing is there to touch.
    let view = r.pad.book().sheet(r.pad.active_sheet()).unwrap().items[0].meta.id.clone();
    call(&mut r, "place_view", &format!(r#"{{"view":"{view}","within":[1500,-500,2000,1500]}}"#));
    assert_eq!(touch(&mut r, -10.0), "");
}

/// A look named as one to start from takes its lines from the project's layers, by hand and by call alike, and a call says what
/// it found no layer for; the legend stands or goes by itself.
#[test]
fn a_page_starts_from_a_look_and_has_its_legend() {
    let make = || {
        let mut r = page();
        r.cmd(r#"{"do":"program","program":"ludwig"}"#);
        call(&mut r, "layer", r##"{"layer":"Water","colour":"#0000ff"}"##);
        call(&mut r, "layer", r##"{"layer":"Paths","colour":"#00ff00"}"##);
        for (y, layer) in [(0, "Fire"), (10, "Water"), (20, "Paths")] {
            let args = json::parse(&format!(r#"{{"refs":[[0,{y}],[50,{y}]]}}"#)).unwrap();
            let sheet = r.pad.active_sheet().0.clone();
            let ask = Request { id: "line".into(), args, checks: vec![], layer: Some(layer.into()) };
            assert!(r.pad.propose(ask).unwrap().summary("line", &sheet).contains(layer));
            let id = r.pad.proposal().unwrap().id.clone();
            r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
        }
        r.cmd(r#"{"do":"look","sheet":"sheet-1","format":"A4"}"#);
        r
    };
    let (mut hand, mut agent) = (make(), make());
    set(&mut hand, r#"{"look":"Fire"}"#);
    set(&mut hand, r#"{"legend":true}"#);
    let said = print(&mut agent, r#"{"look":"Fire","legend":true}"#);
    for part in [
        "no layer is named for escape",
        "Fire prints in black, but Fire in #c82020",
        "stands a legend",
        "Water and Paths",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert_eq!(look(&hand), look(&agent));
    let strip = |r: &Rig| ludwig_book::legend::items(r.pad.book(), r.sheet()).len();
    assert_eq!((strip(&hand), strip(&agent)), (3, 3), "a frame, a sample and a name");
    let view = hand.pad.chrome().prints.unwrap();
    assert!(view.alike.unwrap().ends_with("Water and Paths"));
    let said = print(&mut agent, r#"{"legend":false}"#);
    assert!(said.contains("takes off the legend") && strip(&agent) == 0, "{said}");
    assert_eq!(propose(&mut agent, "print_look", r#"{"legend":false}"#), Err("the call makes nothing".into()));
}

/// By its name it is a look to start from; any other look takes the manner up, and gives it back.
#[test]
fn a_look_draws_what_is_cut_as_a_technical_or_a_concept_drawing() {
    let mut r = page();
    let manner = |r: &Rig| look(r).unwrap().manner;
    let said = print(&mut r, r#"{"look":"technical"}"#);
    assert!(said.contains("Technical prints in black, as a technical drawing; no"), "{said}");
    assert_eq!(manner(&r), Some(Manner::Technical));
    print(&mut r, r#"{"look":"Plans","drawing":"concept","rest":"grey"}"#);
    assert_eq!((manner(&r), look(&r).unwrap().base), (Some(Manner::Concept), Base::Grey));
    let text = r.pad.book().to_json();
    assert_eq!(ludwig_book::model::Book::from_json(&text).unwrap(), *r.pad.book());
    let said = print(&mut r, r#"{"drawing":null}"#);
    assert!(said.contains("Plans prints in grey; no"), "{said}");
    assert_eq!(manner(&r), None);
    assert!(propose(&mut r, "print_look", r#"{"drawing":"pretty"}"#).is_err());
}
