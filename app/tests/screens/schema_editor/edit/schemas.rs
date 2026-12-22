use serde_json::json;

use super::super::tests::{CAFE, assert_changed, cafe, edit, parse};
use super::super::{NewType, Refusal};
use super::{Deletion, add_schema, delete_schema, rename_schema};
use crate::screens::schema_editor::model::kind::Kind;
use crate::support::at;

const OBJECT: NewType = NewType::Kind(Kind::Object);

#[test]
fn a_schema_can_be_the_first_one() {
    let mut spec = parse("openapi: 3.1.0\ninfo: { title: A, version: '1' }\npaths: {}\n");
    edit(&mut spec, |spec| add_schema(spec, "Cat", &OBJECT)).unwrap();
    assert_eq!(
        spec.get(&at("/components/schemas")),
        Some(&json!({ "Cat": { "type": "object" } }))
    );
    assert_changed(&mut spec, &[], &["components:", "schemas:", "Cat:", "type: object"]);
}

#[test]
fn names_are_checked() {
    let mut spec = cafe();
    let mut add = |name| edit(&mut spec, |spec| add_schema(spec, name, &OBJECT));
    assert_eq!(add("Cat"), Err(Refusal::SchemaExists("Cat".into())));
    assert_eq!(add("Big cat"), Err(Refusal::BadSchemaName));
    assert_eq!(add(""), Err(Refusal::NoName));
    let mut rename = |from, to| edit(&mut spec, |spec| rename_schema(spec, from, to));
    assert_eq!(rename("Cat", "Only"), Err(Refusal::SchemaExists("Only".into())));
    assert_eq!(rename("Dog", "Bird"), Err(Refusal::Gone));
    assert_eq!(rename("Cat", "a b"), Err(Refusal::BadSchemaName));
    assert_eq!(spec.text(), CAFE);
}

#[test]
fn renaming_updates_every_link() {
    let mut spec = cafe();
    edit(&mut spec, |spec| rename_schema(spec, "Cat", "Resident")).unwrap();
    assert_changed(
        &mut spec,
        &[
            "schema: { $ref: '#/components/schemas/Cat' }",
            "$ref: \"#/components/schemas/Cat/properties/name\"",
            "Cat:",
        ],
        &[
            "schema: { $ref: '#/components/schemas/Resident' }",
            "$ref: \"#/components/schemas/Resident/properties/name\"",
            "Resident:",
        ],
    );
}

#[test]
fn a_used_schema_is_deleted_only_when_that_was_confirmed() {
    let mut spec = cafe();
    let asked = edit(&mut spec, |spec| delete_schema(spec, "Cat", false));
    assert_eq!(asked, Ok(Deletion::StillUsed(2)));
    assert_eq!(spec.text(), CAFE);
    let confirmed = edit(&mut spec, |spec| delete_schema(spec, "Cat", true));
    assert_eq!(confirmed, Ok(Deletion::Deleted));
    assert!(spec.get(&at("/components/schemas/Cat")).is_none());
    assert!(spec.text().contains("#/components/schemas/Cat'"));
}

#[test]
fn a_schema_used_only_by_itself_counts_as_unused() {
    let text = "openapi: 3.0.3\npaths: {}\ncomponents:\n  schemas:\n    Node: { properties: { next: { $ref: '#/components/schemas/Node' } } }\n";
    let mut spec = parse(text);
    assert_eq!(
        edit(&mut spec, |spec| delete_schema(spec, "Node", false)),
        Ok(Deletion::Deleted)
    );
    assert_eq!(spec.text(), "openapi: 3.0.3\npaths: {}\n");
}
