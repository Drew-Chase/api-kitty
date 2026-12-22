use kitten_spec::{Method, ParameterLocation};

use super::prefill;
use crate::support::{SPEC, operation, spec};

#[test]
fn required_parameters_are_on_and_filled() {
    let spec = spec(SPEC);
    let draft = prefill(&spec, &operation(&spec, Method::Get, "/cats/{catId}"));
    let cat = draft.parameter(ParameterLocation::Path, "catId").unwrap();
    let include = draft.parameter(ParameterLocation::Query, "include").unwrap();
    assert!(cat.enabled && cat.value == "cat_mochi");
    assert!(!include.enabled && include.value.is_empty());
}

#[test]
fn parameters_that_hold_secrets_are_marked() {
    let spec = spec(SPEC);
    let draft = prefill(&spec, &operation(&spec, Method::Get, "/cats/{catId}"));
    assert!(
        draft
            .parameter(ParameterLocation::Query, "accessToken")
            .unwrap()
            .sensitive
    );
    assert!(!draft.parameter(ParameterLocation::Path, "catId").unwrap().sensitive);
}

#[test]
fn the_body_starts_from_the_schema() {
    let spec = spec(SPEC);
    let draft = prefill(&spec, &operation(&spec, Method::Post, "/visits"));
    assert_eq!(draft.body.content_type.as_deref(), Some("application/json"));
    assert_eq!(draft.body.text, "{\n  \"name\": \"Mochi\"\n}");
}
