//! Group and ungroup (R4), delete and bring to front, by hand on what is selected and by call on the items named ([`ludwig_book::group`]).

use super::Pad;
use super::gather::left_out;
use crate::tool::{Cx, and, free};
use ludwig_book::edit::Edit;
use ludwig_book::group;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{Body, GroupId, Item, ItemId, Sheet, SheetId};
use ludwig_book::tape;
use ludwig_ops::CommandSpec;
use ludwig_ops::table::shared as s;

const FEW: &str = "a group is two items or more, not all of one group already";
const NONE: &str = "none of these is in a group";
const BLOCK: &str = "a block is no group: Take apart (TA) makes lines of it";

fn tie(sheet: &Sheet, fresh: ItemId, items: &[ItemId]) -> Result<Vec<Edit>, &'static str> {
    Some(group::tie(sheet, &GroupId(fresh.0), items)).filter(|e| !e.is_empty()).ok_or(FEW)
}

/// What works on lines of another drawing than the one in hand, where all of them are on that.
pub(super) static ANYWHERE: [&CommandSpec; 4] = [&s::GROUP, &s::UNGROUP, &s::TO_FRONT, &s::TO_BACK];

fn dissolve(sheet: &Sheet, items: &[ItemId]) -> Result<Vec<Edit>, &'static str> {
    let block = |id: &ItemId| matches!(sheet.item(id).map(|i| &i.body), Some(Body::View(v)) if v.copy);
    let why = if items.iter().any(block) { BLOCK } else { NONE };
    Some(group::dissolve(sheet, items)).filter(|e| !e.is_empty()).ok_or(why)
}

/// The sheet and the items a call names, all of them on it.
pub(crate) fn named<'a>(args: &Value, cx: &Cx<'a>) -> Result<(&'a Sheet, Vec<ItemId>), String> {
    let items: Vec<String> = Fields::of(args).and_then(|f| f.req("items")).map_err(|e| e.to_string())?;
    let sheet = cx.book.sheet(cx.sheet).ok_or("no sheet is open")?;
    let items: Vec<ItemId> = items.into_iter().map(ItemId).collect();
    match items.iter().find(|id| sheet.item(id).is_none_or(|i| i.meta.deleted)) {
        Some(id) => Err(format!("{} is not on this sheet", id.0)),
        None => Ok((sheet, items)),
    }
}

/// `{"items": [ids]}`: the items named are one group, out of any they were in.
pub(crate) fn tie_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let (sheet, items) = named(args, cx)?;
    Ok(tie(sheet, cx.ids.item(Some(sheet)), &items)?)
}

/// `{"items": [ids]}`: every group one of them is in is dissolved.
pub(crate) fn dissolve_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let (sheet, items) = named(args, cx)?;
    Ok(dissolve(sheet, &items)?)
}

/// `{"items": [ids]}`: they are taken off the sheet, as Delete takes what is selected.
pub(crate) fn delete_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let (_, items) = named(args, cx)?;
    let edits = items.into_iter().map(|id| Edit::Delete { sheet: cx.sheet.clone(), id }).collect();
    Ok(tape::deleted(cx.book, edits, |sheet| cx.ids.item(Some(sheet))))
}

/// Each above everything else on the sheet; they keep the order they lie in.
pub(super) fn front(sheet: &Sheet, items: &[ItemId]) -> Vec<Edit> {
    let ids = sheet.live().map(|i| ItemId(i.meta.id.clone())).filter(|id| items.contains(id));
    ids.map(|id| Edit::Raise { sheet: sheet.id(), id }).collect()
}

/// Each under everything else, in the same way: the last goes first.
pub(super) fn back(sheet: &Sheet, items: &[ItemId]) -> Vec<Edit> {
    let ids: Vec<ItemId> = sheet.live().map(|i| ItemId(i.meta.id.clone())).filter(|id| items.contains(id)).collect();
    ids.into_iter().rev().map(|id| Edit::Lower { sheet: sheet.id(), id }).collect()
}

/// `{"items": [ids]}`.
pub(crate) fn front_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let (sheet, items) = named(args, cx)?;
    Ok(front(sheet, &items))
}

/// `{"items": [ids]}`.
pub(crate) fn back_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let (sheet, items) = named(args, cx)?;
    Ok(back(sheet, &items))
}

/// Whether these lie together at the end that `from_there` starts at, so that sending them there changes nothing.
fn lie_there<'a>(mut from_there: impl Iterator<Item = &'a Item>, items: &[ItemId]) -> bool {
    let held = |i: &Item| items.iter().any(|id| id.0 == i.meta.id);
    from_there.by_ref().take(items.len()).all(held)
}

impl Pad {
    /// Whether the row would change something of what is selected, for the four that do nothing else (V189): their keys are in sight
    /// only then. Every other row can ask for what it needs, and in 3D these lead to the drawing.
    pub(super) fn has_use(&self, row: &CommandSpec) -> bool {
        let Some(of) = ANYWHERE.iter().position(|r| *r == row) else { return true };
        if self.in_space {
            return true;
        }
        let (on, items) = self.drawn_things();
        let Some(sheet) = self.book.sheet(&on).filter(|_| !items.is_empty()) else { return false };
        match of {
            0 => !group::tie(sheet, &GroupId(String::new()), &items).is_empty(),
            1 => !group::dissolve(sheet, &items).is_empty(),
            2 => !lie_there(sheet.live().rev(), &items),
            _ => !lie_there(sheet.live(), &items),
        }
    }

    /// Lays what is selected above or under everything else. It stays selected.
    pub(super) fn reorder(&mut self, to: fn(&Sheet, &[ItemId]) -> Vec<Edit>) {
        let (on, items, said) = self.free_lines();
        let edits = self.book.sheet(&on).map_or_else(Vec::new, |s| to(s, &items));
        if edits.is_empty() {
            self.refuse(said.unwrap_or_else(|| "nothing is selected".into()));
        } else {
            self.commit_saying(edits, said);
        }
    }

    /// What is selected on one drawing and may change, and what is said of the rest, the solids too that are no line of it.
    fn free_lines(&self) -> (SheetId, Vec<ItemId>, Option<String>) {
        let (on, items, locked) = self.free();
        let left = left_out(self.held_things().not_whole(&self.book, &on));
        (on, items, and(left, locked))
    }

    /// What is selected on one drawing and may change, and what is said of the rest ([`Cx::free`]).
    pub(super) fn free(&self) -> (SheetId, Vec<ItemId>, Option<String>) {
        let (on, mut items) = self.drawn_things();
        let said = free(&self.book, &on, &mut items);
        (on, items, said)
    }

    /// Commits, and then says what was left as it is.
    pub(super) fn commit_saying(&mut self, edits: Vec<Edit>, said: Option<String>) -> bool {
        let done = self.commit(edits);
        if let Some(said) = said.filter(|_| done) {
            self.report(said);
        }
        done
    }

    /// Ties what is selected, or dissolves its groups. It stays selected.
    pub(super) fn group(&mut self, ties: bool) {
        let (on, items, said) = self.free_lines();
        let Some(sheet) = self.book.sheet(&on) else { return };
        let edits = match (items.is_empty(), ties) {
            (true, _) => Err("nothing is selected"),
            (_, true) => tie(sheet, self.ids.item(Some(sheet)), &items),
            (_, false) => dissolve(sheet, &items),
        };
        match edits {
            Ok(edits) => drop(self.commit_saying(edits, said)),
            Err(why) => self.refuse(said.unwrap_or_else(|| why.into())),
        }
    }
}
