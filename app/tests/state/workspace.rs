use gpui_kit::TestAppContext;

use super::{NoticeKind, View, WorkspaceEvent};
use crate::state::SaveOutcome;
use crate::support::{SPEC, TestApp, at, record_events};

#[gpui_kit::test]
fn saving_a_new_spec_asks_where_to_put_it(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let workspace = &app.state.workspace;
    workspace.update(cx, |workspace, cx| workspace.open_sample(cx));
    cx.run_until_parked();
    let document = app.active(cx);
    let cancelled = workspace.update(cx, |workspace, cx| workspace.save(&document, cx));
    assert_eq!(cx.foreground_executor().block_test(cancelled), SaveOutcome::NeedsPath);

    let path = app.path("cafe.yaml");
    *app.picker.answer.borrow_mut() = Some(path.clone());
    let saved = workspace.update(cx, |workspace, cx| workspace.save(&document, cx));
    assert_eq!(cx.foreground_executor().block_test(saved), SaveOutcome::Saved);
    assert_eq!(app.picker.asked.get(), 2);
    assert_eq!(document.read_with(cx, |document, _| document.file_name()), "cafe.yaml");
    assert!(path.exists());
}

#[gpui_kit::test]
fn a_failed_edit_becomes_a_notice(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let events = record_events::<_, WorkspaceEvent>(&app.state.workspace, cx);
    document.update(cx, |document, cx| document.remove(at("/nowhere"), cx));
    cx.run_until_parked();
    let events = events.borrow();
    assert!(matches!(&events[..], [WorkspaceEvent::Notice(notice)] if notice.kind == NoticeKind::Error));
}

#[gpui_kit::test]
fn the_view_changes_once(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let events = record_events::<_, WorkspaceEvent>(&app.state.workspace, cx);
    app.state.workspace.update(cx, |workspace, cx| {
        workspace.show_view(View::Source, cx);
        workspace.show_view(View::Source, cx);
        assert_eq!(workspace.view(), View::Source);
    });
    assert_eq!(events.borrow().len(), 1);
}
