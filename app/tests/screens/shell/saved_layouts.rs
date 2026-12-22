use std::time::Duration;

use gpui_kit::{TestAppContext, VisualTestContext};
use serde_json::json;

use super::*;
use crate::commands::ToggleHistory;
use crate::support::{book_visit, get_cat, wait};

const LONG_ENOUGH: Duration = Duration::from_secs(1);

fn tabs(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    draw(cx);
    shell.read_with(cx, |shell, cx| shell.workbench.read(cx).tab_names(cx))
}

fn leave_two_requests_open(app: &TestApp, cx: &mut TestAppContext) {
    let document = app.open_text(SPEC, cx);
    let (_, cx) = open_shell(app, cx);
    document.update(cx, |document, cx| {
        document.open_operation(get_cat(), cx);
        document.open_operation(book_visit(), cx);
    });
    draw(cx);
    cx.dispatch_action(ToggleHistory);
    draw(cx);
    wait(LONG_ENOUGH, cx);
    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.close_without_saving(&document, cx));
    draw(cx);
    cx.update(|window, _| window.remove_window());
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_layout_and_its_requests_come_back(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    leave_two_requests_open(&app, cx);
    let app = app.restart(cx);
    let document = app.open(&app.path("spec.yaml"), cx);
    let (shell, cx) = open_shell(&app, cx);
    let shown = tabs(&shell, cx);
    assert!(shown.contains(&"GET /cats/{catId}".to_owned()));
    assert!(shown.contains(&"POST /visits".to_owned()));
    assert!(!shown.contains(&"History".to_owned()));
    let active = document.read_with(cx, |document, _| document.active_operation().cloned());
    assert_eq!(active, Some(book_visit()));
}

#[gpui_kit::test]
fn a_request_that_left_the_spec_is_skipped(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    leave_two_requests_open(&app, cx);
    app.write("spec.yaml", &SPEC.replace("/visits:", "/bookings:"));
    let app = app.restart(cx);
    app.open(&app.path("spec.yaml"), cx);
    let (shell, cx) = open_shell(&app, cx);
    let shown = tabs(&shell, cx);
    assert!(shown.contains(&"GET /cats/{catId}".to_owned()));
    assert!(!shown.iter().any(|tab| tab.contains("/visits")));
    assert!(!shown.contains(&"History".to_owned()));
}

#[gpui_kit::test]
fn another_spec_gets_the_layout_without_the_requests(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    leave_two_requests_open(&app, cx);
    app.write("other.yaml", SPEC);
    let app = app.restart(cx);
    app.open(&app.path("other.yaml"), cx);
    let (shell, cx) = open_shell(&app, cx);
    let shown = tabs(&shell, cx);
    assert!(shown.contains(&"Requests".to_owned()));
    assert!(!shown.contains(&"History".to_owned()));
}

#[gpui_kit::test]
fn a_damaged_layout_falls_back_to_the_default(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.state.workspace.update(cx, |workspace, cx| {
        workspace.save_layout(View::Send, json!({ "version": 1, "layout": { "tabs": 4 } }), cx);
    });
    cx.run_until_parked();
    app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    let shown = tabs(&shell, cx);
    assert_eq!(
        shown,
        ["Endpoints", "Requests", "Response", "Docs", "History", "Problems"]
    );
}
