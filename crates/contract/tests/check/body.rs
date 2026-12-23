use serde_json::json;

use super::*;

fn run_check(schema: Value, body: &[u8], content_type: Option<&str>) -> Check {
    let media = json!({ "schema": schema });
    check(&json!({}), Some(&media), body, content_type, Dialect::OpenApi3_1)
}

#[test]
fn reports_invalid_and_empty_bodies() {
    let invalid = run_check(json!({}), b"{oops", Some("application/json"));
    assert_eq!(invalid.title, "Body is not valid JSON");
    let empty = run_check(json!({}), b"", None);
    assert_eq!(empty.details, ["The body is empty"]);
}

#[test]
fn survives_extremely_nested_bodies() {
    let body = "[".repeat(100_000);
    assert_eq!(
        run_check(json!({}), body.as_bytes(), None).outcome,
        CheckOutcome::Failed
    );
}

#[test]
fn checks_plain_text_against_string_schemas() {
    let text = run_check(json!({"type": "string", "maxLength": 1}), b"ab", Some("text/plain"));
    assert_eq!(text.details, ["The body should have a length of at most 1, but has 2"]);
    let other = run_check(json!({"type": "object"}), b"<a/>", Some("text/xml"));
    assert_eq!(other.outcome, CheckOutcome::Skipped);
}

#[test]
fn accepts_a_byte_order_mark() {
    let marked = run_check(json!({"type": "object"}), b"\xEF\xBB\xBF{}", None);
    assert_eq!(marked.title, "Body matches the schema");
}

#[test]
fn valid_json_that_is_nested_too_deeply_is_not_called_invalid() {
    let body = format!("{}{}", "[".repeat(5_000), "]".repeat(5_000));
    let check = run_check(json!({"type": "array"}), body.as_bytes(), Some("application/json"));
    assert_eq!(check.outcome, CheckOutcome::Skipped);
    assert_eq!(check.title, "The body is nested too deeply to check");
}
