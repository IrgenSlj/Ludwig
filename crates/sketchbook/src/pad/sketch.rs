//! Sketching over what one sees (V267, V274, ON5). In Ludwig's Sketch a mark never lands on a drawing: the first one lays a
//! sketch over it, and the next ones go on with that. Back in 2D the drawing under it is in hand again. Over a view of the model
//! the sketch is laid as Sketch is pressed, and stays with the place that is looked from: the page paints the model under it.

use super::paper::{Cut, cut};
use super::{Pad, PadError};
use crate::Point2;
use crate::tool::catalogue::LUDWIG;
use ludwig_book::edit::{self, Edit};
use ludwig_book::frame::Frame;
use ludwig_book::json::{Out, ToJson};
use ludwig_book::layer::LayerDef;
use ludwig_book::model::{Anchor, Body, Image, Item, ItemId, Pen, Rect, Sheet, SheetId, SheetKind};
use ludwig_book::placed::{eye_anchor, eye_under, is_block, listed};
use ludwig_book::view::Viewport;
use ludwig_ops::modes::{self, Mode};

/// How much of the window a new sketch covers, each way.
const COVERS: f64 = 0.9;

/// The layer of the pictures kept behind sketches.
const BEHIND: &str = "Behind";

/// The view of the model under a sketch, for the page to paint: where it is looked from, and how far the picture goes from its
/// middle, across and up, in the sheet's units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Under {
    frame: Frame,
    half: crate::Vec2,
}

impl Under {
    pub(super) fn of(sheet: &Sheet) -> Option<Self> {
        let frame = *eye_under(sheet)?;
        // As it was when the sketch was laid: the whole window, of which the sketch covers so much.
        let Rect { min, max } = sheet.head.rect?;
        let most = |a: f64, b: f64| a.abs().max(b.abs()) / COVERS;
        Some(Self { frame, half: crate::Vec2::new(most(min.x, max.x), most(min.y, max.y)) })
    }

    pub(super) fn half(self) -> crate::Vec2 {
        self.half
    }
}

