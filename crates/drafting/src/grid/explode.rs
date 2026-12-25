//! A grid turned into plain lines, circles and names (V231): what each figure shows of it stays there as items of its own, in
//! its look and on its layer, and those of a figure are one group. That ends the grid, so nothing goes along with its lines.

use crate::block::lay;
use ludwig_book::edit::Edit;
use ludwig_book::grid::{Grid, shown};
use ludwig_book::group;
use ludwig_sketchbook::tool::Cx;

/// The edits, and on how many figures its lines are. The group has the grid's id, which says what it was.
pub(crate) fn exploded(cx: &mut Cx, grid: &Grid) -> (Vec<Edit>, usize) {
    let (mut edits, mut figures) = (Vec::new(), 0);
    for sheet in cx.book.sheets.iter().filter(|s| !s.head.meta.deleted) {
        let items = shown::of(cx.book, sheet, &grid.id());
        figures += usize::from(!items.is_empty());
        for item in items {
            let id = cx.ids.item(Some(sheet));
            edits.extend(lay(cx, &sheet.id(), id.clone(), item));
            edits.push(group::named(&sheet.id(), id, &grid.meta.id));
        }
    }
    edits.push(Edit::DeleteGrid { id: grid.id() });
    (edits, figures)
}

/// What it was, and what no longer happens.
pub(crate) fn said(name: &str, figures: usize) -> String {
    let on = if figures == 1 { "1 figure".into() } else { format!("{figures} figures") };
    format!("{name} is plain lines now on {on}, a group on each: nothing goes along with them")
}
