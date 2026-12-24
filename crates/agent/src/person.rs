//! What an agent is told of the person beside it (PLAN OC17a): what they have selected, the solid they picked in 3D and the command in
//! their hand, so that "this" needs no question back.

use crate::pad::decode_record;
use crate::port::Refusal;
use ludwig_book::inspect::Laid;
use ludwig_book::model::{Book, PartId, SheetId};
use serde_json::{Value, json};

/// What the page says of the person's `hand` on `open`, told as a look tells things; null where they hold and have selected nothing.
pub(crate) fn told(book: &Book, open: &str, hand: &Value) -> Result<Value, Refusal> {
    let mut person = json!({});
    let sheet = book.sheet(&SheetId(open.to_owned()));
    let mut selected = Vec::new();
    for id in hand["items"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        if let Some(item) = sheet.and_then(|s| s.live().find(|item| item.meta.id == id)) {
            selected.push(decode_record(&Laid::of(book, item))?);
        }
    }
    if !selected.is_empty() {
        person["selected"] = selected.into();
    }
    if let Some(count) = hand["count"].as_u64() {
        person["selected_in_all"] = count.into();
    }
    let solid = &hand["solid"];
    if let Some(part) = solid["part"].as_str().and_then(|id| book.part(&PartId(id.to_owned()))) {
        person["solid"] = json!({"id": part.meta.id, "name": part.def.name, "sheet": part.def.of.0});
        if part.def.places.len() > 1 {
            person["solid"]["place"] = solid["place"].clone();
            person["solid"]["places"] = part.def.places.len().into();
        }
    }
    if let Some(command) = hand["holds"].as_str() {
        person["holds"] = command.into();
    }
    Ok(if person.as_object().is_some_and(serde_json::Map::is_empty) { Value::Null } else { person })
}
