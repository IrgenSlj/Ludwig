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
use crate::hit::{Bounds, Shape, path_bounds, winding};
use crate::layer::LayerId;
use crate::model::{Anchor, Body, Book, Dimension, Fill, Item, ItemId, Meta, Path, Pen, Place, Rect, Sheet, View};
use crate::outline::line_radius;
use crate::paint::{self, Geom, Part};
use crate::prints::Print;
use crate::view::CSS_PX_PER_MM;

/// Paper mm per screen px at true size: what a pen's width and a pattern's spacing are taken at on paper.
pub(crate) const PAPER: f64 = 1.0 / CSS_PX_PER_MM;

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

/// The live figures a view can show, in the order of the stack.
pub fn figures(book: &Book) -> impl Iterator<Item = &Sheet> {
    book.sheets.iter().filter(|s| !s.head.meta.deleted && is_figure(s))
}

/// The middle of what a view of `figure` shows, in model mm: of the part it is given, else of the lines' and areas' own
/// geometry, whatever pens drew them; an empty figure's origin.
pub fn middle(figure: &Sheet, within: Option<Rect>) -> Point2 {
    let shown = within.map(|r| Bounds { min: r.min, max: r.max }).or_else(|| extent(figure));
    shown.map_or(Point2::ORIGIN, |b| b.min.lerp(b.max, 0.5))
}

/// The box of a path or a hatch on its sheet, whatever pen drew it; `None` for what no view shows.
fn boxed(item: &Item) -> Option<Bounds> {
    match &item.body {
        Body::Path(p) => path_bounds(&p.path, item.place),
        Body::Hatch(h) => Bounds::of(h.boundary.iter().map(|&p| item.place.apply(p))),
        _ => None,
    }
}

/// What a view of the whole `figure` shows, in model mm; `None` for an empty figure.
pub(crate) fn extent(figure: &Sheet) -> Option<Bounds> {
    Bounds::of(figure.live().filter_map(boxed).flat_map(|b| [b.min, b.max]))
}

/// Where all of its figure lies on the page of a view item, whatever part of it shows.
pub fn whole(book: &Book, item: &Item) -> Option<Bounds> {
    let (all, onto) = (extent(figure(book, item)?)?, onto(item)?);
    Bounds::of(all.ring().into_iter().map(|p| onto.apply(p)))
}

/// Where a view of `figure` lies when the [`middle`] of what it shows is at `at`.
pub fn centred(figure: &Sheet, view: &View, at: Point2) -> Place {
    Place::translate(at.to_vec() - middle(figure, view.within).to_vec() * (1.0 / view.scale))
}

/// The figure a view shows; `None` when it is deleted or not on a plane.
fn shown_by<'a>(book: &'a Book, view: &View) -> Option<&'a Sheet> {
    book.sheet(&view.of).filter(|s| !s.head.meta.deleted && is_figure(s))
}

/// The figure a view item shows; `None` when it is gone, and for any other item.
pub fn figure<'a>(book: &'a Book, item: &Item) -> Option<&'a Sheet> {
    let Body::View(view) = &item.body else { return None };
    shown_by(book, view)
}

/// The N of a view item's 1:N; `None` for any other item.
pub fn scale(item: &Item) -> Option<f64> {
    if let Body::View(view) = &item.body { Some(view.scale) } else { None }
}

/// Where a view puts its figure on the page: from model mm to paper mm; `None` for any other item.
pub fn onto(item: &Item) -> Option<Place> {
    let Body::View(view) = &item.body else { return None };
    Some(at_scale(view, item.place))
}

fn at_scale(view: &View, place: Place) -> Place {
    place.after(&Place { a: 1.0 / view.scale, b: 0.0, t: Vec2::ZERO })
}

/// The corners on the page of the part a view shows, counter-clockwise; `None` when it shows all of its figure.
pub(crate) fn window(view: &View, place: Place) -> Option<[Point2; 4]> {
    let Rect { min, max } = view.within?;
    let onto = at_scale(view, place);
    Some([min, Point2::new(max.x, min.y), max, Point2::new(min.x, max.y)].map(|p| onto.apply(p)))
}

