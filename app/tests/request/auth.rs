use std::collections::HashMap;

use kitten_http::{Auth, Secret};
use kitten_spec::{Method, SecurityScheme};

use super::{CredentialField, CredentialSlot, auth_entries, credential_slots, required_schemes, secret_values};
use crate::support::{SPEC, operation, spec};

const SERVER: &str = "http://localhost:1";

fn schemes() -> Vec<SecurityScheme> {
    spec(SPEC).security_schemes()
}

fn slot(scheme: &str, field: CredentialField) -> CredentialSlot {
    CredentialSlot {
        scheme: scheme.to_owned(),
        server: SERVER.to_owned(),
        field,
    }
}

#[test]
fn each_scheme_asks_for_its_own_fields() {
    let schemes = schemes();
    let slots: Vec<_> = schemes
        .iter()
        .flat_map(|scheme| credential_slots(scheme, SERVER))
        .collect();
    let expected = [
        slot("cafeToken", CredentialField::Token),
        slot("cafeLogin", CredentialField::Username),
        slot("cafeLogin", CredentialField::Password),
        slot("cafeKey", CredentialField::Key),
    ];
    assert_eq!(slots, expected);
}

#[test]
fn only_filled_credentials_are_sent() {
    let schemes = schemes();
    let schemes: Vec<_> = schemes.iter().collect();
    let secrets = HashMap::from([
        (slot("cafeToken", CredentialField::Token), Secret::new("")),
        (slot("cafeKey", CredentialField::Key), Secret::new("k1")),
    ]);
    let auth = auth_entries(&schemes, SERVER, &secrets);
    assert_eq!(auth.len(), 1);
    assert!(matches!(&auth[0], Auth::Query { name, value } if name == "key" && value.expose() == "k1"));
}

#[test]
fn a_secret_for_one_server_is_not_used_for_another() {
    let schemes = schemes();
    let schemes: Vec<_> = schemes.iter().collect();
    let secrets = HashMap::from([(slot("cafeKey", CredentialField::Key), Secret::new("k1"))]);
    assert!(auth_entries(&schemes, "https://elsewhere.example", &secrets).is_empty());
}

#[test]
fn an_operation_names_the_schemes_it_needs() {
    let spec = spec(SPEC);
    let schemes = spec.security_schemes();
    let visit = operation(&spec, Method::Post, "/visits");
    let names: Vec<_> = required_schemes(&visit, &schemes, 7)
        .iter()
        .map(|scheme| scheme.name.clone())
        .collect();
    assert_eq!(names, ["cafeToken"]);
    assert!(required_schemes(&operation(&spec, Method::Get, "/cats/{catId}"), &schemes, 0).is_empty());
}

#[test]
fn a_user_name_is_only_kept_secret_without_a_password() {
    let values = |username: &str, password: &str| {
        let secrets = HashMap::from([
            (slot("cafeLogin", CredentialField::Username), Secret::new(username)),
            (slot("cafeLogin", CredentialField::Password), Secret::new(password)),
        ]);
        let values = secret_values(&secrets).into_iter();
        let mut values: Vec<_> = values.map(|secret| secret.expose().to_owned()).collect();
        values.sort();
        values
    };
    assert_eq!(values("robin", "hunter2"), ["cm9iaW46aHVudGVyMg==", "hunter2"]);
    assert_eq!(values("sk-1", ""), ["c2stMTo=", "sk-1"]);
    assert_eq!(values("", "hunter2"), ["Omh1bnRlcjI=", "hunter2"]);
    assert!(values("", "").is_empty());
}
