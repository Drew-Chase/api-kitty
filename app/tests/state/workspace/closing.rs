use gpui_kit::TestAppContext;

use crate::state::WorkspaceEvent;
use crate::support::{SPEC, TestApp, at, record_events};

#[gpui_kit::test]
fn a_clean_document_closes_at_once(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let first = app.open_text(SPEC, cx);
    let path = app.write("other.yaml", SPEC);
    let other = app.open(&path, cx);
    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.request_close(&other, cx));
    cx.run_until_parked();
    assert_eq!(app.active(cx), first);
}

#[gpui_kit::test]
fn an_edit_still_being_made_counts_as_unsaved(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let events = record_events::<_, WorkspaceEvent>(&app.state.workspace, cx);
    document.update(cx, |document, cx| document.set(at("/info/title"), "New", cx));
    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.request_close(&document, cx));
    cx.run_until_parked();
    assert!(matches!(&events.borrow()[..], [WorkspaceEvent::ConfirmClose(asked)] if *asked == document));

    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.save_and_close(&document, cx));
    cx.run_until_parked();
    let count = app
        .state
        .workspace
        .read_with(cx, |workspace, _| workspace.documents().count());
    assert_eq!(count, 0);
    assert!(
        std::fs::read_to_string(app.path("spec.yaml"))
            .unwrap()
            .contains("title: New")
    );
}

#[gpui_kit::test]
fn quitting_asks_about_unsaved_text(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let events = record_events::<_, WorkspaceEvent>(&app.state.workspace, cx);
    document.update(cx, |document, cx| document.type_source("openapi: 3.1.0\n", cx));
    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.request_quit(cx));
    cx.run_until_parked();
    assert!(matches!(&events.borrow()[..], [WorkspaceEvent::ConfirmQuit(unsaved)] if unsaved.len() == 1));
}

#[gpui_kit::test]
fn quitting_writes_what_was_just_typed(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    document.update(cx, |document, cx| document.use_custom_server("http://localhost:77", cx));
    let written = app
        .state
        .workspace
        .update(cx, |workspace, cx| workspace.finish_writing(cx));
    cx.foreground_executor().block_test(written);
    assert!(app.stored_text().contains("http://localhost:77"));
}
