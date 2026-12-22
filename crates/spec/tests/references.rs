use serde_json::json;

use super::{collect, resolve};
use crate::whisker_cafe::{at, json as cafe_json, yaml};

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

#[test]
fn every_schema_use_is_counted_in_one_pass() {
    for document in [yaml(), cafe_json()] {
        let uses = document.schema_uses();
        let schemas = document.value()["components"]["schemas"].as_object().unwrap();
        for name in schemas.keys() {
            let schema = at("/components/schemas").child(name);
            let usages = document.usages_of(&schema);
            let elsewhere = usages.iter().filter(|usage| !usage.starts_with(&schema)).count();
            assert_eq!(uses.get(name).copied().unwrap_or(0), elsewhere, "{name}");
        }
        assert!(uses.values().any(|count| *count > 1));
    }
}
