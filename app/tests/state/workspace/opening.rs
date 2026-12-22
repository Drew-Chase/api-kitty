use gpui_kit::TestAppContext;
use kitten_spec::Format;

use crate::state::WorkspaceEvent;
use crate::support::{SPEC, TestApp, record_events};

#[gpui_kit::test]
fn opening_the_same_file_twice_shows_it_again(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let first = app.open_text(SPEC, cx);
    let path = app.write("other.yaml", SPEC);
    let other = app.open(&path, cx);
    assert_ne!(first, other);
    let again = app.open(&app.path("data").join("..").join("spec.yaml"), cx);
    assert_eq!(first, again);
    let count = app
        .state
        .workspace
        .read_with(cx, |workspace, _| workspace.documents().count());
    assert_eq!(count, 2);
}

#[gpui_kit::test]
fn two_quick_requests_open_one_document(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let path = app.write("spec.yaml", SPEC);
    app.state.workspace.update(cx, |workspace, cx| {
        workspace.open(path.clone(), cx);
        workspace.open(path, cx);
        assert!(workspace.is_opening());
    });
    cx.run_until_parked();
    app.state.workspace.read_with(cx, |workspace, _| {
        assert_eq!(workspace.documents().count(), 1);
        assert!(!workspace.is_opening());
    });
}

#[gpui_kit::test]
fn a_file_that_cannot_be_opened_is_explained(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let events = record_events::<_, WorkspaceEvent>(&app.state.workspace, cx);
    let missing = app.path("missing.yaml");
    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.open(missing, cx));
    cx.run_until_parked();
    let is_notice = |event: &WorkspaceEvent| matches!(event, WorkspaceEvent::Notice(notice) if notice.message.contains("missing.yaml"));
    assert!(events.borrow().iter().any(is_notice));
}

#[gpui_kit::test]
fn new_specs_and_the_sample_have_no_file(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.create("Naps", Format::Json, cx));
    cx.run_until_parked();
    app.active(cx).read_with(cx, |document, _| {
        assert_eq!(document.outline().title, "Naps");
        assert!(document.path().is_none() && !document.is_dirty());
    });
    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.open_sample(cx));
    cx.run_until_parked();
    let title = app
        .active(cx)
        .read_with(cx, |document, _| document.outline().title.clone());
    assert_eq!(title, "Whisker Cafe");
}
