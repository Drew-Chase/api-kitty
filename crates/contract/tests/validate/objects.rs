use serde_json::json;

use crate::dialect::Dialect;
use crate::validate::tests::{check, messages};
use crate::validate::{Direction, run};

#[test]
fn checks_required_and_additional_properties() {
    let schema = json!({"required": ["a"], "properties": {"a": {}}, "additionalProperties": false});
    assert_eq!(
        check(schema, json!({"b": 1})),
        [
            "a|is missing, but the spec requires it",
            "b|is not a property the schema allows"
        ]
    );
}

#[test]
fn pattern_properties_count_as_declared() {
    let schema = json!({"patternProperties": {"^x-": {"type": "string"}}, "additionalProperties": {"type": "number"}});
    assert!(check(schema.clone(), json!({"x-a": "b", "c": 1})).is_empty());
    assert_eq!(check(schema, json!({"x-a": 1, "c": "d"})).len(), 2);
}

#[test]
fn checks_names_counts_and_dependencies() {
    assert_eq!(
        check(
            json!({"propertyNames": {"maxLength": 1}}),
            json!({"ab": 1, "c": 2, "de": 3})
        )
        .len(),
        2
    );
    assert_eq!(check(json!({"minProperties": 1}), json!({})).len(), 1);
    assert_eq!(check(json!({"maxProperties": 0}), json!({"a": 1})).len(), 1);
    assert_eq!(
        check(json!({"dependentRequired": {"a": ["b"]}}), json!({"a": 1})),
        ["b|is missing, but is required when a is present"]
    );
}

#[test]
fn read_only_and_write_only_may_be_absent() {
    let root = json!({"Base": {"properties": {"id": {"readOnly": true}, "password": {"writeOnly": true}}}});
    let schema = json!({"allOf": [{"$ref": "#/Base"}, {"required": ["id", "password"]}]});
    assert!(messages(&root, &schema, &json!({})).is_empty());
    let response = run(&root, &schema, &json!({}), Dialect::OpenApi3_1, Direction::Response);
    assert_eq!(response.violations.len(), 1);
    assert_eq!(response.violations[0].instance_path, "id");
}

#[test]
fn self_referencing_compositions_stay_fast() {
    let member = json!({"$ref": "#/A"});
    let root = json!({"A": {"required": ["x"], "allOf": vec![member; 40]}});
    assert_eq!(messages(&root, &root["A"], &json!({})).len(), 1);
}
