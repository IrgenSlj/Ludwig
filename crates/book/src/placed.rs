//! What a placed view shows: the paths and hatches of its figure, a sheet on a work plane in model mm, at 1:N on paper.
//! And what a copy shows: a view that lies on another figure, so that a block is drawn once and placed many times. A copy
//! may hold copies; [`walk`] goes through them all, and everything here is made of what it meets.
//!
//! A view keeps no copy. It is derived from the book each time its figure changes, so the figure is drawn once and
//! every view follows it. Lines keep their pen's width on paper and hatches their spacing, whatever N is and at
//! whatever zoom the figure was drawn. Ink, notes, pictures and dimensions stay on the figure's own sheet. A figure
//! hidden on screen still shows in its views; a deleted one leaves them empty.
//!
//! A copy is part of the drawing it lies on: its lines are as wide as on their own sheet, whatever its size, and what lies
//! on a hidden layer is hidden in it. What lies on no layer in the block takes the copy's.

use crate::Point2;
use crate::Vec2;
use crate::beside;
use crate::bounds::{Bounds, path_bounds};
use crate::cache;
use crate::family::{self, Fit, Shift};
use crate::frame::{AXIS_TOL, Frame};
use crate::grid;
use crate::hatch;
use crate::hit::{Shape, winding};
use crate::layer::{DrawnOn, Layer, Layered, Own};

use crate::model;
use crate::model::{
    Anchor, Body, Book, Dimension, Fill, Item, ItemId, Meta, Path, Pen, Place, Rect, Sheet, SheetId, SheetKind, View,
};
use crate::off::LeftOut;
use crate::outline::line_radius;
use crate::paint::{self, Geom, Part};
use crate::pen::Dash;
use crate::prints::Print;
use crate::section;
use crate::veil;
use crate::view::CSS_PX_PER_MM;
use ludwig_plane::path::Span;
use std::borrow::Cow;

/// Paper mm per screen px at true size: what a pen's width and a pattern's spacing are taken at on paper.
pub(crate) const PAPER: f64 = 1.0 / CSS_PX_PER_MM;

/// Half the side, in paper mm, of the mark an empty view leaves to be picked by.
const EMPTY: f64 = 5.0;

/// How many copies lie in one another at most. Real drawings stay under ten.
pub(crate) const DEEPEST: usize = 16;
/// What one view shows at most: a file from elsewhere can name more than any drawing has with a few blocks in one another.
pub(crate) const MOST: usize = 200_000;

/// What the view of a block's own sheet is called, before the sheet's id.
const BLOCK: &str = "block:";

/// The anchor of a figure made to be placed as copies. It names its sheet, as each block has an origin of its own and lies
/// with no other figure on that plane; a trace over it takes the anchor and lies with it.
pub fn block_anchor(id: &SheetId, frame: Frame) -> Anchor {
    Anchor::View { view: format!("{BLOCK}{}", id.0), frame }
}

/// What the view of a sheet is called that holds only the outlines of solids, before the sheet's id.
const OUTLINES: &str = "outlines:";

/// The anchor of a drawing that is gone but for what solids are made from: on the plane it had, in a space of its own.
pub(crate) fn outlines_anchor(sheet: &Sheet) -> Option<Anchor> {
    let Anchor::View { frame: frame @ Frame::Plane { .. }, .. } = &sheet.head.anchor else { return None };
    Some(outlines_on(&sheet.id(), *frame))
}

/// The anchor of a sheet that is made for nothing but outlines of solids.
pub(crate) fn outlines_on(id: &SheetId, frame: Frame) -> Anchor {
    Anchor::View { view: format!("{OUTLINES}{}", id.0), frame }
}

/// Whether a sheet is no drawing: it holds the outlines of solids, which are the model's.
pub fn is_outlines(sheet: &Sheet) -> bool {
    holds_outlines(&sheet.head.anchor)
}

/// The same of a sheet that is to be, by its anchor.
pub fn holds_outlines(anchor: &Anchor) -> bool {
    matches!(anchor, Anchor::View { view, .. } if view.starts_with(OUTLINES))
}

/// The system of the layers that hold what is kept behind sketches, one for each.
pub const BEHIND: &str = "Behind";

/// The layer of the background of a sketch, where `item` is its picture (V284); before 2026-12-27 all sketches had one between them.
pub fn behind<'a>(book: &'a Book, item: &Item) -> Option<&'a Layer> {
    let layer = book.layer_of(item).filter(|_| matches!(item.body, Body::Image(_)))?;
    (layer.def.system.as_deref() == Some(BEHIND) || layer.def.name == BEHIND).then_some(layer)
}

