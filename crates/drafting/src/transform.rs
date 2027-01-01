//! Items carried through a motion as a batch: moved, or copied under new names (decision D6).
//!
//! A drafted path's coordinates are rewritten through the motion, its place folded in first, so the file holds the
//! exact result and the place goes back to identity: a move adds the same vector to every point, so the path's ends
//! stay shared and level or plumb segments stay so. Any other item (a stroke, a note) moves by its place, as the
//! pad's own drag moves it. A mirror, which no place makes, carries drafted paths, copies of a block and what a hand drew, both of
//! which it turns over, and construction lines, which it only turns. A scale with a size of its own along each axis ([`Flat::Scale`])
//! carries drafted paths, hatches and construction lines; a note goes along and keeps its size, and what has a shape of its own refuses it.

use crate::refs::Fault;
use crate::sizes::{self, By, Flat};
use ludwig_book::edit::Edit;
use ludwig_book::group;
use ludwig_book::layer::Ink;
use ludwig_book::made;
use ludwig_book::model::{self, Body, Book, Item, ItemId, Place, Sheet, SheetId, View};
use ludwig_book::placed;
use ludwig_book::section;
use ludwig_book::turned;
use ludwig_math::angle;
use ludwig_math::tol::{EXTENT, Tol};
use ludwig_plane::curve::Refusal;
use ludwig_plane::path::{Path, Refused};
use ludwig_plane::place::Motion;
use ludwig_plane::scale::Scale;
use ludwig_sketchbook::{Dir2, Point2};
use std::borrow::Cow;

/// The edits that carry the named items of `sheet` through `motion`, or that lay copies of them carried so, each
/// named by `fresh`, and leave the originals. An item is carried once however often it is named, in the sheet's
/// order. Nothing is carried when an item is not live on the sheet or would be refused.
pub fn carry(
    book: &Book,
    sheet: &Sheet,
    items: &[ItemId],
    motion: &Motion,
    copy: bool,
    fresh: impl FnMut() -> ItemId,
    tol: Tol,
) -> Result<Vec<Edit>, Fault> {
    carry_by(book, sheet, items, (*motion).into(), copy, fresh, tol)
}

/// The same by a motion or by a scale of two sizes.
pub(crate) fn carry_by(
    book: &Book,
    sheet: &Sheet,
    items: &[ItemId],
    by: By,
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
    let beyond = |i| Fault::Carried(i, Refused { span: 0, why: Refusal::OutOfSpace });
    for (item, i) in sheet.live().filter_map(|item| named(item).map(|i| (item, i))) {
        let placed = lifted(sheet, carried_item(item, by, i, tol)?, by).ok_or(beyond(i))?;
        if copy {
            let id = fresh();
            let Ink { pen, layer } = book.ink(item);
            let level = made::level(sheet, &placed, &id);
            copies.push((item, id.clone()));
            edits.push(Edit::Add { sheet: on.clone(), id: id.clone(), pen, layer, body: placed.body });
            if !placed.place.is_identity() {
                edits.push(Edit::Place { sheet: on.clone(), id, place: placed.place });
            }
            edits.extend(level);
        } else {
            if placed.high != item.high {
                edits.push(Edit::Lift { sheet: on.clone(), id: ItemId(item.meta.id.clone()), high: placed.high });
            }
            edits.push(relay(&on, item, placed));
        }
    }
    edits.extend(group::copied(&on, &copies));
    Ok(edits)
}

/// An item that was carried on its drawing, as high as it lies once it went up or down too. `None` where nothing can lie.
pub(crate) fn lifted(sheet: &Sheet, item: Item, by: By) -> Option<Item> {
    if by.up.rests() {
        return Some(item);
    }
    let Some(was) = section::height(sheet, &item) else {
        // What has no height, as on a page, has none that another size could change.
        return (by.up.times > 0.0 && by.up.by == 0.0).then_some(item);
    };
    let high = by.up.of(was);
    if high == was {
        return Some(item);
    }
    (high.abs() <= EXTENT).then_some(Item { high: Some(high), ..item })
}

