//! The eraser. On ink it works in three ways: whole items the pointer's path touches, what a circle swept along the path covers,
//! or what a window drawn on the paper holds. One gesture is one undo step, and no way removes ink outside the
//! area the gesture marked.
//!
//! Chalk, pastel and charcoal are rubbed as on paper: the item and circle erasers lay a rubber's stroke over them
//! ([`ludwig_book::pen::Pen::rubs`]), one for each layer whose paint they came to, and a trace stays. So the strokes are
//! all there still, and an undo brings them back. A window takes them as it takes ink.
//!
//! A paper tape is taken off: the marks over it stay as they came ([`ludwig_book::tape`]).
//!
//! What a gesture takes is hidden from the draft at once and committed together when the contact ends, so a slip
//! can still be undone in one step. The circle, and a window dragged to the left, cut strokes and lines at their
//! edge ([`ludwig_book::cut`]): a cut item is deleted and what is left of it added as new items with its pen and
//! placement, painted on top. A window dragged to the right takes only the items wholly inside it ([`Window`]).
//! Fills and notes go whole, when the item eraser touches them or the circle or window holds them. A latched
//! eraser erases while it hovers, until the press that lifts it. The item and circle erasers show a rubber block at
//! the pointer ([`super::look`]), its round end as wide as what they take; a touch leaves none behind when it lifts.

use super::freehand::Live;
use super::{Cx, Draft, Event, Outcome, Tool, look};
use crate::Point2;
use crate::gesture::Point;
use crate::taps::Pointer;
use ludwig_book::across;
use ludwig_book::cache::Derived;
use ludwig_book::cut::{self, Capsule, Convex, Left, Rect};
use ludwig_book::edit::Edit;
use ludwig_book::hit::{Bounds, Take, Window};
use ludwig_book::layer::Ink;
use ludwig_book::model::{Body, Item, ItemId, LayerId};
use ludwig_book::paint::{self, Geom, Part, Rgba};
use ludwig_book::tape::{self, Tapes};
use ludwig_book::{made, media};
use ludwig_math::angle;

/// How far past an item's ink the item eraser rubs, screen px: its block is twice this across, wide enough to read, and as
/// large under a finger, as it takes all it touches.
const RUBBER_PX: f64 = 6.0;
/// The circle's diameter at size 1, screen px.
pub const CIRCLE_PX: f64 = 24.0;
/// The shortest piece a cut keeps, screen px.
const CRUMB_PX: f64 = 1.5;
/// The circle and the window as drawn: a thin grey line.
/// The colour of guides drawn over the sheet.
pub const GUIDE: Rgba = Rgba(0x6a6e_76c0);
const GUIDE_PX: f64 = 1.0;

/// The circle's radius in sheet units, from the style's radius: the circle eraser's and the circle fill's.
pub(super) fn radius(cx: &Cx) -> f64 {
    0.5 * CIRCLE_PX * cx.style.radius.factor() * cx.units_per_px
}

/// The circle of radius `r` at `c` as drawn: a thin grey ring.
pub(crate) fn circle_guide(c: Point2, r: f64, units_per_px: f64) -> Part {
    let pts: Vec<Point2> = angle::circle(1).into_iter().map(|d| c + d * r).collect();
    let segs = pts.iter().zip(pts.iter().cycle().skip(1)).map(|(&a, &b)| [a, b]).collect();
    Part { geom: Geom::Lines { segs, width: GUIDE_PX * units_per_px }, colour: GUIDE }
}

/// A way of erasing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Erase {
    /// Whole items the path touches.
    Item,
    /// What the circle covers along the path.
    Circle,
    /// What a window holds: dragged left, the ink inside it, cut at its edge; dragged right, the items wholly
    /// inside it.
    Window,
}

/// An item the gesture has taken, and what is left of it.
#[derive(Clone, Debug)]
struct Taken {
    item: Item,
    left: Vec<Body>,
}

#[derive(Clone, Debug)]
pub struct Eraser {
    way: Erase,
    /// Where the contact began (the window's corner) and where it was last.
    from: Option<Point2>,
    last: Option<Point2>,
    taken: Vec<Taken>,
    /// The rubber on its way, and the strokes of sticks it came to.
    rubber: Option<Live>,
    rubbed: Vec<ItemId>,
    /// Where the pointer hovers, for the block and the circle.
    hover: Option<Point2>,
}

/// Whether a stick drew it.
fn stick(item: &Item) -> bool {
    !item.rubs && media::of(item.medium).is_stick()
}

impl Eraser {
    pub fn new(way: Erase) -> Self {
        Self { way, from: None, last: None, taken: Vec::new(), rubber: None, rubbed: Vec::new(), hover: None }
    }

    fn has(&self, item: &Item) -> bool {
        self.taken.iter().any(|t| t.item.meta.id == item.meta.id)
    }

    /// How wide the block rubs, screen px.
    fn wide(&self, cx: &Cx) -> f64 {
        if self.way == Erase::Circle { 2.0 * radius(cx) / cx.units_per_px } else { 2.0 * RUBBER_PX }
    }