/// What the view of a sheet is called that lies over the model as it is looked at (ON5 b), whoever looks from there.
const EYE: &str = "eye";

/// The anchor of a sketch over a view of the model: it stays with the place that is looked from, and no drawing lies there.
pub fn eye_anchor(frame: Frame) -> Anchor {
    Anchor::View { view: EYE.into(), frame }
}

/// Where the model is looked at from under a sheet, if it lies over such a view.
pub fn eye_under(sheet: &Sheet) -> Option<&Frame> {
    match &sheet.head.anchor {
        Anchor::View { view, frame } if view == EYE => Some(frame),
        _ => None,
    }
}

/// Whether it is one of the project's drawings, pages and sketches: there, and no sheet of outlines.
pub fn listed(sheet: &Sheet) -> bool {
    !sheet.head.meta.deleted && !is_outlines(sheet)
}

/// Whether two views on one plane are one space to draw in.
pub(crate) fn one_space(a: &str, b: &str) -> bool {
    let own = |view: &str| view.starts_with(BLOCK) || view.starts_with(OUTLINES) || view == EYE || section::own(view);
    a == b || !own(a) && !own(b)
}

/// From a figure to the sheet it shows on: mirrored across its upright line first if it is turned over, then placed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Onto {
    pub place: Place,
    pub mirrored: bool,
}

impl Onto {
    pub(crate) const SELF: Onto = Onto { place: Place::IDENTITY, mirrored: false };

    pub fn apply(&self, p: Point2) -> Point2 {
        self.place.apply(if self.mirrored { over(p) } else { p })
    }

    /// The point it takes to `p`; `None` where it collapses.
    pub fn unapply(&self, p: Point2) -> Option<Point2> {
        self.place.unapply(p).map(|p| if self.mirrored { over(p) } else { p })
    }

    /// `self` applied after `inner`.
    pub(crate) fn after(&self, inner: &Onto) -> Onto {
        Onto { place: self.of(&inner.place), mirrored: self.mirrored != inner.mirrored }
    }

    /// Where an item with a place of its own lies, once its body is turned over if this mirrors.
    pub(crate) fn of(&self, place: &Place) -> Place {
        let Place { a, b, t } = *place;
        // A mirror passes through a turn by turning it the other way.
        let place = if self.mirrored { Place { a, b: -b, t: Vec2::new(-t.x, t.y) } } else { *place };
        self.place.after(&place)
    }

    /// `body` as this turns it over. The lines that fill an area keep their slope, as a material has one.
    pub(crate) fn turned<'a>(&self, body: &'a Body) -> Cow<'a, Body> {
        if !self.mirrored {
            return Cow::Borrowed(body);
        }
        let mut body = body.clone();
        let turn = |s: &mut Span| match s {
            Span::Line { to } => *to = over(*to),
            Span::Arc { center, to, ccw } => (*center, *to, *ccw) = (over(*center), over(*to), !*ccw),
            Span::Free { way, to } => (*way, *to) = (way.moved(over, true), over(*to)),
        };
        match &mut body {
            Body::Path(p) => {
                let mut spans: Vec<Span> = p.path.spans().collect();
                spans.iter_mut().for_each(turn);
                // As sound as the path it mirrors: every length in it is the same.
                if let Ok(path) = ludwig_plane::path::Path::new(over(p.path.start()), &spans, TOL) {
                    p.path = path;
                }
            }
            Body::Hatch(h) => {
                h.boundary.iter_mut().chain(h.holes.iter_mut().flatten()).for_each(|p| *p = over(*p));
                for span in h.spans.iter_mut().flatten() {
                    match span {
                        model::Span::Line => {}
                        model::Span::Arc { center, ccw } => (*center, *ccw) = (over(*center), !*ccw),
                        model::Span::Free { way } => *way = way.moved(over, true),
                    }
                }
            }
            _ => {}
        }
        Cow::Owned(body)
    }
}

const TOL: ludwig_math::tol::Tol = ludwig_math::tol::Tol::RESOLUTION;

fn over(p: Point2) -> Point2 {
    Point2::new(-p.x, p.y)
}

/// Whether a figure was made to be placed as copies.
pub fn is_block(sheet: &Sheet) -> bool {
    let own = |view: &str| view.strip_prefix(BLOCK) == Some(&*sheet.head.meta.id);
    matches!(&sheet.head.anchor, Anchor::View { view, .. } if own(view)) && is_figure(sheet)
}

