//! Items carried through a motion as a batch: moved, or copied under new names (decision D6).
//!
//! A drafted path's coordinates are rewritten through the motion, its place folded in first, so the file holds the
//! exact result and the place goes back to identity: a move adds the same vector to every point, so the path's ends
//! stay shared and level or plumb segments stay so. Any other item (a stroke, a note) moves by its place, as the
//! pad's own drag moves it. A mirror, which no place makes, carries drafted paths, copies of a block and what a hand drew, both of
//! which it turns over, and construction lines, which it only turns.

use crate::refs::Fault;
use ludwig_book::edit::Edit;
use ludwig_book::group;
use ludwig_book::layer::Ink;
use ludwig_book::model::{self, Body, Book, Construction, Item, ItemId, Place, Sheet, View};
use ludwig_book::placed;
use ludwig_book::turned;
use ludwig_math::angle;
use ludwig_math::tol::Tol;
use ludwig_plane::path::{Path, Refused};
use ludwig_plane::place::Motion;
use ludwig_sketchbook::{Dir2, Point2, Vec2};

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
    let mut copies: Vec<(&Item, ItemId)> = Vec::new();
    for (item, i) in sheet.live().filter_map(|item| named(item).map(|i| (item, i))) {
        let placed = carried_item(item, motion, i, tol)?;
        let id = if copy { fresh() } else { ItemId(item.meta.id.clone()) };
        if copy {
            let Ink { pen, layer } = book.ink(item);
            copies.push((item, id.clone()));
            edits.push(Edit::Add { sheet: on.clone(), id: id.clone(), pen, layer, body: placed.body });
            if !placed.place.is_identity() {
                edits.push(Edit::Place { sheet: on.clone(), id, place: placed.place });
            }
        } else {
            edits.push(match placed.body.clone() {
                Body::Path(p) => Edit::Reshape { sheet: on.clone(), id, path: p.path },
                Body::View(View { scale, mirrored, .. }) if placed.body != item.body => {
                    Edit::Resize { sheet: on.clone(), id, scale, mirrored, place: placed.place }
                }
                _ if placed.body != item.body => Edit::TurnOver { sheet: on.clone(), id, place: placed.place },
                _ => Edit::Place { sheet: on.clone(), id, place: placed.place },
            });
        }
    }
    edits.extend(group::copied(&on, &copies));
    Ok(edits)
}

/// One transformed item, also used to paint a preview with the committed pen and placement.
pub(crate) fn carried_item(item: &Item, motion: &Motion, index: usize, tol: Tol) -> Result<Item, Fault> {
    let rigid = !motion.mirrors() && motion.scale() == 1.0;
    if let Body::View(view) = &item.body
        && view.copy
        && !rigid
    {
        return carried_copy(view, item, motion).ok_or(Fault::Missing(index));
    }
    if let Body::Construction(c) = &item.body {
        return Ok(Item { place: turned(c, &item.place, motion).ok_or(Fault::Missing(index))?, ..item.clone() });
    }
    let mut placed = item.clone();
    if let Body::Path(p) = &item.body {
        let path = carried(&p.path, &item.place, motion, tol).map_err(|why| Fault::Carried(index, why))?;
        placed.body = Body::Path(model::Path::new(path, p.scale));
        placed.place = Place::IDENTITY;
    } else if motion.mirrors() {
        placed.body = item.body.turned_over().ok_or(Fault::Mirrored(index))?;
        placed.place = turned::placed_over(|p| motion.point(item.place.apply(p)));
    } else {
        let (a, b, t) = motion.as_similar().ok_or(Fault::Mirrored(index))?;
        placed.place = Place { a, b, t }.after(&item.place);
    }
    Ok(placed)
}

/// Where a construction line's place puts it once it is carried through a motion. It has no size and no sides, so even a mirror
/// only turns and moves it.
fn turned(c: &Construction, place: &Place, motion: &Motion) -> Option<Place> {
    let was = c.placed(place);
    let [at, on] = [was.at, was.at + was.along].map(|p| motion.point(p));
    let along = Dir2::new(on - at)?.vec();
    let turn = Place { a: c.along.dot(along), b: c.along.cross(along), t: Vec2::ZERO };
    Some(Place { t: at - turn.apply(c.at), ..turn })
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

/// A copy of a block carried through a motion: a mirror turns it over and a scale is its own, so its place stays rigid.
fn carried_copy(view: &View, item: &Item, motion: &Motion) -> Option<Item> {
    let onto = placed::onto(item)?;
    let mirrored = view.mirrored != motion.mirrors();
    let side = if mirrored { -1.0 } else { 1.0 };
    let [at, along] = [0.0, side].map(|x| motion.point(onto.apply(Point2::new(x, 0.0))));
    let (step, size) = (along - at, motion.scale() / view.scale);
    let place = Place { a: step.x / step.length(), b: step.y / step.length(), t: at.to_vec() };
    Some(Item { place, body: Body::View(View { scale: 1.0 / size, mirrored, ..view.clone() }), ..item.clone() })
}

/// The most copies of a row.
pub(crate) const MOST: u32 = 1000;

/// Build the same rigid rotation from a numeric argument or a picked bearing.
pub(crate) fn rotation(base: Point2, degrees: f64) -> Option<Motion> {
    let dir = angle::direction(degrees)?;
    (dir != Dir2::X).then(|| Motion::turned(base, dir))
}

pub(crate) fn scale(base: Point2, factor: f64) -> Option<Motion> {
    if factor == 1.0 {
        return None;
    }
    Motion::scaled(base, factor).ok()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Operation {
    Move,
    Copy,
    Rotate,
    Mirror,
    Scale,
    Align,
}
