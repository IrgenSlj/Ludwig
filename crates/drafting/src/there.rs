//! What a call says of an item that is there: its `item`, and none of what would lay a new one (LC1).

use ludwig_book::edit::Edit;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{Body, Item, ItemId};
use ludwig_plane::path::Path;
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

/// The path that `item` names, as it is drawn now, with its id.
pub(crate) fn path<'c>(fields: &Fields, cx: &'c Cx) -> Result<Option<(&'c str, &'c Path)>, String> {
    match item(fields, &[], cx)? {
        None => Ok(None),
        Some(Item { body: Body::Path(drawn), meta, .. }) => Ok(Some((&meta.id, &drawn.path))),
        Some(item) => Err(format!("`{}` is no path: `item` names one to draw anew", item.meta.id)),
    }
}

/// What `call` lays, or with an `item` that path drawn anew in its place (3.15): it keeps its id, its pen and its layer, and all that
/// is made of it follows.
pub(crate) fn redrawn(
    args: &Value,
    cx: &mut Cx,
    call: impl FnOnce(&Value, &mut Cx) -> Result<Vec<Edit>, String>,
) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let Some(id) = path(&fields, cx)?.map(|(id, _)| ItemId(id.to_owned())) else { return call(args, cx) };
    let anew = call(args, cx)?.into_iter().map(|edit| match edit {
        Edit::Add { sheet, body: Body::Path(body), .. } => Edit::Reshape { sheet, id: id.clone(), path: body.path },
        other => other,
    });
    Ok(anew.collect())
}

/// The names of the fields that say a path's shape, for a call that goes by which of them there are.
pub(crate) fn shape(args: &Value) -> Vec<&str> {
    let Value::Obj(all) = args else { return Vec::new() };
    all.iter().map(|(key, _)| &**key).filter(|key| *key != "item").collect()
}
