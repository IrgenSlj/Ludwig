//! Things chosen by what they are (G7b, V234): each step narrows what the one before it left, and what is left says what it
//! could be narrowed by.

use crate::chosen::book;
use crate::parts::{frame, pid, scene, st};
use ludwig_book::about::{About, Role};
use ludwig_book::edit::{Edit, History, commit};
use ludwig_book::json::{self, Value};
use ludwig_book::layer::LayerId;
use ludwig_book::model::{Book, Definition, SheetId};
use ludwig_book::sift::{self, Kept, Sifted, Thing};
use ludwig_material::catalogue::Material;

fn steps(asked: &str) -> Kept {
    json::from_str(asked).unwrap()
}

fn left(book: &Book, sheet: &SheetId, asked: &str) -> Vec<String> {
    let things = sift::on(book, book.sheet(sheet).unwrap());
    let left = sift::left(book, things, &steps(asked));
    let id = |t: &Thing| match t {
        Thing::Item(item) => item.meta.id.clone(),
        Thing::Solid(..) => panic!("a sheet holds items"),
    };
    left.iter().map(id).collect()
}

fn told(book: &Book, things: Vec<Thing>, asked: &str) -> Value {
    json::parse(&json::to_string(&Sifted::of(book, things, &steps(asked)))).unwrap()
}

/// The offer `by`, as `Lines 2, Texts 1`.
fn offer(told: &Value, by: &str) -> Option<String> {
    let all = told.get("offers").and_then(Value::as_array).unwrap();
    let one = all.iter().find(|o| o.get("by").and_then(Value::as_str) == Some(by))?;
    let read = |c: &Value| {
        let Some(Value::Uint(of)) = c.get("of") else { panic!() };
        format!("{} {of}", c.get("said").and_then(Value::as_str).unwrap())
    };
    let choices: Vec<_> = one.get("choices").and_then(Value::as_array).unwrap().iter().map(read).collect();
    Some(choices.join(", "))
}

#[test]
fn each_step_narrows_what_the_one_before_it_left() {
    let (book, sheet) = book();
    assert_eq!(left(&book, &sheet, "{}").len(), 7);
    assert_eq!(left(&book, &sheet, r#"{"kind":"line"}"#), ["a", "b"]);
    assert_eq!(left(&book, &sheet, r##"{"kind":"line","colour":"#A84A2C"}"##).len(), 1);
    assert_eq!(left(&book, &sheet, r#"{"layer":"walls"}"#), ["a", "b"], "small letters do");
    assert_eq!(left(&book, &sheet, r#"{"layer":"","kind":"text"}"#), ["words"], "on none");
    assert_eq!(left(&book, &sheet, r#"{"weight":"0.50 mm"}"#), ["a", "b"], "as it is read");
    assert!(left(&book, &sheet, r#"{"kind":"hatch","dash":"dashed"}"#).is_empty(), "a hatch has no line");
}

#[test]
fn it_offers_only_what_is_there_with_its_count() {
    let (book, sheet) = book();
    let on = |asked: &str| told(&book, sift::on(&book, book.sheet(&sheet).unwrap()), asked);
    let all = on("{}");
    assert_eq!(offer(&all, "kind").unwrap(), "Closed shapes 2, Lines 2, Open shapes 1, Hatches 1, Texts 1");
    assert_eq!(offer(&all, "layer").unwrap(), "No layer 5, Walls 2");

    let lines = on(r#"{"kind":"line"}"#);
    assert_eq!(offer(&lines, "kind"), None, "asked already");
    assert_eq!(offer(&lines, "layer"), None, "all of them say the same: it narrows nothing");
    assert!(offer(&lines, "colour").unwrap().contains("#"), "{lines:?}");
    let step = &lines.get("steps").and_then(Value::as_array).unwrap()[0];
    assert_eq!(step.get("said").and_then(Value::as_str), Some("Lines"));
    assert!(matches!(step.get("left"), Some(Value::Uint(2))));
}

#[test]
fn what_a_hidden_layer_holds_is_not_there() {
    let (mut book, sheet) = book();
    let mut def = book.layer(&LayerId("w".into())).unwrap().def.clone();
    def.hidden = true;
    commit(&mut book, &mut History::default(), vec![Edit::SetLayer { id: LayerId("w".into()), def }], st(9)).unwrap();
    let left = left(&book, &sheet, "{}");
    assert!(left.len() == 5 && !left.contains(&"a".into()), "{left:?}");
}

#[test]
fn a_question_no_thing_answers_is_refused_by_name() {
    let why = json::from_str::<Kept>(r#"{"color":"red"}"#).unwrap_err().to_string();
    assert!(why.contains("color") && why.contains("colour"), "{why}");
}

#[test]
fn solids_are_asked_what_they_are_at_each_of_their_places() {
    let (mut book, mut h) = scene();
    let about =
        |material: Material| About { role: Some(Role::Column), material: Some(material.into()), ..About::default() };
    let def = |name: &str, material| Definition { name: name.into(), about: about(material), ..frame() };
    let edits = vec![
        Edit::AddPart { id: pid("post"), def: def("Post", Material::Concrete) },
        Edit::AddPart { id: pid("prop"), def: def("Prop", Material::WoodPanel) },
    ];
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    let each = frame().places.iter().count();
    let all = told(&book, sift::solids(&book), "{}");
    assert!(matches!(all.get("whole"), Some(Value::Uint(n)) if *n as usize == 2 * each), "{all:?}");
    assert_eq!(offer(&all, "role"), None, "all are columns");
    assert_eq!(offer(&all, "material").unwrap().matches(&format!(" {each}")).count(), 2);
    let posts = sift::left(&book, sift::solids(&book), &steps(r#"{"role":"column","material":"LW-CONCRETE"}"#));
    assert_eq!(posts.len(), each);
    assert!(posts.iter().all(|t| matches!(t, Thing::Solid(part, _) if part.meta.id == "post")));
}
