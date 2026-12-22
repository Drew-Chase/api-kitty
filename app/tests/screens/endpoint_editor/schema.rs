use serde_json::{Value, json};

use super::{SchemaChoice, choose, may_be_null, reference_to, referenced_schema, with_null};

const INTEGER: SchemaChoice = SchemaChoice::Type("integer");

fn cat() -> SchemaChoice {
    SchemaChoice::Named("Cat".into())
}

#[test]
fn a_new_type_keeps_everything_else() {
    let before = json!({ "type": "string", "x-a": 1, "description": "Hi", "example": 3 });
    let after = choose(Some(&before), &INTEGER, false, true);
    assert_eq!(
        after,
        json!({ "type": "integer", "x-a": 1, "description": "Hi", "example": 3 })
    );
}

#[test]
fn a_new_type_stays_nullable_in_both_versions() {
    let older = choose(
        Some(&json!({ "type": "string", "nullable": true })),
        &INTEGER,
        false,
        true,
    );
    assert_eq!(older, json!({ "type": "integer", "nullable": true }));
    let newer = choose(Some(&json!({ "type": ["string", "null"] })), &INTEGER, false, false);
    assert_eq!(newer, json!({ "type": ["integer", "null"] }));
}

#[test]
fn a_reference_keeps_only_what_the_version_allows_beside_it() {
    let before = json!({ "type": "string", "x-a": 1, "description": "Hi", "minLength": 2 });
    let reference = "#/components/schemas/Cat";
    assert_eq!(
        choose(Some(&before), &cat(), false, true),
        json!({ "$ref": reference, "x-a": 1 })
    );
    let newer = choose(Some(&before), &cat(), false, false);
    assert_eq!(newer, json!({ "$ref": reference, "x-a": 1, "description": "Hi" }));
}

#[test]
fn a_reference_is_replaced_by_a_type() {
    let before = json!({ "$ref": "#/components/schemas/Cat" });
    assert_eq!(
        choose(Some(&before), &INTEGER, false, true),
        json!({ "type": "integer" })
    );
}

#[test]
fn lists_keep_their_limits() {
    let before = json!({ "type": "array", "maxItems": 3, "items": { "type": "string", "x-b": 1 } });
    let after = choose(Some(&before), &INTEGER, true, true);
    assert_eq!(
        after,
        json!({ "type": "array", "maxItems": 3, "items": { "type": "integer", "x-b": 1 } })
    );
    assert_eq!(
        choose(Some(&before), &INTEGER, false, true),
        json!({ "type": "integer" })
    );
    let fresh = choose(None, &cat(), true, true);
    assert_eq!(fresh["items"]["$ref"], json!("#/components/schemas/Cat"));
}

#[test]
fn null_is_written_the_way_each_version_wants() {
    let schema = json!({ "type": "string", "x-a": 1 });
    let older = with_null(&schema, true, true);
    assert_eq!(older, json!({ "type": "string", "x-a": 1, "nullable": true }));
    let newer = with_null(&schema, true, false);
    assert_eq!(newer, json!({ "type": ["string", "null"], "x-a": 1 }));
    assert_eq!(with_null(&older, false, true), schema);
    assert_eq!(with_null(&newer, false, false), schema);
}

#[test]
fn only_plain_types_can_be_null() {
    assert_eq!(may_be_null(&json!({ "type": "string" })), Some(false));
    assert_eq!(may_be_null(&json!({ "type": ["string", "null"] })), Some(true));
    for schema in [
        json!({}),
        json!(true),
        json!({ "$ref": "#/a" }),
        json!({ "type": "null" }),
        Value::Null,
    ] {
        assert_eq!(may_be_null(&schema), None);
    }
}

#[test]
fn odd_schema_names_are_escaped() {
    assert_eq!(reference_to("A/b c~"), "#/components/schemas/A~1b%20c~0");
    let list = json!({ "type": "array", "items": { "$ref": reference_to("Cat") } });
    assert_eq!(referenced_schema(&list).as_deref(), Some("Cat"));
    let awkward = json!({ "$ref": reference_to("A/b c~") });
    assert_eq!(referenced_schema(&awkward).as_deref(), Some("A/b c~"));
    assert_eq!(
        referenced_schema(&json!({ "$ref": "#/components/schemas/Cat/properties/a" })),
        None
    );
    assert_eq!(referenced_schema(&json!({ "$ref": "other.yaml" })), None);
}
