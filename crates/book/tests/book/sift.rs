//! Things chosen by what they are (G7b, V234): each step narrows what the one before it left, and what is left says what it
//! could be narrowed by.

use crate::chosen::book;
use crate::parts::{frame, pid, scene, st};
use ludwig_book::about::{About, Role};
use ludwig_book::edit::{Edit, History, commit};
use ludwig_book::json::{self, Value};
use ludwig_book::layer::LayerId;
use ludwig_book::model::{Book, Definition, SheetId};
use ludwig_book::sift::{self, Asked, Kept, Sifted, Thing};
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

/// Several values, taken out, and from so long to so long (2.3).
#[test]
fn a_step_keeps_several_takes_out_or_goes_by_size() {
    let (book, sheet) = book();
    let left = |asked: &str| left(&book, &sheet, asked);
    assert_eq!(left(r#"{"kind":["line","text"]}"#), ["a", "b", "words"]);
    assert_eq!(left(r#"{"kind":{"not":"line"}}"#).len(), 5);
    assert_eq!(left(r#"{"kind":{"not":["line","closed shape"]}}"#).len(), 3);
    // What says nothing of its line is not a dashed one either.
    let hatches = left(r#"{"kind":"hatch","dash":{"not":"dashed"}}"#);
    assert_eq!(hatches.len(), 1);
    let [thin, thick] = [r#"{"weight":{"to":0.49}}"#, r#"{"weight":{"from":"0.5 mm"}}"#].map(left);
    assert!(thick.contains(&"a".to_owned()) && !thin.contains(&"a".to_owned()), "{thin:?} {thick:?}");
    let all = left(r#"{"length":{"from":0}}"#);
    assert!(!all.contains(&"words".to_owned()) && all.len() == 5, "only what has a length: {all:?}");

    for wrong in [r#"{"kind":[]}"#, r#"{"kind":{}}"#, r#"{"length":{"from":"long"}}"#, r#"{"kind":{"nor":"line"}}"#] {
        assert!(json::from_str::<Kept>(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn a_step_is_read_back_and_offers_what_else_it_could_be() {
    let (book, sheet) = book();
    let on = |asked: &str| told(&book, sift::on(&book, book.sheet(&sheet).unwrap()), asked);
    let read = |asked: &str| {
        let told = on(asked);
        let step = told.get("steps").and_then(Value::as_array).unwrap()[0].clone();
        (step.get("said").and_then(Value::as_str).unwrap().to_owned(), step)
    };
    let (said, step) = read(r#"{"kind":["line","text"]}"#);
    assert_eq!(said, "Lines or Texts");
    let offer = step.get("offer").unwrap();
    assert_eq!(offer.get("choices").and_then(Value::as_array).unwrap().len(), 5, "all kinds, those it keeps too");
    let is: Vec<_> = step.get("is").unwrap().as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(is, ["line", "text"]);
    assert_eq!(read(r#"{"kind":{"not":"line"}}"#).0, "Not Lines");
    assert_eq!(read(r#"{"length":{"from":500,"to":"2 m"}}"#).0, "Length 500 to 2000 mm");
    assert_eq!(read(r#"{"weight":{"to":0.35}}"#).0, "Size up to 0.35 mm");
    let short = json::to_string(
        &Sifted::of(&book, sift::on(&book, book.sheet(&sheet).unwrap()), &steps(r#"{"kind":"line"}"#)).short(),
    );
    assert!(!short.contains("\"offer\":"), "a program asks again: {short}");
}

#[test]
fn what_is_like_one_thing_is_found_by_all_it_says_but_its_size() {
    let (book, sheet) = book();
    let things = sift::on(&book, book.sheet(&sheet).unwrap());
    let asked = |text: &str| json::from_str::<Asked>(text).unwrap().of(&book, &things);
    let names = |steps: &Kept| steps.0.iter().map(|(by, _)| by.clone()).collect::<Vec<_>>().join(" ");
    let like = asked(r#"{"as":"a"}"#).unwrap();
    assert_eq!(names(&like), "kind layer colour dash weight");
    let left = sift::left(&book, things.clone(), &like);
    assert!(left.iter().any(|t| matches!(t, Thing::Item(i) if i.meta.id == "a")), "itself at least");
    // A step of its own takes the place of what the thing says, one more comes after.
    let other = asked(r#"{"as":"a","layer":{"not":"walls"},"length":{"from":1}}"#).unwrap();
    assert_eq!(names(&other), "kind layer colour dash weight length");
    assert!(sift::left(&book, things.clone(), &other).is_empty());
    assert!(asked(r#"{"as":"nobody"}"#).unwrap_err().contains("nobody"));
}
