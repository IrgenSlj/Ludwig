//! What a batch changes beyond its edits, in the same undo step (M12, DECISIONS "A dimension is one body: points
//! with their constructions, followed in the writer"):
//!
//! - a dimension's point kept with its construction is located again when a path it names changed, or the
//!   construction is dropped when it no longer makes its point: its curve is gone, its path's span count changed
//!   (a trim or a fillet may have moved the span it names), or the dimension was moved alone;
//! - a measured number is measured again where its points, its place or its sheet's scale changed.

use super::change::check_body;
use super::{Change, Stamp, State, bump};
use crate::model::{Body, Book, Item, Sheet, SheetId};
use crate::refs::{CurveRef, Curves};
use ludwig_math::tol::Tol;

const TOL: Tol = Tol::RESOLUTION;

/// A path the batch changed, and whether it kept its span count.
struct Moved {
    sheet: SheetId,
    item: String,
    same_spans: bool,
}

/// The changes that follow from `done`, against the book as `done` left it.
pub(super) fn follow(book: &Book, done: &[Change], stamp: Stamp) -> Vec<Change> {
    // Each item at most once: those the batch changed, every item of a sheet whose scale it changed, and every
    // dimension with a construction on a sheet where a path changed.
    let mut touched: Vec<(SheetId, String)> = Vec::new();
    let mut touch = |sheet: &SheetId, id: &str| {
        if !touched.iter().any(|(s, i)| s == sheet && i == id) {
            touched.push((sheet.clone(), id.to_owned()));
        }
    };
    let mut moved: Vec<Moved> = Vec::new();
    for c in done {
        match (&c.before, &c.after) {
            (before, State::Item(sheet, item)) => {
                touch(sheet, &item.meta.id);
                let was = match before {
                    Some(State::Item(_, b)) => spans(b),
                    _ => None,
                };
                if was.is_some() || spans(item).is_some() {
                    let same_spans = item.meta.deleted || was == spans(item) || was.is_none();
                    moved.push(Moved { sheet: sheet.clone(), item: item.meta.id.clone(), same_spans });
                }
            }
            (Some(State::Head(was)), State::Head(head)) if was.anchor != head.anchor => {
                let sheet = SheetId(head.meta.id.clone());
                for item in book.sheet(&sheet).map(Sheet::live).into_iter().flatten() {
                    touch(&sheet, &item.meta.id);
                }
            }
            _ => {}
        }
    }
    for m in &moved {
        for item in book.sheet(&m.sheet).map(Sheet::live).into_iter().flatten() {
            if matches!(&item.body, Body::Dimension(d) if d.on.iter().any(Option::is_some)) {
                touch(&m.sheet, &item.meta.id);
            }
        }
    }

    let mut curves: Vec<(SheetId, Curves)> = Vec::new();
    let mut out = Vec::new();
    for (sheet_id, id) in touched {
        let Some(sheet) = book.sheet(&sheet_id) else { continue };
        let Some(item) = sheet.items.iter().find(|i| i.meta.id == id && !i.meta.deleted) else { continue };
        let Body::Dimension(d) = &item.body else { continue };
        // The sheet's curves are read once, and only for a dimension that keeps a construction.
        let here = d.on.iter().any(Option::is_some).then(|| {
            curves.iter().position(|(s, _)| *s == sheet_id).unwrap_or_else(|| {
                curves.push((sheet_id.clone(), Curves::of(sheet, TOL)));
                curves.len() - 1
            })
        });
        let moved: Vec<&Moved> = moved.iter().filter(|m| m.sheet == sheet_id).collect();
        let none = Curves::default();
        let on = here.map_or(&none, |i| &curves[i].1);
        if let Some(mut after) = followed(sheet, item, on, &moved) {
            bump(&mut after.meta, stamp);
            out.push(Change {
                before: Some(State::Item(sheet_id.clone(), item.clone())),
                after: State::Item(sheet_id, after),
            });
        }
    }
    out
}

/// A path item's span count, as [`Curves`] names its spans; `None` for any other body.
fn spans(item: &Item) -> Option<usize> {
    let Body::Path(p) = &item.body else { return None };
    Some(if p.path.circle().is_some() { 1 } else { p.path.curves().len() })
}

/// The dimension `item` with its points followed and its number measured again, if that changes it.
fn followed(sheet: &Sheet, item: &Item, curves: &Curves, moved: &[&Moved]) -> Option<Item> {
    let Body::Dimension(d) = &item.body else { return None };
    let mut next = d.clone();
    for (i, slot) in next.on.iter_mut().enumerate() {
        let Some(on) = slot else { continue };
        let names: Vec<CurveRef> = on.curves().into_iter().cloned().collect();
        let changed =
            |same: bool| names.iter().any(|r| moved.iter().any(|m| m.item == r.item.0 && m.same_spans == same));
        if changed(false) {
            *slot = None;
            continue;
        }
        let point = match i {
            0 => &mut next.a,
            1 => &mut next.b,
            _ => match next.c.as_mut() {
                Some(c) => c,
                None => continue,
            },
        };
        match curves.locate(on, TOL).and_then(|p| item.place.unapply(p)) {
            Some(p) if changed(true) => *point = p,
            Some(p) if (*point - p).length() <= TOL.mm() => {}
            _ => *slot = None,
        }
    }
    if check_body(&Body::Dimension(next.clone()), item.size).is_err() {
        // Followed onto each other or off to nowhere: it stays where it was, let go of its curves.
        next = d.clone();
        *next.on = [None, None, None];
    }
    if let Some(text) = next.placed(&item.place).measured(&sheet.head.anchor) {
        next.text = text;
    }
    (next != *d).then(|| Item { body: Body::Dimension(next), ..item.clone() })
}
