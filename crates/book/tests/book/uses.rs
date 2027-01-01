//! What a run of a recipe made (3.16, V489): a record beside the recipe. What a run writes into it: `drafting/tests/drafting/uses.rs`.

use crate::recipes::{COLUMN, Kept, def, id, runs};
use ludwig_book::edit::{Edit, History, Stamp, merge, undo};
use ludwig_book::family::Values;
use ludwig_book::model::{Book, SheetId};
use ludwig_book::recipe::{Recipe, RecipeDef};
use ludwig_book::used::{UseDef, UseId};
use ludwig_book::{Point2, json};

fn run(recipe: &str, values: &[(&str, f64)]) -> UseDef {
    UseDef {
        recipe: id(recipe),
        values: Values(values.iter().map(|(name, v)| ((*name).to_owned(), *v)).collect()),
        on: SheetId("plan".into()),
        at: Point2::new(4000.0, 0.0),
        degrees: 0.0,
        rise: 0.0,
        made: vec!["line".into(), "post".into()],
    }
}

fn add(name: &str, def: UseDef) -> Edit {
    Edit::AddUse { id: UseId(name.into()), def }
}

/// Of each run that is there, its id.
fn live(book: &Book) -> Vec<String> {
    book.live_uses().map(|(used, _)| used.id().0).collect()
}

#[test]
fn a_run_is_remembered_changed_let_go_of_and_each_is_undone() {
    let mut kept = Kept::new([def(COLUMN)]);
    kept.edit(add("one", run("Column", &[]))).unwrap();
    let wide = run("Column", &[("width", 400.0)]);
    kept.edit(Edit::SetUse { id: UseId("one".into()), def: wide.clone() }).unwrap();
    assert_eq!(kept.book.live_uses().next().unwrap().0.def, wide);
    kept.edit(Edit::DeleteUse { id: UseId("one".into()) }).unwrap();
    assert_eq!(live(&kept.book), [""; 0]);
    for (there, values) in [(1, 1), (1, 0), (0, 0)] {
        assert!(undo(&mut kept.book, &mut kept.history, Stamp { nonce: 1, at_ms: 99 }));
        let now: Vec<usize> = kept.book.live_uses().map(|(used, _)| used.def.values.0.len()).collect();
        assert_eq!(now, vec![values; there]);
    }
}

#[test]
fn a_run_of_no_recipe_or_at_no_place_is_not_remembered() {
    let mut kept = Kept::new([def(COLUMN)]);
    assert_eq!(kept.why(add("one", run("Bay", &[]))), "no recipe `bay`");
    let why = "the place and the values of a run are numbers";
    assert_eq!(kept.why(add("one", UseDef { rise: f64::NAN, ..run("Column", &[]) })), why);
    assert_eq!(kept.why(add("one", run("Column", &[("width", f64::INFINITY)]))), why);
    assert_eq!(kept.why(Edit::DeleteUse { id: UseId("one".into()) }), "no run `one` of a recipe");
    // With its recipe it goes, and comes again.
    kept.edit(add("one", run("Column", &[]))).unwrap();
    kept.edit(Edit::DeleteRecipe { id: id("Column") }).unwrap();
    assert_eq!(live(&kept.book), [""; 0]);
    assert!(undo(&mut kept.book, &mut kept.history, Stamp { nonce: 1, at_ms: 99 }));
    assert_eq!(live(&kept.book), ["one"]);
}

#[test]
fn the_file_holds_the_runs_and_one_without_them_is_written_back_unchanged() {
    let mut kept = Kept::new([def(COLUMN)]);
    let without = kept.book.to_json();
    assert!(!without.contains("uses"));
    assert_eq!(Book::from_json(&without).unwrap().to_json(), without);
    let turned = UseDef { degrees: 90.0, rise: 3000.0, ..run("Column", &[("width", 400.0)]) };
    kept.edit(add("one", run("Column", &[]))).unwrap();
    kept.edit(add("two", turned)).unwrap();
    let text = kept.book.to_json();
    let again = Book::from_json(&text).unwrap();
    assert_eq!((again.to_json(), &again.uses), (text, &kept.book.uses));
    let plain = json::to_string(&again.uses[0].def);
    assert_eq!(plain, r#"{"recipe":"column","on":"plan","at":[4000.0,0.0],"made":["line","post"]}"#);
}

#[test]
fn two_copies_of_a_project_come_together_with_the_runs_of_both() {
    let mut a = Kept::new([def(COLUMN)]);
    let mut b = Kept { book: a.book.clone(), history: History::default(), at: 10 };
    a.edit(add("one", run("Column", &[]))).unwrap();
    b.edit(add("two", run("Column", &[]))).unwrap();
    assert_eq!((merge(&mut a.book, &b.book), merge(&mut b.book, &a.book)), (1, 1));
    assert_eq!(a.book.to_json(), b.book.to_json());
    assert_eq!(live(&a.book).len(), 2);
}

/// A recipe that is kept anew lets go of the runs that would come out otherwise now, and of no others.
#[test]
fn only_the_runs_that_would_come_out_otherwise_are_let_go_of() {
    let facade = runs("Facade", &["Bay"]);
    let mut kept = Kept::new([def(COLUMN), runs("Bay", &["Column"]), facade, runs("Louvre", &[])]);
    for (name, run) in [
        ("drawn", run("Column", &[])),
        ("wide", run("Column", &[("width", 400.0)])),
        ("facade", run("Facade", &[])),
        ("louvre", run("Louvre", &[])),
    ] {
        kept.edit(add(name, run)).unwrap();
    }
    let column: &Recipe = kept.book.recipe(&id("Column")).unwrap();
    let gone = |def: &RecipeDef| -> Vec<String> { kept.book.let_go(column, def).into_iter().map(|u| u.0).collect() };
    let was = def(COLUMN);
    assert_eq!(gone(&RecipeDef { name: "Post".into(), text: "Another.".into(), ..was.clone() }), [""; 0]);
    // The width goes otherwise: as drawn it is the same. What runs it may run it at any width.
    let mut other = was.clone();
    other.varies[0].goes.pop();
    assert_eq!(gone(&other), ["wide", "facade"]);
    let none = ["drawn", "wide", "facade"];
    assert_eq!(gone(&RecipeDef { base: Point2::new(1.0, 0.0), ..was.clone() }), none);
    assert_eq!(gone(&RecipeDef { steps: was.steps[..2].to_vec(), varies: Vec::new(), ..was }), none);
}
