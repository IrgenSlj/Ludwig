//! A copy of a block that was taken apart, a copy again (G10). It is still on the sheet, deleted, and what its block shows tells
//! which lines were its own: those that lie as they did. What has changed since is no longer of the block, and stays.

use super::{again as dimensions, carried, lay};
use crate::refs::CurveRef;
use crate::restore::Whole;
use ludwig_book::edit::Edit;
use ludwig_book::model::{Body, Item, ItemId, Sheet};
use ludwig_book::{group, placed};
use ludwig_plane::place::Motion;
use ludwig_sketchbook::tool::Cx;

/// A line of the sheet with the item of the block that it was.
type Left<'a> = Vec<(&'a Item, ItemId)>;

pub(crate) fn again(cx: &mut Cx, sheet: &Sheet, items: &[ItemId]) -> Option<Whole> {
    // The copy that most of is left, what is left of it, and how many lines it had.
    let mut best: Option<(&Item, Left, usize)> = None;
    for was in sheet.items.iter().filter(|i| i.meta.deleted && matches!(&i.body, Body::View(v) if v.copy)) {
        let made = placed::apart(cx.book, was);
        let mut left: Left = Vec::new();
        for one in &made {
            let Ok(one) = carried(one, &Motion::IDENTITY) else { continue };
            let same = |i: &&Item| {
                i.place == one.place && i.body == one.body && left.iter().all(|(l, _)| l.meta.id != i.meta.id)
            };
            if let Some(item) = sheet.live().find(same) {
                left.push((item, ItemId(one.meta.id.clone())));
            }
        }
        let picked = left.iter().any(|(l, _)| items.iter().any(|id| id.0 == l.meta.id));
        if picked && 2 * left.len() >= made.len() && best.as_ref().is_none_or(|(_, b, _)| left.len() > b.len()) {
            best = Some((was, left, made.len()));
        }
    }
    let (was, left, all) = best?;
    let id = cx.ids.item(Some(sheet));
    let mut edits: Vec<Edit> =
        left.iter().map(|(i, _)| Edit::Delete { sheet: sheet.id(), id: ItemId(i.meta.id.clone()) }).collect();
    edits.extend(lay(cx, &sheet.id(), id.clone(), was.clone()));
    edits.extend(group::kept(&sheet.id(), was, &id));
    let now = |c: &CurveRef| {
        let (_, of) = left.iter().find(|(i, _)| i.meta.id == c.item.0)?;
        Some(CurveRef { item: of.clone(), ..c.clone() })
    };
    edits.extend(dimensions(cx, sheet, None, Some(&id), now));
    let name = match &was.body {
        Body::View(v) => cx.book.sheet(&v.of).map(|s| &*s.head.name),
        _ => None,
    };
    let mut said = format!("a copy of {} again", name.unwrap_or("its block"));
    let (back, stay) =
        (all - left.len(), items.iter().filter(|id| left.iter().all(|(l, _)| l.meta.id != id.0)).count());
    if back > 0 {
        said += &format!("; {back} that had changed or gone are as in the block");
    }
    if stay > 0 {
        said += &format!("; {stay} picked that are not as they were stay on the sheet");
    }
    Some((edits, said))
}
