//! A DXF file as a figure by call (D2d): its items at true size on a sheet of their own, in one undo, with what is not
//! read named and a proposal that stays short however much the file holds.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::dxf::read::Answers;
use ludwig_book::json;
use ludwig_book::layer::{LayerDef, Own};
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

const WALL: &str = "0 LINE 8 walls 10 0 20 0 11 3 21 0 0 WIPEOUT 8 doors 10 1 20 0 0 WIPEOUT 8 doors 10 2 20 0 0 TEXT 8 notes 10 1 20 1 40 0.2 50 90 1 WALL ";

#[test]
fn a_file_becomes_a_figure_at_true_size_in_one_undo() {
    let mut r = framed();
    let (sheets, on) = (r.pad.book().sheets.len(), r.pad.active_sheet().clone());
    let before = r.pad.book().sheets.clone();
    // Three metres, as the file states its unit.
    let p = r.pad.propose(ask(&file("9 $INSUNITS 70 6 ", WALL), "Site", None)).unwrap();
    assert_eq!(
        p.summary("import_dxf", "sheet-1"),
        "import_dxf on sheet-1: makes the drawing Site with 2 items, makes 2 layers: walls, notes; 3000 by 0 mm, as \
         the file says 1 of its units is 1000 mm; not read: WIPEOUT (2); the file states no line weight for some; by \
         colour: medium 0.25 mm (1); no checks."
    );
    let record = json::to_string(p);
    assert!(record.contains(r#"is 1000 mm","not read: WIPEOUT (2)","the file"#), "{record}");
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
    let words = why(&file(stated, "0 WIPEOUT 8 a 10 0 20 0 "), "Site");
    assert!(words.contains("nothing") && words.contains("WIPEOUT (1)"), "{words}");
}

/// The pen is the hand's, with the file's own line type; what was changed on the way in is told.
#[test]
fn the_line_type_is_kept_and_a_change_is_told() {
    let mut r = framed();
    let all = "0 SECTION 2 HEADER 9 $INSUNITS 70 4 0 ENDSEC 0 SECTION 2 TABLES \
               0 LTYPE 2 HIDDEN 49 6 49 -3 0 ENDSEC 0 SECTION 2 ENTITIES \
               0 LINE 8 a 6 HIDDEN 10 0 20 0 11 30 21 0 0 CIRCLE 8 a 10 0 20 0 30 5 40 9 0 ENDSEC 0 EOF";
    let p = r.pad.propose(ask(&lines(all), "Site", None)).unwrap();
    assert_eq!(p.notes[2], "changed: CIRCLE above the plane, laid on it (1)");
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
    // The last note is of its line weights.
    let sizes = |notes: &[String]| notes[..notes.len() - 1].join("; ");
    let mut told = |unit: Option<&str>| sizes(&r.pad.propose(ask(&file, "Site", unit)).unwrap().notes);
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
        assert_eq!(r.pad.propose(ask(&file, "Site", None)).unwrap().notes.len(), 2, "{unit} {wide} {high}");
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
    assert_eq!(p.notes[1..2], ["moved by -480000, -4200000 m, as site coordinates lie outside model space"]);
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
    assert!(
        p.summary("import_dxf", "sheet-1").contains("makes the drawing Site with 20000 items, makes the layer a; ")
    );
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
        let read =
            ludwig_book::dxf::read::asked(&text, &Answers { unit: unit.map(str::to_owned), ..Answers::default() })
                .unwrap();
        let json::Value::Obj(args) = &mut from_read.args else { panic!("arguments") };
        args.iter_mut().find(|(k, _)| k == "dxf").unwrap().1 = json::parse(&json::to_string(&read)).unwrap();
        // The page shows the weights the file leaves open as rows, so only the text's caller is told in words.
        let (words, book) = made(&from_text);
        let open = " the file states no line weight for some; by colour: medium 0.25 mm (1);";
        assert!(words.contains(open), "{words}");
        assert_eq!((words.replace(open, ""), book), made(&from_read));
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

/// In Sketch a file's lines are in the hand's ink and on no layer, and so is what the file fills in no colour of its own.
#[test]
fn in_a_sketch_a_file_comes_in_the_hand_s_ink() {
    let area = "0 SOLID 62 7 10 0 20 0 11 3 21 0 12 0 22 3 0 LINE 62 1 10 0 20 0 11 3 21 0 0 SOLID 62 1 10 0 20 0 11 3 21 0 12 0 22 3 ";
    let mut r = framed();
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    r.cmd(r##"{"do":"style","colour":"#a84a2c"}"##);
    let p = r.pad.propose(ask(&file("9 $INSUNITS 70 6 ", area), "Site", None)).unwrap();
    assert!(!p.summary("import_dxf", "sheet-1").contains("layer"));
    commit(&mut r);
    assert_eq!(r.pad.book().live_layers().count(), 0);
    let made = &r.pad.book().sheets.last().unwrap().items;
    let ink = Some(Colour(0xa8_4a2c));
    assert_eq!([made[0].colour, made[1].colour, made[2].colour], [ink, ink, Some(Colour(0xff_0000))]);
    // A red arrow on a dimension's line in the hand's ink would be neither the file's nor ours.
    let picture = "0 SECTION 2 HEADER 9 $INSUNITS 70 4 0 ENDSEC 0 SECTION 2 BLOCKS 0 BLOCK 2 *D1 10 0 20 0 \
                   0 SOLID 62 1 10 0 20 0 11 3 21 1 12 3 22 -1 0 ENDBLK 0 ENDSEC \
                   0 SECTION 2 ENTITIES 0 DIMENSION 2 *D1 0 ENDSEC 0 EOF";
    r.pad.propose(ask(&lines(picture), "Arrow", None)).unwrap();
    commit(&mut r);
    assert_eq!(r.pad.book().sheets.last().unwrap().items[0].colour, ink);
}

const TABLES: &str = "0 SECTION 2 HEADER 9 $INSUNITS 70 4 0 ENDSEC 0 SECTION 2 TABLES 0 LTYPE 2 HIDDEN 49 6 49 -3 \
                      0 LAYER 2 Walls 70 0 62 1 370 50 0 LAYER 2 Axes 70 4 62 3 6 HIDDEN 0 LAYER 2 Unused 70 0 62 5 0 ENDSEC \
                      0 SECTION 2 ENTITIES 0 LINE 8 Walls 10 0 20 0 11 30 21 0 0 LINE 8 Walls 62 5 370 25 10 0 20 5 11 30 21 5 \
                      0 LINE 8 Axes 10 0 20 9 11 30 21 9 0 ENDSEC 0 EOF";

fn layer(r: &Rig, name: &str) -> LayerDef {
    r.pad.book().layer_named(name, None).unwrap_or_else(|| panic!("no layer {name}")).def.clone()
}

/// A file's layers are the project's: each with its look, and what a thing has of its own stays its own.
#[test]
fn a_file_s_layers_come_in_with_their_look() {
    let mut r = framed();
    let green = Some(Colour(0x00_ff00));
    let mut asked = ask(&lines(TABLES), "Site", None);
    r.pad.propose(asked.clone()).unwrap();
    assert!(r.pad.proposal().unwrap().notes.last().unwrap().ends_with("by colour: #00ff00 0.25 mm (1)"));
    // The one weight it does not state is answered.
    let json::Value::Obj(args) = &mut asked.args else { panic!("arguments") };
    args.push(("weights".into(), json::parse(r##"[{"colour":"#00ff00","weight":13}]"##).unwrap()));
    r.pad.propose(asked).unwrap();
    commit(&mut r);
    let walls = LayerDef { weight: 50, colour: Some(Colour(0xff_0000)), ..LayerDef::new("Walls".into()) };
    assert_eq!(layer(&r, "Walls"), walls);
    let axes = LayerDef { weight: 13, dash: Dash::Dashed, colour: green, locked: true, ..LayerDef::new("Axes".into()) };
    assert_eq!(layer(&r, "Axes"), axes);
    assert_eq!(r.pad.book().live_layers().count(), 2, "one that holds nothing stays out");
    let own: Vec<_> = r.pad.book().sheets.last().unwrap().items.iter().map(|i| i.on.as_ref().unwrap().own).collect();
    let plain = Own::default();
    assert_eq!(own, [plain, Own { weight: true, colour: true, ..plain }, plain]);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(r.pad.book().live_layers().count(), 0);
}

/// A name that is there already is one layer, and what comes in follows the look it has here.
#[test]
fn a_layer_that_is_there_already_keeps_its_look() {
    let mut r = framed();
    let args = json::parse(r#"{"layer":"WALLS","weight":100}"#).unwrap();
    r.pad.propose(Request { id: "layer".into(), args, checks: vec![], layer: None }).unwrap();
    commit(&mut r);
    let p = r.pad.propose(ask(&lines(TABLES), "Site", None)).unwrap();
    let said = p.notes.last().unwrap();
    assert_eq!(said, "there already, and what is read follows their look: WALLS");
    commit(&mut r);
    assert_eq!((layer(&r, "walls").weight, r.pad.book().live_layers().count()), (100, 2));
    let book = r.pad.book();
    let items = &book.sheets.last().unwrap().items;
    assert_eq!(items[0].on.as_ref().unwrap().own, Own::default());
    assert_eq!(book.pen(&items[1]).colour, Some(Colour(0x00_00ff)), "its own colour stays");
}

/// Nothing is drawn on a layer that is locked, by a file no more than by the hand.
#[test]
fn a_file_does_not_draw_on_a_locked_layer() {
    let mut r = framed();
    let args = json::parse(r#"{"layer":"walls","locked":true}"#).unwrap();
    r.pad.propose(Request { id: "layer".into(), args, checks: vec![], layer: None }).unwrap();
    commit(&mut r);
    let why = r.pad.propose(ask(&lines(TABLES), "Site", None)).unwrap_err().to_string();
    assert!(why.contains("walls is locked"), "{why}");
}

/// A block of the file is a block here on a sheet of its own, in the same undo: drawn once, its copies on the figure, and what
/// is on no layer in it is on none here.
#[test]
fn a_file_s_blocks_come_in_as_blocks() {
    let text = "0 SECTION 2 HEADER 9 $INSUNITS 70 4 0 ENDSEC 0 SECTION 2 TABLES 0 LAYER 2 Doors 70 0 62 1 370 50 0 LAYER 2 Glass 70 0 62 3 370 18 0 ENDSEC \
        0 SECTION 2 BLOCKS 0 BLOCK 2 Leaf 10 5 20 0 0 LINE 8 0 10 5 20 0 11 5 21 900 0 LINE 8 Glass 10 5 20 0 11 25 21 0 0 ENDBLK \
        0 BLOCK 2 *U7 10 0 20 0 0 INSERT 8 0 2 Leaf 10 0 20 0 0 INSERT 8 0 2 Leaf 10 2000 20 0 41 -1 0 ENDBLK 0 ENDSEC \
        0 SECTION 2 ENTITIES 0 INSERT 8 Doors 2 *U7 10 100 20 50 50 90 0 INSERT 8 Doors 2 Leaf 10 7 20 0 0 ENDSEC 0 EOF";
    let mut r = framed();
    let before = r.pad.book().clone();
    let p = r.pad.propose(ask(&lines(text), "Leaf", None)).unwrap();
    let said = p.summary("import_dxf", "sheet-1");
    assert!(said.contains("makes the drawing Leaf with 2 items") && said.contains("drawn once"), "{said}");
    assert!(json::to_string(p).contains(r#""figures":[{"id":"#));
    commit(&mut r);
    let book = r.pad.book();
    let named = |name: &str| book.sheets.iter().find(|s| s.head.name == name).unwrap_or_else(|| panic!("no {name}"));
    let (plan, leaf, pair) = (named("Leaf"), named("Leaf 2"), named("U7"));
    assert_eq!(book.sheets.last().unwrap().head.name, "Leaf", "the figure is on top");
    assert!(book.sheets[..2].iter().all(ludwig_book::placed::is_block), "and the blocks lie under all");
    assert!(ludwig_book::placed::is_block(leaf) && ludwig_book::placed::is_block(pair));
    let of = |s: &ludwig_book::model::Sheet| -> Vec<_> {
        s.live()
            .filter_map(|i| if let Body::View(v) = &i.body { Some((v.of.clone(), v.copy, v.mirrored)) } else { None })
            .collect()
    };
    assert_eq!(of(plan), [(pair.id(), true, false), (leaf.id(), true, false)]);
    assert_eq!(of(pair), [(leaf.id(), true, false), (leaf.id(), true, true)]);
    let on = |i: &ludwig_book::model::Item| book.layer_of(i).map(|l| l.def.name.clone());
    assert_eq!(leaf.live().map(on).collect::<Vec<_>>(), [None, Some("Glass".into())]);
    assert_eq!(plan.live().map(on).collect::<Vec<_>>(), [Some("Doors".into()), Some("Doors".into())]);
    // As its layer draws it in the file.
    assert_eq!(leaf.items[0].colour, Some(Colour(0xff_0000)));
    let count = |book: &ludwig_book::model::Book| book.sheets.iter().filter(|s| !s.head.meta.deleted).count();
    assert_eq!(count(book), count(&before) + 3);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(count(r.pad.book()), count(&before), "one undo");
}
