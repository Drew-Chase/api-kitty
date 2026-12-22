use std::sync::Arc;

use kitten_http::{RequestOptions, Secret};
use kitten_spec::{Method, ParameterLocation};

use super::{CurlSource, curl_command};
use crate::request::{FieldDraft, prefill};
use crate::support::{SPEC, operation, snapshot};

fn source(method: Method, path: &str) -> CurlSource {
    let snapshot = Arc::new(snapshot(SPEC));
    let operation = operation(&snapshot.document, method, path);
    CurlSource {
        draft: prefill(&snapshot.document, &operation),
        snapshot,
        operation,
        address: Some("https://whisker.example".to_owned()),
        options: RequestOptions::default(),
        secrets: vec![Secret::new("purr-secret")],
    }
}

#[test]
fn the_command_has_the_request_and_an_auth_placeholder() {
    let command = curl_command(source(Method::Post, "/visits")).unwrap();
    assert!(command.contains("https://whisker.example/visits"));
    assert!(command.contains("Bearer <token>"));
    assert!(command.contains("Mochi"));
}

#[test]
fn typed_secrets_become_placeholders() {
    let mut source = source(Method::Get, "/cats/{catId}");
    let token = source.draft.parameter_mut(ParameterLocation::Query, "accessToken");
    let token = token.unwrap();
    token.value = "typed-token".to_owned();
    token.enabled = true;
    source.draft.headers = vec![
        FieldDraft::new("X-Plain", "has purr-secret inside"),
        FieldDraft::new("X-Session", "typed-session"),
    ];
    source.address = Some("https://whisker.example/purr-secret".to_owned());
    let command = curl_command(source).unwrap();
    for secret in ["purr-secret", "typed-token", "typed-session"] {
        assert!(!command.contains(secret), "{command}");
    }
    assert!(command.contains("accessToken=YOUR_VALUE"), "{command}");
}

#[test]
fn a_secret_in_a_body_is_left_out() {
    let mut json = source(Method::Post, "/visits");
    json.draft.body.text = "{\"password\":\"typed-password\",\"name\":\"Mochi\"}".to_owned();
    let command = curl_command(json).unwrap();
    assert!(!command.contains("typed-password"));
    assert!(command.contains("Mochi"));

    let mut broken = source(Method::Post, "/visits");
    broken.draft.body.text = "{\"password\":\"typed-password\"".to_owned();
    let command = curl_command(broken).unwrap();
    assert!(!command.contains("typed-password"));
    assert!(command.contains("YOUR_VALUE"));
}

#[test]
fn a_request_that_cannot_be_built_says_why() {
    let mut source = source(Method::Get, "/cats/{catId}");
    source.draft.parameters[0].value.clear();
    assert!(curl_command(source).unwrap_err().contains("catId"));
}
