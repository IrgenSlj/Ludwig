//! Sketching over what one sees (V267, V274, ON5). In Ludwig's Sketch a mark never lands on a drawing: the first one lays a
//! sketch over it, and the next ones go on with that. Back in 2D the drawing under it is in hand again. Over a view of the model
//! the sketch is laid as Sketch is pressed, and stays with the place that is looked from: the page paints the model under it.

use super::paper::{Cut, cut};
use super::{Pad, PadError};
use crate::Point2;
use ludwig_book::edit::{self, Edit};
use ludwig_book::frame::Frame;
use ludwig_book::hung::Hung;
use ludwig_book::json::{Out, ToJson};
use ludwig_book::layer::{Layer, LayerDef, LayerId};
use ludwig_book::model::{Anchor, Body, Book, Image, Item, ItemId, Pen, Place, Rect, Sheet, SheetId, SheetKind};
use ludwig_book::placed::{BEHIND, behind, eye_anchor, eye_under, is_block, listed, stack};
use ludwig_book::section::follows;
use ludwig_book::twin;
use ludwig_book::view::Viewport;
use ludwig_ops::modes::{self, Mode};

/// What a new sketch leaves of the window at each edge, of the shorter side.
const MARGIN: f64 = 0.05;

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
        // As it was when the sketch was laid: the whole window, of which the sketch leaves a margin.
        let Rect { min, max } = sheet.head.rect?;
        let half = crate::Vec2::new(min.x.abs().max(max.x.abs()), min.y.abs().max(max.y.abs()));
        let margin = half.x.min(half.y) * MARGIN / (0.5 - MARGIN);
        Some(Self { frame, half: half + crate::Vec2::new(margin, margin) })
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

/// The background of a sketch: the layer that its kept picture lies on, as the list of sketches shows it under it (V284).
#[derive(Clone, Debug, PartialEq)]
pub struct Behind {
    pub layer: LayerId,
    pub hidden: bool,
    pub locked: bool,
    /// A solid changed since it was kept, and the sketch lies over the model or a drawing that follows it (7.8).
    pub old: bool,
}

impl Behind {
    pub(super) fn of(book: &Book, sheet: &Sheet) -> Option<Self> {
        let (picture, l) = kept(book, sheet).find(|(_, l)| l.def.system.as_deref() == Some(BEHIND))?;
        let of_solids = || eye_under(sheet).is_some() || stack(book, &sheet.id()).is_some_and(|(on, _)| follows(on));
        let old = book.parts.iter().any(|p| p.meta.at_ms > picture.meta.at_ms) && of_solids();
        Some(Self { layer: l.id(), hidden: l.def.hidden, locked: l.def.locked, old })
    }
}

impl ToJson for Behind {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("layer", &self.layer.0)
            .field("hidden", &self.hidden)
            .field("locked", &self.locked)
            .field_if(self.old, "old", &self.old);
    }
}

