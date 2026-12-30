//! What is known of a part (G2, V156): said once for all of its places, and by a place only where it differs. One question
//! finds parts by any of it.

use crate::common::p;
use crate::parts::{add, frame, iid, line, pid, scene, st};
use ludwig_book::about::{About, Props, Role, Said};
use ludwig_book::edit::{Edit, EditError, History, commit};
use ludwig_book::facts::{Fact, Question};
use ludwig_book::json;
use ludwig_book::layer::{LayerDef, LayerId, Own};
use ludwig_book::model::{Book, Definition, PlaceId};
use ludwig_material::catalogue::Material;

const LAYER: &str = "layer-1";

fn text(s: &str) -> Said {
    Said::Text(s.into())
}

/// Six columns of concrete in one record, the third of them of steel, with a number of its own; and a door on the layer
/// of its outline.
pub fn columns() -> Book {
    let (mut book, mut h) = scene();
    let props = Props(vec![("Fire rating".into(), text("R 90"))]);
    let about =
        About { role: Some(Role::Column), material: Some(Material::Concrete.into()), props, ..About::default() };
    let mut def = Definition { name: "Column".into(), about, ..frame() };
    let props = Props(vec![("Fire rating".into(), text("R 30")), ("Bolted".into(), Said::Yes(true))]);
    let own = About { number: Some("C3".into()), material: Some(Material::Metal.into()), props, ..About::default() };
    *def.places.about(PlaceId(2)).unwrap() = own;
    let layer = LayerId(LAYER.into());
    let door = Definition {
        name: "Door".into(),
        outline: iid("leaf"),
        holes: vec![],
        places: frame().places.first().map(|s| s.frame).into_iter().collect(),
        about: About { role: Some(Role::Door), ..About::default() },
        ..frame()
    };
    let edits = vec![
        Edit::AddLayer { id: layer.clone(), def: LayerDef::new("Doors".into()) },
        add("leaf", line(&[p(0.0, 0.0), p(5.0, 0.0), p(5.0, 5.0), p(0.0, 0.0)])),
        Edit::Lay { sheet: def.of.clone(), id: iid("leaf"), layer: Some(layer), own: Own::default() },
        Edit::AddPart { id: pid("columns"), def },
        Edit::AddPart { id: pid("door"), def: door },
    ];
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    book
}

/// The parts and places a question finds, asked as a program asks it.
fn found(book: &Book, question: &str) -> Vec<(String, Vec<u32>)> {
    let question: Question = json::from_str(question).unwrap();
    assert_eq!(json::from_str::<Question>(&json::to_string(&question)).unwrap(), question);
    let of = |(id, places): (_, Vec<PlaceId>)| {
        let ludwig_book::model::PartId(id) = id;
        (id, places.into_iter().map(|p| p.0).collect())
    };
    book.asked(&question).into_iter().map(of).collect()
}

#[test]
fn a_place_says_only_what_differs_and_the_rest_is_its_parts() {
    let book = columns();
    let part = book.part(&pid("columns")).unwrap();
    let say = |fact: Fact, place: u32| fact.of(&book, part, part.def.places.find(PlaceId(place)));
    let rating = || Fact::Prop("Fire rating".into());
    for (fact, usual, third) in [
        (Fact::Name, Some(text("Column")), Some(text("Column"))),
        (Fact::Number, None, Some(text("C3"))),
        (Fact::Role, Some(text("column")), Some(text("column"))),
        (Fact::Material, Some(text("LW-CONCRETE")), Some(text("LW-METAL"))),
        (Fact::Layer, None, None),
        (rating(), Some(text("R 90")), Some(text("R 30"))),
        (Fact::Prop("Bolted".into()), None, Some(Said::Yes(true))),
    ] {
        assert_eq!((say(fact.clone(), 0), say(fact.clone(), 2)), (usual, third), "{fact:?}");
    }
    // Kept in the file, beside the plane of that place alone.
    let written = book.to_json();
    assert_eq!(Book::from_json(&written).unwrap(), book);
    let own = r#""number":"C3","material":"LW-METAL","props":{"Fire rating":"R 30","Bolted":true}}"#;
    assert_eq!(written.matches(own).count(), 1, "{written}");
}