/// Where a dimension's constructions are made.
#[derive(Clone, Copy)]
pub(crate) struct Source<'a> {
    /// The sheet whose curves they name.
    pub sheet: &'a Sheet,
    /// From that sheet to the dimension's own, where they are two.
    pub onto: Option<Place>,
    /// Real mm per unit of the dimension's own sheet.
    pub world: Option<f64>,
}

impl Source<'_> {
    pub fn place(&self, p: Point2) -> Point2 {
        self.onto.map_or(p, |onto| onto.apply(p))
    }
}

/// Where a dimension on `sheet` is made and what it reads: there, or through one of `views`, the live views there.
/// `None` when that view or its figure is gone.
pub(crate) fn source<'a>(book: &'a Book, sheet: &'a Sheet, views: &[&Item], d: &Dimension) -> Option<Source<'a>> {
    let Some(through) = &d.through else {
        return Some(Source { sheet, onto: None, world: sheet.head.anchor.world_per_unit() });
    };
    let item = views.iter().find(|i| i.meta.id == through.0)?;
    let Body::View(view) = &item.body else { return None };
    Some(Source { sheet: shown_by(book, view)?, onto: onto(item), world: Some(view.scale) })
}

/// The live views on a sheet.
pub fn views(sheet: &Sheet) -> Vec<&Item> {
    sheet.live().filter(|i| matches!(i.body, Body::View(_))).collect()
}

impl View {
    /// What it leaves out once `layer` is left `out` or shown again.
    pub fn leaving(&self, layer: &LayerId, out: bool) -> Vec<LayerId> {
        let mut without = self.without.clone();
        without.retain(|l| l != layer);
        if out {
            without.push(layer.clone());
        }
        without
    }

    /// Whether the view leaves out the layer an item of its figure lies on.
    pub(crate) fn leaves_out(&self, book: &Book, item: &Item) -> bool {
        !self.without.is_empty() && book.layer_of(item).is_some_and(|l| self.without.iter().any(|w| w.0 == l.meta.id))
    }
}

/// The figure's paths and hatches, in paint order, but for the layers the view leaves out.
fn drawn<'a>(book: &'a Book, view: &'a View) -> impl Iterator<Item = &'a Item> {
    let shown = shown_by(book, view).into_iter().flat_map(Sheet::live);
    shown.filter(move |i| matches!(i.body, Body::Path(_) | Body::Hatch(_)) && !view.leaves_out(book, i))
}

/// What a view shows of its figure, each with whether any of it lies in the part shown, which is reckoned when asked.
pub(crate) fn shows<'a>(book: &'a Book, view: &'a View) -> impl Iterator<Item = (&'a Item, impl Fn() -> bool + 'a)> {
    drawn(book, view).map(move |item| (item, move || inside(view, item)))
}

/// Whether an item of the figure reaches into the part a view shows.
fn inside(view: &View, item: &Item) -> bool {
    let part = view.within.map(|r| Bounds { min: r.min, max: r.max });
    part.is_none_or(|part| boxed(item).is_some_and(|b| b.overlaps(&part)))
}

