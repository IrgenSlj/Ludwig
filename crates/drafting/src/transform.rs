//! Items carried through a motion as a batch: moved, or copied under new names (docs/PLANE.md 3.3, D6).
//!
//! A drafted path's coordinates are rewritten through the motion, its place folded in first, so the file holds the
//! exact result and the place goes back to identity: a move adds the same vector to every point, so the path's ends
//! stay shared and level or plumb segments stay so. Any other item (a stroke, a note) moves by its place, as the
//! pad's own drag moves it; a mirror, which no place makes, carries drafted paths only.

use crate::refs::Fault;
use ludwig_book::edit::Edit;
use ludwig_book::layer::Ink;
use ludwig_book::model::{self, Body, Book, Item, ItemId, Place, Sheet};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{Path, Refused};
use ludwig_plane::place::Motion;

/// The edits that carry the named items of `sheet` through `motion`, or that lay copies of them carried so, each
/// named by `fresh`, and leave the originals. An item is carried once however often it is named, in the sheet's
/// order. Nothing is carried when an item is not live on the sheet or would be refused.
pub fn carry(
    book: &Book,
    sheet: &Sheet,
    items: &[ItemId],
    motion: &Motion,
    copy: bool,
    mut fresh: impl FnMut() -> ItemId,
    tol: Tol,
) -> Result<Vec<Edit>, Fault> {
    if items.is_empty() {
        return Err(Fault::TooFew);
    }
    if let Some(i) = items.iter().position(|n| sheet.live().all(|item| item.meta.id != n.0)) {
        return Err(Fault::Missing(i));
    }
    let named = |item: &Item| items.iter().position(|n| n.0 == item.meta.id);
    let on = sheet.id();
    let mut edits = Vec::new();
    for (item, i) in sheet.live().filter_map(|item| named(item).map(|i| (item, i))) {
        let placed = carried_item(item, motion, i, tol)?;
        let id = if copy { fresh() } else { ItemId(item.meta.id.clone()) };
        if copy {
            let Ink { pen, layer } = book.ink(item);
            edits.push(Edit::Add { sheet: on.clone(), id: id.clone(), pen, layer, body: placed.body });
            if !placed.place.is_identity() {
                edits.push(Edit::Place { sheet: on.clone(), id, place: placed.place });
            }
        } else {
            edits.push(match placed.body {
                Body::Path(p) => Edit::Reshape { sheet: on.clone(), id, path: p.path },
                _ => Edit::Place { sheet: on.clone(), id, place: placed.place },
            });
        }
    }
    Ok(edits)
}

/// One transformed item, also used to paint a preview with the committed pen and placement.
pub(crate) fn carried_item(item: &Item, motion: &Motion, index: usize, tol: Tol) -> Result<Item, Fault> {
    let mut placed = item.clone();
    if let Body::Path(p) = &item.body {
        let path = carried(&p.path, &item.place, motion, tol).map_err(|why| Fault::Carried(index, why))?;
        placed.body = Body::Path(model::Path::new(path, p.scale));
        placed.place = Place::IDENTITY;
    } else {
        let (a, b, t) = motion.as_similar().ok_or(Fault::Mirrored(index))?;
        placed.place = Place { a, b, t }.after(&item.place);
    }
    Ok(placed)
}

/// A path where its place puts it, then carried through the motion; a refused span is named.
fn carried(path: &Path, place: &Place, motion: &Motion, tol: Tol) -> Result<Path, Refused> {
    if place.is_identity() {
        return motion.path(path, tol);
    }
    // The book checks a place when it is set (finite, a scale above zero), so its motion is made.
    let fold = Motion::similar(place.a, place.b, place.t).map_err(|why| Refused { span: 0, why })?;
    motion.path(&fold.path(path, tol)?, tol)
}
