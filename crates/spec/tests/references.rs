use serde_json::json;

use super::{collect, resolve};
use crate::whisker_cafe::{at, yaml};

#[test]
fn pointers_lead_through_references() {
    let document = yaml();
    let (pointer, value) = document.resolve(&at("/paths/~1cats/get/parameters/0/name")).unwrap();
    assert_eq!(pointer, at("/components/parameters/Limit/name"));
    assert_eq!(value, "limit");
    assert_eq!(document.resolve(&at("/paths/~1cats/get/parameters/9")), None);
}

#[test]
fn chains_of_references_are_followed() {
    let root = json!({ "a": { "$ref": "#/b" }, "b": { "$ref": "#/c/d" }, "c": { "$ref": "#/e" }, "e": { "d": 1 } });
    assert_eq!(resolve(&root, &at("/a")), Some((at("/e/d"), &json!(1))));
}

#[test]
fn text_that_looks_like_a_reference_in_data_is_ignored() {
    let root = json!({
        "components": { "schemas": {
            "A": {
                "example": { "$ref": "#/nowhere" },
                "default": { "$ref": "#/nowhere" },
                "examples": [{ "$ref": "#/nowhere" }],
                "properties": { "example": { "$ref": "#/here" }, "$ref": { "type": "string" } },
            }
        } },
        "paths": { "/a": { "get": { "responses": {
            "default": { "$ref": "#/here" },
            "200": { "content": { "a/b": { "examples": {
                "one": { "$ref": "#/here" },
                "two": { "value": { "$ref": "#/nowhere" } },
            } } } },
        } } } },
    });
    let targets: Vec<_> = collect(&root).into_iter().map(|reference| reference.written).collect();
    assert_eq!(targets, ["#/here"; 3]);
}

#[test]
fn usages_cover_schemas_and_security_schemes() {
    let document = yaml();
    let moods = document.usages_of(&at("/components/schemas/Mood"));
    assert_eq!(
        moods,
        [
            at("/paths/~1cats/get/parameters/1/schema"),
            at("/components/schemas/Cat/properties/mood"),
        ]
    );
    let staff = document.usages_of(&at("/components/securitySchemes/staffKey"));
    assert_eq!(staff, [at("/paths/~1cats/post/security/0")]);
    assert_eq!(document.usages_of(&at("/components/responses/NotFound")).len(), 3);
}
