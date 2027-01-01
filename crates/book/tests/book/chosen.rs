//! What chosen things have in common (G6b, V235): one value where they agree, "several" where they differ, and the call that
//! sets it for those that have it.

use crate::common::p;
use crate::parts::{frame, pid, scene, st};
use ludwig_book::about::{About, Role};
use ludwig_book::chosen::Chosen;
use ludwig_book::edit::{Edit, commit};
use ludwig_book::hatch;
use ludwig_book::json::{self, Value};
use ludwig_book::layer::{LayerDef, LayerId, Own};
use ludwig_book::model::Path as Drafted;
use ludwig_book::model::{Body, Book, Definition, Hatch, How, ItemId, Note, PartId, Pen, PlaceId, SheetId};
use ludwig_book::pen::Colour;
use ludwig_material::catalogue::Material;
use ludwig_math::tol::Tol;
use ludwig_plane::build;
use ludwig_plane::path::{Path, Span};

const TOL: Tol = Tol::RESOLUTION;

const RED: Colour = Colour(0xa8_4a2c);

pub fn iid(name: &str) -> ItemId {
    ItemId(name.into())
}

/// Two lines on one layer, one of them red, a concrete hatch and a text on none.
pub fn book() -> (Book, SheetId) {
    let (mut book, mut h) = scene();
    let sheet = book.sheets[0].id();
    let line =
        |y: f64| Body::Path(Drafted::new(Path::new(p(0.0, y), &[Span::Line { to: p(3000.0, y) }], TOL).unwrap(), 1.0));
    let square = build::rectangle(p(0.0, 0.0), p(900.0, 900.0), TOL).unwrap();
    let fill: Hatch = hatch::section(Material::Concrete, &[square], 810_000.0, 1.0, 1.0);
    let bodies = [
        ("a", line(0.0)),
        ("b", line(100.0)),
        ("fill", Body::Hatch(fill)),
        ("words", Body::Note(Note::label("Hall".into(), p(0.0, 0.0), 100.0))),
    ];
    let wall = LayerDef { weight: 50, ..LayerDef::new("Walls".into()) };
    let mut edits = vec![Edit::AddLayer { id: LayerId("w".into()), def: wall }];
    for (id, body) in bodies {
        edits.push(Edit::Add { sheet: sheet.clone(), id: iid(id), pen: Pen::default(), layer: None, body });
    }
    for id in ["a", "b"] {
        let layer = Some(LayerId("w".into()));
        edits.push(Edit::Lay { sheet: sheet.clone(), id: iid(id), layer, own: Own::default() });
    }
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    let was = book.pen(book.sheet(&sheet).unwrap().item(&iid("b")).unwrap());
    let pen = Pen { colour: Some(RED), ..was };
    commit(&mut book, &mut h, vec![Edit::Restyle { sheet: sheet.clone(), id: iid("b"), pen }], st(3)).unwrap();
    (book, sheet)
}