impl ToJson for Under {
    fn write(&self, out: &mut Out) {
        out.obj().field("frame", &self.frame).field("half", &[self.half.x, self.half.y]);
    }
}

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

    /// Lays a sketch over the model as the window shows it, `half` of its height being so many units of `frame`; or takes up the
    /// topmost one from the same place that may be drawn on, unless one is wanted `anew`.
    pub(super) fn sketch_view(&mut self, frame: Frame, half: f64, anew: bool) -> Result<(), PadError> {
        if !(self.is_ludwig() && half.is_finite() && half > 0.0) {
            return Err(PadError::Invalid("a sketch over the model needs how much of it the window shows"));
        }
        frame.check().map_err(PadError::Invalid)?;
        self.put_down();
        self.drops_the_sketch(None);
        let from = self.sheet.clone();
        if self.book.sheet(&from).is_some_and(|s| eye_under(s).is_none()) {
            self.before = Some(from.clone());
        }
        let anchor = eye_anchor(frame);
        let (middle, scale) = (Point2::ORIGIN + self.room * 0.5, 0.5 * self.room.y / half);
        let there = |s: &&Sheet| {
            listed(s) && s.head.kind == SheetKind::Trace && s.head.anchor == anchor && !s.head.locked && !s.head.hidden
        };
        match self.book.sheets.iter().rev().find(there).filter(|_| !anew).map(Sheet::id) {
            Some(id) => self.turn_to(id),
            None => {
                let half = self.room * (0.5 * COVERS / scale);
                let rect = Rect { min: Point2::ORIGIN - half, max: Point2::ORIGIN + half };
                self.add_sketch(anchor, rect)?;
                self.laid = Some(Laid { sheet: self.sheet.clone(), from, depth: self.history.depth() });
            }
        }
        self.view = Viewport::new(Point2::ORIGIN, middle, scale);
        self.changed.view = true;
        self.set_mode(Mode::Sketch.id())
    }

    fn add_sketch(&mut self, anchor: Anchor, size: Rect) -> Result<(), PadError> {
        let id = SheetId(format!("sheet-{}", self.ids.item(None).0));
        let name = self.or_next(String::new(), "Sketch", |s| s.head.kind == SheetKind::Trace);
        let mut cut = cut(id.clone(), &anchor, self.blank(SheetKind::Trace), Cut::About(Point2::ORIGIN));
        if let Edit::StyleSheet { rect, .. } = &mut cut {
            *rect = Some(size);
        }
        self.commit_or_refuse(vec![Edit::AddSheet { id: id.clone(), name, kind: SheetKind::Trace, anchor }, cut])?;
        self.turn_to(id);
        Ok(())
    }

    /// Keeps the picture of what shows behind the sketch in hand on it, under its marks and in place of the one before. It lies on a
    /// layer of its own, locked, so no eraser or pick takes it.
    pub(super) fn keep_behind(&mut self, image: Image, at: Point2, across: f64) -> Result<(), PadError> {
        if !(at.is_finite() && across.is_finite() && across > 0.0) {
            return Err(PadError::Invalid("a kept picture lies at a finite point, some px across"));
        }
        self.put_down();
        let Some(on) = self.book.sheet(&self.sheet).filter(|s| s.head.kind == SheetKind::Trace) else {
            return Err(PadError::Invalid("what is behind is kept on a sketch: take one in hand"));
        };
        let (sheet, place, id) = (on.id(), self.view.lay(at, across, image.w.max(1)), self.ids.item(None));
        let had = self.book.layer_named(BEHIND, None).map(|l| (l.id(), l.def.clone()));
        let kept = |i: &&Item| {
            matches!(i.body, Body::Image(_))
                && self.book.layer_of(i).is_some_and(|l| had.as_ref().is_some_and(|h| h.0 == l.id()))
        };
        let before: Vec<ItemId> = on.live().filter(kept).map(|i| ItemId(i.meta.id.clone())).collect();
        let new = had.is_none();
        let (layer, def) = had.unwrap_or_else(|| (self.ids.layer(&self.book), LayerDef::new(BEHIND.to_owned())));
        let shut = LayerDef { hidden: false, locked: true, ..def };
        let (open, to) = (LayerDef { locked: false, ..shut.clone() }, layer.clone());
        let mut edits =
            vec![if new { Edit::AddLayer { id: to, def: open } } else { Edit::SetLayer { id: to, def: open } }];
        edits.extend(before.into_iter().map(|id| Edit::Delete { sheet: sheet.clone(), id }));
        let (pen, body) = (Pen::default(), Body::Image(image));
        edits.extend([
            Edit::Add { sheet: sheet.clone(), id: id.clone(), pen, layer: Some(layer.clone()), body },
            Edit::Place { sheet: sheet.clone(), id: id.clone(), place },
            Edit::Lower { sheet, id },
            Edit::SetLayer { id: layer, def: shut },
        ]);
        self.commit_or_refuse(edits)
    }

    /// Whether the sheet in hand lies over a view of the model.
    pub(super) fn over_the_model(&self) -> bool {
        self.book.sheet(&self.sheet).is_some_and(|s| eye_under(s).is_some())
    }

    /// The step just made on a sketch laid for it is one with the laying: one undo takes both back. Over the model the sketch
    /// stays, as without it there would be another drawing in sight.
    pub(super) fn joins_the_sketch(&mut self) {
        if self.over_the_model() {
            return;
        }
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

    /// Back in 2D: the drawing under the sketch in hand, or from over the model the one that was in hand before.
    pub(super) fn leaves_the_sketch(&mut self) {
        let drawing = |id: &SheetId| self.book.sheet(id).is_some_and(|s| listed(s) && eye_under(s).is_none());
        let under = if self.over_the_model() {
            let topmost = || self.book.sheets.iter().rev().map(Sheet::id).find(drawing);
            let was = self.before.clone().filter(drawing).or_else(topmost);
            was.map(|id| self.lay_over(&id).unwrap_or(id))
        } else {
            self.lay_over(&self.sheet)
        };
        if let Some(id) = under.filter(|_| self.is_ludwig()) {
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
