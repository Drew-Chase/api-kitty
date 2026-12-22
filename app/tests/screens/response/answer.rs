use std::sync::Arc;
use std::time::Duration;

use kitten_contract::{Check, CheckOutcome, ResponseReport};
use kitten_http::HttpResponse;

use super::*;
use crate::request::Redactor;
use crate::response::{Answer, ResponseBody};
use crate::support::{SPEC, get_cat, snapshot};

fn answer(status: u16, truncated: bool, report: Option<ResponseReport>) -> Arc<Answer> {
    Arc::new(Answer {
        response: HttpResponse {
            status,
            reason: "R".repeat(100),
            headers: vec![("x-cat".to_owned(), "Mochi".to_owned())],
            body: "hello".into(),
            truncated,
            elapsed: Duration::from_millis(61),
            final_url: String::new(),
        },
        body: ResponseBody::Empty,
        report,
        redactor: Redactor::default(),
    })
}

fn described(is_described: bool) -> Option<ResponseReport> {
    Some(ResponseReport {
        described: is_described,
        checks: vec![Check {
            title: "Checked".to_owned(),
            outcome: CheckOutcome::Failed,
            details: Vec::new(),
        }],
    })
}

#[test]
fn a_summary_is_ready_to_draw() {
    let summary = AnswerSummary::new(answer(200, true, described(true)), None);
    assert_eq!((summary.duration.as_str(), summary.size.as_str()), ("61 ms", "5 B"));
    assert_eq!(summary.headers_text(), "x-cat: Mochi");
    assert!(summary.reason.len() < 100 && summary.is_truncated());
    assert!(summary.spec_line.is_none());
}

#[test]
fn an_unchecked_answer_says_the_operation_is_gone() {
    let summary = AnswerSummary::new(answer(200, false, None), None);
    let line = summary.spec_line.clone().unwrap();
    assert!(line.text.contains("no longer in the spec") && !line.is_described);
    assert!(summary.checks().is_empty());
}

#[test]
fn an_error_without_a_description_is_still_called_described() {
    let summary = AnswerSummary::new(answer(404, false, described(true)), Some(" ".to_owned()));
    assert_eq!(summary.spec_line.clone().unwrap().text, "Described in the spec.");
}

#[test]
fn finds_the_description_for_a_status_range_or_the_default() {
    let spec = SPEC.replace(
        "          description: The cat\n",
        "          description: The cat\n        4XX:\n          description: Not found\n        default:\n          description: Anything\n",
    );
    let snapshot = snapshot(&spec);
    let operation = snapshot.outline.operation(&get_cat()).unwrap();
    assert_eq!(description_of(operation, 200).as_deref(), Some("The cat"));
    assert_eq!(description_of(operation, 404).as_deref(), Some("Not found"));
    assert_eq!(description_of(operation, 500).as_deref(), Some("Anything"));
}