/// Whether a sheet can be shown by a view: a drawing on a plane, in model mm, and none over a view of the model.
pub fn is_figure(sheet: &Sheet) -> bool {
    matches!(sheet.head.anchor, Anchor::View { frame: Frame::Plane { .. }, .. }) && eye_under(sheet).is_none()
}

/// Whether a sheet has a plane of its own in the model, or lies over one that has: no block, and no outlines of solids.
pub fn stands(sheet: &Sheet) -> bool {
    is_figure(sheet) && !is_block(sheet) && !is_outlines(sheet)
}

/// The drawing that a sheet is or lies over, and the live tracing paper over that, which goes where it goes.
pub fn stack<'a>(book: &'a Book, sheet: &SheetId) -> Option<(&'a Sheet, Vec<&'a Sheet>)> {
    let at = book.sheets.iter().position(|s| s.head.meta.id == sheet.0)?;
    let on = &book.sheets[at].head.anchor;
    let with = |s: &&Sheet| !s.head.meta.deleted && on.lies_with(&s.head.anchor);
    let paper = |s: &Sheet| s.head.kind == SheetKind::Paper && with(&s);
    let base = book.sheets[..=at].iter().rposition(paper).filter(|i| stands(&book.sheets[*i]))?;
    let over = book.sheets[base + 1..].iter().take_while(|s| !paper(s)).filter(with);
    Some((&book.sheets[base], over.collect()))
}

/// What a figure of the project is a view of the building as: as it was made, else by the plane it is drawn on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    /// It lies level.
    Plan,
    /// It stands, and was made to show what its plane cuts.
    Section,
    /// It stands, and shows what is seen from there, or was drawn.
    Elevation,
}

/// What a sheet is a view of the building as. `None` for a page, a block, the outlines of solids, and a trace, which stands
/// with what it lies over.
pub fn seen_as(sheet: &Sheet) -> Option<Seen> {
    let Anchor::View { frame: Frame::Plane { u, v, .. }, .. } = &sheet.head.anchor else { return None };
    if is_block(sheet) || is_outlines(sheet) || sheet.head.kind == SheetKind::Trace {
        return None;
    }
    if let Some(shows) = sheet.head.shows {
        return Some(shows.seen);
    }
    // Level when neither axis climbs, to what a stored axis may be off.
    let level = u.z.abs() <= AXIS_TOL && v.z.abs() <= AXIS_TOL;
    Some(if level { Seen::Plan } else { Seen::Elevation })
}

/// Whether a sheet can hold a view: paper with no scale of its own, as the scale is the view's.
pub fn holds_views(anchor: &Anchor) -> bool {
    matches!(anchor, Anchor::Page { scale: None } | Anchor::DrawingSheet { .. })
}

/// The live figures a view can show, in the order of the stack.
pub fn figures(book: &Book) -> impl Iterator<Item = &Sheet> {
    book.sheets.iter().filter(|s| listed(s) && is_figure(s))
}

/// The middle of what a view of `figure` shows, in model mm: of the part it is given, else of the lines' and areas' own
/// geometry, whatever pens drew them; an empty figure's origin.
pub fn middle(book: &Book, figure: &Sheet, within: Option<Rect>) -> Point2 {
    middle_at(book, figure, within, None)
}

fn middle_at(book: &Book, figure: &Sheet, within: Option<Rect>, n: Option<f64>) -> Point2 {
    let shown = within.map(|r| Bounds { min: r.min, max: r.max }).or_else(|| extent(book, figure, &Fit::default(), n));
    shown.map_or(Point2::ORIGIN, |b| b.min.lerp(b.max, 0.5))
}

/// Something a view shows: an item of its figure, or of a block whose copy lies there.
#[derive(Clone, Copy)]
pub(crate) struct Met<'s, 'a> {
    pub item: &'a Item,
    /// The item it has its layer from: itself, or the copy it is seen in when it lies on none.
    pub by: &'a Item,
    /// From the sheet it is on to the figure.
    pub onto: Onto,
    /// What the copy it is in has other than its block is drawn at.
    shift: &'s Shift<'a>,
}

