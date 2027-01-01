//! Paper tape by hand: a drag lays a strip, a tap on one that lies there takes it off ([`ludwig_book::tape`]).
//!
//! It is as wide as the circle eraser's circle is set, and on the screen it has that width at any zoom, as a pen's line has. While
//! the hand hovers, the tape that a tap would take off has an outline.

use super::{Cx, Draft, Event, Outcome, Tool};
use crate::Point2;
use ludwig_book::edit::Edit;
use ludwig_book::model::{Body, Hatch, Item, ItemId};
use ludwig_book::paint::{Geom, Part};
use ludwig_book::tape;

/// How wide a tape is at size 1, screen px: a narrow roll, 12 mm at true size.
pub(crate) const WIDE_PX: f64 = 45.0;

#[derive(Clone, Debug, Default)]
pub struct Taper {
    /// Where the strip on its way begins.
    from: Option<Point2>,
}

fn shows(parts: Vec<Part>) -> Outcome {
    Outcome::draft(Draft { parts, hidden: Vec::new() })
}

/// The tape under `p`.
pub(super) fn lying<'a>(cx: &Cx<'a>, p: Point2) -> Option<&'a Item> {
    tape::at(cx.book, cx.book.sheet(cx.sheet)?, p)
}

impl Taper {
    pub fn new() -> Self {
        Self::default()
    }

    fn strip(&self, to: Point2, cx: &Cx) -> Option<Hatch> {
        tape::strip(self.from?, to, WIDE_PX * cx.style.radius.factor() * cx.units_per_px, cx.units_per_px)
    }

    fn shown(&self, to: Point2, cx: &Cx) -> Outcome {
        let parts = self.strip(to, cx).map(|h| ludwig_book::paint::hatch(&h, tape::pen(), &|p| p, 1.0));
        shows(parts.unwrap_or_default())
    }

    /// The tape that a tap would take off, outlined.
    pub(super) fn hovers(p: Point2, cx: &Cx) -> Outcome {
        let outline = |item: &Item| {
            let Body::Hatch(h) = &item.body else { return Vec::new() };
            let ring = h.boundary.iter().map(|&p| item.place.apply(p)).collect();
            vec![Part { geom: Geom::Frame(ring), colour: super::eraser::GUIDE }]
        };
        shows(lying(cx, p).map(outline).unwrap_or_default())
    }

    pub(super) fn take_off(p: Point2, cx: &mut Cx) -> Outcome {
        let Some((sheet, item)) = cx.book.sheet(cx.sheet).zip(lying(cx, p)) else { return Outcome::clear() };
        let mut ids: Vec<ItemId> = vec![ItemId(item.meta.id.clone())];
        if let Some(said) = cx.free(&mut ids) {
            return Outcome { said: Some(said), ..Outcome::clear() };
        }
        let id = cx.ids.item(Some(sheet));
        Outcome::commit(tape::off(sheet, item, |_| true, id))
    }
}

impl Tool for Taper {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::Begin { p, .. } => {
                self.from = Some(p.at);
                Outcome::default()
            }
            Event::Move { p } => self.shown(p.at, cx),
            Event::End { p, tap: Some(_) } => {
                self.from = None;
                Self::take_off(p.at, cx)
            }
            Event::End { p, tap: None } => {
                let strip = self.strip(p.at, cx);
                self.from = None;
                let Some(strip) = strip else { return Outcome::clear() };
                let id = cx.ids.item(cx.book.sheet(cx.sheet));
                let (sheet, layer) = (cx.sheet.clone(), cx.layer.clone());
                Outcome::commit(vec![Edit::Add { sheet, id, pen: tape::pen(), layer, body: Body::Hatch(strip) }])
            }
            Event::Hover { p } => Self::hovers(p.at, cx),
            Event::Cancel => self.abort(),
            Event::Settled { .. } => Outcome::default(),
        }
    }

    fn abort(&mut self) -> Outcome {
        self.from = None;
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        self.from.is_some()
    }

    /// Two quick taps take off two tapes that lie on each other.
    fn latching(&self) -> bool {
        false
    }
}
