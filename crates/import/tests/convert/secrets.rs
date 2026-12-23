use serde_json::json;

use super::*;
use crate::collection::Environment;

fn secrets_of(auth: Auth, variables: Vec<Variable>) -> Secrets {
    Secrets::gather(&Collection {
        auth,
        variables,
        ..Collection::default()
    })
}

#[test]
fn secret_names_are_recognised() {
    for name in [
        "X-API-Key",
        "db_pwd",
        "clientSecret",
        "jwt",
        "PRIVATE_KEY",
        "access_token",
    ] {
        assert!(is_secret_name(name), "{name}");
    }
    for name in ["name", "key", "monkey", "author"] {
        assert!(!is_secret_name(name), "{name}");
    }
}

#[test]
fn a_variable_used_to_sign_in_is_secret_whatever_its_name() {
    let auth = Auth::new(AuthKind::Bearer, ["{{mine}}".to_owned()]);
    let variables = vec![Variable::new("mine", "{{inner}}"), Variable::new("inner", "abcdef123")];
    let secrets = secrets_of(auth, variables);
    assert!(secrets.names.contains("mine") && secrets.names.contains("inner"));
    assert_eq!(secrets.clean("see abcdef123."), "see [removed].");
}

#[test]
fn short_values_are_removed_only_as_whole_words() {
    let secrets = secrets_of(Auth::new(AuthKind::Bearer, ["test".to_owned()]), Vec::new());
    assert_eq!(secrets.clean("the latest test"), "the latest [removed]");
    assert_eq!(secrets.clean_name("test"), "test");
}

#[test]
fn encoded_forms_are_removed_too() {
    let secrets = secrets_of(Auth::basic("miso", "p@ss/word \"9\""), Vec::new());
    let encoded = STANDARD.encode("miso:p@ss/word \"9\"");
    for text in ["p%40ss%2Fword%20%229%22", "p@ss/word \\\"9\\\"", encoded.as_str()] {
        assert_eq!(secrets.clean(text), REMOVED, "{text}");
    }
}

#[test]
fn every_environment_is_searched() {
    let hidden = Variable {
        secret: true,
        ..Variable::new("x", "from-staging-9")
    };
    let secrets = Secrets::gather(&Collection {
        environments: vec![Environment {
            name: "Staging".to_owned(),
            variables: vec![hidden],
        }],
        ..Collection::default()
    });
    assert!(secrets.holds("from-staging-9"));
}

#[test]
fn json_loses_secret_fields_and_keeps_the_rest() {
    let secrets = secrets_of(Auth::none(), Vec::new());
    let mut value = json!({
        "token": "a", "password": 5, "sessions": [{ "id": 1 }], "tokens": ["a", "b"], "isSecret": true, "name": "n"
    });
    let mut removed = Vec::new();
    secrets.clean_json(&mut value, &mut removed);
    assert_eq!(
        value,
        json!({ "token": "", "password": 0, "sessions": [{ "id": 1 }], "tokens": ["", ""], "isSecret": true, "name": "n" })
    );
    assert_eq!(removed, ["token", "password", "tokens"]);
}

#[test]
fn credentials_are_found_in_addresses() {
    assert_eq!(split_credentials("https://a:b@c/d"), Some((8, "a:b")));
    assert_eq!(split_credentials("https://c/d@e"), None);
    assert_eq!(split_credentials("c@d"), None);
}
