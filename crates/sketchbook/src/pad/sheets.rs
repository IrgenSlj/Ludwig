//! The sheet stack as the notebook shows it: rename, show or hide, lock, opacity, reorder, delete. Each is one undo
//! step through the same commit as drawing. Also the sheet the pad works on, and what keeps a tool off it: a pad
//! never draws where the drawing would not show.

use super::Pad;
use super::command::PadError;
use super::zoom::shown_whole;
use crate::Point2;
use crate::tool::Act;
use crate::tool::writer::NOT_LETTERED;
use ludwig_book::edit::Edit;
use ludwig_book::gone;
use ludwig_book::model::{Anchor, Sheet, SheetHead, SheetId};
use ludwig_book::placed::{eye_under, listed, stands};
use ludwig_book::title::{self, Title};
use ludwig_book::view::Viewport;
use ludwig_ops::modes::Mode;
use ludwig_plane::letter;

/// A view of the solids that a tool opened as it made it.
pub(super) struct Opened {
    pub sheet: SheetId,
    /// The drawing in hand before: an undo goes back to it.
    pub from: SheetId,
    /// The host has not drawn it yet; once it has, all of it comes in sight.
    pub empty: bool,
}

/// Which sheets lie with each other, and so share one view: what they are anchored to, and the page of a set.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stack {
    on: Anchor,
    page: Option<SheetId>,
}

impl Stack {
    fn is(&self, other: &Stack) -> bool {
        self.page == other.page && self.on.lies_with(&other.on)
    }
}

/// Whether it is a floor plan: a drawing in the model, seen from above.
pub(super) fn is_plan(sheet: &Sheet) -> bool {
    stands(sheet) && matches!(&sheet.head.anchor, Anchor::View { frame, .. } if frame.faces() == Some(true))
}

impl Pad {
    pub(super) fn live_sheet(&self, id: &str) -> Result<&Sheet, PadError> {
        let id = SheetId(id.to_owned());
        self.book.sheet(&id).filter(|s| !s.head.meta.deleted).ok_or(PadError::NoSheet(id.0))
    }

    /// Commits one sheet edit, or says why not.
    fn sheet_edit(&mut self, edit: Edit) -> Result<(), PadError> {
        self.commit_or_refuse(vec![edit])
    }

    /// Commits edits as one step, or says why not.
    pub(super) fn commit_or_refuse(&mut self, edits: Vec<Edit>) -> Result<(), PadError> {
        if self.commit(edits) {
            Ok(())
        } else {
            Err(PadError::Edit(self.notice.as_ref().map(|n| n.text.clone()).unwrap_or_default()))
        }
    }

    pub(super) fn rename_sheet(&mut self, sheet: &str, name: String) -> Result<(), PadError> {
        let name = name.trim().to_owned();
        if name.is_empty() {
            return Err(PadError::Invalid("a sheet needs a name"));
        }
        let sheet = self.live_sheet(sheet)?.id();
        let along = self.renames_its_background(&sheet, &name);
        let edits = std::iter::once(Edit::RenameSheet { sheet: sheet.clone(), name }).chain(along);
        self.commit_or_refuse(edits.collect())?;
        self.tell_unlettered(&sheet);
        Ok(())
    }

    pub(super) fn title_sheet(&mut self, sheet: &str, title: Option<Title>) -> Result<(), PadError> {
        let sheet = self.live_sheet(sheet)?.id();
        self.sheet_edit(Edit::TitleSheet { sheet: sheet.clone(), title })?;
        self.tell_unlettered(&sheet);
        Ok(())
    }

    /// Says so when the title block of `sheet` holds words the lettering cannot set; they are kept.
    fn tell_unlettered(&mut self, sheet: &SheetId) {
        let said = self.book.sheet(sheet).and_then(|s| title::said(&self.book, s));
        if said.into_iter().flatten().any(|(_, words)| letter::width(&words, 1.0).is_err()) {
            self.refuse(NOT_LETTERED.into());
        }
    }

