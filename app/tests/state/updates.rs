use std::path::PathBuf;

use gpui_kit::TestAppContext;

use super::*;
use crate::state::WorkspaceEvent;
use crate::support::{SPEC, TestApp, at, record_events, releases, version, wait_until};

fn finished() -> Installing {
    Installing::Done(Ok(Finish::RunSetup(PathBuf::from("/nowhere/setup"))))
}

fn with_update(cx: &mut TestAppContext) -> (TestApp, Entity<Updates>) {
    let app = TestApp::start(cx);
    let updates = app.state.updates.clone();
    updates.update(cx, |updates, cx| {
        updates.pretend(version("0.1.0"), releases(&["0.1.0", "0.2.0"]), cx);
    });
    (app, updates)
}

#[gpui_kit::test]
fn the_steps_follow_the_installation(cx: &mut TestAppContext) {
    let (_app, updates) = with_update(cx);
    updates.update(cx, |updates, cx| {
        assert_eq!(updates.step(), UpdateStep::Available);
        updates.hear(Installing::Progress(0.5), cx);
        assert_eq!(updates.step(), UpdateStep::Installing(0.5));
        updates.hear(finished(), cx);
        assert_eq!(updates.step(), UpdateStep::ReadyToRestart);
    });
}

#[gpui_kit::test]
fn a_failed_installation_can_be_tried_again(cx: &mut TestAppContext) {
    let (app, updates) = with_update(cx);
    let notices = record_events(&app.state.workspace, cx);
    updates.update(cx, |updates, cx| {
        updates.hear(Installing::Progress(0.5), cx);
        updates.hear(Installing::Done(Err(UpdateError::Damaged)), cx);
        assert_eq!(updates.step(), UpdateStep::Available);
    });
    cx.run_until_parked();
    let is_notice = |event: &WorkspaceEvent| matches!(event, WorkspaceEvent::Notice(_));
    assert!(notices.borrow().iter().any(is_notice));
}

#[gpui_kit::test]
fn a_failed_check_keeps_the_known_releases(cx: &mut TestAppContext) {
    let (_app, updates) = with_update(cx);
    updates.update(cx, Updates::check);
    wait_until(cx, |cx| updates.read_with(cx, |updates, _| !updates.is_checking()));
    updates.read_with(cx, |updates, _| {
        assert!(updates.list_error().is_some());
        assert_eq!(updates.releases().all().len(), 2);
        assert_eq!(updates.step(), UpdateStep::Available);
    });
}

#[gpui_kit::test]
fn unsaved_edits_hold_the_restart_back(cx: &mut TestAppContext) {
    let (app, updates) = with_update(cx);
    let document = app.open_text(SPEC, cx);
    let summary = at("/paths/~1visits/post/summary");
    document.update(cx, |document, cx| document.set(summary, "Book", cx));
    let events = record_events(&app.state.workspace, cx);
    updates.update(cx, |updates, cx| {
        updates.hear(finished(), cx);
        updates.restart(cx);
    });
    let is_question = |event: &WorkspaceEvent| matches!(event, WorkspaceEvent::ConfirmQuit(_));
    wait_until(cx, |_| events.borrow().iter().any(is_question));
    updates.read_with(cx, |updates, _| assert!(updates.is_restarting));
    cx.update(|cx| app.state.request_quit(cx));
    updates.update(cx, |updates, _| {
        assert!(!updates.is_restarting);
        updates.finish_if_restarting();
        assert_eq!(updates.step(), UpdateStep::ReadyToRestart);
    });
}