impl<'a> Met<'_, 'a> {
    /// An item of the figure itself, as it is drawn.
    fn own(item: &'a Item) -> Self {
        Met { item, by: item, onto: Onto::SELF, shift: const { &Vec::new() } }
    }

    pub fn on(&self) -> Option<&'a Layered> {
        self.by.on.as_ref()
    }

    /// Its box on the figure, whatever pen drew it; `None` for what no view shows.
    fn boxed(&self) -> Option<Bounds> {
        let item = family::seen(self.item, self.shift);
        let place = self.onto.of(&item.place);
        match &item.body {
            Body::Path(_) => {
                let Body::Path(p) = &*self.onto.turned(&item.body) else { return None };
                path_bounds(&p.path, place)
            }
            Body::Hatch(h) => {
                let at = |p: &Point2| self.onto.apply(item.place.apply(*p));
                Bounds::of(h.boundary.iter().map(at))
            }
            _ => None,
        }
    }

    /// As it lies where `onto` puts the figure, on the layer it has there, as wide as on its own sheet.
    fn laid(&self, book: &Book, print: Option<&Print>, onto: &Onto) -> Item {
        let onto = onto.after(&self.onto);
        let here = family::seen(self.item, self.shift);
        let mut item = if self.by.meta.id == self.item.meta.id {
            book.dressed(&here, DrawnOn { print, ..DrawnOn::default() }).into_owned()
        } else {
            // What it says itself stays: the copy's layer gives it a colour in print and hides it, no look on screen.
            let own = Own { weight: true, dash: true, colour: true };
            let on = self.on().map(|on| Layered { layer: on.layer.clone(), own });
            book.dressed(&Item { on, ..here.into_owned() }, DrawnOn { print, ..DrawnOn::default() }).into_owned()
        };
        let wide = item.place.scale();
        item.body = match onto.turned(&item.body) {
            Cow::Owned(body) => body,
            Cow::Borrowed(_) => item.body,
        };
        item.place = onto.of(&item.place);
        let k = wide / item.place.scale();
        rescale(&mut item.body, |scale| scale * k);
        item
    }
}

/// Gives a path or a hatch another scale, which is how wide its lines are and how far apart.
fn rescale(body: &mut Body, to: impl Fn(f64) -> f64) {
    match body {
        Body::Path(p) => p.scale = to(p.scale),
        Body::Hatch(h) => {
            let scale = to(h.scale);
            // A section's span was set at the zoom the hatch was laid at, so both go by the same factor.
            if let Fill::Section(s) = &mut h.fill {
                s.unit *= scale / h.scale;
            }
            h.scale = scale;
        }
        _ => {}
    }
}

/// Whether a view shows it, or a copy holds it.
pub(crate) fn drawn(item: &&Item) -> bool {
    match &item.body {
        Body::Hatch(h) => !matches!(h.fill, Fill::Tape(_)),
        body => matches!(body, Body::Path(_) | Body::View(_)),
    }
}

/// The views one is inside of, the innermost first.
struct Inside<'s, 'a> {
    view: &'s View,
    up: Option<&'s Inside<'s, 'a>>,
    /// The copy that gives its layer to what has none.
    by: Option<&'a Item>,
    /// From the view's figure to the outermost one.
    onto: Onto,
}

/// Goes through what `view` shows in paint order: the paths and hatches of its figure, and each copy on it, then what that
/// holds. What the view or a copy on the way leaves out is passed over, and in a copy what lies on a hidden layer.
fn walk<'a>(book: &'a Book, view: &View, met: &mut dyn FnMut(Met<'_, 'a>)) {
    let mut left = MOST;
    // What a copy is made of shows as the drawing has it that it is on.
    let hides = view.copy.then(|| LeftOut { apart: view.apart, ..LeftOut::default() });
    into(book, &Inside { view, up: None, by: None, onto: Onto::SELF }, hides, &mut left, met);
}

fn into<'a>(
    book: &'a Book,
    at: &Inside<'_, 'a>,
    hides: Option<LeftOut>,
    left: &mut usize,
    met: &mut dyn FnMut(Met<'_, 'a>),
) {
    let mut above = std::iter::successors(at.up, |i| i.up).enumerate();
    // Two books merged can hold a block in itself, which no edit makes: it shows once.
    if above.any(|(deep, i)| deep >= DEEPEST || i.view.of == at.view.of) {
        return;
    }
    let Some(figure) = shown_by(book, at.view) else { return };
    let shift = family::shift(figure, &at.view.fit);
    for item in figure.live().filter(drawn) {
        let by = at.by.filter(|_| item.on.is_none()).unwrap_or(item);
        let out = std::iter::successors(Some(at), |i| i.up).any(|i| i.view.leaves_out(book, by));
        if out || item.stood || hides.is_some_and(|hides| book.hides(hides, by)) {
            continue;
        }
        if *left == 0 {
            return;
        }
        *left -= 1;
        met(Met { item, by, onto: at.onto, shift: &shift });
        if let Body::View(view) = &item.body {
            let onto = at.onto.after(&at_scale(view, family::seen(item, &shift).place));
            into(book, &Inside { view, up: Some(at), by: Some(by), onto }, hides, left, met);
        }
    }
}

