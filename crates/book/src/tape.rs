//! Paper tape on a sketch (7.1, A8): a strip with torn ends that keeps the marks drawn after it off what lies under it. Taken off, it leaves
//! that place clean. A stencil (7.2, A9) is the same in card: cut all round, with the shape that is to be sprayed cut out of it.
//!
//! A strip is a hatch whose fill is tape, in its place in the order of the sheet. Taking it off changes nothing below: a second one
//! that lies the same, [`Tape::Off`], is added above all. The marks between the two never came to the paper under the tape, those after
//! the second do. So nothing names another item, and an undo, a copy of all of it and two people's changes work as for any marks.
//! Like a rubber, a tape acts on its own layer, as a layer can be hidden, locked or moved alone.
//!
//! What a tape keeps off is never stored. Ink is clipped outside the strip, paint leaves its cells alone.

use crate::Point2;
use crate::collage::{self, Cutout, Texture};
use crate::drawn::{Geom, Part};
use crate::edit::Edit;
use crate::hit::Bounds;
use crate::json::names;
use crate::model::{Body, Book, Fill, Hatch, Item, ItemId, LayerId, Place, Sheet, SheetId};
use crate::pen::{Colour, Opacity, Pen};
use crate::screen::stencil;
use ludwig_math::area::polygon_area;

/// What a strip says: a tape lies there from here on, or no more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tape {
    Lies,
    Off,
}

names!(Tape { Lies: "lies", Off: "off" });

/// The edges of a strip that are torn: its two ends.
const TORN: [[u32; 3]; 2] = [[0, 1, 2], [0, 3, 4]];
/// How near the corners of two strips lie that are the same one, as a share of its length.
const SAME: f64 = 1e-6;

/// What a tape looks like: pale, and a little see-through.
pub fn pen() -> Pen {
    Pen { colour: Some(Colour(0xe6_d9b0)), opacity: Opacity::new(0.85).unwrap_or_default(), ..Pen::default() }
}

/// A tape from `a` to `b`, so wide; none from a point to itself.
pub fn strip(a: Point2, b: Point2, wide: f64, scale: f64) -> Option<Hatch> {
    let long = a.distance(b);
    let side = (b - a).perp() * (wide / (2.0 * long));
    let boundary = vec![a - side, b - side, b + side, a + side];
    let lies = long > 0.0 && boundary.iter().all(|p| p.is_finite());
    lies.then(|| Hatch { fill: Fill::Tape(Tape::Lies), boundary, holes: Vec::new(), spans: Vec::new(), scale })
}

/// What a stencil looks like: oiled card.
pub fn board() -> Pen {
    Pen { colour: Some(Colour(0xd2_ab6b)), opacity: Opacity::new(0.92).unwrap_or_default(), ..Pen::default() }
}

/// A card with this shape cut out of it, so wide around it; none for a shape without a size.
pub fn card(shape: Vec<Point2>, wide: f64, scale: f64) -> Option<Hatch> {
    let all = Bounds::of(shape.iter().copied())?.grow(wide);
    let (low, high) = (all.min, all.max);
    let boundary = vec![low, Point2::new(high.x, low.y), high, Point2::new(low.x, high.y)];
    let holes = vec![shape];
    let lies = boundary.iter().all(|p| p.is_finite()) && polygon_area(&holes[0]) != 0.0;
    lies.then(|| Hatch { fill: Fill::Tape(Tape::Lies), boundary, holes, spans: Vec::new(), scale })
}

/// The paper it is of: a strip is torn at its ends, a card is cut.
fn paper(h: &Hatch) -> Cutout {
    Cutout { texture: Texture::Card, torn: if h.holes.is_empty() { TORN.to_vec() } else { Vec::new() } }
}

/// Why it is no strip, or `None`.
pub(crate) fn fault(h: &Hatch) -> Option<&'static str> {
    (h.boundary.len() != 4 || !h.spans.is_empty())
        .then_some("a tape is a strip of four corners, a stencil a card of four with holes")
}

/// What a strip draws while it lies there; where one was taken off there is nothing to see.
pub(crate) fn parts(h: &Hatch, tape: Tape, pen: Pen, place: &dyn Fn(Point2) -> Point2, k: f64) -> Vec<Part> {
    match tape {
        Tape::Lies => collage::parts(h, &paper(h), pen, place, k),
        Tape::Off => Vec::new(),
    }
}

fn of(item: &Item) -> Option<(&Hatch, Tape)> {
    let Body::Hatch(h) = &item.body else { return None };
    if let Fill::Tape(tape) = h.fill { Some((h, tape)) } else { None }
}

