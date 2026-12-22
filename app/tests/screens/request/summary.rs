use kitten_spec::{Method, ParameterLocation};
use serde_json::json;

use super::{MissingPathValues, chosen_requirement, is_missing, known_values, readable_name, shown_path, title};
use crate::request::{RequestDraft, prefill};
use crate::support::{SPEC, operation, spec};

const PATH: &str = "/cats/{catId}";

fn cat_draft(value: &str) -> RequestDraft {
    let spec = spec(SPEC);
    let mut draft = prefill(&spec, &operation(&spec, Method::Get, PATH));
    draft.parameter_mut(ParameterLocation::Path, "catId").unwrap().value = value.to_owned();
    draft
}

#[test]
fn an_empty_path_value_is_missing() {
    let spec = spec(SPEC);
    let get_cat = operation(&spec, Method::Get, PATH);
    assert!(MissingPathValues::of(&get_cat, &cat_draft("cat_mochi")).is_empty());

    let missing = MissingPathValues::of(&get_cat, &cat_draft(""));
    assert_eq!(missing.to_fill, ["catId"]);
    assert_eq!(missing.message(), "Fill in catId to send this request.");
    assert!(is_missing(&get_cat.parameters[0], &cat_draft("")));
}

#[test]
fn a_placeholder_without_a_parameter_is_explained() {
    let spec = spec("openapi: 3.0.3\npaths:\n  /cats/{catId}:\n    get: { responses: {} }\n");
    let get_cat = operation(&spec, Method::Get, PATH);
    let missing = MissingPathValues::of(&get_cat, &RequestDraft::default());
    assert!(missing.to_fill.is_empty());
    assert!(missing.message().contains("no path parameter"));
}

#[test]
fn the_address_shows_values_but_not_secrets() {
    assert_eq!(shown_path(PATH, Some(&cat_draft("cat_mochi"))), "/cats/cat_mochi");
    assert_eq!(shown_path(PATH, Some(&cat_draft(""))), PATH);
    assert_eq!(shown_path(PATH, None), PATH);

    let mut draft = cat_draft("cat_mochi");
    draft.parameters[0].sensitive = true;
    assert!(!shown_path(PATH, Some(&draft)).contains("cat_mochi"));
}

#[test]
fn titles_fall_back_to_the_path_and_stay_short() {
    let spec = spec(SPEC);
    let mut get_cat = operation(&spec, Method::Get, PATH);
    assert_eq!(title(Some(&get_cat), PATH), "Get a cat");
    assert_eq!(title(None, PATH), PATH);
    get_cat.summary = Some("é".repeat(500));
    assert_eq!(title(Some(&get_cat), PATH).chars().count(), 83);
}

#[test]
fn example_names_read_like_words() {
    assert_eq!(readable_name("weekendVisit"), "Weekend visit");
    assert_eq!(readable_name("two_treats-please"), "Two treats please");
    assert_eq!(readable_name("badURL"), "Bad URL");
    assert_eq!(readable_name(""), "");
}

#[test]
fn enums_and_booleans_offer_their_values() {
    assert_eq!(known_values(&json!({ "enum": ["a", 2, null] })), ["a", "2"]);
    assert_eq!(known_values(&json!({ "type": "boolean" })), ["true", "false"]);
    assert!(known_values(&json!({ "type": "string" })).is_empty());
}

#[test]
fn an_unknown_security_choice_means_the_first() {
    let spec = spec(SPEC);
    let book = operation(&spec, Method::Post, "/visits");
    assert_eq!(chosen_requirement(&book, 7).unwrap().0, 0);
    assert!(chosen_requirement(&operation(&spec, Method::Get, PATH), 0).is_none());
}
