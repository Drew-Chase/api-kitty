use super::*;
use serde_json::json;

#[test]
fn references_to_schemas_are_counted_wherever_they_sit() {
    let document = json!({
        "paths": {
            "/visits": {
                "post": {
                    "requestBody": { "content": { "application/json": { "schema": { "$ref": "#/components/schemas/VisitInput" } } } },
                    "responses": { "201": { "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Visit" } } } } }
                }
            },
            "/visits/{id}": {
                "get": { "responses": { "200": { "content": { "application/json": { "schema": { "type": "array", "items": { "$ref": "#/components/schemas/Visit" } } } } } } }
            }
        },
        "components": { "schemas": { "Visit": { "type": "object" }, "VisitInput": { "type": "object" } } }
    });
    let counts = count_uses(&document);
    assert_eq!(counts.get("Visit"), Some(&2));
    assert_eq!(counts.get("VisitInput"), Some(&1));
    assert_eq!(counts.get("Unused"), None);
}

#[test]
fn other_references_are_ignored() {
    let document = json!({ "a": { "$ref": "#/components/parameters/Id" }, "b": [1, "text", null] });
    assert!(count_uses(&document).is_empty());
}