    /// Whether it is rubbed, and not taken. A rubber's own stroke is neither.
    fn rubs(&self, item: &Item) -> bool {
        self.way != Erase::Window && (item.rubs || stick(item))
    }

    /// Notes the strokes of sticks that the move `a`–`b` comes to.
    fn rub(&mut self, a: Point2, b: Point2, cx: &mut Cx) {
        let Some(sheet) = cx.book.sheet(cx.sheet).filter(|_| self.rubber.is_some()) else { return };
        let tol = 0.5 * self.wide(cx) * cx.units_per_px;
        let Some(reach) = Bounds::of([a, b]).map(|r| r.grow(tol)) else { return };
        for item in sheet.own().filter(|i| stick(i) && !cx.book.passes(sheet.head.left_out(), i)) {
            let d = cx.cache.get(cx.book, cx.sheet, item);
            let known = || self.rubbed.iter().any(|id| id.0 == item.meta.id);
            if d.bounds.is_some_and(|bx| bx.overlaps(&reach)) && !known() && d.shape.erased_by(a, b, tol) {
                self.rubbed.push(ItemId(item.meta.id.clone()));
            }
        }
    }

    /// The layers whose paint is rubbed, each once; and why not one that is locked.
    fn layers(&self, cx: &Cx) -> (Vec<Option<LayerId>>, Option<String>) {
        let mut free = self.rubbed.clone();
        let said = cx.free(&mut free);
        let Some(sheet) = cx.book.sheet(cx.sheet) else { return (Vec::new(), said) };
        let mut all = Vec::new();
        for item in free.iter().filter_map(|id| sheet.item(id)) {
            let layer = item.on.as_ref().map(|on| on.layer.clone());
            if !all.contains(&layer) {
                all.push(layer);
            }
        }
        (all, said)
    }

    /// The item eraser: adds the items the move `a`–`b` touches.
    fn touch(&mut self, a: Point2, b: Point2, cx: &mut Cx) {
        let Some(sheet) = cx.book.sheet(cx.sheet) else { return };
        let tol = RUBBER_PX * cx.units_per_px;
        let Some(reach) = Bounds::of([a, b]).map(|r| r.grow(tol)) else { return };
        let tapes = Tapes::among(sheet.live());
        for (nth, item) in sheet.live().enumerate().filter(|(_, i)| !across::is_line(sheet, i)) {
            if self.has(item) || self.rubs(item) || cx.book.passes(sheet.head.left_out(), item) || tapes.gone(nth, item)
            {
                continue;
            }
            let d = cx.cache.get(cx.book, cx.sheet, item);
            if d.bounds.is_some_and(|bx| bx.overlaps(&reach)) && d.shape.erased_by(a, b, tol) {
                self.taken.push(Taken { item: item.clone(), left: Vec::new() });
            }
        }
    }

    /// The circle and the leftward window: cuts what the region reaches, the pieces of items already cut included.
    fn cut(&mut self, region: &dyn Convex, cx: &mut Cx) {
        let Some(sheet) = cx.book.sheet(cx.sheet) else { return };
        let crumb = CRUMB_PX * cx.units_per_px;
        let reach = region.bounds();
        for t in &mut self.taken {
            let mut left = Vec::new();
            for body in t.left.drain(..) {
                let piece = Item { body, veil: None, ..t.item.clone() };
                match cut::cut(&piece, region, crumb) {
                    Left::Whole => left.push(piece.body),
                    Left::Pieces(p) => left.extend(p),
                }
            }
            t.left = left;
        }
        for item in sheet.own() {
            if self.has(item) || self.rubs(item) {
                continue;
            }
            let Some(bx) = cx.cache.get(cx.book, cx.sheet, item).bounds else { continue };
            if !bx.overlaps(&reach) {
                continue;
            }
            match cut::cut(item, region, crumb) {
                Left::Pieces(left) => self.taken.push(Taken { item: item.clone(), left }),
                Left::Whole if cut::holds(region, &bx) => {
                    self.taken.push(Taken { item: item.clone(), left: Vec::new() })
                }
                Left::Whole => {}
            }
        }
    }

    /// The circle and the item eraser along the move `a`–`b`; the window erases what it frames as it stands.
    fn sweep(&mut self, a: Point2, b: Point2, cx: &mut Cx) {
        match self.way {
            Erase::Item => self.touch(a, b, cx),
            Erase::Circle => self.cut(&Capsule { a, b, r: radius(cx) }, cx),
            Erase::Window => {
                self.taken.clear();
                let Some(w) = self.window() else { return };
                match w.take() {
                    Take::Touch => self.cut(&Rect(w.bounds()), cx),
                    Take::Inside => {
                        let Some(sheet) = cx.book.sheet(cx.sheet) else { return };
                        self.taken = w
                            .items(cx.book, sheet)
                            .into_iter()
                            .filter(|i| !across::is_line(sheet, i))
                            .map(|i| Taken { item: i.clone(), left: Vec::new() })
                            .collect();
                    }
                }
            }
        }
    }

    /// The contact goes on from `a` to `p`.
    fn goes(&mut self, a: Point2, p: &Point, cx: &mut Cx) {
        self.sweep(a, p.at, cx);
        if let Some(rubber) = &mut self.rubber {
            rubber.push(p);
        }
        self.rub(a, p.at, cx);
    }

