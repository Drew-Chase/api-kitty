use super::pretty_json;

#[test]
fn adds_layout_without_changing_values() {
    let body = br#"{"id":12345678901234567890123, "text":"a, {\"b\": [1]}","empty":[ ],"list":[1.0,{}]}"#;
    let expected = r#"{
  "id": 12345678901234567890123,
  "text": "a, {\"b\": [1]}",
  "empty": [],
  "list": [
    1.0,
    {}
  ]
}"#;
    assert_eq!(pretty_json(body).as_deref(), Some(expected));
}

#[test]
fn leaves_other_text_alone() {
    assert_eq!(pretty_json(b"{\"a\":"), None);
    assert_eq!(pretty_json(b"5"), None);
    assert_eq!(pretty_json(b"\xff"), None);
    assert_eq!(pretty_json("[".repeat(100_000).as_bytes()), None);
}
