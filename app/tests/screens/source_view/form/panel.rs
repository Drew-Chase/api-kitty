use std::time::Duration;

use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::FormPanel;
use crate::screens::source_view::show_line;
use crate::state::OpenDocument;
use crate::support::{SPEC, TestApp, wait, wait_until};

const PAUSE: Duration = Duration::from_millis(700);
const SUMMARY_LINE: usize = 14;

fn open<'a>(
    app: &TestApp,
    cx: &'a mut TestAppContext,
) -> (Entity<OpenDocument>, Entity<FormPanel>, &'a mut VisualTestContext) {
    let document = app.open_text(SPEC, cx);
    let state = app.state.clone();
    let (panel, cx) = cx.add_window_view(|window, cx| FormPanel::new(state, window, cx));
    cx.update(|_, cx| show_line(&app.state, &document, SUMMARY_LINE, cx));
    cx.run_until_parked();
    (document, panel, cx)
}

fn type_summary(panel: &Entity<FormPanel>, typed: &str, cx: &mut VisualTestContext) {
    let field = panel.read_with(cx, |panel, _| panel.fields[0].clone());
    field.update_in(cx, |field, window, cx| field.type_text(typed, window, cx));
}

fn text(document: &Entity<OpenDocument>, cx: &mut VisualTestContext) -> String {
    document.read_with(cx, |document, _| document.spec().text().to_owned())
}

#[gpui_kit::test]
fn the_form_follows_the_cursor(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (document, panel, cx) = open(&app, cx);
    let title = |cx: &mut VisualTestContext| panel.read_with(cx, |panel, _| panel.form.as_ref().unwrap().title.clone());
    assert_eq!(title(cx), "/cats/{catId}");
    cx.update(|_, cx| show_line(&app.state, &document, 1, cx));
    cx.run_until_parked();
    assert_eq!(title(cx), "API details");
}

#[gpui_kit::test]
fn a_pause_writes_only_the_changed_field(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (document, panel, cx) = open(&app, cx);
    type_summary(&panel, "Find a cat", cx);
    cx.run_until_parked();
    assert_eq!(text(&document, cx), SPEC);
    wait(PAUSE, cx);
    wait_until(cx, |cx| {
        document.read_with(cx, |document, _| document.spec().text().contains("Find a cat"))
    });
    assert_eq!(text(&document, cx), SPEC.replace("Get a cat", "Find a cat"));
}

#[gpui_kit::test]
fn saving_from_the_form_includes_what_was_just_typed(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (document, panel, cx) = open(&app, cx);
    type_summary(&panel, "Saved at once", cx);
    panel.update(cx, |panel, cx| panel.commit_fields(cx));
    let saving = app
        .state
        .workspace
        .update(cx, |workspace, cx| workspace.save(&document, cx));
    saving.detach();
    let path = app.path("spec.yaml");
    wait_until(cx, |_| {
        std::fs::read_to_string(&path).unwrap().contains("Saved at once")
    });
}

#[gpui_kit::test]
fn a_syntax_error_keeps_the_form_but_turns_it_off(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (document, panel, cx) = open(&app, cx);
    document.update(cx, |document, cx| {
        document.type_source(SPEC.replace("Get a cat", "Get: ["), cx);
    });
    wait(PAUSE, cx);
    panel.read_with(cx, |panel, _| {
        assert!(panel.is_broken);
        assert_eq!(panel.fields.len(), 2);
    });
}
