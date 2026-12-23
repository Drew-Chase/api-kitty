use std::time::Duration;

use kitten_contract::CheckOutcome;
use kitten_http::{Bytes, HttpError, HttpResponse, Secret};
use kitten_spec::Method;

use super::{Answer, FailureKind, ResponseBody, SendFailure};
use crate::request::Redactor;
use crate::state::OperationKey;
use crate::support::{SPEC, get_cat, snapshot};

fn response(body: &'static [u8], truncated: bool) -> HttpResponse {
    HttpResponse {
        status: 200,
        reason: "OK".to_owned(),
        headers: vec![("content-type".to_owned(), "application/json".to_owned())],
        body: Bytes::from_static(body),
        truncated,
        elapsed: Duration::ZERO,
        final_url: String::new(),
    }
}

fn answer(body: &'static [u8], truncated: bool) -> Answer {
    Answer::read(
        &snapshot(SPEC),
        &get_cat(),
        response(body, truncated),
        Redactor::default(),
    )
}

fn text(answer: &Answer) -> Option<&str> {
    match &answer.body {
        ResponseBody::Text(document) => Some(document.text()),
        _ => None,
    }
}

#[test]
fn json_is_laid_out_and_checked() {
    let answer = answer(b"{\"name\":1}", false);
    assert_eq!(text(&answer), Some("{\n  \"name\": 1\n}"));
    let report = answer.report.unwrap();
    assert!(report.described);
    assert!(report.checks.iter().any(|check| check.outcome == CheckOutcome::Failed));
}

#[test]
fn a_cut_off_character_does_not_make_text_binary() {
    assert_eq!(text(&answer(b"caf\xc3", true)), Some("caf"));
    assert!(matches!(answer(b"caf\xc3", false).body, ResponseBody::Binary));
    assert!(matches!(answer(b"", false).body, ResponseBody::Empty));
    assert!(matches!(answer(b"a\0b", false).body, ResponseBody::Binary));
}

#[test]
fn failures_do_not_show_secrets() {
    let redactor = Redactor::new(&[Secret::new("s3cret")]);
    let failure = SendFailure::of(&HttpError::Other("refused s3cret".to_owned()), &redactor);
    assert_eq!(failure.kind, FailureKind::Other);
    assert_eq!(failure.message, "The request failed: refused hidden.");
}

#[test]
fn a_head_response_is_not_reported_as_empty() {
    let text = SPEC.replace("    get:\n      tags: [cats]", "    head:\n      tags: [cats]");
    let key = OperationKey::new(Method::Head, "/cats/{catId}");
    let answer = Answer::read(&snapshot(&text), &key, response(b"", false), Redactor::default());
    let checks = answer.report.unwrap().checks;
    assert!(checks.iter().all(|check| check.outcome != CheckOutcome::Failed));
}
