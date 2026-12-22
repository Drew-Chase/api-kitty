use serde_json::json;

use super::*;

#[test]
fn prefers_exact_then_range_then_default() {
    let operation = json!({"responses": {"404": 1, "4xx": 2, "default": 3}});
    assert_eq!(find(&operation, 404), Some(&json!(1)));
    assert_eq!(find(&operation, 409), Some(&json!(2)));
    assert_eq!(find(&operation, 500), Some(&json!(3)));
    assert_eq!(find(&json!({}), 200), None);
}
