use kitten_spec::OpenApiVersion::{V3_0, V3_1};
use serde_json::json;

use super::summary;

#[test]
fn rows_sum_up_the_rules() {
    let cases = [
        (
            json!({ "type": "string", "readOnly": true, "pattern": "^visit_" }),
            "Read only, ^visit_",
        ),
        (
            json!({ "type": "string", "description": "Hidden", "enum": ["pending", "confirmed"] }),
            "pending, confirmed",
        ),
        (
            json!({ "$ref": "#/components/schemas/Cat" }),
            "Uses the shared Cat schema",
        ),
        (json!({ "$ref": "cats.yaml#/Cat" }), "Uses a schema from another file"),
        (
            json!({ "type": "string", "minLength": 1, "maxLength": 80 }),
            "1 to 80 characters",
        ),
        (
            json!({ "type": "integer", "minimum": 15, "maximum": 120, "default": 30 }),
            "15 to 120, default 30",
        ),
        (json!({ "type": "array", "maxItems": 5 }), "Up to 5 items"),
        (json!({ "type": "array", "minItems": 1 }), "At least 1 item"),
        (json!({ "type": "boolean", "default": false }), "Default false"),
        (
            json!({ "type": "string", "description": "During\nopening hours" }),
            "During opening hours",
        ),
        (json!({ "oneOf": [{ "type": "string" }, true] }), "string, anything"),
        (json!(false), "Accepts no value"),
        (json!({}), ""),
    ];
    for (schema, expected) in cases {
        assert_eq!(summary(&schema, V3_0), expected, "{schema}");
    }
}

#[test]
fn null_is_read_in_both_versions() {
    let old = json!({ "type": "string", "nullable": true });
    let new = json!({ "type": ["string", "null"] });
    assert_eq!(summary(&old, V3_0), "Can be null");
    assert_eq!(summary(&new, V3_1), "Can be null");
}

#[test]
fn a_huge_schema_gives_a_short_summary() {
    let values: Vec<String> = (0..5_000).map(|index| format!("value-{index}").repeat(50)).collect();
    assert!(summary(&json!({ "enum": values }), V3_0).chars().count() < 200);
}
