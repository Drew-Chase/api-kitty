use serde_json::{Value, json};

use super::*;

fn of(schema: Value) -> String {
    type_label(&json!({}), &schema)
}

#[test]
fn labels_scalars_lists_and_references() {
    assert_eq!(of(json!({"type": "string"})), "string");
    assert_eq!(
        of(json!({"type": "string", "format": "date-time"})),
        "string (date-time)"
    );
    assert_eq!(
        of(json!({"type": "array", "items": {"$ref": "#/components/schemas/Cat"}})),
        "Cat[]"
    );
    assert_eq!(of(json!({"type": ["string", "null"]})), "string | null");
    assert_eq!(of(json!({"type": "integer", "nullable": true})), "integer | null");
}

#[test]
fn labels_compositions() {
    let cat = json!({"$ref": "#/components/schemas/Cat"});
    let dog = json!({"$ref": "#/components/schemas/Dog"});
    assert_eq!(of(json!({"oneOf": [cat.clone(), dog.clone()]})), "Cat | Dog");
    assert_eq!(
        of(json!({"type": "array", "items": {"anyOf": [cat.clone(), dog]}})),
        "(Cat | Dog)[]"
    );
    assert_eq!(of(json!({"allOf": [cat, {"required": ["a"]}]})), "Cat");
}

#[test]
fn infers_missing_types() {
    assert_eq!(of(json!({"properties": {}})), "object");
    assert_eq!(of(json!({"enum": ["a"]})), "string");
    assert_eq!(of(json!({})), "any");
    assert_eq!(of(json!(false)), "never");
}

#[test]
fn stays_short_for_hostile_schemas() {
    let mut schema = json!({"type": "string"});
    for _ in 0..60 {
        schema = json!({"type": "array", "items": schema});
    }
    assert!(of(schema).len() < 40);
}