/// One transformed item, also used to paint a preview with the committed pen and placement.
pub(crate) fn carried_item(item: &Item, by: By, index: usize, tol: Tol) -> Result<Item, Fault> {
    if let Body::Construction(c) = &item.body {
        return Ok(Item { place: by.turned(c, &item.place).ok_or(Fault::Missing(index))?, ..item.clone() });
    }
    match &by.flat {
        Flat::Motion(motion) => moved_item(item, motion, index, tol),
        Flat::Scale(scale) => scaled_item(item, scale, index, tol),
        Flat::Pull(_) => match &item.body {
            Body::Path(p) => {
                let path = unplaced(&p.path, &item.place, tol).and_then(|p| by.path(&p, tol));
                let path = path.map_err(|why| Fault::Carried(index, why))?;
                Ok(Item { body: Body::Path(model::Path::new(path, p.scale)), place: Place::IDENTITY, ..item.clone() })
            }
            _ => Err(Fault::Uneven(index)),
        },
    }
}

/// An item made longer one way than the other. What it was made with a size of its own keeps that and refuses, but for a note,
/// which goes along, and a dimension laid on curves, which follows those.
fn scaled_item(item: &Item, by: &Scale, index: usize, tol: Tol) -> Result<Item, Fault> {
    let mut scaled = item.clone();
    let carried = |why| Fault::Carried(index, why);
    match &item.body {
        Body::Path(p) => {
            let path = unplaced(&p.path, &item.place, tol).and_then(|p| by.path(&p, tol)).map_err(carried)?;
            (scaled.body, scaled.place) = (Body::Path(model::Path::new(path, p.scale)), Place::IDENTITY);
        }
        Body::Hatch(h) => {
            let by = sizes::within(by, &item.place).ok_or(Fault::Missing(index))?;
            scaled.body = Body::Hatch(sizes::hatch(h, &by, tol).map_err(carried)?);
        }
        Body::Note(n) => {
            let at = item.place.apply(n.at);
            scaled.place = Place::translate(by.point(at) - at).after(&item.place);
        }
        Body::Dimension(d) if d.on[0].is_some() && d.on[1].is_some() => {}
        _ => return Err(Fault::Uneven(index)),
    }
    Ok(scaled)
}

fn moved_item(item: &Item, motion: &Motion, index: usize, tol: Tol) -> Result<Item, Fault> {
    let rigid = !motion.mirrors() && motion.scale() == 1.0;
    if let Body::View(view) = &item.body
        && view.copy
        && !rigid
    {
        return carried_copy(view, item, motion).ok_or(Fault::Missing(index));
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

/// The edit that lays an item on what it was carried to.
pub(crate) fn relay(on: &SheetId, was: &Item, now: Item) -> Edit {
    let (sheet, id, place) = (on.clone(), ItemId(was.meta.id.clone()), now.place);
    let same = now.body == was.body;
    match now.body {
        // A circle that is an ellipse now is two halves of one: the first goes on from it, so what names the circle finds that.
        Body::Path(p)
            if p.path.circle().is_none() && matches!(&was.body, Body::Path(w) if w.path.circle().is_some()) =>
        {
            Edit::RebuildPath { sheet, id, path: p.path, kept: vec![Some(0), None], moved: Vec::new() }
        }
        Body::Path(p) => Edit::Reshape { sheet, id, path: p.path },
        _ if same => Edit::Place { sheet, id, place },
        Body::Hatch(hatch) => Edit::Recut { sheet, id, hatch },
        Body::View(View { scale, mirrored, .. }) => Edit::Resize { sheet, id, scale, mirrored, place },
        _ => Edit::TurnOver { sheet, id, place },
    }
}

/// A path where its place puts it; a refused span is named.
fn unplaced<'a>(path: &'a Path, place: &Place, tol: Tol) -> Result<Cow<'a, Path>, Refused> {
    if place.is_identity() {
        return Ok(Cow::Borrowed(path));
    }
    // The book checks a place when it is set (finite, a scale above zero), so its motion is made.
    let fold = Motion::similar(place.a, place.b, place.t).map_err(|why| Refused { span: 0, why })?;
    fold.path(path, tol).map(Cow::Owned)
}

/// The same, then carried through the motion.
fn carried(path: &Path, place: &Place, motion: &Motion, tol: Tol) -> Result<Path, Refused> {
    motion.path(&*unplaced(path, place, tol)?, tol)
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Operation {
    Move,
    Copy,
    Rotate,
    Mirror,
    Scale,
    Align,
}
