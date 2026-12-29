//! Carry the selected items and the solids that follow them, by hand or by call.

use crate::refs::{Fault, TOL};
use crate::sizes::By;
use crate::solids;
use crate::solids::window::{self, Windows};
use crate::transform::carry_by;
use ludwig_book::edit::Edit;
use ludwig_book::model::ItemId;
use ludwig_sketchbook::tool::Cx;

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
        if let By::Motion(motion) = &by {
            edits.extend(with.far(cx, &moved, motion));
        }
        with.told(&mut cx.notes);
    }
    Ok(edits)
}

/// The same for a row of `count` copies, each one step on from the one before; a scale has no row.
pub(crate) fn carry_row(cx: &mut Cx, items: &[ItemId], by: By, copy: bool, count: u32) -> Result<Vec<Edit>, Fault> {
    let By::Motion(motion) = by else { return carry_selection(cx, items, by, copy) };
    let mut edits = Vec::new();
    for by in solids::row(motion, 0.0, count) {
        edits.extend(carry_selection(cx, items, by.motion.into(), copy)?);
    }
    Ok(edits)
}
