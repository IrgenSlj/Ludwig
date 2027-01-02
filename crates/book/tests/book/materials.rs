//! The materials of a project (4.6): each by a name of its own and of one kind, given to parts and to single places of them.

use crate::facts::columns;
use crate::parts::{pid, st};
use ludwig_book::card::Card;
use ludwig_book::dress::{Dress, Style, Tone};
use ludwig_book::edit::{Edit, EditError, History, commit, merge, undo};
use ludwig_book::facts::{Fact, Question};
use ludwig_book::json;
use ludwig_book::list;
use ludwig_book::matter::{MadeOf, MatterDef, MatterId};
use ludwig_book::model::{Book, Definition, PlaceId};
use ludwig_book::pen::Colour;
use ludwig_book::types::{Size, TypeDef, TypeId};
use ludwig_material::catalogue::Material;
use ludwig_material::look::{Look, known_as};
use std::collections::BTreeSet;

fn mid(id: &str) -> MatterId {
    MatterId(id.into())
}

fn library(name: &str) -> MatterDef {
    known_as(name).unwrap().into()
}

fn def(book: &Book, part: &str) -> Definition {
    book.part(&pid(part)).unwrap().def.clone()
}

/// The six columns are of oak, but the third, which is of steel, and the sixth, which is of a glass of its own.
fn oak() -> (Book, History) {
    let (mut book, mut history) = (columns(), History::default());
    let mut columns = def(&book, "columns");
    columns.about.material = Some(MadeOf::Own(mid("m1")));
    columns.places.about(PlaceId(5)).unwrap().material = Some(MadeOf::Own(mid("m2")));
    let edits = vec![
        Edit::AddMaterial { id: mid("m1"), def: library("Oak") },
        Edit::AddMaterial { id: mid("m2"), def: library("Tinted glass") },
        Edit::SetPart { id: pid("columns"), def: columns },
    ];
    commit(&mut book, &mut history, edits, st(3)).unwrap();
    (book, history)
}

fn tones(book: &Book, style: Style) -> Vec<Tone> {
    let dress = Dress { style, ..Dress::default() };
    dress.tones(book, book.part(&pid("columns")).unwrap(), &dress.key(book))
}

fn places(book: &Book, question: &str) -> Vec<u32> {
    let question: Question = json::from_str(question).unwrap();
    book.asked(&question).into_iter().flat_map(|(_, places)| places).map(|p| p.0).collect()
}