/// Whether what `of` shows, through copies on it too, is any of the sheet `is`.
pub(crate) fn shows_sheet(book: &Book, of: &SheetId, is: &SheetId) -> bool {
    let mut met = vec![of];
    let mut next = 0;
    while let Some(&at) = met.get(next) {
        next += 1;
        if at == is {
            return true;
        }
        // A deleted copy counts too: undo brings it back.
        for item in book.sheet(at).into_iter().flat_map(|s| &s.items) {
            if let Body::View(view) = &item.body
                && !met.contains(&&view.of)
            {
                met.push(&view.of);
            }
        }
    }
    false
}

/// What a view of the whole `figure` shows at 1:`n`, in model mm, at the values it has; `None` for an empty figure.
pub(crate) fn extent(book: &Book, figure: &Sheet, fit: &Fit, n: Option<f64>) -> Option<Bounds> {
    let beside = beside::of_figure(book, figure, n);
    let beside = beside.iter().filter_map(|i| Met::own(i).boxed());
    Bounds::of(held(book, figure, fit).into_iter().chain(beside).flat_map(|b| [b.min, b.max]))
}

/// What the figure's own items take up, in model mm; `None` for an empty figure.
pub(crate) fn content(book: &Book, figure: &Sheet) -> Option<Bounds> {
    held(book, figure, &Fit::default())
}

fn held(book: &Book, figure: &Sheet, fit: &Fit) -> Option<Bounds> {
    let mut all: Option<Bounds> = None;
    walk(book, &View { fit: fit.clone(), ..View::whole(figure.id(), 1.0) }, &mut |m| {
        if let Some(b) = m.boxed() {
            all = Bounds::of(all.into_iter().chain([b]).flat_map(|b| [b.min, b.max]));
        }
    });
    all
}

/// Where all of its figure lies on the sheet of a view item, whatever part of it shows.
pub fn whole(book: &Book, item: &Item) -> Option<Bounds> {
    let Body::View(view) = &item.body else { return None };
    let (all, onto) = (extent(book, figure(book, item)?, &view.fit, Some(view.scale))?, onto(item)?);
    Bounds::of(all.ring().into_iter().map(|p| onto.apply(p)))
}

/// What a view of `figure` at `place` takes up on its sheet: the part it shows, or all of it; `None` for an empty figure.
pub fn shown(book: &Book, figure: &Sheet, view: &View, place: Place) -> Option<Bounds> {
    if let Some(corners) = window(view, place) {
        return Bounds::of(corners);
    }
    let onto = at_scale(view, place);
    Bounds::of(extent(book, figure, &view.fit, Some(view.scale))?.ring().into_iter().map(|p| onto.apply(p)))
}

/// Where a view of `figure` lies when the [`middle`] of what it shows is at `at`.
pub fn centred(book: &Book, figure: &Sheet, view: &View, at: Point2) -> Place {
    Place::translate(at.to_vec() - middle_at(book, figure, view.within, Some(view.scale)).to_vec() * (1.0 / view.scale))
}

/// The figure a view shows; `None` when it is deleted or not on a plane.
fn shown_by<'a>(book: &'a Book, view: &View) -> Option<&'a Sheet> {
    book.sheet(&view.of).filter(|s| listed(s) && is_figure(s))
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

/// Where a view puts its figure: from model mm to the units of the sheet it lies on; `None` for any other item.
pub fn onto(item: &Item) -> Option<Onto> {
    matches!(item.body, Body::View(_)).then(|| lies(&item.body, item.place))
}

/// Where a view at `place` puts its figure; any other body is where it is.
pub(crate) fn lies(body: &Body, place: Place) -> Onto {
    if let Body::View(view) = body { at_scale(view, place) } else { Onto { place, mirrored: false } }
}

fn at_scale(view: &View, place: Place) -> Onto {
    let place = place.after(&Place { a: 1.0 / view.scale, b: 0.0, t: Vec2::ZERO });
    Onto { place, mirrored: view.mirrored }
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
    pub onto: Option<Onto>,
    /// Real mm per unit of the dimension's own sheet.
    pub world: Option<f64>,
    /// The view they are read through, which may have values of its own.
    pub view: Option<&'a View>,
}

