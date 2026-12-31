//! How high over the drawing in hand its lines lie (2.43, V443): from where that is measured, what is as high as the first place it was
//! drawn from, and which line shows at another height under the pointer.

use super::Pad;
use super::sight::Sighted;
use super::values::short;
use crate::Point2;
use crate::tool::Seeks;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::model::SheetId;
use ludwig_book::section;
use ludwig_ops::modes::Mode;
use ludwig_ops::{CommandSpec, Tone};

impl Pad {
    /// The plane from which heights over the drawing in hand are measured; none where that is no view of the model.
    pub(super) fn figure(&self) -> Option<Frame> {
        self.book.sheet(&self.sheet).and_then(section::zero)
    }

    /// Whether the command in hand works level: its places are as high as the first one, wherever they are taken.
    pub(super) fn flat(&self) -> bool {
        let cmd = self.current().cmd;
        cmd.needs.low || !Mode::Solid.profile().runs(cmd)
    }

    /// Whether what it makes is drawn from place to place, and so lies as high as the first one.
    pub(super) fn draws(&self) -> bool {
        self.current().cmd.tone == Tone::Draw
            && if self.tool.busy() { self.places.begun() } else { self.seeks != Seeks::Line }
    }

    /// What is new on the drawing lies as high as the first place it was drawn from. No tool knows of it; one that makes something of
    /// a line says itself how high that lies ([`ludwig_book::made`]).
    pub(super) fn as_high(&self, edits: &[Edit]) -> Vec<Edit> {
        let high = self.places.lies().filter(|_| self.entry.cmd.tone == Tone::Draw);
        high.map_or_else(Vec::new, |high| lifts(&self.sheet, edits, high))
    }

    /// The same of what a call drew on a drawing, whose first place it says ([`crate::tool::Aim::saw`]).
    pub(super) fn as_high_there(
        &self,
        sheet: &SheetId,
        cmd: &CommandSpec,
        took: Option<Point2>,
        edits: &[Edit],
    ) -> Vec<Edit> {
        let on = self.book.sheet(sheet).filter(|_| cmd.tone == Tone::Draw);
        let high = on.zip(took).and_then(|(on, at)| section::height_at(&self.book, on, at));
        high.filter(|high| *high != 0.0).map_or_else(Vec::new, |high| lifts(sheet, edits, high))
    }

    /// How deep a line lies that is drawn on a flat view, where that is not on 0: in hand as its first place, else as what draws the
    /// pointer to it.
    pub(super) fn deep(&self) -> Option<String> {
        if self.in_space || !self.draws() {
            return None;
        }
        let sheet = self.book.sheet(&self.sheet)?;
        let high = if self.tool.busy() {
            self.places.held()?
        } else {
            let at = self.places.sight().filter(|_| self.places.drawn)?.at;
            section::height_at(&self.book, sheet, at)?
        };
        let Frame::Plane { u, v, .. } = section::zero(sheet)? else { return None };
        // Seen from right above, what is nearer to the eye is higher.
        let [near, far] = if u.cross(v).z > 0.5 { ["above", "below"] } else { ["in front", "behind"] };
        let deep = short(high.abs());
        (deep != "0").then(|| format!("{deep} {}", if high > 0.0 { near } else { far }))
    }

    /// How high over the figure the line of the drawing in hand lies that shows under the pointer.
    pub(super) fn lies_there(&mut self, by: &Sighted) -> Option<f64> {
        let met = self.lines_at(&by.seen(), by.hand());
        let sheet = self.book.sheet(&self.sheet)?;
        met.iter().filter(|m| m.sheet == self.sheet).find_map(|m| section::height(sheet, sheet.item(&m.item)?))
    }
}

/// Lifts what these edits add to a sheet so high over its zero.
fn lifts(on: &SheetId, edits: &[Edit], high: f64) -> Vec<Edit> {
    let new = edits.iter().filter_map(|edit| match edit {
        Edit::Add { sheet, id, .. } if sheet == on => Some(id),
        _ => None,
    });
    new.map(|id| Edit::Lift { sheet: on.clone(), id: id.clone(), high: Some(high) }).collect()
}