#[test]
fn one_question_finds_parts_by_any_of_it() {
    let book = columns();
    let all = |places: &[u32]| vec![("columns".to_owned(), places.to_vec())];
    let door = vec![("door".to_owned(), vec![0])];
    for (question, answer) in [
        (r#"{"role":"column","material":"LW-CONCRETE"}"#, all(&[0, 1, 3, 4, 5])),
        (r#"{"material":"LW-METAL"}"#, all(&[2])),
        (r#"{"number":"C3","props":{"Bolted":true}}"#, all(&[2])),
        (r#"{"role":"column","props":{"Bolted":null}}"#, all(&[0, 1, 3, 4, 5])),
        // On the layer its outline lies on, by its name and by its id.
        (r#"{"layer":"Doors"}"#, door.clone()),
        (r#"{"layer":"layer-1"}"#, door.clone()),
        // What a check asks: the doors that say no fire rating.
        (r#"{"role":"door","props":{"Fire rating":null}}"#, door),
        (r#"{"role":"window"}"#, vec![]),
        (r#"{"props":{"Fire rating":"R 90"},"name":"Door"}"#, vec![]),
    ] {
        assert_eq!(found(&book, question), answer, "{question}");
    }
    assert_eq!(found(&book, "{}").len(), 2, "nothing asked, every part");
    let odd = json::from_str::<Question>(r#"{"materiel":"LW-METAL"}"#).unwrap_err().to_string();
    assert!(odd.contains("materiel"), "a word it does not know is no question for all: {odd}");
}

#[test]
fn what_is_known_changes_no_solid_and_what_cannot_be_is_refused() {
    let mut book = columns();
    let def = book.part(&pid("columns")).unwrap().def.clone();
    let mut other = def.clone();
    other.places.about(PlaceId(0)).unwrap().number = Some("C1".into());
    assert!(other != def && other.stands_as(&def));
    other.places.take(PlaceId(0));
    assert!(!other.stands_as(&def));

    let mut refuse = |change: &dyn Fn(&mut Definition)| {
        let mut odd = def.clone();
        change(&mut odd);
        commit(&mut book, &mut History::default(), vec![Edit::SetPart { id: pid("columns"), def: odd }], st(3))
            .unwrap_err()
    };
    let none = LayerId("none".into());
    assert_eq!(refuse(&|d| d.about.layer = Some(none.clone())), EditError::NoLayer(none.clone()));
    assert!(matches!(refuse(&|d| d.about.number = Some(" ".into())), EditError::Invalid(_)));
    let blank =
        |d: &mut Definition| d.places.about(PlaceId(1)).unwrap().props = Props(vec![("".into(), Said::Yes(true))]);
    assert!(matches!(refuse(&blank), EditError::Invalid(_)));
}

#[test]
fn an_indexed_figure_resolves_layers_like_the_book() {
    let mut book = columns();
    let mut h = History::default();
    let own = LayerId("override".into());
    let mut columns = book.part(&pid("columns")).unwrap().def.clone();
    columns.lay(Some(PlaceId(2)), Some(&own));
    let edits = vec![
        Edit::AddLayer { id: own.clone(), def: LayerDef { hidden: true, ..LayerDef::new("Out".into()) } },
        Edit::SetPart { id: pid("columns"), def: columns },
    ];
    commit(&mut book, &mut h, edits, st(3)).unwrap();
    let check = |book: &Book| {
        let plan = book.figure_items(&book.part(&pid("door")).unwrap().def.of).unwrap();
        let other = book.figure_items(&ludwig_book::model::SheetId("page".into())).unwrap();
        assert!(plan.get(&iid("leaf")).is_some());
        assert!(other.get(&iid("leaf")).is_none());
        for part in &book.parts {
            for place in part.def.places.iter() {
                let expected = part.on_layer(book, place);
                assert_eq!(plan.layer_of(part, place), expected);
                assert_eq!(other.layer_of(part, place), expected);
            }
        }
    };
    check(&book);
    commit(&mut book, &mut h, vec![Edit::DeleteLayer { id: own }], st(4)).unwrap();
    check(&book);
}
