//! The sheet stack as the notebook shows it: rename, show or hide, lock, veil, reorder, delete. Each is one undo
//! step through the same commit as drawing.

use super::Pad;
use super::command::PadError;
use crate::edit::Edit;
use crate::model::{Sheet, SheetId};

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
        self.sheet_edit(Edit::RenameSheet { sheet, name })
    }

    pub(super) fn sheet_state(
        &mut self,
        sheet: &str,
        hidden: Option<bool>,
        locked: Option<bool>,
    ) -> Result<(), PadError> {
        let head = &self.live_sheet(sheet)?.head;
        let (hidden, locked) = (hidden.unwrap_or(head.hidden), locked.unwrap_or(head.locked));
        let sheet = SheetId(head.meta.id.clone());
        if sheet == self.sheet {
            self.put_down();
        }
        self.sheet_edit(Edit::SheetState { sheet, hidden, locked })
    }

    /// Moves a sheet `by` places up the stack (down when negative), stopping at either end.
    pub(super) fn move_sheet(&mut self, sheet: &str, by: i32) -> Result<(), PadError> {
        let id = self.live_sheet(sheet)?.id();
        let others: Vec<SheetId> =
            self.book.sheets.iter().filter(|s| !s.head.meta.deleted && s.id() != id).map(Sheet::id).collect();
        let now = self.book.sheets.iter().filter(|s| !s.head.meta.deleted).position(|s| s.id() == id).unwrap_or(0);
        let to = (now as i64 + i64::from(by)).clamp(0, others.len() as i64) as usize;
        if to == now {
            return Ok(());
        }
        let above = to.checked_sub(1).map(|i| others[i].clone());
        self.sheet_edit(Edit::MoveSheet { sheet: id, above })
    }

    /// Deletes a sheet; the last one stays. The active sheet passes to the one below, or the new bottom.
    pub(super) fn delete_sheet(&mut self, sheet: &str) -> Result<(), PadError> {
        let id = self.live_sheet(sheet)?.id();
        let live: Vec<SheetId> = self.book.sheets.iter().filter(|s| !s.head.meta.deleted).map(Sheet::id).collect();
        if live.len() < 2 {
            return Err(PadError::Invalid("a book keeps at least one sheet"));
        }
        self.put_down();
        self.sheet_edit(Edit::DeleteSheet { sheet: id.clone() })?;
        if self.sheet == id {
            let i = live.iter().position(|s| *s == id).unwrap_or(0);
            self.sheet = live[if i > 0 { i - 1 } else { 1 }].clone();
        }
        Ok(())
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
        if head.hidden {
            Some(format!("{} is hidden", head.name))
        } else if head.locked {
            Some(format!("{} is locked", head.name))
        } else {
            None
        }
    }
}
