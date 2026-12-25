//! What a call says of an item that is there: its `item`, and none of what would lay a new one (LC1).

use ludwig_book::json::Fields;
use ludwig_book::model::{Item, ItemId};
use ludwig_sketchbook::tool::Cx;

/// The item `fields` name to change, or `None` where they lay a new one. `new` are the fields that only a new one has.
pub(crate) fn item<'c>(fields: &Fields, new: &[&str], cx: &'c Cx) -> Result<Option<&'c Item>, String> {
    let Some(id) = fields.opt::<String>("item").map_err(|e| e.to_string())? else { return Ok(None) };
    for name in new {
        if let Ok(Some(_)) = fields.get(name) {
            return Err(format!("`item` changes what is there, and `{name}` lays a new one: give one of the two"));
        }
    }
    let there = cx.active().and_then(|s| s.item(&ItemId(id.clone()))).filter(|i| !i.meta.deleted);
    there.map(Some).ok_or_else(|| format!("no item `{id}` on this sheet"))
}
