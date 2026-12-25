//! An answer without what is as always, which a model reads again and again (PLAN LC8). `inspect` says so in its description. The
//! document's own records stay whole: other programs read those.

use serde_json::{Map, Value};

/// `record`, of an answer that names `sheet`, without the name of its format, a last page's `next_offset`, a `hidden` or `locked`
/// that is false, and what is said twice: a level plane is its `origin` alone, what has a `shape` is a path, and the sheet's own
/// id and what is `of` it is said beside the record. The `length` of a closed outline is its `perimeter`: without `kind: path`
/// beside it a small model took it for the length of the beam that the outline makes (4 times in 5, 2026-12-25).
pub(super) fn plain(mut record: Value, sheet: &str) -> Value {
    if record["active"]["id"] == sheet
        && let Some(active) = record["active"].as_object_mut()
    {
        active.remove("id");
    }
    without(record, sheet)
}

fn without(record: Value, sheet: &str) -> Value {
    match record {
        Value::Array(list) => list.into_iter().map(|one| without(one, sheet)).collect(),
        Value::Object(fields) => {
            let (level, shaped) = (lies_level(&fields), fields.contains_key("shape"));
            let closed = fields.get("shape").is_some_and(|shape| shape == "closed");
            let name = |key: String| if closed && key == "length" { "perimeter".into() } else { key };
            let usual = |key: &str, value: &Value| match key {
                "format" => value.as_str().is_some_and(|name| name.starts_with("ludwig.")),
                "next_offset" => value.is_null(),
                "hidden" | "locked" => *value == false,
                "of" => *value == sheet,
                "u" | "v" => level,
                "kind" => level || shaped && value == "path",
                _ => false,
            };
            let kept = fields.into_iter().filter(|(key, value)| !usual(key, value));
            kept.map(|(key, value)| (name(key), without(value, sheet))).collect()
        }
        one => one,
    }
}

/// A plane whose x and y are the model's.
fn lies_level(plane: &Map<String, Value>) -> bool {
    let along = |key: &str, to: [f64; 3]| {
        let axis = plane.get(key).and_then(Value::as_array);
        axis.is_some_and(|a| a.iter().map(Value::as_f64).eq(to.map(Some)))
    };
    plane.get("kind").is_some_and(|kind| kind == "plane")
        && plane.contains_key("origin")
        && along("u", [1.0, 0.0, 0.0])
        && along("v", [0.0, 1.0, 0.0])
}
