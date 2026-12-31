//! Carry the selected items and the solids that follow them, by hand or by call.

use crate::refs::{Fault, TOL};
use crate::sizes::By;
use crate::solids;
use crate::solids::window::{self, Windows};
use crate::transform::{carried_item, carry_by, lifted};
use ludwig_book::cache::Derived;
use ludwig_book::edit::Edit;
use ludwig_book::model::{Item, ItemId};
use ludwig_book::{figures, section};
use ludwig_sketchbook::tool::{Cx, Edge};

pub(crate) fn carry_selection(cx: &mut Cx, items: &[ItemId], by: By, copy: bool) -> Result<Vec<Edit>, Fault> {
    let sheet = cx.book.sheet(cx.sheet).ok_or(Fault::Missing(0))?;
    let with = if copy || !by.rigid() { Windows::default() } else { window::along(cx, items) };
    let moved: Vec<ItemId> = items.iter().chain(&with.lines).cloned().collect();
    let mut fresh = Vec::new();
    let next = || {
        fresh.push(cx.ids.item(Some(sheet)));
        fresh[fresh.len() - 1].clone()
    };
    let mut edits = carry_by(cx.book, sheet, &moved, by, copy, next, TOL)?;
    // The copies are named in the sheet's order.
    let was = sheet.live().map(|item| ItemId(item.meta.id.clone())).filter(|id| items.contains(id));
    let copied: Vec<_> = was.zip(fresh).collect();
    edits.extend(solids::along(cx, &copied, &by));
    if !copy {
        edits.extend(solids::remade(cx, &moved, &by));
        if let By::Carry(by) = &by {
            edits.extend(with.far(cx, &moved, by));
        }
        with.told(&mut cx.notes);
    }
    Ok(edits)
}

/// The same for a row of `count` copies, each one step on from the one before; a scale has no row.
pub(crate) fn carry_row(cx: &mut Cx, items: &[ItemId], by: By, copy: bool, count: u32) -> Result<Vec<Edit>, Fault> {
    let By::Carry(by) = by else { return carry_selection(cx, items, by, copy) };
    let mut edits = Vec::new();
    for by in solids::row(by, count) {
        edits.extend(carry_selection(cx, items, by.into(), copy)?);
    }
    Ok(edits)
}

/// These lines as each of `all` leaves them, to be shown on the way; none where one of them cannot go there.
pub(crate) fn gone(cx: &Cx, items: &[ItemId], all: &[By]) -> Vec<Item> {
    let Some(sheet) = cx.active() else { return Vec::new() };
    let gone = |by: By, index: usize| {
        let item = sheet.item(&items[index]).filter(|i| !i.meta.deleted)?;
        lifted(sheet, carried_item(item, by, index, TOL).ok()?, by)
    };
    let every = all.iter().flat_map(|by| (0..items.len()).map(move |index| gone(*by, index)));
    every.collect::<Option<_>>().unwrap_or_default()
}

/// What these are in the model, each on its own plane.
pub(crate) fn edges(cx: &Cx, items: &[Item]) -> Vec<Edge> {
    let Some(sheet) = cx.active() else { return Vec::new() };
    let edges = |item: &Item| {
        let plane = section::plane_of(sheet, item)?;
        Some(figures::shown(&plane, &Derived::on(cx.book, cx.print(), item).parts))
    };
    items.iter().filter_map(edges).flatten().collect()
}