/// The pictures on `sheet` that were kept behind it, each with its layer.
fn kept<'a>(book: &'a Book, sheet: &'a Sheet) -> impl Iterator<Item = (&'a Item, &'a Layer)> {
    sheet.live().filter_map(|i| Some((i, behind(book, i)?)))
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
        let makes = self.mode == Mode::Sketch && modes::on_a_sketch(self.entry.cmd);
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
                let half = self.covers() * (1.0 / scale);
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

    /// Keeps the picture of what showed behind a sketch on it, under its marks and in place of the one before. It lies on a layer of
    /// its own, locked, so no eraser or pick takes it. It may come when another sheet is in hand already: then it is one with the step
    /// before, and what is drawn meanwhile goes on.
    pub(super) fn keep_behind(&mut self, sheet: &str, image: Image, place: Place) -> Result<(), PadError> {
        let on = self.live_sheet(sheet)?;
        if on.head.kind != SheetKind::Trace {
            return Err(PadError::Invalid("what is behind is kept on a sketch: take one in hand"));
        }
        let (sheet, left) = (on.id(), on.id() != self.sheet || on.head.hidden);
        let name = on.head.name.clone();
        if !left {
            self.put_down();
        }
        let edits = self.lay_behind(sheet, &name, image, place);
        self.commit_or_refuse(edits)?;
        if left {
            self.history.join();
        }
        Ok(())
    }

    /// The edits that lay a picture behind the marks of the sketch `name`, on the layer it has for that.
    pub(super) fn lay_behind(&mut self, sheet: SheetId, name: &str, image: Image, place: Place) -> Vec<Edit> {
        let on = self.book.sheet(&sheet);
        let has = on.and_then(|on| Behind::of(&self.book, on)).and_then(|b| self.book.layer(&b.layer));
        let had = has.map(|l| (l.id(), l.def.clone()));
        let before: Vec<ItemId> =
            on.into_iter().flat_map(|on| kept(&self.book, on)).map(|(i, _)| ItemId(i.meta.id.clone())).collect();
        let new = had.is_none();
        let (layer, def) = had.unwrap_or_else(|| {
            let def = LayerDef::new(self.free_for(name, None));
            (self.ids.layer(&self.book), LayerDef { system: Some(BEHIND.to_owned()), of: Some(sheet.clone()), ..def })
        });
        let id = self.ids.item(None);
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
        edits
    }

    /// Lays the sketch once more over itself with its layers and all on them, and goes on with the copy; one undo takes it back.
    pub(super) fn copy_sketch(&mut self, sheet: &str) -> Result<(), PadError> {
        let on = self.live_sheet(sheet)?;
        let (of, name) = (on.id(), self.name_for_a_copy(&on.head.name));
        let id = SheetId(format!("sheet-{}", self.ids.item(None).0));
        let edits = twin::sketch(&self.book, &of, &id, &name, || self.ids.layer(&self.book));
        // The layer in hand is the same one of the copy: they come in one order.
        let picked = self.sketch_layer.as_ref().and_then(|on| self.book.layers_of(&of).position(|l| l.id() == *on));
        self.put_down();
        self.commit_or_refuse(edits.map_err(PadError::Invalid)?)?;
        self.sketch_layer = picked.and_then(|at| self.book.layers_of(&id).nth(at)).map(|l| l.id());
        self.turn_to(id);
        Ok(())
    }

    /// One more file or link on a sketch, last in its list; the same once more changes nothing.
    pub(super) fn hang(&mut self, sheet: &str, thing: Hung) -> Result<(), PadError> {
        let head = &self.live_sheet(sheet)?.head;
        if head.hung.contains(&thing) {
            return Ok(());
        }
        let hung = head.hung.iter().cloned().chain([thing]).collect();
        self.commit_or_refuse(vec![Edit::Hang { sheet: SheetId(sheet.to_owned()), hung }])
    }

    pub(super) fn unhang(&mut self, sheet: &str, at: usize) -> Result<(), PadError> {
        let mut hung = self.live_sheet(sheet)?.head.hung.clone();
        if at >= hung.len() {
            return Err(PadError::Invalid("nothing hangs at that place of the list"));
        }
        hung.remove(at);
        self.commit_or_refuse(vec![Edit::Hang { sheet: SheetId(sheet.to_owned()), hung }])
    }

    /// "Sketch 1 copy", or the next number of that; a copy of a copy is called after the first too.
    fn name_for_a_copy(&self, name: &str) -> String {
        let numbered = name.rsplit_once(' ').filter(|(_, n)| n.parse::<u32>().is_ok());
        let first = numbered.map_or(name, |(copy, _)| copy).strip_suffix(" copy").unwrap_or(name);
        let taken = |name: &str| self.book.sheets.iter().any(|s| !s.head.meta.deleted && s.head.name == name);
        let (mut free, mut n) = (format!("{first} copy"), 1);
        while taken(&free) {
            n += 1;
            free = format!("{first} copy {n}");
        }
        free
    }

    /// What the background of a sketch called `name` is called: the same, with a number where another layer has that name.
    fn free_for(&self, name: &str, own: Option<&LayerId>) -> String {
        let (mut free, mut n) = (name.to_owned(), 1);
        let used = |name: &str| {
            let mut all =
                self.book.layers.iter().filter(|l| !l.meta.deleted && own.is_none_or(|own| own.0 != l.meta.id));
            all.any(|l| l.def.name.eq_ignore_ascii_case(name))
        };
        while used(&free) {
            n += 1;
            free = format!("{name} {n}");
        }
        free
    }

    /// The layer of the background of `sheet`, if nothing of another sheet lies there: it is the sketch's own (ON11).
    fn own_background(&self, sheet: &SheetId) -> Option<&Layer> {
        let behind = Behind::of(&self.book, self.book.sheet(sheet)?)?;
        let there = |i: &Item| self.book.layer_of(i).is_some_and(|l| l.id() == behind.layer);
        let mut others = self.book.sheets.iter().filter(|s| !s.head.meta.deleted && s.id() != *sheet);
        if others.any(|s| s.live().any(there)) {
            return None;
        }
        self.book.layer(&behind.layer)
    }

    /// Called `name`, a sketch has its background called so too.
    pub(super) fn renames_its_background(&self, sheet: &SheetId, name: &str) -> Option<Edit> {
        let layer = self.own_background(sheet)?;
        let id = layer.id();
        let def = LayerDef { name: self.free_for(name, Some(&id)), ..layer.def.clone() };
        (def != layer.def).then_some(Edit::SetLayer { id, def })
    }

    /// A sketch that goes takes its background along. One that says whose it is goes with the sketch in any case
    /// ([`ludwig_book::gone::drawing`]); older ones do not say it.
    pub(super) fn drops_its_background(&self, sheet: &SheetId) -> Option<Edit> {
        self.own_background(sheet)
            .filter(|layer| layer.def.of.is_none())
            .map(|layer| Edit::DeleteLayer { id: layer.id() })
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
        self.unmakes();
    }

    /// Takes the last step back as if it had never been.
    pub(super) fn unmakes(&mut self) {
        let stamp = self.stamp();
        if edit::unmake(&mut self.book, &mut self.history, stamp) {
            self.cut_again(stamp);
            self.book_changed();
            self.scene.sync(&self.book, &self.sheet, &mut self.cache);
            self.changed.chrome = true;
        }
    }

    /// Half of what a new sketch covers, each way, screen px.
    fn covers(&self) -> crate::Vec2 {
        let margin = self.room.x.min(self.room.y) * MARGIN;
        self.room * 0.5 - crate::Vec2::new(margin, margin)
    }

    /// The extent of a new sketch: the window but for a margin, about its middle, and on to `holds` where a mark begins nearer the edge.
    pub(super) fn sketch_size(&self, holds: Option<Point2>) -> Rect {
        let half = self.covers() * (1.0 / self.view.px_per_unit);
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

    pub(super) fn is_ludwig(&self) -> bool {
        std::ptr::eq(self.program, &modes::LUDWIG)
    }
}

/// Whether a mark in Sketch lies over this sheet and not on it: a drawing or a page, and no block, whose copies would not show it.
fn sketched_over(s: &Sheet) -> bool {
    s.head.kind != SheetKind::Trace && !is_block(s)
}
