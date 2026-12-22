use kitten_spec::Document;
use serde_json::{Value, json};

use super::super::Refusal;
use super::super::tests::{assert_changed, cafe, edit, newer, parse};
use super::{Keyword, set_flag, set_keyword, set_nullable};
use crate::support::at;

const CAFE: &str = super::super::tests::CAFE;

fn keyword(spec: &Document, property: &str, name: &'static str) -> Keyword {
    let schema = at(&format!("/components/schemas/Cat/properties/{property}"));
    Keyword {
        seen: spec.get(&schema.child(name)).cloned(),
        schema,
        name,
    }
}

#[test]
fn a_changed_limit_touches_one_line() {
    let mut spec = cafe();
    let limit = keyword(&spec, "name", "minLength");
    edit(&mut spec, |spec| set_keyword(spec, &limit, Some(json!(2)))).unwrap();
    assert_changed(&mut spec, &["minLength: 1"], &["minLength: 2"]);
}

#[test]
fn an_emptied_field_is_removed() {
    let mut spec = cafe();
    let limit = keyword(&spec, "name", "minLength");
    edit(&mut spec, |spec| set_keyword(spec, &limit, None)).unwrap();
    assert_changed(&mut spec, &["minLength: 1"], &[]);
}

#[test]
fn the_same_value_changes_nothing() {
    let mut spec = cafe();
    let limit = keyword(&spec, "name", "minLength");
    edit(&mut spec, |spec| set_keyword(spec, &limit, Some(json!(1)))).unwrap();
    let missing = keyword(&spec, "name", "format");
    edit(&mut spec, |spec| set_keyword(spec, &missing, None)).unwrap();
    assert_eq!(spec.text(), CAFE);
    assert!(!spec.can_undo());
}

#[test]
fn a_newer_value_from_the_source_view_wins() {
    let mut spec = cafe();
    let limit = keyword(&spec, "name", "minLength");
    let typed = CAFE.replace("minLength: 1", "minLength: 7");
    spec.set_text(typed.clone());
    let outcome = edit(&mut spec, |spec| set_keyword(spec, &limit, Some(json!(2))));
    assert_eq!(outcome, Err(Refusal::Outdated));
    assert_eq!(spec.text(), typed);
}

#[test]
fn a_property_removed_meanwhile_is_not_brought_back() {
    let mut spec = cafe();
    let limit = keyword(&spec, "age", "minimum");
    let typed = CAFE.replace("        age: { type: integer, minimum: 0 }\n", "");
    spec.set_text(typed.clone());
    let outcome = edit(&mut spec, |spec| set_keyword(spec, &limit, Some(json!(2))));
    assert_eq!(outcome, Err(Refusal::Gone));
    assert_eq!(spec.text(), typed);
}

#[test]
fn flags_are_written_only_when_on() {
    let mut spec = cafe();
    let flag = keyword(&spec, "name", "readOnly");
    edit(&mut spec, |spec| set_flag(spec, &flag, true)).unwrap();
    assert_changed(&mut spec, &[], &["readOnly: true"]);
    let flag = keyword(&spec, "name", "readOnly");
    edit(&mut spec, |spec| set_flag(spec, &flag, false)).unwrap();
    assert_eq!(spec.text(), CAFE);
}

#[test]
fn null_in_3_0_is_a_flag() {
    let mut spec = cafe();
    let name = at("/components/schemas/Cat/properties/name");
    edit(&mut spec, |spec| set_nullable(spec, &name, true)).unwrap();
    assert_changed(&mut spec, &[], &["nullable: true"]);
    edit(&mut spec, |spec| set_nullable(spec, &name, false)).unwrap();
    assert_eq!(spec.text(), CAFE);
}

#[test]
fn null_in_3_1_is_a_type_and_an_allowed_value() {
    let mut spec = newer(CAFE);
    let mood = at("/components/schemas/Cat/properties/mood");
    edit(&mut spec, |spec| set_nullable(spec, &mood, true)).unwrap();
    let schema = spec.get(&mood).unwrap();
    assert_eq!(schema["type"], json!(["string", "null"]));
    assert_eq!(schema["enum"], json!(["playful", "sleepy", null]));
    edit(&mut spec, |spec| set_nullable(spec, &mood, false)).unwrap();
    let schema = spec.get(&mood).unwrap();
    assert_eq!(schema["type"], json!("string"));
    assert_eq!(schema["enum"], json!(["playful", "sleepy"]));
}

#[test]
fn values_shared_through_an_anchor_are_left_alone() {
    let text = "openapi: 3.0.3\ncomponents:\n  schemas:\n    A: &a { type: string }\n    B: *a\n";
    let mut spec = parse(text);
    let shared = Keyword {
        schema: at("/components/schemas/B"),
        name: "type",
        seen: Some(json!("string")),
    };
    assert!(set_keyword(&mut spec, &shared, Some(Value::from("integer"))).is_err());
    assert_eq!(spec.text(), text);
}
