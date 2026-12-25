//! Group and ungroup (R4), delete and bring to front, by hand on what is selected and by call on the items named ([`ludwig_book::group`]).

use super::Pad;
use crate::tool::Cx;
use crate::tool::catalogue::LUDWIG;
use ludwig_book::edit::Edit;
use ludwig_book::group;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{Body, GroupId, ItemId, Sheet};

const FEW: &str = "a group is two items or more, not all of one group already";
const NONE: &str = "none of these is in a group";
const BLOCK: &str = "a block is no group: Take apart (TA) makes lines of it";

fn tie(sheet: &Sheet, fresh: ItemId, items: &[ItemId]) -> Result<Vec<Edit>, &'static str> {
    Some(group::tie(sheet, &GroupId(fresh.0), items)).filter(|e| !e.is_empty()).ok_or(FEW)
}

fn dissolve(sheet: &Sheet, items: &[ItemId]) -> Result<Vec<Edit>, &'static str> {
    let block = |id: &ItemId| matches!(sheet.item(id).map(|i| &i.body), Some(Body::View(v)) if v.copy);
    let why = if LUDWIG && items.iter().any(block) { BLOCK } else { NONE };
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
    Ok(items.into_iter().map(|id| Edit::Delete { sheet: cx.sheet.clone(), id }).collect())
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

impl Pad {
    /// Lays what is selected above or under everything else. It stays selected.
    pub(super) fn reorder(&mut self, to: fn(&Sheet, &[ItemId]) -> Vec<Edit>) {
        let (items, said) = self.free();
        let edits = self.book.sheet(&self.sheet).map_or_else(Vec::new, |s| to(s, &items));
        if edits.is_empty() {
            self.refuse("nothing is selected".into());
        } else {
            self.commit_saying(edits, said);
        }
    }

    /// What is selected and may change, and what is said of the rest ([`Cx::free`]).
    pub(super) fn free(&mut self) -> (Vec<ItemId>, Option<String>) {
        let mut items = self.laid();
        let said = self.call_cx(self.entry).free(&mut items);
        (items, said)
    }

    /// Commits, and then says what was left as it is.
    pub(super) fn commit_saying(&mut self, edits: Vec<Edit>, said: Option<String>) -> bool {
        let done = self.commit(edits);
        if let Some(said) = said.filter(|_| done) {
            self.refuse(said);
        }
        done
    }

    /// Ties what is selected, or dissolves its groups. It stays selected.
    pub(super) fn group(&mut self, on: bool) {
        let (items, said) = self.free();
        let Some(sheet) = self.book.sheet(&self.sheet) else { return };
        let edits = match (items.is_empty(), on) {
            (true, _) => Err("nothing is selected"),
            (_, true) => tie(sheet, self.ids.item(Some(sheet)), &items),
            (_, false) => dissolve(sheet, &items),
        };
        match edits {
            Ok(edits) => drop(self.commit_saying(edits, said)),
            Err(why) => self.refuse(why.into()),
        }
    }
}