/// Whether a tape keeps it off the paper: what a hand or a pen draws, and not what is laid there.
fn marks(item: &Item) -> bool {
    match &item.body {
        Body::Stroke(_) | Body::Line(_) | Body::Path(_) => item.light.is_none() && item.burn.is_none(),
        Body::Hatch(h) => matches!(h.fill, Fill::Pattern(_) | Fill::Screen(_)),
        _ => false,
    }
}

fn layer(item: &Item) -> Option<&LayerId> {
    item.on.as_ref().map(|on| &on.layer)
}

/// The corners of a strip on the sheet, or of a card, and then those of its holes.
fn corners(h: &Hatch, place: Place) -> impl Iterator<Item = Point2> + '_ {
    h.boundary.iter().chain(h.holes.iter().flatten()).map(move |&p| place.apply(p))
}

/// A tape on a sheet.
struct Strip<'a> {
    /// Its place among the items, and that of the one that takes it off.
    from: usize,
    off: Option<usize>,
    item: &'a Item,
    hatch: &'a Hatch,
}

impl Strip<'_> {
    fn is(&self, item: &Item, h: &Hatch) -> bool {
        let long = self.hatch.boundary.first().zip(self.hatch.boundary.get(1)).map_or(0.0, |(a, b)| a.distance(*b));
        let near = SAME * long * self.item.place.scale();
        let count = |h: &Hatch| h.holes.iter().map(Vec::len).sum::<usize>();
        layer(self.item) == layer(item)
            && count(self.hatch) == count(h)
            && corners(self.hatch, self.item.place).zip(corners(h, item.place)).all(|(a, b)| a.distance(b) <= near)
    }

    /// Whether it lay there as the `nth` item was drawn.
    fn under(&self, nth: usize) -> bool {
        self.from < nth && self.off.is_none_or(|off| nth < off)
    }

    /// Where it covers the paper, as one ring: the way to a hole and back is a line.
    fn outline(&self) -> Vec<Point2> {
        let edge = collage::outline(self.hatch, &paper(self.hatch));
        let rings: Vec<_> = std::iter::once(edge).chain(self.hatch.holes.iter().cloned()).collect();
        stencil(&rings).into_iter().map(|p| self.item.place.apply(p)).collect()
    }
}

/// The tapes among the items of a sheet, which are counted from the bottom up.
pub struct Tapes<'a>(Vec<Strip<'a>>);

impl<'a> Tapes<'a> {
    pub fn among(items: impl Iterator<Item = &'a Item>) -> Self {
        let mut all: Vec<Strip> = Vec::new();
        for (nth, item) in items.enumerate() {
            match of(item) {
                Some((hatch, Tape::Lies)) => all.push(Strip { from: nth, off: None, item, hatch }),
                Some((hatch, Tape::Off)) => {
                    let lying = all.iter_mut().rev().filter(|s| s.off.is_none());
                    lying.filter(|s| s.is(item, hatch)).for_each(|s| s.off = Some(nth));
                }
                None => {}
            }
        }
        Self(all)
    }

    /// Whether the `nth` item is a tape that is not there any more, or what took it off: nobody sees it.
    pub fn gone(&self, nth: usize, item: &Item) -> bool {
        match of(item) {
            Some((_, Tape::Lies)) => self.0.iter().any(|s| s.from == nth && s.off.is_some()),
            Some((_, Tape::Off)) => true,
            None => false,
        }
    }

    /// Those that keep the `nth` item off the paper.
    fn over<'s>(&'s self, nth: usize, on: Option<&'s LayerId>) -> impl Iterator<Item = &'s Strip<'a>> {
        self.0.iter().filter(move |s| s.under(nth) && layer(s.item) == on)
    }

    /// What the tapes do to the `nth` item, as a number: another one, and it shows otherwise.
    pub fn state(&self, nth: usize, item: &Item) -> u64 {
        if self.gone(nth, item) {
            return 1;
        }
        let mix = |h: u64, v: u32| (h ^ u64::from(v)).wrapping_mul(0x0000_0100_0000_01b3);
        let all = self.over(nth, layer(item)).filter(|_| marks(item));
        all.fold(0, |h, s| mix(mix(h ^ 0xcbf2_9ce4_8422_2325, s.item.meta.version), s.item.meta.nonce))
    }

    /// Makes the parts of the `nth` item what shows of them.
    pub fn keep_off(&self, nth: usize, item: &Item, parts: &mut Vec<Part>) {
        if self.gone(nth, item) {
            parts.clear();
        } else if marks(item) {
            self.over(nth, layer(item)).for_each(|s| spare(parts, s.outline()));
        }
    }
}

/// Makes the parts of a mark on its way what shows of them: it lies over all that is on the sheet.
pub fn keep_off(book: &Book, sheet: &SheetId, on: Option<&LayerId>, parts: &mut Vec<Part>) {
    let Some(sheet) = book.sheet(sheet) else { return };
    Tapes::among(sheet.live()).over(usize::MAX, on).for_each(|s| spare(parts, s.outline()));
}

