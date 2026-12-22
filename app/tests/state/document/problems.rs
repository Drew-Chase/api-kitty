use std::time::Duration;

use gpui_kit::TestAppContext;
use kitten_spec::Severity;

use crate::state::DocumentEvent;
use crate::support::{SPEC, TestApp, at, record_events, wait};

const DELAY: Duration = Duration::from_millis(150);

#[gpui_kit::test]
fn only_the_newest_text_is_checked(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    wait(DELAY, cx);
    assert!(!document.read_with(cx, |document, _| document.is_checking_problems()));
    let events = record_events::<_, DocumentEvent>(&document, cx);
    let schema = at("/paths/~1visits/post/requestBody/content/application~1json/schema/$ref");
    for name in ["Ct", "Ca"] {
        let reference = format!("#/components/schemas/{name}");
        document.update(cx, |document, cx| document.set(schema.clone(), reference, cx));
        cx.run_until_parked();
    }
    assert!(document.read_with(cx, |document, _| document.is_checking_problems()));
    wait(DELAY, cx);
    let checks = events
        .borrow()
        .iter()
        .filter(|event| **event == DocumentEvent::ProblemsChanged)
        .count();
    assert_eq!(checks, 1);
    let fix = document.read_with(cx, |document, _| {
        assert_eq!(document.problem_count(Severity::Error), 1);
        let mut problems = document.problems().iter();
        let error = problems.find(|problem| problem.severity == Severity::Error);
        error.and_then(|problem| problem.fix.clone())
    });

    document.update(cx, |document, cx| document.apply_fix(fix.unwrap(), cx));
    cx.run_until_parked();
    wait(DELAY, cx);
    assert_eq!(
        document.read_with(cx, |document, _| document.problem_count(Severity::Error)),
        0
    );
}
