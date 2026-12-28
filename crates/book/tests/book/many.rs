//! Many items in one edit (D2c): a batch finds its items by a table once it is long, and gives the same book as the
//! same edits one at a time, which walk the sheet; nor does its time grow with the square of its length.

use crate::common::p;
use crate::dxf::{path, sid};
use ludwig_book::edit::{Edit, EditError, History, Stamp, commit, redo, undo};
use ludwig_book::model::{Anchor, Book, ItemId, Pen, Place, SheetKind};
use ludwig_book::{Point2, Vec2};
use ludwig_plane::path::Span;
use proptest::prelude::*;

const STAMP: Stamp = Stamp { nonce: 7, at_ms: 7 };

fn blank() -> Book {
    let mut book = Book::new("Many");
    let sheet =
        |id: &str| Edit::AddSheet { id: sid(id), name: id.into(), kind: SheetKind::Paper, anchor: Anchor::PAGE };
    commit(&mut book, &mut History::default(), vec![sheet("a"), sheet("b")], STAMP).unwrap();
    book
}

fn id(n: usize) -> ItemId {
    ItemId(format!("in-{n}"))
}

fn add(sheet: &str, n: usize) -> Edit {
    let body = path(p(n as f64, 0.0), &[Span::Line { to: Point2::new(n as f64, 5.0) }]);
    Edit::Add { sheet: sid(sheet), id: id(n), pen: Pen::default(), layer: None, body }
}

fn place(sheet: &str, n: usize) -> Edit {
    Edit::Place { sheet: sid(sheet), id: id(n), place: Place::translate(Vec2::new(0.0, n as f64)) }
}

/// Each edit in a batch of its own; those refused leave the book as it was.
fn one_by_one(book: &mut Book, edits: &[Edit]) -> Vec<Result<(), EditError>> {
    edits.iter().map(|e| commit(book, &mut History::default(), vec![e.clone()], STAMP)).collect()
}

/// An edit of an item among the first sixty, on one sheet or the other.
fn any_edit() -> impl Strategy<Value = Edit> {
    (0..10_u8, 0..60_usize, any::<bool>()).prop_map(|(kind, n, first)| {
        let sheet = if first { "a" } else { "b" };
        match kind {
            0..=5 => add(sheet, n),
            6 | 7 => place(sheet, n),
            8 => Edit::Raise { sheet: sid(sheet), id: id(n) },
            _ => Edit::Delete { sheet: sid(sheet), id: id(n) },
        }
    })
}

proptest! {
    #[test]
    fn a_batch_is_the_same_edits_one_at_a_time(edits in prop::collection::vec(any_edit(), 1..200)) {
        let mut slow = blank();
        let told = one_by_one(&mut slow, &edits);
        let taken: Vec<Edit> = edits.iter().zip(&told).filter(|(_, r)| r.is_ok()).map(|(e, _)| e.clone()).collect();
        let (mut fast, mut history) = (blank(), History::default());
        commit(&mut fast, &mut history, taken.clone(), STAMP).unwrap();
        prop_assert!(fast == slow, "the batch differs");
        let sorted = |b: &Book| b.sheets.iter().all(|s| s.items.is_sorted_by(|a, b| a.meta.order < b.meta.order));
        prop_assert!(sorted(&fast), "the items do not lie in paint order");

        // Undone, everything it made is deleted; redone, it lies as it did.
        prop_assert_eq!(undo(&mut fast, &mut history, STAMP), !taken.is_empty());
        prop_assert!(fast.sheets.iter().all(|s| s.live().next().is_none()));
        redo(&mut fast, &mut history, STAMP);
        for (a, b) in fast.sheets.iter().zip(&slow.sheets) {
            let lies = |s: &ludwig_book::model::Sheet| {
                s.items.iter().map(|i| (i.meta.id.clone(), i.meta.deleted, i.place, i.body.clone())).collect::<Vec<_>>()
            };
            prop_assert!(lies(a) == lies(b));
        }

        // With one refused edit at its end the whole batch is refused, and the book is untouched.
        if let Some((refused, why)) = edits.iter().zip(&told).rfind(|(_, r)| r.is_err()) {
            let mut before = blank();
            let (first, rest) = taken.split_at(taken.len() / 2);
            commit(&mut before, &mut History::default(), first.to_vec(), STAMP).unwrap();
            let (kept, mut book) = (before.clone(), before);
            let batch: Vec<Edit> = rest.iter().cloned().chain([refused.clone(), refused.clone(), refused.clone()]).collect();
            if commit(&mut book, &mut History::default(), batch, STAMP).is_err() {
                prop_assert!(book == kept, "a refused batch left something behind: {:?}", why);
            }
        }
    }
}

/// An item raised in the middle of a long batch moves every one above it, and each is still found.
#[test]
fn items_are_found_after_one_of_them_was_raised() {
    let made: Vec<Edit> = (0..40).map(|n| add("a", n)).collect();
    let mut batch: Vec<Edit> = (0..40).map(|n| place("a", n)).collect();
    batch.push(Edit::Raise { sheet: sid("a"), id: id(3) });
    batch.extend((0..40).map(|n| Edit::Place {
        sheet: sid("a"),
        id: id(n),
        place: Place::translate(Vec2::new(1.0, 1.0)),
    }));
    let (mut fast, mut slow) = (blank(), blank());
    commit(&mut fast, &mut History::default(), [made.clone(), batch.clone()].concat(), STAMP).unwrap();
    assert!(one_by_one(&mut slow, &[made, batch].concat()).iter().all(Result::is_ok));
    assert!(fast == slow);
    assert_eq!(fast.sheets[0].items.last().unwrap().meta.id, "in-3");
}

/// Twenty thousand items made, moved, undone and redone. Searching the sheet for each took 87 s in this build.
#[test]
fn a_long_batch_does_not_search_the_sheet_for_each_item() {
    let start = std::time::Instant::now();
    let (mut book, mut history) = (blank(), History::default());
    let edits: Vec<Edit> = (0..20_000).flat_map(|n| [add("a", n), place("a", n)]).collect();
    commit(&mut book, &mut history, edits, STAMP).unwrap();
    commit(&mut book, &mut history, (0..20_000).rev().map(|n| place("a", n)).collect(), STAMP).unwrap();
    assert!(undo(&mut book, &mut history, STAMP) && undo(&mut book, &mut history, STAMP));
    assert_eq!(book.sheets[0].live().count(), 0);
    assert!(redo(&mut book, &mut history, STAMP));
    assert_eq!(book.sheets[0].live().count(), 20_000);
    let mut again: Vec<Edit> = (20_000..40_000).flat_map(|n| [add("a", n), place("a", n)]).collect();
    again.push(add("a", 0));
    assert_eq!(commit(&mut book, &mut history, again, STAMP), Err(EditError::Exists("in-0".into())));
    assert_eq!(book.sheets[0].items.len(), 20_000);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}
