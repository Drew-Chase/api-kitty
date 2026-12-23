use serde_json::json;

use super::*;

#[test]
fn samples_share_one_schema() {
    let first = json!({ "id": 1, "note": null, "size": 1 });
    let second = json!({ "id": 2, "note": "x", "size": 1.5, "tags": [] });
    assert_eq!(
        infer(&[&first, &second]),
        json!({
            "type": "object",
            "properties": {
                "id": { "type": "integer" },
                "note": { "type": ["string", "null"] },
                "size": { "type": "number" },
                "tags": { "type": "array", "items": {} }
            }
        })
    );
    assert_eq!(infer(&[&json!(null)]), json!({}));
    assert_eq!(infer(&[]), json!({}));
}

#[test]
fn depth_counts_nesting() {
    assert_eq!(depth(&json!(1)), 0);
    assert_eq!(depth(&json!({ "a": [1, { "b": 2 }] })), 3);
}
