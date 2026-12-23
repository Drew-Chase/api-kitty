use std::time::Duration;

use gpui_kit::{Entity, TestAppContext};
use kitten_contract::CheckOutcome;

use crate::response::FailureKind;
use crate::state::{Exchange, OpenDocument, OperationKey, RequestSession};
use crate::support::{MockServer, Reply, SPEC, TestApp, at, book_visit, get_cat, wait, wait_for_answer, wait_until};

const TOKEN: &str = "t0p-secret";

fn open(app: &TestApp, url: &str, cx: &mut TestAppContext) -> Entity<OpenDocument> {
    app.open_text(&SPEC.replace("http://localhost:1", url), cx)
}

fn send(document: &Entity<OpenDocument>, key: &OperationKey, cx: &mut TestAppContext) -> Entity<RequestSession> {
    let session = document.update(cx, |document, cx| document.session(key, cx));
    cx.run_until_parked();
    document.update(cx, |document, cx| document.send(key, cx));
    session
}

fn failure(session: &Entity<RequestSession>, cx: &mut TestAppContext) -> (FailureKind, String) {
    session.read_with(cx, |session, _| match session.exchange() {
        Exchange::Failed(failure) => (failure.kind, failure.message.clone()),
        _ => panic!("a failure is expected"),
    })
}

fn store_token(document: &Entity<OpenDocument>, cx: &mut TestAppContext) {
    let slot = document.read_with(cx, |document, _| {
        document.needed_credentials(&book_visit(), 0).remove(0)
    });
    let vault = document.read_with(cx, |document, _| document.vault().clone());
    vault.update(cx, |vault, cx| vault.set(slot, TOKEN, cx));
}

#[gpui_kit::test]
fn sends_with_credentials_checks_the_answer_and_keeps_history(cx: &mut TestAppContext) {
    let server = MockServer::start(vec![Reply::Json(409, "{\"token\":\"t0p-secret\"}")]);
    let app = TestApp::start(cx);
    let document = open(&app, &server.url, cx);
    store_token(&document, cx);
    let session = send(&document, &book_visit(), cx);
    assert!(session.read_with(cx, |session, _| session.is_sending()));
    wait_for_answer(&session, cx);

    let request = server.requests.recv().unwrap();
    assert!(request.starts_with("POST /visits HTTP/1.1"));
    assert!(request.to_lowercase().contains("authorization: bearer t0p-secret"));
    assert!(request.ends_with("{\n  \"name\": \"Mochi\"\n}"));
    session.read_with(cx, |session, _| {
        let answer = session.answer().unwrap();
        let report = answer.report.as_ref().unwrap();
        assert_eq!(answer.response.status, 409);
        assert!(!report.described && report.checks[0].outcome == CheckOutcome::Failed);
    });
    cx.run_until_parked();
    document.read_with(cx, |document, _| {
        let entry = &document.history()[0];
        assert_eq!((entry.status, entry.path.as_str()), (Some(409), "/visits"));
        assert_eq!(entry.server, server.url);
        assert!(!document.is_dirty());
    });
    wait(Duration::from_secs(1), cx);
    assert!(!app.stored_text().contains(TOKEN));
    assert!(!std::fs::read_to_string(app.path("spec.yaml")).unwrap().contains(TOKEN));
}

#[gpui_kit::test]
fn cancelling_stops_the_request_and_is_recorded(cx: &mut TestAppContext) {
    let server = MockServer::start(vec![Reply::Hang]);
    let app = TestApp::start(cx);
    let document = open(&app, &server.url, cx);
    let session = send(&document, &get_cat(), cx);
    wait_until(cx, |_| server.requests.try_recv().is_ok());
    document.update(cx, |document, cx| document.cancel(&get_cat(), cx));
    cx.run_until_parked();
    assert_eq!(failure(&session, cx).0, FailureKind::Cancelled);
    document.read_with(cx, |document, _| {
        assert_eq!(document.history().len(), 1);
        assert!(document.history()[0].error.is_some());
    });
}

#[gpui_kit::test]
fn a_server_that_is_down_is_reported_and_recorded(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = open(&app, "http://robin:hunter2@127.0.0.1:1", cx);
    let session = send(&document, &get_cat(), cx);
    wait_for_answer(&session, cx);
    cx.run_until_parked();
    assert_eq!(failure(&session, cx).0, FailureKind::NoConnection);
    document.read_with(cx, |document, _| {
        assert_eq!(document.history()[0].server, "http://127.0.0.1:1");
        assert!(!document.history()[0].error.as_ref().unwrap().contains("hunter2"));
    });
}

#[gpui_kit::test]
fn a_request_that_was_never_sent_is_not_in_the_history(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = open(&app, "/v1", cx);
    let session = send(&document, &get_cat(), cx);
    wait_for_answer(&session, cx);
    let (kind, message) = failure(&session, cx);
    assert_eq!(kind, FailureKind::NotSent);
    assert!(message.contains("/v1"));
    assert!(document.read_with(cx, |document, _| document.history().is_empty()));
}

#[gpui_kit::test]
fn a_locked_keychain_stops_the_request(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = open(&app, "http://localhost:1", cx);
    app.store.lock();
    let session = send(&document, &book_visit(), cx);
    wait_for_answer(&session, cx);
    let (kind, message) = failure(&session, cx);
    assert!(kind == FailureKind::NotSent && message.contains("locked"));
}

#[gpui_kit::test]
fn sending_right_away_uses_the_newest_spec(cx: &mut TestAppContext) {
    let server = MockServer::start(vec![Reply::Json(200, "{}")]);
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let session = document.update(cx, |document, cx| {
        document.set(at("/servers/0/url"), server.url.clone(), cx);
        document.send(&get_cat(), cx);
        document.session(&get_cat(), cx)
    });
    wait_until(cx, |cx| session.read_with(cx, |session, _| session.answer().is_some()));
    assert!(server.requests.recv().unwrap().starts_with("GET /cats/cat_mochi "));
}

#[gpui_kit::test]
fn a_redirect_to_another_app_is_shown_and_recorded(cx: &mut TestAppContext) {
    let server = MockServer::start(vec![Reply::Redirect("myapp://callback?code=1")]);
    let app = TestApp::start(cx);
    let document = open(&app, &server.url, cx);
    let session = send(&document, &get_cat(), cx);
    wait_for_answer(&session, cx);
    cx.run_until_parked();
    let status = session.read_with(cx, |session, _| session.answer().map(|answer| answer.response.status));
    assert_eq!(status, Some(302));
    document.read_with(cx, |document, _| assert_eq!(document.history()[0].status, Some(302)));
}
