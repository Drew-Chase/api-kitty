use std::collections::HashSet;

use super::*;
use crate::collection::Collection;

fn describe(auths: &[Auth]) -> (Vec<Requirement>, Vec<String>, Value) {
    let none = HashSet::new();
    let secrets = Secrets::gather(&Collection::default());
    let mut schemes = Schemes::default();
    let mut problems = Vec::new();
    let required = auths
        .iter()
        .map(|auth| schemes.require(auth, &Scope::new(&none), &secrets, &mut problems));
    let required = required.collect();
    (required, problems, schemes.into_value().unwrap_or_default())
}

fn key(name: &str) -> Auth {
    let kind = AuthKind::ApiKey {
        name: name.to_owned(),
        place: KeyPlace::Query,
    };
    Auth::new(kind, [])
}

#[test]
fn equal_schemes_are_shared_and_others_get_their_own_name() {
    let (required, _, schemes) = describe(&[key("a"), key("b"), key("a")]);
    assert_eq!(required[0], required[2]);
    assert_eq!(schemes["apiKeyAuth"]["name"], "a");
    assert_eq!(schemes["apiKeyAuth2"]["name"], "b");
}

#[test]
fn sign_in_that_openapi_cannot_describe_is_reported() {
    let unsupported = Auth::new(AuthKind::Unsupported("NTLM".to_owned()), []);
    let (required, problems, _) = describe(&[unsupported, key("")]);
    assert_eq!(required, [Requirement::Open, Requirement::Open]);
    assert_eq!(problems.len(), 2);
}

#[test]
fn oauth_without_addresses_falls_back_to_a_bearer_token() {
    let (_, problems, schemes) = describe(&[Auth::new(AuthKind::OAuth2(OAuth2::default()), [])]);
    assert_eq!(schemes, json!({ "bearerAuth": { "type": "http", "scheme": "bearer" } }));
    assert_eq!(problems.len(), 1);
}
