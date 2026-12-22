use serde_json::json;

use super::super::Refusal;
use super::super::tests::{CAFE, assert_changed, cafe, edit};
use super::{add_allowed_value, remove_allowed_value};
use crate::support::at;

const MOOD: &str = "/components/schemas/Cat/properties/mood";

#[test]
fn allowed_values_come_and_go_on_one_line() {
    let mut spec = cafe();
    edit(&mut spec, |spec| add_allowed_value(spec, &at(MOOD), json!("napping"))).unwrap();
    assert_changed(
        &mut spec,
        &["enum: [playful, sleepy]"],
        &["enum: [playful, sleepy, napping]"],
    );
    edit(&mut spec, |spec| {
        remove_allowed_value(spec, &at(MOOD), &json!("napping"))
    })
    .unwrap();
    assert_eq!(spec.text(), CAFE);
}

#[test]
fn removing_the_last_value_removes_the_list() {
    let mut spec = cafe();
    for value in ["playful", "sleepy"] {
        edit(&mut spec, |spec| remove_allowed_value(spec, &at(MOOD), &json!(value))).unwrap();
    }
    assert_eq!(
        spec.get(&at(MOOD)),
        Some(&json!({ "type": "string", "default": "sleepy" }))
    );
}

#[test]
fn a_value_is_listed_once() {
    let mut spec = cafe();
    let outcome = edit(&mut spec, |spec| add_allowed_value(spec, &at(MOOD), json!("sleepy")));
    assert_eq!(outcome, Err(Refusal::ValueExists("sleepy".into())));
}

#[test]
fn text_that_looks_like_something_else_stays_text() {
    let mut spec = cafe();
    edit(&mut spec, |spec| add_allowed_value(spec, &at(MOOD), json!("true"))).unwrap();
    assert_eq!(spec.get(&at(MOOD)).unwrap()["enum"][2], json!("true"));
}
