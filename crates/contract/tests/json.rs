use serde_json::json;

use super::*;

#[test]
fn numbers_compare_by_value() {
    assert!(equal(&json!(1), &json!(1.0)));
    assert!(equal(&json!({"a": [1]}), &json!({"a": [1.0]})));
    assert!(!equal(&json!(u64::MAX), &json!(u64::MAX - 1)));
}

#[test]
fn fingerprints_ignore_key_order_and_number_form() {
    let first = serde_json::from_str::<serde_json::Value>(r#"{"a":1,"b":2.0}"#).unwrap();
    let second = serde_json::from_str::<serde_json::Value>(r#"{"b":2,"a":1.0}"#).unwrap();
    assert_eq!(fingerprint(&first), fingerprint(&second));
    assert_ne!(fingerprint(&json!("1")), fingerprint(&json!(1)));
}

#[test]
fn shortens_long_text_on_character_boundaries() {
    let shortened = shorten(&"é".repeat(100));
    assert_eq!(shortened.chars().count(), 63);
}

#[test]
fn counts_every_node() {
    assert_eq!(count_nodes(&json!({"a": [1, 2]})), 4);
}
