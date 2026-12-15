//! JSON values checked against the JSON Schema (2020-12) subset the tools are written in, so a model's bad argument
//! is refused with its place before a document reads it ([`check`]), and our own schemas stay inside the subset
//! ([`audit`]). Local references only: `{"$ref": "#/$defs/<name>"}` into the schema's root.

use serde_json::{Map, Value};

/// The keywords the subset reads; annotations (`title`, `description`, `examples`, `default`) are skipped.
pub const KEYWORDS: [&str; 20] = [
    "$ref",
    "$defs",
    "type",
    "properties",
    "required",
    "additionalProperties",
    "items",
    "minItems",
    "maxItems",
    "minLength",
    "minimum",
    "maximum",
    "exclusiveMinimum",
    "exclusiveMaximum",
    "enum",
    "anyOf",
    "title",
    "description",
    "examples",
    "default",
];

/// The first way `value` fails `schema`, as `` `refs[1].curve`: an object `` from `at`. References resolve in
/// `defs`, the root's `$defs`.
pub fn check_at(defs: Option<&Value>, schema: &Value, value: &Value, at: &str) -> Result<(), String> {
    Checker { defs }.node(schema, value, at)
}

/// [`check_at`] with the schema as its own root.
pub fn check(schema: &Value, value: &Value) -> Result<(), String> {
    check_at(schema.get("$defs"), schema, value, "")
}

/// Why `schema`, a root, leaves the subset: an unknown keyword, an open `additionalProperties` that is not `false`,
/// a required name that is not a property, or a reference that does not resolve.
pub fn audit(schema: &Value) -> Result<(), String> {
    walk(schema.get("$defs"), schema, "#")
}

struct Checker<'a> {
    defs: Option<&'a Value>,
}

impl Checker<'_> {
    fn node(&self, s: &Value, v: &Value, at: &str) -> Result<(), String> {
        if let Some(r) = s.get("$ref") {
            self.node(resolve(self.defs, r)?, v, at)?;
        }
        if let Some(Value::Array(forms)) = s.get("anyOf") {
            self.any(forms, v, at)?;
        }
        if let Some(t) = s.get("type").and_then(Value::as_str)
            && !typed(t, v)
        {
            return Err(fail(at, noun(t)));
        }
        if let Some(Value::Array(e)) = s.get("enum")
            && !e.iter().any(|x| same(x, v))
        {
            let e: Vec<_> = e.iter().map(Value::to_string).collect();
            return Err(fail(at, format!("one of {}", e.join(", "))));
        }
        match v {
            Value::Object(m) => self.object(s, m, at),
            Value::Array(items) => self.array(s, items, at),
            Value::Number(n) => number(s, n.as_f64().unwrap_or(f64::NAN), at),
            Value::String(t) => match s.get("minLength").and_then(Value::as_u64) {
                Some(n) if (t.chars().count() as u64) < n => Err(fail(at, "not empty")),
                _ => Ok(()),
            },
            _ => Ok(()),
        }
    }

    fn object(&self, s: &Value, m: &Map<String, Value>, at: &str) -> Result<(), String> {
        let properties = s.get("properties").and_then(Value::as_object);
        for key in s.get("required").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            if !m.contains_key(key) {
                return Err(fail(&join(at, key), "required"));
            }
        }
        for (key, x) in m {
            match properties.and_then(|p| p.get(key)) {
                Some(p) => self.node(p, x, &join(at, key))?,
                None if s.get("additionalProperties") == Some(&Value::Bool(false)) => {
                    return Err(format!("unknown argument `{}`", join(at, key)));
                }
                None => {}
            }
        }
        Ok(())
    }

    fn array(&self, s: &Value, items: &[Value], at: &str) -> Result<(), String> {
        let (lo, hi) = (s.get("minItems").and_then(Value::as_u64), s.get("maxItems").and_then(Value::as_u64));
        let n = items.len() as u64;
        if lo.is_some_and(|lo| n < lo) || hi.is_some_and(|hi| n > hi) {
            let what = match (lo, hi) {
                (Some(lo), Some(hi)) if lo == hi => format!("exactly {lo} entries"),
                (Some(lo), Some(hi)) => format!("{lo} to {hi} entries"),
                (Some(lo), None) => format!("at least {lo} entries"),
                (_, hi) => format!("at most {} entries", hi.unwrap_or(0)),
            };
            return Err(fail(at, what));
        }
        let Some(item) = s.get("items") else { return Ok(()) };
        items.iter().enumerate().try_for_each(|(i, x)| self.node(item, x, &format!("{at}[{i}]")))
    }

    /// The first form `v` takes; else the error of the form it comes closest to: its type, then the most of its
    /// fields known.
    fn any(&self, forms: &[Value], v: &Value, at: &str) -> Result<(), String> {
        let mut best: Option<(usize, String)> = None;
        for form in forms {
            match self.node(form, v, at) {
                Ok(()) => return Ok(()),
                Err(e) => {
                    let fit = self.fit(form, v);
                    if best.as_ref().is_none_or(|(b, _)| fit > *b) {
                        best = Some((fit, e));
                    }
                }
            }
        }
        match best {
            Some((fit, e)) if fit > 0 => Err(e),
            _ => Err(fail(at, "none of its forms")),
        }
    }

    fn fit(&self, form: &Value, v: &Value) -> usize {
        let form = match form.get("$ref") {
            Some(r) => resolve(self.defs, r).unwrap_or(form),
            None => form,
        };
        match form.get("type").and_then(Value::as_str) {
            Some(t) if !typed(t, v) => 0,
            _ => {
                let properties = form.get("properties").and_then(Value::as_object);
                let known = v
                    .as_object()
                    .map_or(0, |m| m.keys().filter(|k| properties.is_some_and(|p| p.contains_key(*k))).count());
                1 + known
            }
        }
    }
}