impl<'a> Source<'a> {
    /// What the values of the view change on the sheet.
    pub fn shift(&self) -> Shift<'a> {
        self.view.map_or_else(Vec::new, |view| family::shift(self.sheet, &view.fit))
    }

    /// Whether it reads the same curves as another.
    pub fn reads(&self, other: &Source) -> bool {
        let fit = |s: &Source| s.view.map(|v| v.fit.clone()).filter(|f| !f.is_drawn());
        self.sheet.head.meta.id == other.sheet.head.meta.id && fit(self) == fit(other)
    }

    pub fn place(&self, p: Point2) -> Point2 {
        self.onto.map_or(p, |onto| onto.apply(p))
    }
}

/// Where a dimension on `sheet` is made and what it reads: there, or through one of `views`, the live views there.
/// `None` when that view or its figure is gone.
pub(crate) fn source<'a>(book: &'a Book, sheet: &'a Sheet, views: &[&'a Item], d: &Dimension) -> Option<Source<'a>> {
    let Some(through) = &d.through else {
        return Some(Source { sheet, onto: None, world: sheet.head.anchor.world_per_unit(), view: None });
    };
    let item: &'a Item = views.iter().find(|i| i.meta.id == through.0)?;
    let Body::View(view) = &item.body else { return None };
    // A copy lies in model mm already, whatever its size.
    let world = if view.copy { sheet.head.anchor.world_per_unit() } else { Some(view.scale) };
    Some(Source { sheet: shown_by(book, view)?, onto: onto(item), world, view: Some(view) })
}

/// The live views on a sheet.
pub fn views(sheet: &Sheet) -> Vec<&Item> {
    sheet.live().filter(|i| matches!(i.body, Body::View(_))).collect()
}

impl View {
    /// All of a figure at 1:`scale`, on paper.
    pub fn whole(of: SheetId, scale: f64) -> Self {
        let (copy, mirrored, titled, apart) = (false, false, false, false);
        Self { of, scale, without: vec![], within: None, copy, mirrored, fit: Fit::default(), titled, apart }
    }

    /// A copy of a block at its own size.
    pub fn copy(of: SheetId) -> Self {
        Self { copy: true, ..Self::whole(of, 1.0) }
    }

    /// Whether the view leaves out the layer an item of its figure lies on.
    pub(crate) fn leaves_out(&self, book: &Book, item: &Item) -> bool {
        !self.without.is_empty() && book.layer_of(item).is_some_and(|l| self.without.iter().any(|w| w.0 == l.meta.id))
    }
}

/// Gets an item, the layer it lies on where it shows, and whether any of it lies in the part shown.
type Shown<'m, 'a> = dyn FnMut(&'a Item, Option<&'a Layered>, &dyn Fn() -> bool) + 'm;

/// What a view shows of its figure: `met` gets each path and hatch, the layer it lies on there, and whether any of it lies in
/// the part shown, which is reckoned when asked.
pub(crate) fn shows<'a>(book: &'a Book, view: &View, met: &mut Shown<'_, 'a>) {
    walk(book, view, &mut |m| {
        if !matches!(m.item.body, Body::View(_)) {
            met(m.item, m.on(), &|| inside(view, &m));
        }
    });
}

/// Whether what is met reaches into the part a view shows.
fn inside(view: &View, met: &Met) -> bool {
    let part = view.within.map(|r| Bounds { min: r.min, max: r.max });
    part.is_none_or(|part| met.boxed().is_some_and(|b| b.overlaps(&part)))
}

/// The same with what of the item lies behind solids.
fn veiled(mark: u64, item: &Item) -> u64 {
    let Some(veil) = &item.veil else { return mark };
    let all = veil.away.iter().flatten().map(|at| at.to_bits()).chain([u64::from(veil.broken)]);
    all.fold(mark, |mark, n| (mark ^ n).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29))
}