    pub(super) fn sheet_state(
        &mut self,
        sheet: &str,
        [hidden, locked]: [Option<bool>; 2],
        opacity: Option<f64>,
        below: Option<f64>,
        sun: Option<[f64; 2]>,
    ) -> Result<(), PadError> {
        let head = &self.live_sheet(sheet)?.head;
        let (hidden, locked) = (hidden.unwrap_or(head.hidden), locked.unwrap_or(head.locked));
        let opacity = opacity.unwrap_or(head.opacity);
        let sheet = SheetId(head.meta.id.clone());
        if sheet == self.sheet && (hidden, locked) != (head.hidden, head.locked) {
            self.put_down();
        }
        let below = below.map(|below| Edit::Below { sheet: sheet.clone(), below });
        let light = sun.map(|sun| Edit::Sun { sheet: sheet.clone(), sun });
        let state = Edit::SheetState { sheet, hidden, locked, opacity };
        self.commit_or_refuse([state].into_iter().chain(below).chain(light).collect())
    }

    /// Moves a sheet `by` places up the stack (down when negative), stopping at either end.
    pub(super) fn move_sheet(&mut self, sheet: &str, by: i32) -> Result<(), PadError> {
        let id = self.live_sheet(sheet)?.id();
        let others: Vec<SheetId> =
            self.book.sheets.iter().filter(|s| listed(s) && s.id() != id).map(Sheet::id).collect();
        let now = self.book.sheets.iter().filter(|s| listed(s)).position(|s| s.id() == id).unwrap_or(0);
        let to = (now as i64 + i64::from(by)).clamp(0, others.len() as i64) as usize;
        if to == now {
            return Ok(());
        }
        let above = to.checked_sub(1).map(|i| others[i].clone());
        self.sheet_edit(Edit::MoveSheet { sheet: id, above })
    }

    /// Deletes a sheet, and no solid with it; the last one stays, whatever is sketched over the model. The active sheet passes to the
    /// one below, or the new bottom.
    pub(super) fn delete_sheet(&mut self, sheet: &str) -> Result<(), PadError> {
        let id = self.live_sheet(sheet)?.id();
        let live = self.book.sheets.iter().filter(|s| listed(s) && eye_under(s).is_none()).map(Sheet::id);
        let live: Vec<SheetId> = live.collect();
        if live.iter().all(|s| *s == id) {
            return Err(PadError::Invalid("a book keeps at least one sheet"));
        }
        let mut edits = gone::drawing(&self.book, &id).map_err(|why| PadError::Edit(why.to_string()))?;
        edits.extend(self.drops_its_background(&id));
        self.put_down();
        self.commit_or_refuse(edits)?;
        if self.sheet == id {
            let next = match live.iter().position(|s| *s == id) {
                Some(i) => live.get(if i > 0 { i - 1 } else { 1 }).cloned(),
                None => self.top(),
            };
            next.into_iter().for_each(|next| self.turn_to(next));
        }
        Ok(())
    }

    /// Works on `id` if the book has it live; else on what a sketch lay over, or on [`Self::top`]. The one rule for the sheet a pad works on
    /// after a load, an undo or a stored record.
    pub(super) fn work_on(&mut self, id: SheetId) {
        let live = self.book.sheet(&id).is_some_and(|s| !s.head.meta.deleted);
        let id = if live { Some(id) } else { self.lay_over(&id).or_else(|| self.top()) };
        if let Some(id) = id.filter(|id| *id != self.sheet) {
            self.turn_to(id);
        }
    }

    /// The drawing that a tool opened the sheet in hand from, if that is still there.
    fn opened_from(&self) -> Option<SheetId> {
        let from = &self.led.as_ref().filter(|o| o.sheet == self.sheet)?.from;
        self.book.sheet(from).filter(|s| listed(s)).map(Sheet::id)
    }

    /// Whether the sheet in hand is one of the project's, and no sheet of outlines that a solid was opened on.
    pub(super) fn on_a_drawing(&self) -> bool {
        self.book.sheet(&self.sheet).is_some_and(listed)
    }

    /// Goes on with the sheet in hand after a step, or with another when that took it away: from the book, or from the drawings.
    pub(super) fn stay(&mut self, drawing: bool) {
        if drawing && !self.on_a_drawing() {
            if let Some(id) = self.opened_from().or_else(|| self.top()) {
                self.turn_to(id);
            }
            return;
        }
        self.work_on(self.sheet.clone());
    }

    /// The stack the active sheet lies in.
    fn stack(&self) -> Stack {
        Stack { on: self.anchor().clone(), page: self.book.page_of(&self.sheet).map(Sheet::id) }
    }

