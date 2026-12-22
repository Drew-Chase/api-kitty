use kitten_spec::OpenApiVersion::{V3_0, V3_1};
use serde_json::{Value, json};

use super::{Kind, Schema, Shape, combinations, is_nullable, kind_of};

fn keywords(schema: Value) -> Schema {
    schema.as_object().unwrap().clone()
}

#[test]
fn the_kind_is_read_or_worked_out() {
    let kind = |schema| kind_of(&keywords(schema));
    assert_eq!(kind(json!({ "type": "integer" })), Some(Kind::Integer));
    assert_eq!(kind(json!({ "type": ["string", "null"] })), Some(Kind::String));
    assert_eq!(kind(json!({ "properties": {} })), Some(Kind::Object));
    assert_eq!(kind(json!({ "items": true })), Some(Kind::Array));
    assert_eq!(kind(json!({ "type": ["string", "integer"] })), None);
    assert_eq!(kind(json!({ "type": "colour", "properties": {} })), None);
    assert_eq!(kind(json!({ "type": 4 })), None);
    assert_eq!(kind(json!({})), None);
}

#[test]
fn each_version_writes_null_its_own_way() {
    let old = keywords(json!({ "type": "string", "nullable": true }));
    let new = keywords(json!({ "type": ["string", "null"] }));
    assert!(is_nullable(&old, V3_0) && !is_nullable(&old, V3_1));
    assert!(is_nullable(&new, V3_1) && !is_nullable(&new, V3_0));
}

#[test]
fn anything_can_stand_where_a_schema_should_be() {
    assert_eq!(Shape::of(&json!(true)), Shape::Fixed(true));
    assert_eq!(Shape::of(&json!({ "$ref": "#/x" })), Shape::Link("#/x"));
    for broken in [json!(null), json!(3), json!([1]), json!({ "$ref": 3 })] {
        assert_eq!(Shape::of(&broken), Shape::Unreadable);
    }
    assert_eq!(combinations(&keywords(json!({ "oneOf": 1, "allOf": [{}] }))).count(), 1);
}
