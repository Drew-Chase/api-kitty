use serde_json::json;

use crate::validate::tests::check;

#[test]
fn checks_types_and_type_lists() {
    assert!(check(json!({"type": "integer"}), json!(2.0)).is_empty());
    assert_eq!(
        check(json!({"type": "integer"}), json!(2.5)),
        ["|should be a whole number, but has a fraction"]
    );
    assert!(check(json!({"type": ["string", "null"]}), json!(null)).is_empty());
    assert_eq!(
        check(json!({"type": ["string", "null"]}), json!([])),
        ["|should be text or null, but is a list"]
    );
}

#[test]
fn checks_enum_and_const() {
    assert_eq!(
        check(json!({"enum": ["a", "b"]}), json!("c")),
        ["|should be one of \"a\", \"b\", but is \"c\""]
    );
    assert!(check(json!({"const": 1}), json!(1.0)).is_empty());
    assert_eq!(check(json!({"const": 1}), json!(2)), ["|should be 1, but is 2"]);
}

#[test]
fn boolean_schemas_allow_everything_or_nothing() {
    assert!(check(json!(true), json!(1)).is_empty());
    assert_eq!(check(json!(false), json!(1)), ["|is not allowed here"]);
}