    /// The tool in hand goes down for another drawing. What is picked is of no drawing alone: it stays so (V437), but in Sketch, where
    /// each page is a work of its own.
    pub(super) fn leaves_drawing(&mut self) {
        if self.picks() && self.mode != Mode::Sketch && self.status.editing.is_none() {
            self.release();
        } else {
            self.put_down();
        }
    }

    /// Works on `id`. The sheets of another stack than its own leave the screen, and the view goes back to where it was on
    /// this one; the first time, all that is on the sheet is in sight.
    pub(super) fn turn_to(&mut self, id: SheetId) {
        let was = self.stack();
        if self.book.sheet(&self.sheet).is_some_and(is_plan) {
            self.plan = Some(self.sheet.clone());
        }
        let from = std::mem::replace(&mut self.sheet, id.clone());
        self.comes_in_sight(&id);
        self.places.forget();
        self.changed.chrome = true;
        let now = self.stack();
        if now.is(&was) {
            // Another view of the same plane may show other sheets.
            self.scene.sync(&self.book, &self.sheet, &mut self.cache);
            return self.comes_along(from);
        }
        self.away.retain(|(on, _)| !on.is(&was));
        self.away.push((was, self.view));
        match self.away.iter().find(|(on, _)| on.is(&now)) {
            // The window may have another size by now.
            Some((_, view)) if !self.book.sheet(&self.sheet).is_some_and(|s| shown_whole(&s.head)) => {
                self.view = Viewport { at: self.view.at, ..*view }
            }
            _ => self.open_view(),
        }
        self.changed.view = true;
        self.scene.sync(&self.book, &self.sheet, &mut self.cache);
        self.comes_along(from);
    }

    /// What is picked, and what was for the last command, is as the drawing in hand has it now.
    fn comes_along(&mut self, from: SheetId) {
        self.things = std::mem::take(&mut self.things).on(&self.book, &from, &self.sheet);
        let out = self.tell(&Act::Turned(from));
        self.apply(out);
    }

    /// The topmost sheet that shows, or the topmost one if none shows. One over a view of the model is turned to only by hand.
    pub(super) fn top(&self) -> Option<SheetId> {
        let live = || self.book.sheets.iter().rev().filter(|s| listed(s) && eye_under(s).is_none());
        live().find(|s| !s.head.hidden).or_else(|| live().next()).map(|s| s.id())
    }

    /// The topmost opaque paper over the active sheet at this point, using the same outline the painter shows.
    fn cover(&self, p: Point2) -> Option<&SheetHead> {
        let above = self.book.shown(&self.sheet).skip_while(|s| s.head.meta.id != self.sheet.0).skip(1);
        above.map(|s| &s.head).filter(|h| h.covers()).filter(|h| self.scene.paper_holds(&h.meta.id, p)).last()
    }

    /// Why the active tool may not begin at `p`: [`Self::blocked`], or a paper above that would hide the drawing. A
    /// line begun where the active sheet shows goes on over any paper that is not locked.
    pub(super) fn barred_at(&self, p: Point2) -> Option<String> {
        self.blocked().or_else(|| {
            let on = |c: &&SheetHead| self.tool.crosses_papers() && !c.locked;
            let cover = self.cover(p).filter(|c| self.entry.cmd.needs.writable && !on(c))?;
            let name = &self.book.sheet(&self.sheet)?.head.name;
            Some(format!("{name} is under {}", cover.name))
        })
    }

    /// Why the active tool may not draw on the active sheet now, if it may not.
    pub(super) fn blocked(&self) -> Option<String> {
        let head = &self.book.sheet(&self.sheet)?.head;
        let needs = self.entry.cmd.needs;
        if needs.scale && head.anchor.world_per_unit().is_none() {
            return Some(format!("{} is not to scale", head.name));
        }
        if !needs.writable {
            return None;
        }
        if needs.selection && !self.gathering && self.status.grid_lines.is_empty() && self.holds_none() {
            return Some("nothing is selected".into());
        }
        if head.hidden {
            Some(format!("{} is hidden", head.name))
        } else if head.locked {
            Some(format!("{} is locked", head.name))
        } else {
            self.shut()
        }
    }
}
