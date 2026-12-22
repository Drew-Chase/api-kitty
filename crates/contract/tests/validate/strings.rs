use serde_json::json;

use crate::validate::tests::check;

#[test]
fn counts_characters_not_bytes() {
    assert!(check(json!({"maxLength": 2}), json!("éé")).is_empty());
    assert_eq!(check(json!({"minLength": 3}), json!("éé")).len(), 1);
}

#[test]
fn checks_patterns_and_formats() {
    assert_eq!(
        check(json!({"pattern": "^visit_"}), json!("cat_1")),
        ["|should match the pattern ^visit_"]
    );
    assert_eq!(
        check(json!({"format": "date"}), json!("soon")),
        ["|should be in date format, but is \"soon\""]
    );
}

#[test]
fn ignores_patterns_that_cannot_be_compiled() {
    assert!(check(json!({"pattern": "(?!x)y"}), json!("x")).is_empty());
}
