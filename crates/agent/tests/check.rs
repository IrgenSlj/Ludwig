//! The schema subset's checker and audit on small schemas.

use ludwig_agent::check::{audit, check};
use serde_json::json;

#[test]
fn a_value_is_refused_at_its_first_fault_with_its_place() {
    let s = json!({"type": "object", "properties": {
        "n": {"type": "integer", "minimum": 1, "maximum": 3},
        "x": {"type": "number", "exclusiveMinimum": 0, "exclusiveMaximum": 1},
        "name": {"type": "string", "minLength": 1},
        "pair": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2},
        "any": {"type": "array", "maxItems": 1},
        "kind": {"enum": ["a", "b"]},
        "q": {"enum": [0, 1]},
        "at": {"$ref": "#/$defs/at"}
    }, "required": ["n"], "additionalProperties": false, "$defs": {
        "at": {"anyOf": [{"type": "array"}, {"$ref": "#/$defs/named"}]},
        "named": {"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"], "additionalProperties": false}
    }});
    assert_eq!(check(&s, &json!({"n": 2, "x": 0.5, "q": 1.0, "at": {"id": "a"}})), Ok(()));
    assert_eq!(check(&s, &json!({"n": 3.0, "at": [1]})), Ok(()));
    for (v, said) in [
        (json!([]), "an object"),
        (json!({}), "`n`: required"),
        (json!({"n": 1.5}), "`n`: a whole number"),
        (json!({"n": 0}), "`n`: at least 1"),
        (json!({"n": 4}), "`n`: at most 3"),
        (json!({"n": 1, "x": 0}), "`x`: above 0"),
        (json!({"n": 1, "x": 1}), "`x`: below 1"),
        (json!({"n": 1, "name": ""}), "`name`: not empty"),
        (json!({"n": 1, "pair": [1]}), "`pair`: exactly 2 entries"),
        (json!({"n": 1, "pair": [1, true]}), "`pair[1]`: a number"),
        (json!({"n": 1, "any": [1, 2]}), "`any`: at most 1 entries"),
        (json!({"n": 1, "kind": "c"}), "`kind`: one of \"a\", \"b\""),
        (json!({"n": 1, "more": 1}), "unknown argument `more`"),
        (json!({"n": 1, "at": {"id": 1}}), "`at.id`: a string"),
        (json!({"n": 1, "at": {"name": "a"}}), "`at.id`: required"),
        (json!({"n": 1, "at": "a"}), "`at`: none of its forms"),
    ] {
        assert_eq!(check(&s, &v), Err(said.into()), "{v}");
    }
}

#[test]
fn the_audit_keeps_schemas_inside_the_subset() {
    assert_eq!(audit(&json!({"type": "object", "additionalProperties": false})), Ok(()));
    for (s, said) in [
        (json!({"pattern": "a"}), "#: `pattern` is outside the subset"),
        (
            json!({"properties": {"a": {"$ref": "#/$defs/b"}}}),
            "#/properties/a: the reference \"#/$defs/b\" does not resolve",
        ),
        (json!({"additionalProperties": true}), "#: `additionalProperties` is false or left out"),
        (json!({"required": ["a"]}), "#: required \"a\" is not a property"),
        (json!({"items": {"anyOf": [{"oneOf": []}]}}), "#/items/anyOf/0: `oneOf` is outside the subset"),
        (json!({"$defs": {"a": 1}}), "#/$defs/a: a schema is an object"),
    ] {
        assert_eq!(audit(&s), Err(said.into()), "{s}");
    }
}
