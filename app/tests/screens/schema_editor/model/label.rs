use serde_json::{Value, json};

use super::type_label;

#[test]
fn labels_say_what_a_value_looks_like() {
    let cases = [
        (json!({ "type": "string" }), "string"),
        (json!({ "type": "string", "format": "date-time" }), "date-time"),
        (json!({ "type": "integer", "format": "int64" }), "integer"),
        (json!({ "type": "string", "enum": ["a"] }), "enum"),
        (json!({ "type": ["string", "null"] }), "string"),
        (json!({ "type": ["string", "integer"] }), "string or integer"),
        (
            json!({ "type": "array", "items": { "type": "string" } }),
            "array of string",
        ),
        (json!({ "type": "array" }), "array"),
        (json!({ "$ref": "#/components/schemas/Cat" }), "Cat"),
        (json!({ "oneOf": [] }), "one of"),
        (json!({ "properties": {} }), "object"),
        (json!({ "const": 1 }), "one value"),
        (json!({}), "any type"),
        (json!(true), "anything"),
        (json!(false), "nothing"),
        (json!(7), "not a schema"),
    ];
    for (schema, expected) in cases {
        assert_eq!(type_label(&schema), expected, "{schema}");
    }
}

#[test]
fn deep_and_long_labels_are_cut_short() {
    let nested = (0..100).fold(json!({}), |items, _| json!({ "type": "array", "items": items }));
    assert_eq!(type_label(&nested), "array of array of array of array of array");
    let long = Value::String("x".repeat(10_000));
    assert!(type_label(&json!({ "type": long })).chars().count() < 200);
}
