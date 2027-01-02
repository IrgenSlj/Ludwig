//! The folders of the lists (V545). A folder is a name on what lies in it, so it is there while something is, and goes with the last of
//! it. Sketches, drawings and the kept views of 3D have them; of layers the systems are it. What is done to a folder is done to all in
//! it, one step to undo.

use super::Pad;
use super::command::PadError;
use ludwig_book::edit::Edit;
use ludwig_book::eye::{Eye, EyeDef, EyeId};
use ludwig_book::gone;
use ludwig_book::json::{Error, Fields, FromJson, Value};
use ludwig_book::model::{Sheet, SheetHead, SheetId};
use ludwig_book::placed::{eye_under, listed};

/// What is done to several rows of the lists at once; absent fields stay as they are.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Together {
    pub sheets: Vec<String>,
    /// The kept views, by their names.
    pub scenes: Vec<String>,
    pub to: Done,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Done {
    /// Given to lie in that folder, or in none.
    Folder(Option<String>),
    /// Hidden and locked, or not: of sheets alone.
    State { hidden: Option<bool>, locked: Option<bool> },
    #[default]
    Delete,
}

impl FromJson for Together {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (hidden, locked) = (f.opt("hidden")?, f.opt("locked")?);
        let to = match (f.get("folder")?.is_some(), hidden.is_some() || locked.is_some(), f.or("delete", false)?) {
            (true, false, false) => Done::Folder(f.opt::<String>("folder")?.filter(|name| !name.trim().is_empty())),
            (false, true, false) => Done::State { hidden, locked },
            (false, false, true) => Done::Delete,
            _ => return Err(Error::new("one of `folder`, `hidden` with `locked`, or `delete`")),
        };
        Ok(Self { sheets: f.or("sheets", Vec::new())?, scenes: f.or("scenes", Vec::new())?, to })
    }
}

impl Pad {
    pub(super) fn together(&mut self, Together { sheets, scenes, to }: Together) -> Result<(), PadError> {
        let sheets =
            sheets.iter().map(|id| Ok(self.live_sheet(id)?.id())).collect::<Result<Vec<SheetId>, PadError>>()?;
        let edits = match &to {
            Done::Folder(folder) => self.files(&sheets, &scenes, folder.as_ref())?,
            Done::State { hidden, locked } => self.states(&sheets, *hidden, *locked),
            Done::Delete => return self.delete_all(&sheets, &scenes),
        };
        if edits.is_empty() {
            return Ok(());
        }
        if matches!(to, Done::State { .. }) && sheets.contains(&self.sheet) {
            self.put_down();
        }
        self.commit_or_refuse(edits)
    }

    /// Those go there that do not lie there yet.
    fn files(&self, sheets: &[SheetId], scenes: &[String], folder: Option<&String>) -> Result<Vec<Edit>, PadError> {
        let elsewhere = |id: &&SheetId| self.book.sheet(id).is_some_and(|s| s.head.folder.as_ref() != folder);
        let filed = |sheet: &SheetId| Edit::FileSheet { sheet: sheet.clone(), folder: folder.cloned() };
        let mut edits: Vec<Edit> = sheets.iter().filter(elsewhere).map(filed).collect();
        for name in scenes {
            let eye = self.scene(name)?;
            if eye.def.folder.as_ref() != folder {
                edits.push(Edit::SetEye { id: eye.id(), def: EyeDef { folder: folder.cloned(), ..eye.def.clone() } });
            }
        }
        edits.extend(self.sorted(scenes, folder));
        Ok(edits)
    }

    /// The views in the order that is the show's, with those of a folder beside each other: what is moved for it, once `scenes` lie in
    /// `folder`.
    fn sorted(&self, scenes: &[String], folder: Option<&String>) -> Vec<Edit> {
        let eyes: Vec<&Eye> = self.book.live_eyes().collect();
        let lies = |eye: &&Eye| {
            let filed = scenes.contains(&eye.def.name);
            if filed { folder.cloned() } else { eye.def.folder.clone() }
        };
        let mut rows: Vec<(Option<String>, Vec<EyeId>)> = Vec::new();
        for eye in &eyes {
            let of = lies(eye);
            match rows.iter_mut().find(|row| row.0.is_some() && row.0 == of) {
                Some(row) => row.1.push(eye.id()),
                None => rows.push((of, vec![eye.id()])),
            }
        }
        let mut now: Vec<EyeId> = eyes.iter().map(|eye| eye.id()).collect();
        let mut edits = Vec::new();
        let mut after = None;
        for (at, id) in rows.into_iter().flat_map(|row| row.1).enumerate() {
            if now[at] != id {
                now.retain(|one| *one != id);
                now.insert(at, id.clone());
                edits.push(Edit::MoveEye { id: id.clone(), after: after.take() });
            }
            after = Some(id);
        }
        edits
    }

    fn states(&self, sheets: &[SheetId], hidden: Option<bool>, locked: Option<bool>) -> Vec<Edit> {
        let heads = sheets.iter().filter_map(|id| Some((id, &self.book.sheet(id)?.head)));
        let state = |(sheet, head): (&SheetId, &SheetHead)| {
            let (hidden, locked) = (hidden.unwrap_or(head.hidden), locked.unwrap_or(head.locked));
            let state = Edit::SheetState { sheet: sheet.clone(), hidden, locked, opacity: head.opacity };
            ((hidden, locked) != (head.hidden, head.locked)).then_some(state)
        };
        heads.filter_map(state).collect()
    }

    /// Deletes sheets, and no solid with them; the last one stays, whatever is sketched over the model. In the place of the one in
    /// hand comes the next one below that stays, or the bottom one.
    fn delete_all(&mut self, sheets: &[SheetId], scenes: &[String]) -> Result<(), PadError> {
        let live = self.book.sheets.iter().filter(|s| listed(s) && eye_under(s).is_none()).map(Sheet::id);
        let live: Vec<SheetId> = live.collect();
        let stays = |id: &&SheetId| !sheets.contains(id);
        if !sheets.is_empty() && !live.iter().any(|id| stays(&id)) {
            return Err(PadError::Invalid("a book keeps at least one sheet"));
        }
        let mut edits = Vec::new();
        for id in sheets {
            edits.extend(gone::drawing(&self.book, id).map_err(|why| PadError::Edit(why.to_string()))?);
            edits.extend(self.drops_its_background(id));
        }
        for name in scenes {
            edits.push(Edit::DeleteEye { id: self.scene(name)?.id() });
        }
        self.put_down();
        self.commit_or_refuse(edits)?;
        if sheets.contains(&self.sheet) {
            let next = match live.iter().position(|id| *id == self.sheet) {
                Some(at) => live[..at].iter().rev().chain(&live[at..]).find(stays).cloned(),
                None => self.top(),
            };
            next.into_iter().for_each(|next| self.turn_to(next));
        }
        Ok(())
    }

    fn scene(&self, name: &str) -> Result<&Eye, PadError> {
        self.book.eye_named(name, None).ok_or(PadError::Invalid("no view is kept by that name"))
    }

    pub(super) fn delete_sheet(&mut self, sheet: &str) -> Result<(), PadError> {
        let id = self.live_sheet(sheet)?.id();
        self.delete_all(&[id], &[])
    }
}
