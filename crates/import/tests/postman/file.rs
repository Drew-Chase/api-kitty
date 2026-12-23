use serde_json::json;

use super::*;

#[test]
fn older_auth_and_header_forms_are_read() {
    let auth = read_auth(Some(
        &json!({ "type": "basic", "basic": { "username": "a", "password": "b" } }),
    ));
    assert_eq!(
        (auth.username.as_str(), auth.secrets.as_slice()),
        ("a", &["b".to_owned()][..])
    );
    let headers = headers(Some(&json!("A: 1\nB:2\n")));
    assert_eq!(headers.len(), 2);
    assert_eq!(headers[1].value, "2");
}

#[test]
fn an_address_can_be_built_from_its_parts() {
    let url = json!({ "protocol": "https", "host": ["a", "example"], "port": "81", "path": ["x", { "value": ":y" }] });
    assert_eq!(address(&url), "https://a.example:81/x/:y");
}

#[test]
fn other_json_is_not_a_collection() {
    for value in [
        json!({}),
        json!({ "info": {} }),
        json!({ "info": { "schema": "collection/v2" } }),
        json!([]),
    ] {
        assert!(read(&value).is_none());
    }
}