fn number(s: &Value, x: f64, at: &str) -> Result<(), String> {
    let bound = |key| s.get(key).and_then(|b: &Value| b.as_f64().map(|f| (f, b.to_string())));
    if let Some((b, text)) = bound("minimum")
        && x < b
    {
        return Err(fail(at, format!("at least {text}")));
    }
    if let Some((b, text)) = bound("exclusiveMinimum")
        && x <= b
    {
        return Err(fail(at, format!("above {text}")));
    }
    if let Some((b, text)) = bound("maximum")
        && x > b
    {
        return Err(fail(at, format!("at most {text}")));
    }
    if let Some((b, text)) = bound("exclusiveMaximum")
        && x >= b
    {
        return Err(fail(at, format!("below {text}")));
    }
    Ok(())
}

fn resolve<'a>(defs: Option<&'a Value>, r: &Value) -> Result<&'a Value, String> {
    r.as_str()
        .and_then(|r| r.strip_prefix("#/$defs/"))
        .and_then(|name| defs?.get(name))
        .ok_or_else(|| format!("the reference {r} does not resolve"))
}

fn walk(defs: Option<&Value>, s: &Value, at: &str) -> Result<(), String> {
    let Some(m) = s.as_object() else { return Err(format!("{at}: a schema is an object")) };
    if let Some(k) = m.keys().find(|k| !KEYWORDS.contains(&k.as_str())) {
        return Err(format!("{at}: `{k}` is outside the subset"));
    }
    if let Some(r) = m.get("$ref") {
        resolve(defs, r).map_err(|e| format!("{at}: {e}"))?;
    }
    if m.get("additionalProperties").is_some_and(|a| a != &Value::Bool(false)) {
        return Err(format!("{at}: `additionalProperties` is false or left out"));
    }
    let properties = m.get("properties").and_then(Value::as_object);
    for key in m.get("required").and_then(Value::as_array).into_iter().flatten() {
        if !properties.is_some_and(|p| key.as_str().is_some_and(|k| p.contains_key(k))) {
            return Err(format!("{at}: required {key} is not a property"));
        }
    }
    let children = |key| m.get(key).and_then(Value::as_object).into_iter().flatten();
    for (name, p) in children("properties") {
        walk(defs, p, &format!("{at}/properties/{name}"))?;
    }
    for (name, p) in children("$defs") {
        walk(defs, p, &format!("{at}/$defs/{name}"))?;
    }
    if let Some(item) = m.get("items") {
        walk(defs, item, &format!("{at}/items"))?;
    }
    for (i, form) in m.get("anyOf").and_then(Value::as_array).into_iter().flatten().enumerate() {
        walk(defs, form, &format!("{at}/anyOf/{i}"))?;
    }
    Ok(())
}

fn typed(t: &str, v: &Value) -> bool {
    match t {
        "object" => v.is_object(),
        "array" => v.is_array(),
        "string" => v.is_string(),
        "boolean" => v.is_boolean(),
        "null" => v.is_null(),
        "number" => v.is_number(),
        "integer" => v.is_u64() || v.is_i64() || v.as_f64().is_some_and(|x| x.is_finite() && x.fract() == 0.0),
        _ => false,
    }
}

fn noun(t: &str) -> String {
    match t {
        "integer" => "a whole number".into(),
        "boolean" => "true or false".into(),
        "array" | "object" => format!("an {t}"),
        _ => format!("a {t}"),
    }
}

fn same(x: &Value, v: &Value) -> bool {
    x == v || matches!((x.as_f64(), v.as_f64()), (Some(a), Some(b)) if a == b)
}

fn join(at: &str, key: &str) -> String {
    if at.is_empty() { key.to_owned() } else { format!("{at}.{key}") }
}

fn fail(at: &str, what: impl Into<String>) -> String {
    let what = what.into();
    if at.is_empty() { what } else { format!("`{at}`: {what}") }
}
