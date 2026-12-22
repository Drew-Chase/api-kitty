use serde_json::json;

use super::*;

#[test]
fn respects_numeric_limits() {
    assert_eq!(integer(&json!({"minimum": 15, "maximum": 120})), json!(15));
    assert_eq!(integer(&json!({"maximum": -3})), json!(-3));
    assert_eq!(integer(&json!({"minimum": 1, "exclusiveMinimum": true})), json!(2));
    assert_eq!(number(&json!({"minimum": 0.25})), json!(0.25));
}

#[test]
fn pads_and_trims_text() {
    assert_eq!(text(&json!({"minLength": 8})), json!("stringaa"));
    assert_eq!(text(&json!({"maxLength": 2})), json!("st"));
}
