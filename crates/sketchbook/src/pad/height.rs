//! How high over the drawing in hand its lines lie (2.43, V443): from where that is measured, what is as high as the first place it was
//! drawn from, and which line shows at another height under the pointer.

use super::Pad;
use super::sight::Sighted;
use crate::tool::Seeks;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::model::ItemId;
use ludwig_book::section;
use ludwig_ops::Tone;
use ludwig_ops::modes::Mode;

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
        let Some(high) = self.places.lies().filter(|_| self.entry.cmd.tone == Tone::Draw) else { return Vec::new() };
        let new = edits.iter().filter_map(|edit| match edit {
            Edit::Add { sheet, id, .. } if *sheet == self.sheet => Some(id),
            _ => None,
        });
        let lift = |id: &ItemId| Edit::Lift { sheet: self.sheet.clone(), id: id.clone(), high: Some(high) };
        new.map(lift).collect()
    }

    /// How high over the figure the line of the drawing in hand lies that shows under the pointer.
    pub(super) fn lies_there(&mut self, by: &Sighted) -> Option<f64> {
        let met = self.lines_at(&by.seen(), by.hand());
        let sheet = self.book.sheet(&self.sheet)?;
        met.iter().filter(|m| m.sheet == self.sheet).find_map(|m| section::height(sheet, sheet.item(&m.item)?))
    }
}
