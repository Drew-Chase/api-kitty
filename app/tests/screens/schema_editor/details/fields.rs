use kitten_spec::OpenApiVersion::{self, V3_0, V3_1};
use serde_json::{Value, json};

use super::{fields_for, flags_for, unhandled_keywords};

fn titles(schema: &Value, version: OpenApiVersion) -> Vec<&'static str> {
    fields_for(schema, version, false)
        .iter()
        .map(|field| field.title)
        .collect()
}

fn unhandled(schema: &Value, version: OpenApiVersion) -> Vec<String> {
    let schema = schema.as_object().unwrap();
    let fields = fields_for(&Value::Object(schema.clone()), version, false);
    let flags = flags_for(schema, version, true);
    let names = unhandled_keywords(schema, &fields, &flags, version);
    names.into_iter().map(str::to_owned).collect()
}

#[test]
fn each_type_offers_its_own_limits() {
    assert_eq!(
        titles(&json!({"type": "string"}), V3_0),
        [
            "Default",
            "Format",
            "Description",
            "Shortest length",
            "Longest length",
            "Pattern"
        ]
    );
    assert_eq!(
        titles(&json!({"type": "array"}), V3_0),
        ["Description", "Fewest items", "Most items"]
    );
    assert_eq!(titles(&json!({"type": "object"}), V3_0), ["Description"]);
}

#[test]
fn a_link_has_a_description_only_where_the_version_allows_it() {
    let link = json!({"$ref": "#/components/schemas/Cat"});
    assert!(titles(&link, V3_0).is_empty());
    assert_eq!(titles(&link, V3_1), ["Description"]);
}

#[test]
fn a_boolean_schema_has_no_fields() {
    assert!(titles(&json!(true), V3_1).is_empty());
}

#[test]
fn exclusive_limits_follow_the_version() {
    let schema = json!({"type": "integer", "exclusiveMinimum": 3});
    assert!(titles(&schema, V3_1).contains(&"Greater than"));
    assert!(!titles(&schema, V3_0).contains(&"Greater than"));
    assert_eq!(unhandled(&schema, V3_0), ["exclusiveMinimum"]);
    assert!(unhandled(&schema, V3_1).is_empty());
}

#[test]
fn everything_the_form_cannot_edit_is_named() {
    let schema = json!({"type": "string", "x-label": "Name", "contentEncoding": "base64", "maxLength": 3});
    assert_eq!(unhandled(&schema, V3_1), ["x-label", "contentEncoding"]);
}