fn told(book: &Book, sheet: &SheetId, ids: &[&str], solids: &[(PartId, Option<PlaceId>)], alone: bool) -> Value {
    let ids: Vec<ItemId> = ids.iter().map(|id| iid(id)).collect();
    json::parse(&json::to_string(&Chosen::of(book, sheet, &ids, solids, alone).unwrap())).unwrap()
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

/// Each row as `label: said`, with `…` for several, and how many a change reaches.
fn read(chosen: &Value) -> Vec<String> {
    let rows = chosen.get("rows").and_then(Value::as_array).unwrap();
    let reach = |r: &Value| -> usize {
        let to = r.get("to").and_then(Value::as_array).map_or(&[][..], |to| to);
        to.iter().map(|t| t.get("items").and_then(Value::as_array).map_or(1, |all| all.len())).sum()
    };
    let said = |r: &Value| if r.get("several").is_some() { "…".into() } else { text(r, "said").to_owned() };
    rows.iter().map(|r| format!("{}: {} ({} {})", text(r, "label"), said(r), text(r, "run"), reach(r))).collect()
}

#[test]
fn one_line_tells_its_layer_its_look_and_its_length() {
    let (book, sheet) = book();
    let one = told(&book, &sheet, &["b"], &[], false);
    assert_eq!(text(&one, "title"), "1 line");
    let rows = read(&one);
    assert_eq!(
        rows[..4],
        [
            "Layer: Walls (layer 1)",
            "Colour: #a84a2c (restyle 1)",
            "Line: solid (restyle 1)",
            "Thickness: 50 (restyle 1)"
        ]
    );
}

#[test]
fn a_mix_tells_what_is_shared_and_says_several_where_it_differs() {
    let (book, sheet) = book();
    let two = told(&book, &sheet, &["a", "b"], &[], false);
    assert_eq!(text(&two, "title"), "2 lines");
    assert_eq!(read(&two)[..2], ["Layer: Walls (layer 2)", "Colour: … (restyle 2)"]);

    // A change of the thickness reaches the lines alone, one of the material the hatch alone.
    let all = told(&book, &sheet, &["a", "b", "fill", "words"], &[], false);
    assert_eq!(text(&all, "title"), "4 things");
    let rows = read(&all);
    assert_eq!(rows[0], "Layer: … (layer 4)");
    assert!(rows.contains(&"Thickness: 50 (restyle 2)".to_owned()), "{rows:?}");
    assert!(rows.contains(&"Fill: LW-CONCRETE (hatch 1)".to_owned()), "{rows:?}");
    assert!(rows.iter().any(|r| r.starts_with("Text size: ") && r.ends_with("(text 1)")), "{rows:?}");
}

/// DS5: ten mixed things are changed kind by kind.
#[test]
fn of_several_kinds_one_can_be_told_alone() {
    let (book, sheet) = book();
    let ids: Vec<ItemId> = ["a", "b", "fill", "words"].map(iid).to_vec();
    let of = |ids: &[ItemId], only| {
        json::parse(&json::to_string(&Chosen::of_kind(&book, &sheet, ids, &[], false, only).unwrap())).unwrap()
    };
    let all = of(&ids, None);
    let kinds = |v: &Value| -> Vec<String> {
        let kinds = v.get("kinds").and_then(Value::as_array).unwrap_or_default();
        kinds
            .iter()
            .map(|k| {
                format!(
                    "{} = {} {}",
                    text(k, "name"),
                    text(k, "called"),
                    k.get("count").and_then(Value::as_f64).unwrap()
                )
            })
            .collect()
    };
    assert_eq!(kinds(&all), ["line = Lines 2", "hatch = Hatch 1", "text = Text 1"]);

    let lines = of(&ids, Some("line"));
    assert_eq!((text(&lines, "title"), text(&lines, "only")), ("2 of 4", "line"));
    assert_eq!(kinds(&lines), kinds(&all), "the others are still on offer");
    assert_eq!(read(&lines)[0], "Layer: Walls (layer 2)", "and only the lines are told and changed");
    assert!(!read(&lines).iter().any(|r| r.starts_with("Fill")));

    // One that is not among them, or the only one there is, is all of them.
    assert_eq!(text(&of(&ids, Some("circle")), "title"), "4 things");
    let two = of(&ids[..2], Some("line"));
    assert_eq!((text(&two, "title"), kinds(&two).len()), ("2 lines", 0));
}

#[test]
fn what_is_locked_stays_and_that_is_said() {
    let (mut book, sheet) = book();
    let mut h = ludwig_book::edit::History::default();
    let def = LayerDef { weight: 50, locked: true, ..LayerDef::new("Walls".into()) };
    commit(&mut book, &mut h, vec![Edit::SetLayer { id: LayerId("w".into()), def }], st(4)).unwrap();
    let all = told(&book, &sheet, &["a", "b", "words"], &[], false);
    assert_eq!(text(&all, "title"), "3 things");
    assert_eq!(text(&all, "stays"), "2 stay as they are: Walls is locked");
    assert_eq!(read(&all)[0], "Layer:  (layer 1)");
}

#[test]
fn solids_tell_what_is_known_of_them_all() {
    let (mut book, mut h) = scene();
    let sheet = book.sheets[0].id();
    let about =
        |material: Material| About { role: Some(Role::Column), material: Some(material.into()), ..About::default() };
    let def = |name: &str, material| Definition { name: name.into(), about: about(material), ..frame() };
    let edits = vec![
        Edit::AddPart { id: pid("post"), def: def("Post", Material::Concrete) },
        Edit::AddPart { id: pid("prop"), def: def("Prop", Material::WoodPanel) },
    ];
    commit(&mut book, &mut h, edits, st(2)).unwrap();

    let one = told(&book, &sheet, &[], &[(pid("post"), Some(PlaceId(0)))], false);
    assert_eq!(text(&one, "title"), "1 column");
    assert_eq!(read(&one)[0], "Name: Post (describe 1)");

    let both = [(pid("post"), Some(PlaceId(0))), (pid("prop"), Some(PlaceId(0)))];
    let two = told(&book, &sheet, &[], &both, false);
    assert_eq!(text(&two, "title"), "2 columns");
    let rows = read(&two);
    assert_eq!(rows[..2], ["Width, mm: 1200 (box 2)", "Length, mm: 1450 (box 2)"]);
    assert_eq!(rows[4..6], ["Is a: column (describe 2)", "Material: … (describe 2)"]);
    assert!(Chosen::of(&book, &sheet, &[], &[(pid("gone"), None)], false).is_none());

    // How deep they are is of the whole solid, so a place alone has no row for it.
    assert_eq!(rows[2], "Depth, mm: 90 (extrude 2)");
    assert!(!read(&told(&book, &sheet, &[], &both, true)).iter().any(|row| row.starts_with("Depth")));
    let deeper = Definition { how: How::Depth(120.5), ..def("Prop", Material::WoodPanel) };
    commit(&mut book, &mut h, vec![Edit::SetPart { id: pid("prop"), def: deeper }], st(3)).unwrap();
    assert_eq!(read(&told(&book, &sheet, &[], &both, false))[2], "Depth, mm: … (extrude 2)");
    assert_eq!(read(&told(&book, &sheet, &[], &both[1..], false))[3], "Depth, mm: 120.5 (extrude 1)");

    // Two places of one part are the part once, or each alone.
    let places = [(pid("post"), Some(PlaceId(0))), (pid("post"), Some(PlaceId(2)))];
    assert_eq!(read(&told(&book, &sheet, &[], &places, false))[0], "Name: Post (describe 1)");
    assert_eq!(read(&told(&book, &sheet, &[], &places, true))[0], "Number:  (describe 2)");
}

#[test]
fn a_thickness_is_offered_from_the_finest_to_the_widest_line_an_exchange_file_knows() {
    // The weights a DXF file can say, in hundredths of a mm.
    const FILE: [u32; 24] =
        [0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];
    let all = LayerDef::OFFERED;
    assert!(all.is_sorted() && all.len() > LayerDef::WEIGHTS.len());
    assert!(LayerDef::WEIGHTS.iter().all(|w| all.contains(w)), "those of drawing practice are among them");
    assert!(all.iter().all(|w| (1..=LayerDef::HEAVIEST).contains(w) && FILE.contains(w)));
}
