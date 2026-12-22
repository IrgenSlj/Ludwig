//! A DXF file as a figure by call (D2d): its items at true size on a sheet of their own, in one undo, with what is not
//! read named and a proposal that stays short however much the file holds.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::json;
use ludwig_book::model::{Anchor, Body};
use ludwig_book::pen::{Colour, Dash, Opacity, Outline};
use ludwig_sketchbook::pad::Request;

/// Groups of a code and its value in turn, as a file has them line by line.
fn lines(groups: &str) -> String {
    groups.split(' ').map(|g| format!("{g}\n")).collect()
}

fn file(header: &str, entities: &str) -> String {
    let all = format!("0 SECTION 2 HEADER {header}0 ENDSEC 0 SECTION 2 ENTITIES {entities}0 ENDSEC 0 EOF");
    lines(&all)
}

fn ask(dxf: &str, name: &str, unit: Option<&str>) -> Request {
    let text = |s: &str| json::to_string(&s.to_owned());
    let unit = unit.map_or(String::new(), |u| format!(r#","unit":{}"#, text(u)));
    let args = format!(r#"{{"dxf":{},"name":{}{unit}}}"#, text(dxf), text(name));
    Request { id: "import_dxf".into(), args: json::parse(&args).unwrap(), checks: vec![], layer: None }
}

fn commit(r: &mut Rig) {
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
}

const WALL: &str = "0 LINE 8 walls 10 0 20 0 11 3 21 0 0 LEADER 8 doors 10 1 20 0 0 LEADER 8 doors 10 2 20 0 0 TEXT 8 notes 10 1 20 1 40 0.2 50 90 1 WALL ";

#[test]
fn a_file_becomes_a_figure_at_true_size_in_one_undo() {
    let mut r = framed();
    let (sheets, on) = (r.pad.book().sheets.len(), r.pad.active_sheet().clone());
    let before = r.pad.book().sheets.clone();
    // Three metres, as the file states its unit.
    let p = r.pad.propose(ask(&file("9 $INSUNITS 70 6 ", WALL), "Site", None)).unwrap();
    assert_eq!(
        p.summary("import_dxf", "sheet-1"),
        "import_dxf on sheet-1: makes the figure Site with 2 items; 3000 by 0 mm, as the file says 1 of its units is 1000 mm; \
         not read: LEADER (2); no checks."
    );
    let record = json::to_string(p);
    assert!(record.contains(r#"is 1000 mm","not read: LEADER (2)"]"#), "{record}");
    assert!(record.contains(r#""made":[]"#) && record.contains(r#""items":2"#), "{record}");
    assert_eq!(r.pad.book().sheets, before, "a proposal changes nothing");
    commit(&mut r);
    assert_eq!((r.pad.book().sheets.len(), r.pad.active_sheet()), (sheets + 1, &on));
    let made = r.pad.book().sheets.last().unwrap();
    assert_eq!(made.head.name, "Site");
    assert!(matches!(made.head.anchor, Anchor::View { .. }));
    let [wall, note] = &made.items[..] else { panic!("two items") };
    let Body::Path(path) = &wall.body else { panic!("a path") };
    assert_eq!((path.path.end().x, path.path.end().y), (3000.0, 0.0));
    assert!(matches!(&note.body, Body::Note(n) if n.text == "WALL"));
    assert!(note.place != ludwig_book::model::Place::IDENTITY, "the text stands upright");
    r.cmd(r#"{"do":"undo"}"#);
    assert!(r.pad.book().sheets.last().unwrap().head.meta.deleted, "one undo takes it all away");
}

#[test]
fn a_file_without_its_unit_waits_for_one() {
    let mut r = framed();
    let text = file("", WALL);
    let why = r.pad.propose(ask(&text, "Site", None)).unwrap_err().to_string();
    assert!(why.contains("does not state its unit") && why.contains("mm, cm, m, in or ft"), "{why}");
    let why = r.pad.propose(ask(&text, "Site", Some("yard"))).unwrap_err().to_string();
    assert!(why.contains("mm, cm, m, in or ft"), "{why}");
    r.pad.propose(ask(&text, "Site", Some("cm"))).unwrap();
    commit(&mut r);
    let made = r.pad.book().sheets.last().unwrap();
    assert!(matches!(&made.items[0].body, Body::Path(p) if p.path.end().x == 30.0));
}

#[test]
fn what_cannot_make_a_figure_is_refused_in_words() {
    let mut r = framed();
    let stated = "9 $INSUNITS 70 4 ";
    let mut why = |dxf: &str, name: &str| r.pad.propose(ask(dxf, name, None)).unwrap_err().to_string();
    assert!(why(&file(stated, WALL), " ").contains("needs a name"));
    assert!(why("hello", "Site").contains("not a DXF file"));
    let words = why(&file(stated, "0 LEADER 8 a 10 0 20 0 "), "Site");
    assert!(words.contains("nothing") && words.contains("LEADER (1)"), "{words}");
}

/// The pen is the hand's, with the file's own line type; what was changed on the way in is told.
#[test]
fn the_line_type_is_kept_and_a_change_is_told() {
    let mut r = framed();
    let all = "0 SECTION 2 HEADER 9 $INSUNITS 70 4 0 ENDSEC 0 SECTION 2 TABLES \
               0 LTYPE 2 HIDDEN 49 6 49 -3 0 ENDSEC 0 SECTION 2 ENTITIES \
               0 LINE 8 a 6 HIDDEN 10 0 20 0 11 30 21 0 0 CIRCLE 8 a 10 0 20 0 30 5 40 9 0 ENDSEC 0 EOF";
    let p = r.pad.propose(ask(&lines(all), "Site", None)).unwrap();
    assert_eq!(p.notes.last().unwrap(), "changed: CIRCLE above the plane, laid on it (1)");
    commit(&mut r);
    let medium = r.pad.style().pen.medium;
    let pens = r.pad.book().sheets.last().unwrap().items.iter().map(|i| (i.pen().medium, i.pen().dash));
    assert_eq!(pens.collect::<Vec<_>>(), [(medium, Dash::Dashed), (medium, Dash::Solid)]);
}

/// A real file stated millimetres and was drawn in metres. The size is told first, so that a house 37 mm wide is seen.
#[test]
fn the_size_and_the_unit_are_told() {
    let mut r = framed();
    let house = "0 LWPOLYLINE 8 a 70 1 10 1.5 20 2 10 38.1 20 2 10 38.1 20 49 0 CIRCLE 8 a 10 38.1 20 20 40 0.4 ";
    let file = file("9 $INSUNITS 70 4 ", house);
    let mut told = |unit: Option<&str>| r.pad.propose(ask(&file, "Site", unit)).unwrap().notes.join("; ");
    let small = "that is small for a building; 37 by 47 m if it is drawn in metres: choose m";
    assert_eq!(told(None), format!("37 by 47 mm, as the file says 1 of its units is 1 mm; {small}"));
    assert_eq!(
        told(Some("mm")),
        "37 by 47 mm, with 1 unit of the file as 1 mm",
        "a unit chosen by hand is not doubted"
    );
    assert_eq!(told(Some("m")), "37000 by 47000 mm, with 1 unit of the file as 1000 mm");
    assert_eq!(told(Some("in")), "939.8 by 1193.8 mm, with 1 unit of the file as 25.4 mm");
    // A window drawn in millimetres raises no doubt, nor does a small part, nor a house in metres.
    for (unit, wide, high) in [("4", 1200, 1450), ("4", 250, 90), ("4", 3, 2), ("6", 36, 47)] {
        let body = format!("0 LINE 8 a 10 0 20 0 11 {wide} 21 {high} ");
        let file = self::file(&format!("9 $INSUNITS 70 {unit} "), &body);
        assert_eq!(r.pad.propose(ask(&file, "Site", None)).unwrap().notes.len(), 1, "{unit} {wide} {high}");
    }
    // Words alone have no size worth telling.
    let words = lines(
        "0 SECTION 2 HEADER 9 $INSUNITS 70 4 0 ENDSEC 0 SECTION 2 ENTITIES 0 TEXT 10 0 20 0 40 5 1 A 0 ENDSEC 0 EOF",
    );
    assert!(r.pad.propose(ask(&words, "Site", None)).unwrap().notes.is_empty());
}

/// Site coordinates: the drawing comes near the origin, and the note says how far it was moved.
#[test]
fn a_drawing_far_out_is_moved_and_the_note_says_so() {
    let mut r = framed();
    let far = "0 LINE 8 a 10 480000 20 4200000 11 480003 21 4200000 ";
    let p = r.pad.propose(ask(&file("9 $INSUNITS 70 6 ", far), "Site", None)).unwrap();
    assert_eq!(p.notes[1..], ["moved by -480000, -4200000 m, as site coordinates lie outside model space"]);
}

/// The record an agent reads stays under its 16 KiB, and the work grows with the file, not with its square.
#[test]
fn a_big_file_makes_a_short_proposal() {
    let mut r = framed();
    let all: String = (0..10_000)
        .map(|n| {
            format!("0 LINE 8 a 10 {n} 20 0 11 {n} 21 9 0 TEXT 8 a 10 {n} 20 9 40 2 50 90 1 A 0 KIND{} 8 a ", n % 300)
        })
        .collect();
    let start = std::time::Instant::now();
    let p = r.pad.propose(ask(&file("9 $INSUNITS 70 4 ", &all), "Site", None)).unwrap();
    assert!(p.summary("import_dxf", "sheet-1").contains("makes the figure Site with 20000 items; "));
    assert!(p.notes[1].ends_with("and 280 more kinds"), "{:?}", p.notes);
    let out = json::to_string(p);
    assert!(out.len() < 4096, "{}", out.len());
    commit(&mut r);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

/// The page reads the file in another module and hands over what it read (D2j): the same figure, in the same words.
#[test]
fn a_drawing_already_read_makes_the_same_figure() {
    let text = file("9 $INSUNITS 70 6 ", WALL);
    for unit in [None, Some("cm")] {
        let made = |request: &Request| {
            let mut r = framed();
            r.pad.propose(request.clone()).unwrap();
            let words = r.pad.proposal().unwrap().summary("import_dxf", "sheet-1");
            commit(&mut r);
            (words, r.pad.book().to_json())
        };
        let from_text = ask(&text, "Site", unit);
        let mut from_read = from_text.clone();
        let read = ludwig_book::dxf::read::asked(&text, unit).unwrap();
        let json::Value::Obj(args) = &mut from_read.args else { panic!("arguments") };
        args.iter_mut().find(|(k, _)| k == "dxf").unwrap().1 = json::parse(&json::to_string(&read)).unwrap();
        assert_eq!(made(&from_text), made(&from_read));
    }
    let mut r = framed();
    let args = json::parse(r#"{"name":"Site","dxf":{"unit":1}}"#).unwrap();
    let why =
        r.pad.propose(Request { id: "import_dxf".into(), args, checks: vec![], layer: None }).unwrap_err().to_string();
    assert!(why.contains("dxf") && why.contains("moved"), "{why}");
}

/// A solid area comes in its own colour and without the outline that the hand's next hatch would have.
#[test]
fn an_imported_area_has_its_own_colour_and_no_outline() {
    let area =
        "0 HATCH 10 0 20 0 2 SOLID 70 1 62 1 440 33554559 91 1 92 3 72 0 73 1 93 3 10 0 20 0 10 3 20 0 10 0 20 3 75 1 ";
    let mut r = framed();
    r.cmd(r##"{"do":"style","outline":"#00ff00"}"##);
    r.pad.propose(ask(&file("9 $INSUNITS 70 6 ", area), "Site", None)).unwrap();
    commit(&mut r);
    let made = &r.pad.book().sheets.last().unwrap().items[0];
    assert!(matches!(&made.body, Body::Hatch(h) if h.boundary[1].x == 3000.0));
    assert_eq!((made.colour, made.opacity), (Some(Colour(0xff_0000)), Opacity::new(127.0 / 255.0).unwrap()));
    assert_eq!(made.outline, Outline::None);
}

/// What the file fills in no colour of its own is drawn in the hand's, as its lines are.
#[test]
fn an_imported_area_without_a_colour_takes_the_pen_s() {
    let area = "0 SOLID 62 7 10 0 20 0 11 3 21 0 12 0 22 3 0 LINE 10 0 20 0 11 3 21 0 ";
    let mut r = framed();
    r.cmd(r##"{"do":"style","colour":"#a84a2c"}"##);
    r.pad.propose(ask(&file("9 $INSUNITS 70 6 ", area), "Site", None)).unwrap();
    commit(&mut r);
    let made = &r.pad.book().sheets.last().unwrap().items;
    assert_eq!([made[0].colour, made[1].colour], [Some(Colour(0xa8_4a2c)); 2]);
}
