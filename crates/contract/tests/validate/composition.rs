use serde_json::json;

use crate::validate::tests::{check, messages};

#[test]
fn one_of_needs_exactly_one_match() {
    let schema = json!({"oneOf": [{"type": "number"}, {"type": "integer"}]});
    assert!(check(schema.clone(), json!(1.5)).is_empty());
    assert_eq!(
        check(schema, json!(1)),
        ["|should match exactly one schema, but matches both number, integer"]
    );
}

#[test]
fn explains_the_only_plausible_alternative() {
    let schema = json!({"anyOf": [{"type": "object", "required": ["a"]}, {"type": "null"}]});
    assert_eq!(check(schema, json!({})), ["a|is missing, but the spec requires it"]);
}

#[test]
fn names_alternatives_when_none_match() {
    let root = json!({"Cat": {"required": ["meow"]}, "Dog": {"required": ["bark"]}});
    let schema = json!({"anyOf": [{"$ref": "#/Cat"}, {"$ref": "#/Dog"}]});
    assert_eq!(
        messages(&root, &schema, &json!({})),
        ["|does not match any of: Cat, Dog"]
    );
}

#[test]
fn checks_all_of_and_not() {
    let all = json!({"allOf": [{"minimum": 1}, {"maximum": 2}]});
    assert_eq!(check(all, json!(3)).len(), 1);
    assert_eq!(
        check(json!({"not": {"type": "string"}}), json!("a")),
        ["|matches a schema it is not allowed to match (string)"]
    );
}

#[test]
fn applies_the_right_conditional_branch() {
    let schema = json!({"if": {"type": "string"}, "then": {"minLength": 2}, "else": {"minimum": 2}});
    assert_eq!(check(schema.clone(), json!("a")).len(), 1);
    assert_eq!(check(schema.clone(), json!(1)).len(), 1);
    assert!(check(schema, json!(3)).is_empty());
}
