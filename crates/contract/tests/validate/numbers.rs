use serde_json::json;

use crate::validate::tests::check;

#[test]
fn inclusive_and_exclusive_limits_in_both_forms() {
    assert!(check(json!({"minimum": 1, "maximum": 2}), json!(1)).is_empty());
    assert_eq!(
        check(json!({"minimum": 1, "exclusiveMinimum": true}), json!(1)),
        ["|should be greater than 1, but is 1"]
    );
    assert_eq!(
        check(json!({"exclusiveMaximum": 5}), json!(5)),
        ["|should be less than 5, but is 5"]
    );
    assert_eq!(
        check(json!({"maximum": 5}), json!(6)),
        ["|should be at most 5, but is 6"]
    );
}

#[test]
fn multiples_tolerate_floating_point_error() {
    assert!(check(json!({"multipleOf": 0.1}), json!(0.3)).is_empty());
    assert!(check(json!({"multipleOf": 0}), json!(3)).is_empty());
    assert!(check(json!({"multipleOf": 1e-308}), json!(1e308)).is_empty());
    assert_eq!(check(json!({"multipleOf": 2}), json!(3)).len(), 1);
}

#[test]
fn checks_integer_formats() {
    assert_eq!(
        check(json!({"format": "int32"}), json!(3_000_000_000_u64)),
        ["|does not fit in int32: 3000000000"]
    );
}
