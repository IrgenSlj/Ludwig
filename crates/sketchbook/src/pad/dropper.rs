//! The pen takes its look from what is drawn (V188), in three places. Match properties, the key that stands alone, sets all that is
//! drawn from then on, the layer too. The key under a tool's values sets those values; with something selected it is that which
//! takes the look. The key in the window of a colour sets that colour. The last two wait for one click ([`Command::Like`]) over
//! whatever tool is in hand, so a line in progress goes on after it.
//!
//! [`Command::Like`]: super::Command::Like

use super::Pad;
use crate::Point2;
use crate::gesture::{Button, Phase, PointerInput};
use crate::tool::catalogue::Control;
use crate::tool::talk::Talk;
use crate::tool::{Act, under};
use ludwig_book::json::names;
use ludwig_book::layer::{Layer, Own};
use ludwig_book::model::{Body, Fill, ItemId};
use ludwig_book::paint;
use ludwig_book::pen::{Change, Colour, Outline, Pen};
use ludwig_material::catalogue::Material;
use ludwig_ops::modes::Mode;

/// What the thing clicked sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    /// Every value that the tool in hand has a key for.
    Tool,
    /// The colour, a hatch's fill.
    Colour,
    /// A hatch's outline.
    Outline,
}

names!(Of { Tool: "tool", Colour: "colour", Outline: "outline" });

/// It waits for a click, begun or not.
#[derive(Clone, Copy, Debug)]
pub(super) struct Dropper {
    of: Of,
    from: Option<Point2>,
}

impl Pad {
    /// Waits for what to take the look from, or lets that go.
    pub(super) fn like(&mut self, on: bool, of: Option<Of>) {
        self.look_ends();
        self.zoom_ends();
        match of {
            Some(of) if of != Of::Tool || self.tool.held(&self.sheet).is_none_or(|(on, _)| on != self.sheet) => {
                self.dropper = on.then_some(Dropper { of, from: None });
                self.changed.chrome = true;
            }
            _ => self.act(&Act::Like(on)),
        }
    }

    /// What it waits to set.
    pub(super) fn look_waits(&self) -> Option<Of> {
        self.dropper.map(|d| d.of)
    }

    pub(super) fn look_talk(&self) -> Option<Talk> {
        let of = self.look_waits()?;
        let colour = "Click the thing whose colour to take · Esc lets it go";
        Some(Talk::new(if of == Of::Tool { "Click the thing to copy from · Esc lets it go" } else { colour }))
    }

    /// It waits no more; whether it did.
    pub(super) fn look_ends(&mut self) -> bool {
        let waited = self.dropper.take().is_some();
        self.changed.chrome |= waited;
        waited
    }

    /// Takes the click it waits for from the tool in hand. A press that moves on is nothing, and it goes on waiting.
    pub(super) fn look_input(&mut self, e: &PointerInput) -> bool {
        let Some(Dropper { of, from }) = self.dropper else { return false };
        let Some(from) = from else {
            let begins = e.phase == Phase::Down && e.button == Button::Primary && self.recognizer.idle();
            if begins {
                self.dropper = Some(Dropper { of, from: Some(e.at) });
            }
            return begins;
        };
        if matches!(e.phase, Phase::Up | Phase::Cancel) {
            self.dropper = Some(Dropper { of, from: None });
            if e.phase == Phase::Up && from.distance(e.at) <= e.pointer.slop_px() {
                let p = self.view.to_sheet(e.at);
                let top = under(&mut cx!(self, self.entry), p).into_iter().next();
                match top {
                    Some(id) => {
                        self.look_ends();
                        self.look_of(&id, Some(of));
                    }
                    None => self.refuse("nothing lies there: click the thing to copy from".into()),
                }
            }
        }
        true
    }

    /// The pen takes the colour of what lies on top there, if anything does.
    pub(super) fn colour_under(&mut self, at: Point2) {
        let p = self.view.to_sheet(at);
        if let Some(id) = under(&mut cx!(self, self.entry), p).into_iter().next() {
            self.look_of(&id, Some(Of::Colour));
        }
    }

    /// The pen takes the look of the item: all of it and its layer, or only what `of` names.
    pub(super) fn look_of(&mut self, id: &ItemId, of: Option<Of>) {
        let Some(item) = self.book.sheet(&self.sheet).and_then(|s| s.item(id)) else { return };
        let (pen, now) = (self.book.pen(item), self.style());
        let outlined = pen.outline.line().map(Outline::Ink);
        match of {
            Some(Of::Colour) if matches!(pen.outline, Outline::Alone(_)) => return self.change(Change::Bare),
            Some(Of::Colour) => return self.change(Change::Colour(seen(pen, now.pen))),
            Some(Of::Outline) => {
                let line = outlined.unwrap_or_else(|| Outline::Ink(seen(pen, now.pen)));
                return self.change(Change::Outline(line));
            }
            Some(Of::Tool) | None => {}
        }
        let note = matches!(item.body, Body::Note(_));
        let sets = |control| of.is_none() || self.entry.kind.controls().contains(&control);
        // The colour is the one seen, whatever medium the tool in hand draws in; a note's size is its lettering.
        let mut to = if of.is_none() { self.style } else { now };
        if sets(Control::Size) && !note {
            to.pen.size = pen.size;
        }
        if sets(Control::Dash) && !note {
            to.pen.dash = pen.dash;
        }
        if sets(Control::Colour) {
            to.pen.colour = seen(pen, to.pen);
        }
        if sets(Control::Opacity) {
            to.pen.opacity = pen.opacity;
        }
        if let Body::Hatch(h) = &item.body {
            if sets(Control::Outline) {
                to.pen.outline = pen.outline;
            }
            match &h.fill {
                Fill::Pattern(pattern) if sets(Control::Pattern) => to.pattern = *pattern,
                Fill::Section(s) if sets(Control::Material) => {
                    to.material = Material::ALL.into_iter().find(|m| m.name() == s.material).unwrap_or(to.material);
                }
                _ => {}
            }
        }
        if of.is_some() {
            return self.wear(to);
        }
        let free = |l: &&Layer| self.mode != Mode::Sketch && l.closed(self.book.drawn_on(&self.sheet).left).is_none();
        let own = item.on.as_ref().map_or_else(Own::default, |on| on.own);
        let layer = self.book.layer_of(item).filter(free).map(Layer::id);
        if layer.is_some() {
            self.layer.clone_from(&layer);
            self.own = (layer, own);
        }
        self.style = to;
        self.changed.chrome = true;
    }
}

/// The colour that `pen` shows, for a pen that may be of another medium: the medium's own where they are the same.
fn seen(pen: Pen, on: Pen) -> Option<Colour> {
    pen.colour.or_else(|| (pen.medium != on.medium).then(|| Colour(paint::colour(pen).0 >> 8)))
}
