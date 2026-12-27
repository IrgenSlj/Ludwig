//! Sketching over what one sees (V267, V274, ON5). In Ludwig's Sketch a mark never lands on a drawing: the first one lays a
//! sketch over it, and the next ones go on with that. Back in 2D the drawing under it is in hand again.

use super::Pad;
use crate::Point2;
use crate::tool::catalogue::LUDWIG;
use ludwig_book::edit;
use ludwig_book::model::{Rect, Sheet, SheetId, SheetKind};
use ludwig_book::placed::{is_block, listed};
use ludwig_ops::modes::{self, Mode};

/// How much of the window a new sketch covers, each way.
const COVERS: f64 = 0.9;

/// A sketch that no one asked for by name: it was laid for the mark that began, or over a view of the model.
#[derive(Clone, Debug)]
pub(super) struct Laid {
    sheet: SheetId,
    /// The sheet that was in hand before.
    from: SheetId,
    /// How many steps there were, with the one that laid it.
    depth: usize,
}

impl Pad {
    /// Takes up the sketch that a mark begun at `p` lies on, where one of a drawing begins in Sketch: the topmost one there that
    /// may be drawn on, or a new one.
    pub(super) fn takes_a_sketch(&mut self, p: Point2) {
        let makes = LUDWIG && self.mode == Mode::Sketch && modes::on_a_sketch(self.entry.cmd);
        let begins = makes && self.is_ludwig() && self.tool.anchor().is_none();
        let Some(on) = self.book.sheet(&self.sheet).filter(|s| begins && sketched_over(s)) else { return };
        let on = on.id();
        let above = self.book.shown(&on).skip_while(|s| s.id() != on).skip(1);
        let free = |s: &&Sheet| s.head.kind == SheetKind::Trace && !s.head.locked;
        let there = above.filter(free).filter(|s| self.scene.paper_holds(&s.head.meta.id, p)).last().map(Sheet::id);
        match there {
            Some(id) => self.turn_to(id),
            // Refused, it has said why, and the drawing takes the mark if it may.
            None => {
                if self.lay_sketch(p).is_ok() {
                    self.laid = Some(Laid { sheet: self.sheet.clone(), from: on, depth: self.history.depth() });
                }
            }
        }
    }

    /// The step just made on a sketch laid for it is one with the laying: one undo takes both back.
    pub(super) fn joins_the_sketch(&mut self) {
        let Some(laid) = self.laid.take() else { return };
        if self.history.depth() == laid.depth + 1 && self.sheet == laid.sheet {
            self.history.join();
        }
    }

    /// Lets go of a sketch that was laid and that nothing came onto, unless it goes on with `to`.
    pub(super) fn drops_the_sketch(&mut self, to: Option<&SheetId>) {
        let Some(laid) = self.laid.take_if(|l| Some(&l.sheet) != to) else { return };
        let empty = self.book.sheet(&laid.sheet).is_some_and(|s| s.live().next().is_none());
        if !empty || self.history.depth() != laid.depth {
            return;
        }
        if self.sheet == laid.sheet {
            self.put_down();
            self.turn_to(laid.from);
        }
        let stamp = self.stamp();
        if edit::unmake(&mut self.book, &mut self.history, stamp) {
            self.book_changed();
            self.scene.sync(&self.book, &self.sheet, &mut self.cache);
            self.changed.chrome = true;
        }
    }

    /// The extent of a new sketch: nine tenths of the window, about its middle, and on to `holds` where a mark begins nearer the edge.
    pub(super) fn sketch_size(&self, holds: Option<Point2>) -> Rect {
        let half = self.room * (0.5 * COVERS / self.view.px_per_unit);
        let (c, s) = (self.view.turn.x.abs(), self.view.turn.y.abs());
        let half = crate::Vec2::new(half.x * c + half.y * s, half.x * s + half.y * c);
        let middle = self.view.to_sheet(Point2::ORIGIN + self.room * 0.5);
        let (min, max) = (middle - half, middle + half);
        let edge = 0.01 * (max.x - min.x);
        holds.map_or(Rect { min, max }, |p| Rect {
            min: Point2::new(min.x.min(p.x - edge), min.y.min(p.y - edge)),
            max: Point2::new(max.x.max(p.x + edge), max.y.max(p.y + edge)),
        })
    }

    /// The drawing or the page that `sheet` lies over, if it is a sketch or was one.
    pub(super) fn lay_over(&self, sheet: &SheetId) -> Option<SheetId> {
        let at = self.book.sheets.iter().position(|s| s.id() == *sheet)?;
        let on = &self.book.sheets[at].head;
        let below = |s: &&Sheet| listed(s) && s.head.kind != SheetKind::Trace && on.anchor.lies_with(&s.head.anchor);
        let found = self.book.sheets[..at].iter().rev().find(below);
        found.filter(|_| on.kind == SheetKind::Trace).map(Sheet::id)
    }

    /// Back in 2D: the drawing under the sketch in hand.
    pub(super) fn leaves_the_sketch(&mut self) {
        if let Some(id) = self.lay_over(&self.sheet).filter(|_| self.is_ludwig()) {
            self.put_down();
            self.turn_to(id);
        }
    }

    fn is_ludwig(&self) -> bool {
        std::ptr::eq(self.program, &modes::LUDWIG)
    }
}

/// Whether a mark in Sketch lies over this sheet and not on it: a drawing or a page, and no block, whose copies would not show it.
fn sketched_over(s: &Sheet) -> bool {
    s.head.kind != SheetKind::Trace && !is_block(s)
}
