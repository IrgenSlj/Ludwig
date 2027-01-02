//! Groups (R4): items of a sheet tied so that they are picked and moved as one, whatever layers they lie on. A group is no more
//! than the name its items share, so to take it off them dissolves it. Nothing follows it: a copy of a group is one of its own.

use crate::edit::Edit;
use crate::layer::Layer;
use crate::model::{Book, GroupId, Item, ItemId, Sheet, SheetId};

fn id(item: &Item) -> ItemId {
    ItemId(item.meta.id.clone())
}

fn put(sheet: &SheetId, id: ItemId, group: Option<&GroupId>) -> Edit {
    Edit::Tie { sheet: sheet.clone(), id, group: group.cloned() }
}

/// The items `ids` name, each group among them whole and in the sheet's order. A name that is not there stays, for whoever
/// uses it to refuse.
pub fn whole(sheet: &Sheet, ids: &[ItemId]) -> Vec<ItemId> {
    let tied: Vec<&Item> = sheet.live().filter(|i| i.tied.is_some()).collect();
    let mut out: Vec<ItemId> = Vec::with_capacity(ids.len());
    let mut met: Vec<&Option<GroupId>> = Vec::new();
    for one in ids {
        let Some(item) = tied.iter().find(|i| i.meta.id == one.0) else {
            out.push(one.clone());
            continue;
        };
        if !met.contains(&&item.tied) {
            met.push(&item.tied);
            out.extend(tied.iter().filter(|i| i.tied == item.tied).map(|i| id(i)));
        }
    }
    out
}

/// Leaves in `ids` the items that may change, and says why the others are out: they or their layer are locked, or they are in a group
/// with one that is, for a group does not move in part. In place, as every tool calls it: new lists were 2 KB more.
pub fn free(book: &Book, sheet: &Sheet, ids: &mut Vec<ItemId>) -> Option<String> {
    // Each layer that holds one, `None` for what is locked by itself.
    let (mut stuck, mut by) = (Vec::new(), Vec::<Option<&Layer>>::new());
    for id in &*ids {
        if let Some(item) = sheet.item(id).filter(|i| book.locked(i)) {
            let on = book.layer_of(item).filter(|l| l.def.locked);
            if !by.iter().any(|b| b.map(|l| &l.meta.id) == on.map(|l| &l.meta.id)) {
                by.push(on);
            }
            stuck.push(id.clone());
        }
    }
    let (all, stuck) = (ids.len(), whole(sheet, &stuck));
    ids.retain(|id| !stuck.contains(id));
    let why = match *by {
        [] => return None,
        [Some(layer)] => format!("{} is locked", layer.def.name),
        [None] => if stuck.len() == 1 { "it is locked" } else { "they are locked" }.into(),
        _ if by.contains(&None) => "they or their layers are locked".into(),
        _ => "their layers are locked".into(),
    };
    Some(match all - ids.len() {
        _ if ids.is_empty() => why,
        1 => format!("1 stays as it is: {why}"),
        n => format!("{n} stay as they are: {why}"),
    })
}

/// The edits that tie the items `ids` name in the group `name`, one no item of the sheet has, out of any they were in; none
/// when fewer than two are there or they are one group already.
pub fn tie(sheet: &Sheet, name: &GroupId, ids: &[ItemId]) -> Vec<Edit> {
    let of = ids.first().and_then(|id| sheet.item(id)).and_then(|i| i.tied.as_ref());
    let (mut edits, mut same) = (Vec::new(), true);
    for item in sheet.live() {
        let named = ids.iter().any(|id| id.0 == item.meta.id);
        same &= named == (of.is_some() && item.tied.as_ref() == of);
        if named {
            edits.push(put(&sheet.id(), id(item), Some(name)));
        }
    }
    if edits.len() < 2 || same { Vec::new() } else { edits }
}

/// The edits that dissolve every group one of `ids` is in.
pub fn dissolve(sheet: &Sheet, ids: &[ItemId]) -> Vec<Edit> {
    let mut edits = Vec::new();
    for id in whole(sheet, ids) {
        if sheet.item(&id).is_some_and(|i| i.tied.is_some()) {
            edits.push(put(&sheet.id(), id, None));
        }
    }
    edits
}

/// The edits that tie copies as their originals are: `made` is each original with its copy. A group's first copy names theirs.
pub fn copied(sheet: &SheetId, made: &[(&Item, ItemId)]) -> Vec<Edit> {
    let mut edits = Vec::new();
    for (item, copy) in made {
        let mut same = made.iter().filter(|(i, _)| i.tied.is_some() && i.tied == item.tied);
        if let (Some((_, first)), Some(_)) = (same.next(), same.next()) {
            edits.push(put(sheet, copy.clone(), Some(&GroupId(first.0.clone()))));
        }
    }
    edits
}

/// The edit that ties `id` in the group of that name, as where one thing became many.
pub fn named(sheet: &SheetId, id: ItemId, name: &str) -> Edit {
    put(sheet, id, Some(&GroupId(name.into())))
}

/// The edit that puts `id`, what is left or made of `item`, in its group.
pub fn kept(sheet: &SheetId, item: &Item, id: &ItemId) -> Option<Edit> {
    item.tied.is_some().then(|| put(sheet, id.clone(), item.tied.as_ref()))
}