/// Keeps the parts out of a ring: paint by its cells, ink by a clip.
fn spare(parts: &mut Vec<Part>, ring: Vec<Point2>) {
    let (Some(around), Some(own)) = (bounds(parts), Bounds::of(ring.iter().copied())) else { return };
    if !around.overlaps(&own) {
        return;
    }
    let mut ink = false;
    for part in parts.iter_mut() {
        if let Geom::Dry(dry) = &mut part.geom { dry.spares.push(ring.clone()) } else { ink = true }
    }
    if let Some(first) = parts.first().filter(|_| ink) {
        let clip = |ring| Part { geom: Geom::Clip(ring), colour: first.colour };
        let (starts, ends) = (clip(outside(ring, around)), clip(Vec::new()));
        parts.insert(0, starts);
        parts.push(ends);
    }
}

/// The box that all of the parts lie in, with the width of their lines.
fn bounds(parts: &[Part]) -> Option<Bounds> {
    let wide = parts.iter().fold(0.0, |w: f64, p| match p.geom {
        Geom::Lines { width, .. } | Geom::Path { width, .. } => w.max(width),
        Geom::Dots { r, .. } => w.max(2.0 * r),
        _ => w,
    });
    Bounds::of(parts.iter().flat_map(Part::points)).map(|b| b.grow(wide))
}

/// All of a box but what lies inside `ring`, as one line to clip to.
fn outside(ring: Vec<Point2>, around: Bounds) -> Vec<Point2> {
    // A margin, so that no edge of the box comes near the marks.
    let all = around.grow((around.max - around.min).length() * 0.25);
    let (low, high) = (all.min, all.max);
    stencil(&[vec![low, Point2::new(high.x, low.y), high, Point2::new(low.x, high.y)], ring])
}

/// The edits that take a tape off: its counterpart above all, or nothing of it left where no mark came after it.
pub fn off(sheet: &Sheet, item: &Item, stays: impl Fn(&Item) -> bool, id: ItemId) -> Vec<Edit> {
    let on = sheet.id();
    let after = sheet.live().skip_while(|i| i.meta.id != item.meta.id).skip(1);
    let Some((h, _)) = of(item).filter(|_| after.filter(|i| stays(i)).any(|i| marks(i) && layer(i) == layer(item)))
    else {
        return vec![Edit::Delete { sheet: on, id: ItemId(item.meta.id.clone()) }];
    };
    let body = Body::Hatch(Hatch { fill: Fill::Tape(Tape::Off), ..h.clone() });
    let add = Edit::Add { sheet: on.clone(), id: id.clone(), pen: item.pen(), layer: layer(item).cloned(), body };
    vec![add, Edit::Place { sheet: on, id, place: item.place }]
}

/// Has these edits take a tape off where they delete one that lies there with marks over it that stay.
pub fn deleted(book: &Book, edits: Vec<Edit>, mut fresh: impl FnMut(&Sheet) -> ItemId) -> Vec<Edit> {
    let goes: Vec<ItemId> =
        edits.iter().filter_map(|e| if let Edit::Delete { id, .. } = e { Some(id.clone()) } else { None }).collect();
    let stays = |i: &Item| !goes.iter().any(|id| id.0 == i.meta.id);
    let mut out = Vec::with_capacity(edits.len());
    for edit in edits {
        let lying = if let Edit::Delete { sheet, id } = &edit {
            let sheet = book.sheet(sheet);
            sheet.zip(sheet.and_then(|s| s.item(id))).filter(|(sheet, i)| lies(sheet, i))
        } else {
            None
        };
        match lying {
            Some((sheet, item)) => out.extend(off(sheet, item, stays, fresh(sheet))),
            None => out.push(edit),
        }
    }
    out
}

/// Whether it is a tape that lies there still.
pub fn lies(sheet: &Sheet, item: &Item) -> bool {
    let is = matches!(of(item), Some((_, Tape::Lies)));
    is && Tapes::among(sheet.live()).0.iter().any(|s| s.item.meta.id == item.meta.id && s.off.is_none())
}

/// Whether it is a tape or a stencil, or takes one off.
pub fn is(item: &Item) -> bool {
    of(item).is_some()
}

/// The topmost tape that lies at a point of the sheet, of those the hand may take. What is cut out of a card belongs to it here.
pub fn at<'a>(book: &Book, sheet: &'a Sheet, p: Point2) -> Option<&'a Item> {
    let under = |s: &Strip| {
        let ring: Vec<Point2> = s.hatch.boundary.iter().map(|&p| s.item.place.apply(p)).collect();
        s.off.is_none() && !book.passes(sheet.head.left_out(), s.item) && crate::hit::winding(p, &ring) != 0
    };
    Tapes::among(sheet.live()).0.into_iter().rfind(under).map(|s| s.item)
}
