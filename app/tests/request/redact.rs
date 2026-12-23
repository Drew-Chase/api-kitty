use kitten_http::{Auth, Secret};
use serde_json::json;

use super::{Redactor, is_sensitive_name, without_credentials};
use crate::request::{BodyDraft, FieldDraft, RequestDraft};

fn redactor(secret: &str) -> Redactor {
    Redactor::new(&[Secret::new(secret)])
}

fn json_body(text: &str) -> RequestDraft {
    RequestDraft {
        body: BodyDraft {
            text: text.to_owned(),
            ..BodyDraft::default()
        },
        ..RequestDraft::default()
    }
}

#[test]
fn recognizes_names_that_hold_secrets() {
    for name in [
        "Authorization",
        "X-Api-Key",
        "access_token",
        "userPassword",
        "Set-Cookie",
    ] {
        assert!(is_sensitive_name(name), "{name}");
    }
    for name in ["author", "catId", "key", "Accept"] {
        assert!(!is_sensitive_name(name), "{name}");
    }
}

#[test]
fn removes_credentials_from_addresses() {
    assert_eq!(without_credentials("http://a:p@ss@host:1/x@y"), "http://host:1/x@y");
    assert_eq!(without_credentials("/v1"), "/v1");
}

#[test]
fn hides_every_written_form_of_a_secret() {
    let redactor = redactor("p&ss \"1");
    for text in ["p&ss \"1", "p%26ss+%221", "p%26ss%20%221", "p&ss \\\"1"] {
        assert_eq!(redactor.hide(&format!("<{text}>")), "<hidden>");
    }
}

#[test]
fn hides_an_encoded_login() {
    let login = Auth::Basic {
        username: Secret::new("robin"),
        password: Secret::new("hunter2"),
    };
    let mut echoed = json!({ "headers": ["Basic cm9iaW46aHVudGVyMg=="], "ok": true });
    assert!(Redactor::default().and_auth(&[login]).hide_in_value(&mut echoed));
    assert_eq!(echoed, json!({ "headers": ["Basic hidden"], "ok": true }));
}

#[test]
fn stored_drafts_lose_typed_secrets() {
    let mut draft = json_body("{\"name\": \"Mochi\", \"password\": \"hunter2\", \"note\": \"t0ken\"}");
    draft.headers = vec![
        FieldDraft::new("Authorization", "Bearer abc"),
        FieldDraft::new("X-Note", "is t0ken"),
    ];
    let redacted = redactor("t0ken").draft(&draft);
    let stored = serde_json::to_string(&redacted.draft).unwrap();
    assert!(redacted.hides_values);
    assert!(stored.contains("Mochi"));
    for secret in ["hunter2", "t0ken", "abc"] {
        assert!(!stored.contains(secret), "{secret}");
    }
}

#[test]
fn a_body_that_is_not_json_is_dropped_when_it_may_hold_a_secret() {
    let redacted = redactor("x1").draft(&json_body("password: hunter2"));
    assert!(redacted.draft.body.text.is_empty() && redacted.hides_values);
    let harmless = redactor("x1").draft(&json_body("name: Mochi"));
    assert!(harmless.draft.body.text == "name: Mochi" && !harmless.hides_values);
}

#[test]
fn a_short_secret_is_only_hidden_where_it_stands_alone() {
    let text = "latest test contest \"test\" test-1 _test_ a%20test b\\ntest c\\u00e9test testing";
    let shown = "latest hidden contest \"hidden\" hidden-1 _hidden_ a%20hidden b\\nhidden c\\u00e9hidden testing";
    assert_eq!(redactor("test").hide(text), shown);
    assert_eq!(redactor("1234").hide("id=1234&n=912345"), "id=hidden&n=912345");
    assert_eq!(redactor("a1").hide("a1 ba1c"), "hidden ba1c");
}

#[test]
fn a_distinctive_secret_is_hidden_inside_other_text() {
    for secret in ["hunter2", "pa-ss", "correcthorse", "geheim\u{fc}", "20261222"] {
        assert_eq!(redactor(secret).hide(&format!("x{secret}y")), "xhiddeny", "{secret}");
    }
}

#[test]
fn a_user_name_is_only_a_secret_when_it_has_no_password() {
    let login = |password: &str| {
        let auth = Auth::Basic {
            username: Secret::new("sk-live-99"),
            password: Secret::new(password),
        };
        Redactor::default().and_auth(&[auth]).hide("user sk-live-99")
    };
    assert_eq!(login("hunter2"), "user sk-live-99");
    assert_eq!(login(""), "user hidden");
}

#[test]
fn a_mistyped_address_loses_its_password_too() {
    for (typed, stored) in [
        ("https:///admin:hunter2@localhost:8080", "https:///localhost:8080"),
        ("https:/admin:hunter2@localhost", "https:/localhost"),
        ("https:\\\\admin:hunter2@localhost/a", "https:\\\\localhost/a"),
        ("https:admin:hunter2@localhost", "localhost"),
        ("admin:hunter2@localhost:8080", "localhost:8080"),
        ("https://admin:hunter2@{host}/v1", "https://{host}/v1"),
        ("https://admin:hun/ter2@localhost", "https://localhost"),
    ] {
        assert_eq!(without_credentials(typed), stored);
    }
    for harmless in [
        "https://host:443/users/me@example.com",
        "https://{region}.whisker.example:{port}/a@b",
        "http://[::1]:80/a@b",
        "HTTPS://Host",
        "",
    ] {
        assert_eq!(without_credentials(harmless), harmless);
    }
}
