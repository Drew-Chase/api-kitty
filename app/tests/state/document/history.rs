use std::time::Duration;

use gpui_kit::{Entity, TestAppContext};
use kitten_spec::ParameterLocation;

use super::Resend;
use crate::request::RequestDraft;
use crate::state::{OpenDocument, RequestSession};
use crate::support::{MockServer, Reply, SPEC, TestApp, get_cat, wait, wait_for_answer, wait_until};

const SAVE_DELAY: Duration = Duration::from_secs(1);

fn session(document: &Entity<OpenDocument>, cx: &mut TestAppContext) -> Entity<RequestSession> {
    let session = document.update(cx, |document, cx| document.session(&get_cat(), cx));
    cx.run_until_parked();
    session
}

fn set_cat(draft: &mut RequestDraft, value: &str) {
    draft.parameter_mut(ParameterLocation::Path, "catId").unwrap().value = value.to_owned();
}

fn send(document: &Entity<OpenDocument>, cx: &mut TestAppContext) {
    let session = session(document, cx);
    document.update(cx, |document, cx| document.send(&get_cat(), cx));
    wait_for_answer(&session, cx);
    cx.run_until_parked();
}

fn resend_newest(document: &Entity<OpenDocument>, cx: &mut TestAppContext) -> Resend {
    document.update(cx, |document, cx| {
        let id = document.history()[0].id;
        document.resend(id, cx)
    })
}

fn paths(server: &MockServer) -> Vec<String> {
    let lines = server
        .requests
        .try_iter()
        .map(|request| request.lines().next().unwrap().to_owned());
    lines.collect()
}

#[gpui_kit::test]
fn resending_repeats_the_request_as_it_was(cx: &mut TestAppContext) {
    let server = MockServer::start(vec![Reply::Json(200, "{}"), Reply::Json(200, "{}")]);
    let text = SPEC.replace("http://localhost:1", &server.url);
    let app = TestApp::start(cx);
    let document = app.open_text(&text, cx);
    let current = session(&document, cx);
    current.update(cx, |session, cx| {
        session.edit_draft(|draft| set_cat(draft, "first"), cx)
    });
    send(&document, cx);
    current.update(cx, |session, cx| {
        session.edit_draft(|draft| set_cat(draft, "second"), cx)
    });
    wait(SAVE_DELAY, cx);

    let app = app.restart(cx);
    let document = app.open_text(&text, cx);
    assert_eq!(resend_newest(&document, cx), Resend::Sent);
    wait_until(cx, |cx| {
        document.read_with(cx, |document, _| document.history().len() == 2)
    });
    assert_eq!(paths(&server), ["GET /cats/first HTTP/1.1", "GET /cats/first HTTP/1.1"]);
}

#[gpui_kit::test]
fn a_request_that_lost_its_secret_is_shown_first(cx: &mut TestAppContext) {
    let server = MockServer::start(vec![Reply::Json(200, "{}")]);
    let text = SPEC.replace("http://localhost:1", &server.url);
    let app = TestApp::start(cx);
    let document = app.open_text(&text, cx);
    session(&document, cx).update(cx, |session, cx| {
        let type_token = |draft: &mut RequestDraft| {
            let token = draft.parameter_mut(ParameterLocation::Query, "accessToken").unwrap();
            token.enabled = true;
            token.value = "typed-secret".to_owned();
        };
        session.edit_draft(type_token, cx);
    });
    send(&document, cx);
    wait(SAVE_DELAY, cx);
    assert!(!app.stored_text().contains("typed-secret"));
    let path = document.read_with(cx, |document, _| document.history()[0].path.clone());
    assert_eq!(path, "/cats/cat_mochi?accessToken=hidden");

    let app = app.restart(cx);
    let document = app.open_text(&text, cx);
    assert_eq!(resend_newest(&document, cx), Resend::NeedsReview);
    let session = session(&document, cx);
    assert!(!session.read_with(cx, |session, _| session.is_sending()));
}

#[gpui_kit::test]
fn older_entries_fill_in_the_request_from_their_path(cx: &mut TestAppContext) {
    let server = MockServer::start(vec![Reply::Json(200, "{}")]);
    let app = TestApp::start(cx);
    let document = app.open_text(&SPEC.replace("http://localhost:1", &server.url), cx);
    session(&document, cx).update(cx, |session, cx| session.edit_draft(|draft| set_cat(draft, "a b"), cx));
    send(&document, cx);
    let current = session(&document, cx);
    current.update(cx, |session, cx| {
        session.edit_draft(|draft| set_cat(draft, "other"), cx)
    });
    document.update(cx, |document, _| document.drafts.sent.clear());
    assert_eq!(resend_newest(&document, cx), Resend::NeedsReview);
    cx.run_until_parked();
    current.read_with(cx, |session, _| {
        let draft = session.draft().unwrap();
        assert_eq!(draft.parameter(ParameterLocation::Path, "catId").unwrap().value, "a b");
    });
}

#[gpui_kit::test]
fn history_can_be_cleared(cx: &mut TestAppContext) {
    let server = MockServer::start(vec![Reply::Json(200, "{}")]);
    let app = TestApp::start(cx);
    let document = app.open_text(&SPEC.replace("http://localhost:1", &server.url), cx);
    send(&document, cx);
    document.update(cx, |document, cx| document.clear_history(cx));
    cx.run_until_parked();
    let app = app.restart(cx);
    let path = app.path("spec.yaml");
    let document = app.open(&path, cx);
    assert!(document.read_with(cx, |document, _| document.history().is_empty()));
}
