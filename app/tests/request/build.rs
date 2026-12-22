use std::sync::Arc;

use kitten_http::{HttpError, HttpRequest, RequestBody, RequestOptions};
use kitten_spec::{Method, ParameterLocation};

use super::{BuildError, RequestPlan};
use crate::request::{FieldDraft, prefill};
use crate::support::{SPEC, operation, snapshot};

fn plan(method: Method, path: &str) -> RequestPlan {
    let snapshot = Arc::new(snapshot(SPEC));
    let operation = operation(&snapshot.document, method, path);
    RequestPlan {
        draft: prefill(&snapshot.document, &operation),
        operation,
        snapshot,
        address: Some("http://localhost:1/v1/".to_owned()),
        auth: Vec::new(),
        options: RequestOptions::default(),
    }
}

fn build(plan: &RequestPlan) -> HttpRequest {
    plan.build().unwrap()
}

#[test]
fn puts_each_parameter_in_its_place() {
    let mut plan = plan(Method::Get, "/cats/{catId}");
    plan.draft
        .parameter_mut(ParameterLocation::Path, "catId")
        .unwrap()
        .value = "a/b".to_owned();
    let include = plan.draft.parameter_mut(ParameterLocation::Query, "include").unwrap();
    include.enabled = true;
    include.value = "visits,treats".to_owned();
    plan.draft.headers.push(FieldDraft::new("X-Trace", "1"));
    plan.draft.extra_query.push(FieldDraft {
        enabled: false,
        ..FieldDraft::new("off", "1")
    });

    let request = build(&plan);

    assert_eq!(request.method, "GET");
    assert_eq!(request.url, "http://localhost:1/v1/cats/a%2Fb");
    let include = |value: &str| ("include".to_owned(), value.to_owned());
    assert_eq!(request.query, [include("visits"), include("treats")]);
    assert_eq!(request.headers, [("X-Trace".to_owned(), "1".to_owned())]);
    assert!(matches!(request.body, RequestBody::Empty));
}

#[test]
fn sends_the_body_with_its_content_type() {
    let request = build(&plan(Method::Post, "/visits"));
    assert!(matches!(request.body, RequestBody::Text { content_type, .. } if content_type == "application/json"));
}

#[test]
fn explains_what_is_missing() {
    let mut plan = plan(Method::Get, "/cats/{catId}");
    plan.draft.parameters.clear();
    let missing = HttpError::MissingPathValues(vec!["catId".to_owned()]);
    assert_eq!(plan.build().err(), Some(BuildError::Http(missing)));
    plan.address = Some("/v1".to_owned());
    assert_eq!(plan.build().err(), Some(BuildError::RelativeServer("/v1".to_owned())));
    plan.address = None;
    assert_eq!(plan.build().err(), Some(BuildError::NoServer));
}

#[test]
fn a_file_body_needs_a_file() {
    let mut plan = plan(Method::Post, "/visits");
    plan.draft.body.content_type = Some("image/png".to_owned());
    assert_eq!(plan.build().err(), Some(BuildError::NoBodyFile));
}