    fn window(&self) -> Option<Window> {
        Some(Window { from: self.from?, to: self.last? })
    }

    fn draft(&self, cx: &Cx) -> Draft {
        let mut parts: Vec<Part> = self
            .taken
            .iter()
            .flat_map(|t| t.left.iter().map(|b| Item { body: b.clone(), veil: None, ..t.item.clone() }))
            .flat_map(|piece| Derived::on(cx.book, cx.drawn_on(), &piece).parts)
            .collect();
        if let Some(rubber) = &self.rubber {
            parts.extend(rubber.rubs(&self.layers(cx).0, cx));
        }
        let at = self.last.or(self.hover);
        match (self.way, self.window(), at) {
            (Erase::Item, _, Some(c)) => {
                parts.extend(look::rubber(c, 2.0 * RUBBER_PX * cx.units_per_px, cx.units_per_px))
            }
            (Erase::Circle, _, Some(c)) => {
                let r = radius(cx);
                parts.extend(look::rubber(c, 2.0 * r, cx.units_per_px));
                parts.push(circle_guide(c, r, cx.units_per_px));
            }
            (Erase::Window, Some(w), _) => parts.push(paint::window(&w, cx.units_per_px, GUIDE)),
            _ => {}
        }
        let hidden = self.taken.iter().map(|t| ItemId(t.item.meta.id.clone())).collect();
        Draft { parts, hidden }
    }

    fn commit(&mut self, cx: &mut Cx) -> Outcome {
        let mut edits = Vec::new();
        let mut free: Vec<ItemId> = self.taken.iter().map(|t| ItemId(t.item.meta.id.clone())).collect();
        let said = cx.free(&mut free);
        let Some(sheet) = cx.book.sheet(cx.sheet) else { return Outcome::default() };
        for t in self.taken.drain(..).filter(|t| free.iter().any(|id| id.0 == t.item.meta.id)) {
            let ink = cx.book.ink(&t.item);
            for body in t.left {
                let id = cx.ids.item(Some(sheet));
                let Ink { pen, layer } = ink.clone();
                edits.push(Edit::Add { sheet: cx.sheet.clone(), id: id.clone(), pen, layer, body });
                // What a rubber went over stays under it.
                if stick(&t.item) || t.item.rubs {
                    let of = ItemId(t.item.meta.id.clone());
                    edits.push(Edit::Above { sheet: cx.sheet.clone(), id: id.clone(), of });
                }
                edits.extend(made::piece(sheet, &t.item, &id));
                edits.push(Edit::Place { sheet: cx.sheet.clone(), id, place: t.item.place });
            }
            edits.push(Edit::Delete { sheet: cx.sheet.clone(), id: ItemId(t.item.meta.id.clone()) });
        }
        edits = tape::deleted(cx.book, edits, |sheet| cx.ids.item(Some(sheet)));
        let (layers, kept) = self.layers(cx);
        if let Some(rubber) = self.rubber.take() {
            edits.extend(rubber.rubbed(layers, cx));
        }
        self.rubbed.clear();
        self.from = None;
        self.last = None;
        let said = said.or(kept);
        Outcome { edits, said, ..Outcome::draft(self.draft(cx)) }
    }

    fn reset(&mut self, cx: Option<&Cx>) -> Outcome {
        self.from = None;
        self.last = None;
        self.taken.clear();
        (self.rubber, self.rubbed) = (None, Vec::new());
        cx.map_or_else(Outcome::clear, |cx| Outcome::draft(self.draft(cx)))
    }
}

impl Tool for Eraser {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::Begin { p, .. } => {
                self.taken.clear();
                self.rubbed.clear();
                self.rubber = (self.way != Erase::Window).then(|| Live::rubber(&p, cx, self.wide(cx)));
                self.from = Some(p.at);
                self.last = Some(p.at);
                self.sweep(p.at, p.at, cx);
                self.rub(p.at, p.at, cx);
                Outcome::draft(self.draft(cx))
            }
            Event::Move { p } => {
                let Some(a) = self.last.replace(p.at) else { return Outcome::default() };
                self.goes(a, &p, cx);
                Outcome::draft(self.draft(cx))
            }
            Event::End { p, .. } => {
                if let Some(a) = self.last.replace(p.at) {
                    self.goes(a, &p, cx);
                }
                self.hover = (p.pointer != Pointer::Touch).then_some(p.at);
                self.commit(cx)
            }
            Event::Hover { p } if self.way != Erase::Window => {
                self.hover = Some(p.at);
                Outcome::draft(self.draft(cx))
            }
            Event::Cancel => self.reset(Some(cx)),
            Event::Settled { .. } | Event::Hover { .. } => Outcome::default(),
        }
    }

    fn abort(&mut self) -> Outcome {
        self.reset(None)
    }

    fn busy(&self) -> bool {
        self.last.is_some()
    }

    /// The window is drawn by dragging; a double tap does not latch it.
    fn latching(&self) -> bool {
        self.way != Erase::Window
    }
}
