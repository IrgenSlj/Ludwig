//! What a placed view shows: the paths and hatches of its figure, a sheet on a work plane in model mm, at 1:N on paper.
//!
//! A view keeps no copy. It is derived from the book each time its figure changes, so the figure is drawn once and
//! every view follows it. Lines keep their pen's width on paper and hatches their spacing, whatever N is and at
//! whatever zoom the figure was drawn. Ink, notes, pictures and dimensions stay on the figure's own sheet. A figure
//! hidden on screen still shows in its views; a deleted one leaves them empty.

use crate::Point2;
use crate::Vec2;
use crate::frame::Frame;
use crate::hatch;
use crate::hit::{Bounds, Shape};
use crate::model::{Anchor, Body, Book, Fill, Item, Place, Sheet, View};
use crate::outline::line_radius;
use crate::paint::{self, Geom, Part};
use crate::view::CSS_PX_PER_MM;

/// Paper mm per screen px at true size: what a pen's width and a pattern's spacing are taken at on paper.
const PAPER: f64 = 1.0 / CSS_PX_PER_MM;

/// Half the side, in paper mm, of the mark an empty view leaves to be picked by.
const EMPTY: f64 = 5.0;

/// Whether a sheet can be shown by a view: a drawing on a plane, in model mm.
pub fn is_figure(sheet: &Sheet) -> bool {
    matches!(sheet.head.anchor, Anchor::View { frame: Frame::Plane { .. }, .. })
}

/// Whether a sheet can hold a view: paper with no scale of its own, as the scale is the view's.
pub fn holds_views(anchor: &Anchor) -> bool {
    matches!(anchor, Anchor::Page { scale: None } | Anchor::DrawingSheet { .. })
}

/// The figure's paths and hatches, in paint order.
fn figure<'a>(book: &'a Book, view: &View) -> impl Iterator<Item = &'a Item> {
    let sheet = book.sheet(&view.of).filter(|s| !s.head.meta.deleted && is_figure(s));
    sheet.into_iter().flat_map(Sheet::live).filter(|i| matches!(i.body, Body::Path(_) | Body::Hatch(_)))
}

/// A number that differs when what `item` shows from another sheet differs: the versions of a view's figure in paint
/// order, folded. Always 0 for an item that shows only itself.
pub fn seen(book: &Book, item: &Item) -> u64 {
    let Body::View(view) = &item.body else { return 0 };
    figure(book, view).fold(1, |mark: u64, i| {
        let state = u64::from(i.meta.version) << 32 | u64::from(i.meta.nonce);
        (mark ^ state).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29)
    })
}

/// The figure's items as they lie on the page, each at the widths and spacing it has on paper.
fn laid(book: &Book, view: &View, place: Place) -> impl Iterator<Item = Item> {
    let onto = place.after(&Place { a: 1.0 / view.scale, b: 0.0, t: Vec2::ZERO });
    figure(book, view).map(move |item| {
        let mut item = item.clone();
        item.place = onto.after(&item.place);
        let scale = PAPER / item.place.scale();
        match &mut item.body {
            Body::Path(p) => p.scale = scale,
            Body::Hatch(h) => {
                // A section's span was set at the zoom the hatch was laid at, so both go by the same factor.
                if let Fill::Section(s) = &mut h.fill {
                    s.unit *= scale / h.scale;
                }
                h.scale = scale;
            }
            _ => {}
        }
        item
    })
}

/// What a view covers on its page: the lines and areas it shows, so a press between them misses it.
pub(crate) fn shape(book: &Book, view: &View, place: Place) -> Shape {
    let boxed = |s: Shape| s.bounds().map(|b| (b, s));
    let shown: Vec<_> = laid(book, view, place).filter_map(|i| boxed(Shape::of(book, &i))).collect();
    if shown.is_empty() { Shape::Quad(empty(place)) } else { Shape::Seen(shown) }
}

/// What a view draws on its page. A frame stands for what it cannot show: nothing at all, or a hatch too fine at
/// this scale. A page prints no frame and names the item instead.
pub(crate) fn parts(book: &Book, view: &View, at: &Item) -> Vec<Part> {
    let frame = |ring: Vec<Point2>, colour| Part { geom: Geom::Frame(ring), colour };
    let mut out = Vec::new();
    for item in laid(book, view, at.place) {
        let pen = item.pen();
        if let Body::Hatch(h) = &item.body
            && hatch::fault(h, item.size).is_some()
        {
            out.push(frame(h.boundary.iter().map(|&p| item.place.apply(p)).collect(), paint::colour(pen)));
            continue;
        }
        let from = out.len();
        out.extend(paint::item(&item, &[]));
        // Set, not scaled down and up again, so the same pen is equal to the bit in every view.
        if let Body::Path(_) = item.body
            && let Some(Part { geom: Geom::Path { width, .. }, .. }) = out.get_mut(from)
        {
            *width = 2.0 * line_radius(pen.medium, pen.size, PAPER);
        }
    }
    if out.is_empty() {
        out.push(frame(empty(at.place).to_vec(), paint::colour(at.pen())));
    }
    out
}

fn empty(place: Place) -> [Point2; 4] {
    let half = Vec2::new(EMPTY, EMPTY);
    let b = Bounds { min: Point2::ORIGIN - half, max: Point2::ORIGIN + half };
    [b.min, Point2::new(b.max.x, b.min.y), b.max, Point2::new(b.min.x, b.max.y)].map(|p| place.apply(p))
}
