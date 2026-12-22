use kitten_spec::Method;
use serde_json::json;

use super::{
    SecurityMode, own_security, scopes_of, toggle_scope, with_choice, with_scheme, without_choice, without_scheme,
    write,
};
use crate::screens::endpoint_editor::edits::Outcome;
use crate::state::OperationKey;
use crate::support::spec;

const SPEC: &str = "\
openapi: 3.0.3
security:
  - token: []
paths:
  /cats:
    get:
      responses: {}
components:
  securitySchemes:
    login:
      type: oauth2
      flows:
        implicit: { scopes: { read: Read, write: Write } }
        password: { scopes: { read: Read } }
";

#[test]
fn no_security_and_empty_security_mean_different_things() {
    assert_eq!(SecurityMode::of(None), SecurityMode::Inherited);
    assert_eq!(SecurityMode::of(Some(&json!([]))), SecurityMode::Open);
    assert_eq!(SecurityMode::of(Some(&json!([{}]))), SecurityMode::Own);
}

#[test]
fn own_security_starts_from_the_whole_spec() {
    let inherited = json!([{ "token": [] }]);
    assert_eq!(own_security(Some(&inherited), Some("login")), Some(inherited));
    assert_eq!(
        own_security(Some(&json!([])), Some("login")),
        Some(json!([{ "login": [] }]))
    );
    assert_eq!(own_security(None, None), None);
}

#[test]
fn going_back_to_the_whole_spec_leaves_no_trace() {
    let key = OperationKey::new(Method::Get, "/cats");
    let mut spec = spec(SPEC);
    let own = json!([]);
    assert_eq!(write(&mut spec, &key, None, Some(own.clone())).unwrap(), Outcome::Done);
    assert_eq!(write(&mut spec, &key, None, None).unwrap(), Outcome::ChangedElsewhere);
    write(&mut spec, &key, Some(&own), None).unwrap();
    assert_eq!(spec.text(), SPEC);
}

#[test]
fn choices_schemes_and_scopes_change_one_at_a_time() {
    let written = with_choice(&json!([{ "a": [] }]), "b");
    assert_eq!(written, json!([{ "a": [] }, { "b": [] }]));
    let both = with_scheme(&written, 1, "c");
    assert_eq!(both, json!([{ "a": [] }, { "b": [], "c": [] }]));
    let scoped = toggle_scope(&both, 1, "c", "read");
    assert_eq!(scoped[1]["c"], json!(["read"]));
    assert_eq!(toggle_scope(&scoped, 1, "c", "read"), both);
    assert_eq!(without_scheme(&both, 1, "c"), written);
    assert_eq!(without_choice(&written, 1), json!([{ "a": [] }]));
    assert_eq!(without_choice(&written, 9), written);
}

#[test]
fn scopes_are_listed_once() {
    assert_eq!(scopes_of(&spec(SPEC), "login"), ["read", "write"]);
    assert!(scopes_of(&spec(SPEC), "missing").is_empty());
}
