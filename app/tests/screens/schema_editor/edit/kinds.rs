use serde_json::{Value, json};

use super::super::Refusal;
use super::super::tests::{CAFE, assert_changed, cafe, edit, newer};
use super::{NewType, change_type};
use crate::screens::schema_editor::model::kind::Kind;
use crate::support::at;

const PROPERTIES: &str = "/components/schemas/Cat/properties";

fn change(spec: &mut kitten_spec::Document, name: &str, wanted: NewType) -> Result<Value, Refusal> {
    let place = at(&format!("{PROPERTIES}/{name}"));
    let seen = spec.get(&place).unwrap().clone();
    edit(spec, |spec| change_type(spec, &place, &seen, &wanted))?;
    Ok(spec.get(&place).unwrap().clone())
}

#[test]
fn a_new_type_drops_only_the_rules_that_no_longer_fit() {
    let mut spec = cafe();
    change(&mut spec, "name", NewType::Kind(Kind::Integer)).unwrap();
    assert_changed(&mut spec, &["minLength: 1", "type: string"], &["type: integer"]);
}

#[test]
fn an_integer_can_become_a_number_and_keep_its_limits() {
    let mut spec = cafe();
    let schema = change(&mut spec, "age", NewType::Kind(Kind::Number)).unwrap();
    assert_eq!(schema, json!({ "type": "number", "minimum": 0 }));
}

#[test]
fn allowed_values_of_another_type_are_dropped() {
    let mut spec = cafe();
    let schema = change(&mut spec, "mood", NewType::Kind(Kind::Boolean)).unwrap();
    assert_eq!(schema, json!({ "type": "boolean" }));
}

#[test]
fn arrays_start_with_items() {
    let mut spec = cafe();
    let schema = change(&mut spec, "age", NewType::Kind(Kind::Array)).unwrap();
    assert_eq!(schema, json!({ "type": "array", "items": { "type": "string" } }));
}

#[test]
fn a_property_can_become_a_link_and_back() {
    let mut spec = cafe();
    let schema = change(&mut spec, "name", NewType::Link("Only".into())).unwrap();
    assert_eq!(
        schema,
        json!({ "$ref": "#/components/schemas/Only", "x-label": "Name" })
    );
    assert!(spec.text().contains("name: # shown on the door"));
    let schema = change(&mut spec, "name", NewType::Kind(Kind::String)).unwrap();
    assert_eq!(schema, json!({ "type": "string", "x-label": "Name" }));
}

#[test]
fn choosing_the_same_type_changes_nothing() {
    let mut spec = cafe();
    change(&mut spec, "name", NewType::Kind(Kind::String)).unwrap();
    let only = at("/components/schemas/Only");
    let seen = spec.get(&only).unwrap().clone();
    edit(&mut spec, |spec| {
        change_type(spec, &only, &seen, &NewType::Kind(Kind::Object))
    })
    .unwrap();
    assert_eq!(spec.text(), CAFE);
}

#[test]
fn null_stays_allowed_in_3_1() {
    let mut spec = newer(&CAFE.replace("age: { type: integer", "age: { type: [integer, 'null']"));
    let schema = change(&mut spec, "age", NewType::Kind(Kind::String)).unwrap();
    assert_eq!(schema, json!({ "type": ["string", "null"] }));
}

#[test]
fn a_type_changed_in_the_source_is_not_overwritten() {
    let mut spec = cafe();
    let place = at(&format!("{PROPERTIES}/age"));
    let seen = json!({ "type": "string" });
    let outcome = edit(&mut spec, |spec| {
        change_type(spec, &place, &seen, &NewType::Kind(Kind::Boolean))
    });
    assert_eq!(outcome, Err(Refusal::Outdated));
    assert_eq!(
        change(&mut spec, "age", NewType::Link("Nobody".into())),
        Err(Refusal::Gone)
    );
    assert_eq!(spec.text(), CAFE);
}