#[test]
fn a_material_is_kept_with_the_book_and_an_older_book_is_written_as_it_was() {
    let old = columns().to_json();
    assert!(!old.contains("materials"));
    assert_eq!(Book::from_json(&old).unwrap().to_json(), old);
    let (book, _) = oak();
    let file = book.to_json();
    assert!(file.contains(r##""name":"Oak","kind":"LW-TIMBER","colour":"#c9a578","gloss":0.2}"##), "{file}");
    assert!(file.contains(r#""material":"m1""#) && file.contains(r#""material":"LW-METAL""#));
    let again = Book::from_json(&file).unwrap();
    assert_eq!((again.to_json(), &again), (file.clone(), &book));
    for (was, now) in [
        (r#""material":"m1""#, r#""material":"m9""#),
        (r#""material":"LW-METAL""#, r#""material":"LW-JELLY""#),
        (r#""gloss":0.2"#, r#""gloss":2.0"#),
        (r#""id":"m2""#, r#""id":"m1""#),
    ] {
        assert!(file.contains(was) && Book::from_json(&file.replace(was, now)).is_err(), "{now}");
    }
}

#[test]
fn a_changed_material_changes_all_that_is_of_it_as_one_step() {
    let (mut book, mut history) = oak();
    let was = book.clone();
    let steel = tones(&book, Style::Model)[2];
    let dark = MatterDef { look: Look { colour: 0x50_3020, ..library("Oak").look }, ..library("Oak") };
    commit(&mut book, &mut history, vec![Edit::SetMaterial { id: mid("m1"), def: dark }], st(4)).unwrap();
    let now = tones(&book, Style::Model);
    assert_eq!(now.iter().filter(|t| t.colour == Colour(0x50_3020)).count(), 4);
    assert_eq!(now[2], steel);
    assert!(undo(&mut book, &mut history, st(5)));
    assert_eq!(tones(&book, Style::Model), tones(&was, Style::Model));
}

/// A part, a place of it that differs and a type for the next part: each that said the old one says the new one, and no other.
#[test]
fn one_is_put_for_another_wherever_that_is_said() {
    let (mut book, mut history) = oak();
    let id = TypeId("t1".into());
    let wall = |of: &str| TypeDef {
        name: "Wall".into(),
        size: Size::Wall { thickness: 200., height: 2600. },
        layer: None,
        material: Some(MadeOf::Own(mid(of))),
    };
    commit(&mut book, &mut history, vec![Edit::AddType { id: id.clone(), def: wall("m1") }], st(4)).unwrap();
    let [oak, glass] = ["m1", "m2"].map(|m| MadeOf::Own(mid(m)));
    let of_parts = |edits: &[Edit]| edits.iter().filter(|e| matches!(e, Edit::SetPart { .. })).count();

    let steel = book.put_for(&Material::Metal.into(), &glass);
    assert_eq!((steel.len(), of_parts(&steel)), (1, 1), "a kind is said by the third place alone");
    let edits = book.put_for(&oak, &glass);
    assert_eq!((edits.len(), of_parts(&edits)), (2, 1));
    commit(&mut book, &mut history, edits, st(5)).unwrap();
    assert!(!book.uses(&mid("m1")));
    assert_eq!(book.part_type(&id).unwrap().def, wall("m2"));
    assert_eq!(places(&book, r#"{"material":"m2"}"#), [0, 1, 3, 4, 5]);
    assert_eq!(places(&book, r#"{"material":"LW-METAL"}"#), [2]);
    assert!(book.put_for(&oak, &glass).is_empty());
}

/// V375: a material's colour shows on paper as soon as a part has one. A colour of the part's own is paint over it.
#[test]
fn paper_shows_what_a_part_is_of_and_the_other_looks_do_not() {
    let (mut book, mut history) = oak();
    let paper = tones(&book, Style::Model);
    assert_eq!(paper[0], Tone { colour: Colour(0xc9_a578), cover: 1.0, hides: true, gloss: 0.2, metal: false });
    assert_eq!(paper[2].colour, Colour(Material::Metal.look().colour));
    assert_eq!(
        paper[5],
        Tone { colour: Colour(0x6f_8078), cover: (1.0 - 0.55) as f32, hides: false, gloss: 0.9, metal: false }
    );
    assert!(tones(&book, Style::White)[..5].iter().all(|t| t.colour == Colour(0xff_ffff)));
    let mut painted = def(&book, "columns");
    painted.about.colour = Some(Colour(0x1e_1e1e));
    commit(&mut book, &mut history, vec![Edit::SetPart { id: pid("columns"), def: painted }], st(4)).unwrap();
    assert!(tones(&book, Style::Model).iter().all(|t| t.colour == Colour(0x1e_1e1e)));
    assert!(!tones(&book, Style::Model)[5].hides, "painted glass is seen through all the same");
}

#[test]
fn a_question_finds_a_material_by_its_name_its_id_and_its_kind() {
    let (mut book, mut history) = oak();
    for wanted in ["Oak", "m1", "LW-TIMBER"] {
        assert_eq!(places(&book, &format!(r#"{{"material":"{wanted}"}}"#)), [0, 1, 3, 4], "{wanted}");
    }
    assert_eq!(places(&book, r#"{"material":"LW-METAL"}"#), [2]);
    // Kept on a list, it still finds them under another name.
    let kept = json::from_str::<Question>(r#"{"material":"oak"}"#).unwrap().kept(&book);
    let beech = MatterDef { name: "Beech".into(), ..library("Oak") };
    commit(&mut book, &mut history, vec![Edit::SetMaterial { id: mid("m1"), def: beech }], st(4)).unwrap();
    assert_eq!(book.asked(&kept).len(), 1);
    assert_eq!(kept.read(&book), "Beech");
}

/// The lists of quantities go by name: what is of oak is a row, and what is of steel another.
#[test]
fn the_lists_go_by_the_name_of_a_material() {
    let (book, _) = oak();
    let rows = list::rows(&book, &Question::default());
    let at = rows[0].iter().position(|c| c == "Material").unwrap();
    let said: BTreeSet<&str> = rows[1..].iter().map(|row| &*row[at]).filter(|s| *s != "–").collect();
    assert!(said.into_iter().eq(["Oak", "Steel and metals", "Tinted glass"]));
    let kinds: Vec<String> = list::kinds(&book).iter().map(|q| q.read(&book)).collect();
    assert!(kinds.contains(&"Oak".to_owned()) && kinds.contains(&"Tinted glass".to_owned()), "{kinds:?}");
}

#[test]
fn the_card_offers_the_projects_own_first_then_the_library_then_the_kinds() {
    let (book, _) = oak();
    let card = json::to_string(&Card::of(&book, &pid("columns"), None).unwrap());
    let at = |name: &str| card.find(&format!("\"{name}\"")).unwrap_or_else(|| panic!("{name} in {card}"));
    assert!(at("Tinted glass") < at("Painted steel") && at("Painted steel") < at("LW-MASONRY"));
    assert_eq!(card.matches(r#""Tinted glass""#).count(), card.matches(r#""Pine""#).count(), "offered once");
}

#[test]
fn what_cannot_be_is_refused_and_a_material_in_use_stays() {
    let (mut book, mut history) = oak();
    let was = book.clone();
    let oak = || library("Oak");
    let look = |look: Look| MatterDef { name: "New".into(), look, ..oak() };
    let mut lost = def(&book, "door");
    lost.about.material = Some(MadeOf::Own(mid("m9")));
    let add = |def| Edit::AddMaterial { id: mid("m3"), def };
    for edit in [
        add(MatterDef { name: "OAK".into(), ..oak() }),
        add(MatterDef { name: " ".into(), ..oak() }),
        add(MatterDef { name: "LW-OAK".into(), ..oak() }),
        add(look(Look { gloss: f64::NAN, ..oak().look })),
        add(look(Look { clear: 1.0, ..oak().look })),
        Edit::AddMaterial { id: mid("m1"), def: look(oak().look) },
        Edit::SetMaterial { id: mid("m2"), def: oak() },
        Edit::SetMaterial { id: mid("m9"), def: oak() },
        Edit::DeleteMaterial { id: mid("m1") },
        Edit::DeleteMaterial { id: mid("m2") },
        Edit::SetPart { id: pid("door"), def: lost },
    ] {
        let said = format!("{edit:?}");
        assert!(commit(&mut book, &mut history, vec![edit], st(4)).is_err(), "{said}");
        assert_eq!(book, was, "{said}");
    }
    assert_eq!(EditError::NoMaterial(mid("m9")).to_string(), "no material `m9`");
    // Given up by the last part of it, it can go, and its name is free.
    let mut plain = def(&book, "columns");
    plain.about.material = None;
    let edits = vec![Edit::SetPart { id: pid("columns"), def: plain }, Edit::DeleteMaterial { id: mid("m1") }];
    commit(&mut book, &mut history, edits, st(5)).unwrap();
    commit(&mut book, &mut history, vec![add(oak())], st(6)).unwrap();
    assert_eq!(book.live_materials().count(), 2);
}

/// One copy removes a material while the other gives a part of it: the part keeps its look.
#[test]
fn a_material_that_another_copy_removed_is_still_seen_where_it_was_given() {
    let (mut ours, mut history) = (columns(), History::default());
    commit(&mut ours, &mut history, vec![Edit::AddMaterial { id: mid("m1"), def: library("Oak") }], st(3)).unwrap();
    let mut theirs = ours.clone();
    commit(&mut ours, &mut history, vec![Edit::DeleteMaterial { id: mid("m1") }], st(4)).unwrap();
    let mut given = def(&theirs, "columns");
    given.about.material = Some(MadeOf::Own(mid("m1")));
    let give = Edit::SetPart { id: pid("columns"), def: given };
    commit(&mut theirs, &mut History::default(), vec![give], st(5)).unwrap();
    let mut other = theirs.clone();
    merge(&mut other, &ours);
    merge(&mut ours, &theirs);
    assert_eq!(ours, other);
    assert_eq!(tones(&ours, Style::Model)[0].colour, Colour(0xc9_a578));
    assert_eq!(Fact::Material.of(&ours, ours.part(&pid("columns")).unwrap(), None).unwrap().shown(), "Oak");
    assert_eq!(Book::from_json(&ours.to_json()).unwrap(), ours);
}
