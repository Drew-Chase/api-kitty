use kitten_spec::{Document, Method, Parameter};
use serde_json::json;

use super::{query_pairs, simple_value, value_text};
use crate::support::{operation, spec};

fn parameter(details: &str) -> (Document, Parameter) {
    let spec = spec(&format!(
        "openapi: 3.0.3\npaths:\n  /a:\n    get:\n      parameters:\n        - {{ name: tag, {details} }}\n"
    ));
    let parameter = operation(&spec, Method::Get, "/a").parameters.remove(0);
    (spec, parameter)
}

fn query(details: &str, value: &str) -> Vec<(String, String)> {
    let (spec, parameter) = parameter(&format!("in: query, {details}"));
    query_pairs(&spec, &parameter, value)
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

#[test]
fn lists_follow_their_style() {
    const LIST: &str = "schema: { type: array }";
    assert_eq!(query(LIST, "a, b"), pairs(&[("tag", "a"), ("tag", "b")]));
    assert_eq!(query(LIST, "[\"a,b\", 1]"), pairs(&[("tag", "a,b"), ("tag", "1")]));
    assert_eq!(
        query(&format!("explode: false, {LIST}"), "a,b"),
        pairs(&[("tag", "a,b")])
    );
    let piped = format!("style: pipeDelimited, {LIST}");
    assert_eq!(query(&piped, "a,b"), pairs(&[("tag", "a|b")]));
}

#[test]
fn objects_follow_their_style() {
    const OBJECT: &str = "schema: { type: object }";
    assert_eq!(query(OBJECT, "{\"a\": 1}"), pairs(&[("a", "1")]));
    assert_eq!(
        query(&format!("explode: false, {OBJECT}"), "{\"a\": 1}"),
        pairs(&[("tag", "a,1")])
    );
    let deep = format!("style: deepObject, {OBJECT}");
    assert_eq!(query(&deep, "{\"a\": 1}"), pairs(&[("tag[a]", "1")]));
    assert_eq!(query(OBJECT, "not json"), pairs(&[("tag", "not json")]));
}

#[test]
fn plain_values_keep_their_commas() {
    assert_eq!(query("schema: { type: string }", "a,b"), pairs(&[("tag", "a,b")]));
    assert_eq!(
        query("content: { application/json: { schema: { type: array } } }", "[1,2]"),
        pairs(&[("tag", "[1,2]")])
    );
}

#[test]
fn header_objects_are_written_on_one_line() {
    let (spec, parameter) = parameter("in: header, explode: true, schema: { type: object }");
    assert_eq!(simple_value(&spec, &parameter, "{\"a\": 1, \"b\": 2}"), "a=1,b=2");
}

#[test]
fn values_are_shown_as_text() {
    assert_eq!(value_text(&json!(["a", 2])), "a,2");
    assert_eq!(value_text(&json!(["a,b"])), "[\"a,b\"]");
    assert_eq!(value_text(&json!(null)), "");
}