/// A number that differs when what `item` shows from elsewhere differs: the version of its layer, and those of a view's
/// figure in paint order with their layers, folded, and the look it prints in. Always 0 for an item on no layer that shows
/// only itself, as drawn.
pub fn seen(book: &Book, print: Option<&Print>, item: &Item) -> u64 {
    let fold = |mark: u64, meta: &Meta| {
        let state = u64::from(meta.version) << 32 | u64::from(meta.nonce);
        (mark ^ state).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29)
    };
    let layer = |mark, i: &Item| book.under(i).map_or(mark, |l| fold(mark, &l.meta));
    // By its id too: two looks made in one step have the same version and nonce.
    let mark = print.map_or(0, |p| {
        p.meta.id.bytes().fold(fold(0, &p.meta), |m, b| (m ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
    });
    let mark = layer(mark, item);
    let Body::View(view) = &item.body else { return mark };
    drawn(book, view).fold(mark ^ 1, |mark, i| layer(fold(mark, &i.meta), i))
}

/// A path of the figure as a tool would leave it, by its item's id, to show in the view before it is kept.
pub type Swap<'a> = Option<(&'a ItemId, &'a Path)>;

/// The figure's items as they lie on the page, each at the widths and spacing it has on paper, but for those wholly
/// outside the part the view shows.
fn laid<'a>(
    book: &'a Book,
    print: Option<&'a Print>,
    view: &'a View,
    place: Place,
    swap: Swap<'a>,
) -> impl Iterator<Item = Item> + 'a {
    let onto = at_scale(view, place);
    drawn(book, view).filter(|item| inside(view, item)).map(move |item| {
        let mut item = book.dressed(item, print).into_owned();
        if let Some((id, path)) = swap
            && id.0 == item.meta.id
        {
            (item.body, item.place) = (Body::Path(path.clone()), Place::IDENTITY);
        }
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

/// The topmost thing `sheet` shows within `reach` of `p`, itself or, through a view, on the figure it shows.
pub fn at<'a>(book: &'a Book, sheet: &'a Sheet, p: Point2, reach: f64) -> Option<&'a Item> {
    let under = |item: &Item| Shape::of(book, item).touches(p, reach);
    let shown = |item: &'a Item| {
        let Body::View(view) = &item.body else { return under(&book.dressed(item, None)).then_some(item) };
        if window(view, item.place).is_some_and(|ring| winding(p, &ring) == 0) {
            return None;
        }
        let top = laid(book, None, view, item.place, None).filter(under).last()?;
        shown_by(book, view)?.item(&ItemId(top.meta.id))
    };
    sheet.live().filter(|i| !book.hides(i)).filter_map(shown).next_back()
}

/// What a view covers on its page: the lines and areas it shows, so a press between them misses it.
pub(crate) fn shape(book: &Book, view: &View, place: Place) -> Shape {
    let boxed = |s: Shape| s.bounds().map(|b| (b, s));
    let shown: Vec<_> = laid(book, None, view, place, None).filter_map(|i| boxed(Shape::of(book, &i))).collect();
    match window(view, place) {
        _ if shown.is_empty() => Shape::Quad(empty(view, place)),
        Some(ring) => Shape::Framed(ring, shown),
        None => Shape::Seen(shown),
    }
}

/// What a view draws on its page, in the colours of `print`, clipped to the part it shows. A frame stands for what it cannot show: nothing at all, or a hatch too fine at
/// this scale. A page prints no frame and names the item instead.
pub fn parts(book: &Book, print: Option<&Print>, view: &View, place: Place, pen: Pen, swap: Swap) -> Vec<Part> {
    let frame = |ring: Vec<Point2>, colour| Part { geom: Geom::Frame(ring), colour };
    let mut out = Vec::new();
    for item in laid(book, print, view, place, swap) {
        let line = item.pen();
        if let Body::Hatch(h) = &item.body
            && hatch::fault(h, item.size).is_some()
        {
            out.push(frame(h.boundary.iter().map(|&p| item.place.apply(p)).collect(), paint::colour(line)));
            continue;
        }
        let from = out.len();
        out.extend(paint::item(&item, &[]));
        // Set, not scaled down and up again, so the same pen is equal to the bit in every view.
        if let Body::Path(_) = item.body
            && let Some(Part { geom: Geom::Path { width, .. }, .. }) = out.get_mut(from)
        {
            *width = 2.0 * line_radius(line.medium, line.size, PAPER);
        }
    }
    if out.is_empty() {
        out.push(frame(empty(view, place).to_vec(), paint::colour(pen)));
    } else if let Some(ring) = window(view, place) {
        let clip = |ring| Part { geom: Geom::Clip(ring), colour: paint::colour(pen) };
        out.insert(0, clip(ring.to_vec()));
        out.push(clip(Vec::new()));
    }
    out
}

/// The mark of a view that shows nothing: about its figure's origin, or the middle of the part it is given.
fn empty(view: &View, place: Place) -> [Point2; 4] {
    let place = window(view, place).map_or(place, |r| Place { t: r[0].lerp(r[2], 0.5).to_vec(), ..place });
    let half = Vec2::new(EMPTY, EMPTY);
    let b = Bounds { min: Point2::ORIGIN - half, max: Point2::ORIGIN + half };
    [b.min, Point2::new(b.max.x, b.min.y), b.max, Point2::new(b.min.x, b.max.y)].map(|p| place.apply(p))
}