/// A number that differs when what `item` shows from elsewhere differs: the version of its layer, and those of a view's
/// figure, and of the blocks on it, in paint order with their layers, folded, and the look it prints in. Always 0 for an item on no layer that shows
/// only itself, as drawn.
pub fn seen(book: &Book, on: DrawnOn, item: &Item) -> u64 {
    let fold = |mark: u64, meta: &Meta| {
        let state = u64::from(meta.version) << 32 | u64::from(meta.nonce);
        (mark ^ state).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29)
    };
    let layer = |mark, i: &Item| book.under(i).map_or(mark, |l| fold(mark, &l.meta));
    // By its id too: two looks made in one step have the same version and nonce.
    let mark = on.print.map_or(0, |p| {
        p.meta.id.bytes().fold(fold(0, &p.meta), |m, b| (m ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
    });
    let mark = veiled(layer(mark, item), item) ^ u64::from(item.stood) << 32;
    // What the drawing alone hides: the item, or what lies in a block.
    let mark = mark ^ u64::from(book.hides(on.left, item)) << 33 ^ u64::from(on.left.apart) << 34;
    let Body::View(view) = &item.body else { return mark };
    let mut mark = mark ^ 1;
    if view.copy {
        let ids = on.left.layers.iter().flat_map(|l| l.0.bytes().chain([0]));
        mark = ids.fold(mark, |m, b| (m ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    }
    let head = |mark, view: &View| {
        let figure = shown_by(book, view).filter(|s| s.head.family.is_some() && !view.fit.is_drawn());
        figure.map_or(mark, |s| fold(mark, &s.head.meta))
    };
    mark = head(mark, view);
    walk(book, view, &mut |m| {
        mark = veiled(layer(fold(mark, &m.item.meta), m.by), m.item);
        if let Body::View(view) = &m.item.body {
            mark = head(mark, view);
        }
    });
    // What is drawn beside its items: of its parts, and of the grids.
    mark = grid::shown::metas(book).fold(mark, fold);
    mark = grid::shown::built(book).fold(mark, |mark, n| (mark ^ n).wrapping_mul(0x100_0000_01b3).rotate_left(29));
    // A look with a manner goes by what the solids are made of, wherever their outlines lie.
    let mannered = on.print.is_some_and(|p| p.def.manner.is_some());
    let mark = if mannered { book.materials.iter().fold(mark, |mark, m| fold(mark, &m.meta)) } else { mark };
    book.parts.iter().filter(|p| mannered || p.def.of == view.of).fold(mark, |mark, p| fold(mark, &p.meta))
}

/// Paths of the figure as a tool would leave them, by their items' ids, to show in the view before they are kept.
pub type Swap<'a> = &'a [(&'a ItemId, &'a Path)];

/// What a view shows as it lies on the view's sheet, but for what is wholly outside the part shown: on paper at the widths and
/// spacing it has there, in a copy at its own. What is drawn beside the figure's items ([`beside::of_figure`]) comes last, met as none.
fn laid<'a>(
    book: &'a Book,
    print: Option<&Print>,
    view: &View,
    place: Place,
    swap: Swap,
    out: &mut dyn FnMut(Option<Met<'_, 'a>>, Item),
) {
    let onto = at_scale(view, place);
    let paper = |mut item: Item| {
        if !view.copy {
            let scale = PAPER / item.place.scale();
            rescale(&mut item.body, |_| scale);
        }
        item
    };
    walk(book, view, &mut |m| {
        if matches!(m.item.body, Body::View(_)) || !inside(view, &m) {
            return;
        }
        let swapped = swap.iter().find(|(id, _)| id.0 == m.item.meta.id && m.onto == Onto::SELF);
        let item = match swapped {
            Some((_, path)) => {
                let (body, place) = (Body::Path((*path).clone()), Place::IDENTITY);
                let item = Item { body, place, veil: None, ..m.item.clone() };
                Met { item: &item, by: &item, ..m }.laid(book, print, &onto)
            }
            None => m.laid(book, print, &onto),
        };
        veil::shown(item).into_iter().for_each(|item| out(Some(m), paper(item)));
    });
    for item in shown_by(book, view).map_or_else(Vec::new, |figure| beside::of_figure(book, figure, Some(view.scale))) {
        let met = Met::own(&item);
        if inside(view, &met) && !view.leaves_out(book, &item) {
            out(None, paper(met.laid(book, print, &onto)));
        }
    }
}

/// Each thing a view shows, as it lies on the view's sheet.
pub(crate) fn each(book: &Book, view: &View, place: Place, out: &mut dyn FnMut(&Item)) {
    laid(book, None, view, place, &[], &mut |_, item| out(&item));
}

/// The topmost thing `sheet` shows within `reach` of `p`, itself or, through a view, on the figure it shows: the item that has
/// the layer.
pub fn at<'a>(book: &'a Book, sheet: &'a Sheet, p: Point2, reach: f64) -> Option<&'a Item> {
    let under = |item: &Item| cache::in_sight(book, item).touches(p, reach);
    let on = DrawnOn { print: None, left: sheet.head.left_out() };
    let shown = |item: &'a Item| {
        let dressed = book.dressed(item, on);
        let Body::View(view) = &dressed.body else { return under(&dressed).then_some(item) };
        if window(view, item.place).is_some_and(|ring| winding(p, &ring) == 0) {
            return None;
        }
        let mut top = None;
        laid(book, None, view, item.place, &[], &mut |met, item| {
            if let Some(met) = met
                && under(&item)
            {
                top = Some(if met.on().is_some() { met.by } else { met.item });
            }
        });
        top
    };
    sheet.live().filter(|i| !book.hides(on.left, i)).filter_map(shown).next_back()
}

/// What a view covers on its page: the lines and areas it shows, so a press between them misses it.
pub(crate) fn shape(book: &Book, view: &View, place: Place) -> Shape {
    let mut shown: Vec<(Bounds, Shape)> = Vec::new();
    laid(book, None, view, place, &[], &mut |_, item| {
        let shape = Shape::of(book, &item);
        shown.extend(shape.bounds().map(|b| (b, shape)));
    });
    match window(view, place) {
        _ if shown.is_empty() => Shape::Quad(empty(view, place)),
        Some(ring) => Shape::Framed(ring, shown),
        None => Shape::Seen(shown),
    }
}

/// What a view draws on its sheet, in the colours of `print`, clipped to the part it shows. A frame stands for what it cannot
/// show: nothing at all, or a hatch too fine at this scale. A page prints no frame and names the item instead.
pub fn parts(book: &Book, print: Option<&Print>, view: &View, place: Place, pen: Pen, swap: Swap) -> Vec<Part> {
    let frame = |ring: Vec<Point2>, colour| Part { geom: Geom::Frame(ring), colour };
    let mut out = Vec::new();
    laid(book, print, view, place, swap, &mut |met, item| {
        let line = item.pen();
        if let Body::Hatch(h) = &item.body
            && hatch::fault(h, item.size).is_some()
        {
            out.push(frame(h.boundary.iter().map(|&p| item.place.apply(p)).collect(), paint::colour(line)));
            return;
        }
        let from = out.len();
        out.extend(paint::item(&item, &[]));
        // Set, not scaled down and up again, so the same pen is equal to the bit in every view.
        // Of a line type made by hand every strength is one.
        let strokes = if let Dash::Made(_) = line.dash { crate::dash::MOST } else { 1 };
        for part in out[from..].iter_mut().take(if view.copy { 0 } else { strokes }) {
            if let Geom::Path { width, .. } = &mut part.geom {
                *width = 2.0 * line_radius(line.medium, line.size, PAPER);
            }
        }
        if met.is_some_and(|m| book.fades(m.by)) {
            paint::faint(&mut out[from..]);
        }
    });
    if out.is_empty() {
        out.push(frame(empty(view, place).to_vec(), paint::colour(pen)));
    } else if let Some(ring) = window(view, place) {
        let clip = |ring| Part { geom: Geom::Clip(ring), colour: paint::colour(pen) };
        out.insert(0, clip(ring.to_vec()));
        out.push(clip(Vec::new()));
    }
    out
}

/// What a copy shows as items of the sheet it lies on, each with the id and the group it has in the block, the
/// copies in it as copies.
pub fn apart(book: &Book, copy: &Item) -> Vec<Item> {
    let (Body::View(view), Some(onto)) = (&copy.body, onto(copy)) else { return Vec::new() };
    let Some(block) = shown_by(book, view) else { return Vec::new() };
    let shift = family::shift(block, &view.fit);
    let mut out = Vec::new();
    for item in block.live().filter(drawn) {
        let by = if item.on.is_none() { copy } else { item };
        if view.leaves_out(book, by) {
            continue;
        }
        let met = Met { item, by, onto: Onto::SELF, shift: &shift };
        let mut to = met.laid(book, None, &onto);
        to.on = met.on().cloned().map(|on| Layered { own: item.on.as_ref().map_or(on.own, |on| on.own), ..on });
        if let Body::View(inner) = &item.body {
            let there = onto.after(&at_scale(inner, family::seen(item, &shift).place));
            let size = there.place.scale();
            to.body = Body::View(View { scale: 1.0 / size, mirrored: there.mirrored, ..inner.clone() });
            to.place = Place { a: there.place.a / size, b: there.place.b / size, t: there.place.t };
        }
        out.push(to);
    }
    out
}

/// The mark of a view that shows nothing: about its figure's origin, or the middle of the part it is given.
fn empty(view: &View, place: Place) -> [Point2; 4] {
    let place = window(view, place).map_or(place, |r| Place { t: r[0].lerp(r[2], 0.5).to_vec(), ..place });
    // On a figure as large as it is on paper at the usual scale.
    let half = Vec2::new(EMPTY, EMPTY) * if view.copy { crate::scale::USUAL } else { 1.0 };
    let b = Bounds { min: Point2::ORIGIN - half, max: Point2::ORIGIN + half };
    [b.min, Point2::new(b.max.x, b.min.y), b.max, Point2::new(b.min.x, b.max.y)].map(|p| place.apply(p))
}
