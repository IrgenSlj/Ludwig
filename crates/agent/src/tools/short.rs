//! A field's JSON Schema said in one line, as `rows` tells it to a model: how it is written, then what it means. The schema stays
//! what every call is checked against; a model that reads it in full reads the same few forms again and again (PLAN OC11e).

use serde_json::Value;

/// The furthest a number of the drawing goes, which nobody needs to be told.
const FAR: f64 = 1.0e7;

/// The field in one line, as the command `row` takes it: `for` holds what only some commands are told. `parts` are the schemas
/// it may name.
pub(super) fn line(row: &str, schema: &Value, parts: &Value) -> String {
    let mut said = form(schema, parts);
    let own = schema["for"].as_object().and_then(|all| all.iter().find(|(rows, _)| rows.split(' ').any(|r| r == row)));
    let mut between = ": ";
    for means in schema["description"].as_str().into_iter().chain(own.and_then(|(_, means)| means.as_str())) {
        said += between;
        said += means;
        between = " ";
    }
    said
}

fn form(schema: &Value, parts: &Value) -> String {
    if let Some(name) = schema["$ref"].as_str().and_then(|r| r.rsplit('/').next()) {
        return match name {
            "ref" => "point".into(),
            "point" => "[x, y]".into(),
            // These are said once, beside the rows.
            "curve" | "guide" => name.into(),
            _ => form(&parts[name], parts),
        };
    }
    if let Some(any) = schema["anyOf"].as_array() {
        return join(any.iter().map(|s| form(s, parts)), " or ");
    }
    if let Some(values) = schema["enum"].as_array() {
        return join(values.iter().map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned)), " | ");
    }
    match &schema["type"] {
        Value::Array(types) => join(types.iter().filter_map(Value::as_str).map(|t| of(t, schema, parts)), " or "),
        one => of(one.as_str().unwrap_or("any"), schema, parts),
    }
}

/// How a value of one type is written.
fn of(kind: &str, schema: &Value, parts: &Value) -> String {
    match kind {
        "string" => "text".into(),
        "boolean" => "true | false".into(),
        "number" => format!("number{}", bounds(schema)),
        "integer" => format!("whole number{}", bounds(schema)),
        "array" => list(schema, parts),
        "object" => object(schema, parts),
        other => other.into(),
    }
}

fn bounds(schema: &Value) -> String {
    let near = |key: &str| schema[key].as_f64().filter(|n| n.abs() < FAR);
    match (near("minimum"), near("maximum"), near("exclusiveMinimum")) {
        (Some(low), Some(high), _) => format!(", {low} to {high}"),
        (Some(low), None, _) => format!(" from {low}"),
        (None, Some(high), _) => format!(" up to {high}"),
        (None, None, Some(low)) => format!(" above {low}"),
        (None, None, None) => String::new(),
    }
}

fn list(schema: &Value, parts: &Value) -> String {
    let one = form(&schema["items"], parts);
    let times = |n: u64| join((0..n).map(|_| one.clone()), ", ");
    let least = schema["minItems"].as_u64().unwrap_or(0);
    match schema["maxItems"].as_u64() {
        Some(most) if most == least => format!("[{}]", times(most)),
        Some(most) => format!("[{one}, ...], {least} to {most} of them"),
        None => format!("[{}, ...]", times(least.max(1))),
    }
}

/// Its fields, with a `?` where one can be left out, and what each means in brackets.
fn object(schema: &Value, parts: &Value) -> String {
    let needed = |name: &str| schema["required"].as_array().is_some_and(|all| all.iter().any(|n| n == name));
    let field = |(name, schema): (&String, &Value)| {
        let means =
            schema["description"].as_str().map_or_else(String::new, |d| format!(" ({})", d.trim_end_matches('.')));
        format!("{name}{}: {}{means}", if needed(name) { "" } else { "?" }, form(schema, parts))
    };
    format!("{{{}}}", join(schema["properties"].as_object().into_iter().flatten().map(field), ", "))
}

fn join(all: impl Iterator<Item = String>, between: &str) -> String {
    all.collect::<Vec<_>>().join(between)
}
