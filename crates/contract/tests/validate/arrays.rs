use serde_json::json;

use crate::validate::tests::check;

#[test]
fn prefix_items_then_items() {
    let schema = json!({"prefixItems": [{"type": "string"}], "items": {"type": "number"}});
    assert!(check(schema.clone(), json!(["a", 1])).is_empty());
    assert_eq!(check(schema, json!([1, "a"])).len(), 2);
    let closed = json!({"prefixItems": [{}], "items": false});
    assert_eq!(check(closed, json!([1, 2])), ["[1]|is not allowed here"]);
}

#[test]
fn counts_items_and_matches() {
    assert_eq!(check(json!({"minItems": 1}), json!([])).len(), 1);
    assert_eq!(check(json!({"maxItems": 1}), json!([1, 2])).len(), 1);
    let contains = json!({"contains": {"type": "string"}, "maxContains": 1});
    assert!(check(contains.clone(), json!([1, "a"])).is_empty());
    assert_eq!(check(contains.clone(), json!([1])).len(), 1);
    assert_eq!(check(contains, json!(["a", "b"])).len(), 1);
}

#[test]
fn finds_duplicates_in_large_lists() {
    let schema = json!({"uniqueItems": true});
    let mut items: Vec<usize> = (0..50_000).collect();
    assert!(check(schema.clone(), json!(items)).is_empty());
    items.push(7);
    assert_eq!(
        check(schema, json!(items)),
        ["|should not repeat items, but item 50000 is a duplicate"]
    );
}
