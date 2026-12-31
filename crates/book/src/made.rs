//! What a thing that is made of another has of it: a piece of a cut line, a copy, an offset. It lies as high over the drawing, so that a
//! command that works on lines as they are seen leaves each at the depth it had.

use crate::edit::Edit;
use crate::group;
use crate::model::{Item, ItemId, Sheet};
use crate::section;

/// The edit that lays `id`, new on the sheet and made of `item`, as high as that lies; none where it lies so already.
pub fn level(sheet: &Sheet, item: &Item, id: &ItemId) -> Option<Edit> {
    let lift = || Edit::Lift { sheet: sheet.id(), id: id.clone(), high: item.high };
    (item.high != section::unsaid(sheet)).then(lift)
}

/// The edits that make `id` what is left or made of `item`: as high, and in its group.
pub fn piece(sheet: &Sheet, item: &Item, id: &ItemId) -> impl Iterator<Item = Edit> + use<> {
    level(sheet, item, id).into_iter().chain(group::kept(&sheet.id(), item, id))
}

/// The edits that make each of `made`, an original with its copy, as its original: as high, and tied as the originals are.
pub fn copies(sheet: &Sheet, made: &[(&Item, ItemId)]) -> Vec<Edit> {
    let mut edits: Vec<Edit> = made.iter().filter_map(|(item, id)| level(sheet, item, id)).collect();
    edits.extend(group::copied(&sheet.id(), made));
    edits
}
