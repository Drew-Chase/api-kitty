use serde_json::json;

use super::*;

#[test]
fn merges_all_of_members_through_references() {
    let root = json!({"Base": {"type": "object", "properties": {"a": {}}, "allOf": [{"$ref": "#/Base"}]}});
    let schema = json!({"allOf": [{"$ref": "#/Base"}, {"properties": {"b": {}}}]});
    let flattened = flatten(&root, &schema, Dialect::OpenApi3_1);
    assert_eq!(flattened.schema["type"], json!("object"));
    assert_eq!(flattened.schema["properties"], json!({"a": {}, "b": {}}));
    assert_eq!(flattened.sources.len(), 1);
}
