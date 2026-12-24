//! How large an exact drawing's pen is: in mm on the paper it is printed on, never by the zoom it was drawn at. A page is
//! paper itself; a figure is drawn for 1:N, and all that is exact on it is as wide as that scale needs. Freehand marks
//! have no such scale: they are as wide as they looked under the hand.

use crate::model::{Anchor, Body, Book, Sheet};
use crate::placed::PAPER;
use crate::scale::{near, tidy};

/// Sheet units to a px of an exact line's width on `sheet`, seen at `zoom` sheet units to a screen px. On a figure it
/// is that of the first exact thing there, so a figure's lines go together and an old book's stay as they are; else the
/// scale of the first view that shows it; else the standard scale nearest the zoom.
pub fn nib(book: &Book, sheet: &Sheet, zoom: f64) -> f64 {
    let anchor = &sheet.head.anchor;
    if let Some(k) = anchor.paper_per_unit() {
        return PAPER / k;
    }
    if !matches!(anchor, Anchor::View { .. }) {
        return zoom;
    }
    let drawn = sheet.live().find_map(|i| match &i.body {
        Body::Path(p) => Some(p.scale),
        Body::Dimension(d) => Some(d.scale),
        _ => None,
    });
    drawn.unwrap_or_else(|| PAPER * shown_at(book, sheet).unwrap_or_else(|| near(zoom / PAPER)))
}

/// N of 1:N an exact drawing with this nib is made for.
pub fn made_for(nib: f64) -> f64 {
    tidy(nib / PAPER)
}

/// What a length starts with that is `mm` on the paper of a drawing with this nib: a round one, at a standard scale.
pub fn start(mm: f64, nib: f64) -> f64 {
    tidy(mm * near(made_for(nib)))
}

/// N of the first view at 1:N that shows the figure.
pub(crate) fn shown_at(book: &Book, figure: &Sheet) -> Option<f64> {
    let live = book.sheets.iter().filter(|s| !s.head.meta.deleted).flat_map(Sheet::live);
    let mut views = live.filter_map(|i| match &i.body {
        Body::View(v) if v.of == figure.id() && !v.copy => Some(v.scale),
        _ => None,
    });
    views.next()
}
