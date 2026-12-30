//! The card of a part (G2, V156): what a person reads and sets beside a part that is picked, told whole by the book.

use crate::parts::{frame, pid, scene, st};
use ludwig_book::about::{About, Props, Role, Said};
use ludwig_book::card::Card;
use ludwig_book::edit::{Edit, commit};
use ludwig_book::json::{self, Value};
use ludwig_book::layer::{LayerDef, LayerId};
use ludwig_book::level::{LevelDef, LevelId};
use ludwig_book::model::{Book, Definition, PlaceId};
use ludwig_material::catalogue::Material;

fn book() -> Book {
    let (mut book, mut h) = scene();
    let props = Props(vec![("Fire rating".into(), Said::typed("30 min").unwrap())]);
    let about =
        About { role: Some(Role::Column), material: Some(Material::Concrete.into()), props, ..About::default() };
    let mut def = Definition { name: "Column".into(), about, ..frame() };
    let own = def.places.about(PlaceId(2)).unwrap();
    own.number = Some("C3".into());
    own.props = Props(vec![("Bolted".into(), Said::Yes(true))]);
    let edits = vec![
        Edit::AddLayer { id: LayerId("l".into()), def: LayerDef::new("Structure".into()) },
        Edit::AddLevel { id: LevelId("g".into()), def: LevelDef { name: "Ground".into(), height: 0.0 } },
        Edit::AddPart { id: pid("columns"), def },
    ];
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    book
}

/// Each row as `label: what is said here (what holds else)`.
fn read(card: &Value) -> Vec<String> {
    let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).unwrap_or("").to_owned();
    let rows = card.get("rows").and_then(Value::as_array).unwrap();
    rows.iter().map(|r| format!("{}: {} ({})", text(r, "label"), text(r, "said"), text(r, "usual"))).collect()
}

fn card(book: &Book, place: Option<u32>) -> Value {
    let card = Card::of(book, &pid("columns"), place.map(PlaceId)).unwrap();
    json::parse(&json::to_string(&card)).unwrap()
}

#[test]
fn a_card_says_all_of_a_part_and_what_one_place_says_itself() {
    let book = book();
    let all = card(&book, None);
    assert_eq!(all.get("name").and_then(Value::as_str), Some("Column"));
    let common = [
        "Number:  ()",
        "Is a: column ()",
        "Material: LW-CONCRETE ()",
        "Layer:  ()",
        "Level:  (Ground)",
        "Colour: medium ()",
        "Goes along:  ()",
        "Fire rating: 30 min ()",
    ];
    assert_eq!(read(&all), common);
    let one = [
        "Number: C3 ()",
        "Is a:  (Column)",
        "Material:  (Concrete, unreinforced)",
        "Layer:  ()",
        "Level:  (Ground)",
        "Colour: medium ()",
        "Goes along:  ()",
        "Fire rating:  (30 min)",
        "Bolted: yes ()",
    ];
    assert_eq!(read(&card(&book, Some(2))), one);
    assert!(
        Card::of(&book, &pid("gone"), None).is_none() && Card::of(&book, &pid("columns"), Some(PlaceId(9))).is_none()
    );
}

#[test]
fn a_choice_says_what_holds_when_none_is_made() {
    let book = book();
    let choices = |place, row: usize| -> Vec<(String, String)> {
        let card = card(&book, place);
        let row = &card.get("rows").and_then(Value::as_array).unwrap()[row];
        let word = |v: &Value| v.as_str().unwrap().to_owned();
        let pair = |c: &Value| c.as_array().map(|c| (word(&c[0]), word(&c[1]))).unwrap();
        row.get("choices").and_then(Value::as_array).unwrap().iter().map(pair).collect()
    };
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    let kinds = choices(None, 1);
    assert_eq!((kinds.len(), &kinds[0], &kinds[4]), (13, &pair("", "Not said"), &pair("column", "Column")));
    assert_eq!(choices(Some(2), 1)[0], pair("", "As its part: Column"));
    assert!(choices(None, 2).contains(&pair("LW-CONCRETE", "Concrete, unreinforced")));
    assert_eq!(choices(None, 3), [pair("", "As drawn"), pair("Structure", "Structure")]);
    assert_eq!(choices(None, 4), [pair("", "By its foot: Ground"), pair("Ground", "Ground")]);
}

/// Whether it goes along with its line and floor is asked where there is a grid or a level, and what holds is said (V236).
#[test]
fn a_part_says_whether_it_goes_along() {
    let mut book = book();
    let read = |book: &Book, place: Option<u32>| -> Vec<String> {
        let all = card(book, place);
        let rows = all.get("rows").and_then(Value::as_array).unwrap();
        let row = rows.iter().find(|r| r.get("field").and_then(Value::as_str) == Some("loose")).unwrap();
        let choices = row.get("choices").and_then(Value::as_array).unwrap().iter();
        choices.map(|c| c.as_array().unwrap()[1].as_str().unwrap().to_owned()).collect()
    };
    assert_eq!(read(&book, None), ["With its line and floor", "No: let loose"]);
    let about = |book: &mut Book, with: &dyn Fn(&mut About)| {
        with(&mut book.parts.iter_mut().find(|p| p.meta.id == "columns").unwrap().def.about);
    };
    about(&mut book, &|a| a.loose = Some(true));
    assert_eq!(Book::from_json(&book.to_json()).unwrap(), book, "it is kept");
    assert_eq!(read(&book, Some(2)), ["As its part: stays", "No: let loose", "With its line and floor"]);
    about(&mut book, &|a| (a.loose, a.role) = (None, None));
    assert_eq!(read(&book, None)[0], "No: it is not said what it is");
}
