use serde_json::{Value, json};

use super::*;
use crate::validate::validate;

fn root() -> Value {
    json!({"components": {"schemas": {
        "Cat": {"type": "object", "required": ["id", "name"], "properties": {
            "id": {"type": "string", "readOnly": true, "pattern": "^cat_"},
            "name": {"type": "string", "example": "Mochi"},
            "friend": {"$ref": "#/components/schemas/Cat"}
        }},
        "Pet": {"type": "object", "properties": {"kind": {"type": "string"}}, "discriminator": {"propertyName": "kind", "mapping": {"feline": "#/components/schemas/Feline"}}},
        "Feline": {"allOf": [{"$ref": "#/components/schemas/Pet"}, {"properties": {"lives": {"type": "integer", "minimum": 9}}}]}
    }}})
}

fn made(schema: Value) -> Value {
    example(&root(), &schema, Dialect::OpenApi3_1)
}

#[test]
fn prefers_values_the_spec_gives() {
    assert_eq!(made(json!({"example": 1, "default": 2})), json!(1));
    assert_eq!(made(json!({"examples": [3], "default": 2})), json!(3));
    assert_eq!(made(json!({"default": 2, "const": 4})), json!(2));
    assert_eq!(made(json!({"const": 4, "enum": [5]})), json!(4));
    assert_eq!(made(json!({"enum": [null, 5]})), json!(5));
}

#[test]
fn builds_objects_and_stops_at_recursion() {
    let value = made(json!({"$ref": "#/components/schemas/Cat"}));
    assert_eq!(value, json!({"id": "cat_string", "name": "Mochi"}));
}

#[test]
fn request_examples_leave_out_read_only_properties() {
    let cat = json!({"$ref": "#/components/schemas/Cat"});
    let value = request_example(&root(), &cat, Dialect::OpenApi3_0);
    assert_eq!(value, json!({"name": "Mochi"}));
    let given = json!({"type": "array", "items": cat, "example": [{"id": "cat_1", "name": "Bo"}]});
    let value = request_example(&root(), &given, Dialect::OpenApi3_0);
    assert_eq!(value, json!([{"name": "Bo"}]));
}

#[test]
fn sets_discriminators() {
    let feline = json!({"$ref": "#/components/schemas/Feline"});
    assert_eq!(made(feline.clone()), json!({"kind": "feline", "lives": 9}));
    let union = json!({"oneOf": [{"type": "null"}, feline], "discriminator": {"propertyName": "kind"}});
    assert_eq!(made(union)["kind"], json!("Feline"));
}

#[test]
fn examples_satisfy_their_schemas() {
    let schema = json!({"type": "object", "properties": {
        "when": {"type": "string", "format": "date-time"},
        "who": {"type": "string", "format": "email"},
        "count": {"type": "integer", "exclusiveMinimum": 3, "multipleOf": 5},
        "price": {"type": "number", "maximum": 0},
        "tags": {"type": "array", "minItems": 2, "items": {"type": "string", "maxLength": 3}},
        "pair": {"prefixItems": [{"type": "boolean"}, {"type": ["null", "integer"]}]},
        "extra": {"additionalProperties": {"type": "string", "minLength": 10}}
    }});
    let value = made(schema.clone());
    assert!(
        validate(&root(), &schema, &value, Dialect::OpenApi3_1).is_empty(),
        "{value}"
    );
}

#[test]
fn hostile_schemas_stay_small() {
    let mut schemas = serde_json::Map::new();
    for level in 0..12 {
        let next = json!({"$ref": format!("#/s/{}", level + 1)});
        let properties: serde_json::Map<_, _> = (0..30).map(|i| (i.to_string(), next.clone())).collect();
        schemas.insert(level.to_string(), json!({"properties": properties}));
    }
    let root = json!({ "s": schemas });
    let value = example(&root, &root["s"]["0"], Dialect::OpenApi3_1);
    assert!(count_nodes(&value) <= MAX_NODES + 1);
    let huge = made(json!({"type": "string", "minLength": 1_000_000_000_000_u64}));
    assert_eq!(huge.as_str().unwrap().len(), 1_000);
}

#[test]
fn follows_several_levels_of_references() {
    let link = |next: &str| json!({"properties": {"next": {"$ref": next}}});
    let root = json!({"A": link("#/B"), "B": link("#/C"), "C": link("#/D"), "D": link("#/E"), "E": link("#/F"), "F": {"type": "boolean"}});
    let value = example(&root, &root["A"], Dialect::OpenApi3_1);
    assert_eq!(value.pointer("/next/next/next/next/next"), Some(&json!(true)));
}
