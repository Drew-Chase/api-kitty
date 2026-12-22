use std::time::Duration;

use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::Buffer;
use crate::screens::source_view::memory::SourceMemory;
use crate::state::OpenDocument;
use crate::support::{SPEC, TestApp, at, wait, wait_until};

const SOURCE_DELAY: Duration = Duration::from_millis(300);

fn buffer_for<'a>(
    app: &TestApp,
    document: &Entity<OpenDocument>,
    cx: &'a mut TestAppContext,
) -> (Entity<Buffer>, &'a mut VisualTestContext) {
    let memory = cx.update(|cx| SourceMemory::shared(&app.state, cx));
    let document = document.clone();
    let (buffer, cx) = cx.add_window_view(|window, cx| Buffer::new(document, memory, window, cx));
    cx.run_until_parked();
    (buffer, cx)
}

fn shown(buffer: &Entity<Buffer>, cx: &mut VisualTestContext) -> String {
    buffer.read_with(cx, |buffer, cx| buffer.editor.read(cx).value().to_string())
}

fn cursor(buffer: &Entity<Buffer>, cx: &mut VisualTestContext) -> usize {
    buffer.read_with(cx, |buffer, cx| buffer.editor.read(cx).cursor())
}

fn type_after(buffer: &Entity<Buffer>, after: &str, typed: &str, cx: &mut VisualTestContext) {
    buffer.update_in(cx, |buffer, window, cx| {
        buffer.editor.update(cx, |editor, cx| {
            let offset = editor.value().find(after).unwrap() + after.len();
            editor.set_selected_range(offset..offset, cx);
            editor.insert(typed.to_owned(), window, cx);
        });
    });
    cx.run_until_parked();
}

fn text(document: &Entity<OpenDocument>, cx: &mut VisualTestContext) -> String {
    document.read_with(cx, |document, _| document.spec().text().to_owned())
}

#[gpui_kit::test]
fn typing_reaches_the_document_without_being_written_back(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (buffer, cx) = buffer_for(&app, &document, cx);
    type_after(&buffer, "Get a cat", " now", cx);
    assert!(document.read_with(cx, |document, _| document.has_pending_source()));
    let before = cursor(&buffer, cx);
    wait(SOURCE_DELAY, cx);
    assert!(text(&document, cx).contains("Get a cat now"));
    assert_eq!(cursor(&buffer, cx), before);
}

#[gpui_kit::test]
fn windows_line_endings_stay_as_they_are(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(&SPEC.replace('\n', "\r\n"), cx);
    let (buffer, cx) = buffer_for(&app, &document, cx);
    assert!(!shown(&buffer, cx).contains('\r'));
    type_after(&buffer, "Get a cat", "\n      description: Hello", cx);
    wait(SOURCE_DELAY, cx);
    let written = text(&document, cx);
    assert!(written.contains("Get a cat\r\n      description: Hello\r\n"));
    assert_eq!(written.matches('\n').count(), written.matches("\r\n").count());
}

#[gpui_kit::test]
fn a_change_from_elsewhere_keeps_the_cursor_on_its_text(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (buffer, cx) = buffer_for(&app, &document, cx);
    buffer.update(cx, |buffer, cx| {
        buffer.editor.update(cx, |editor, cx| {
            let offset = editor.value().find("Book a visit").unwrap();
            editor.set_selected_range(offset..offset, cx);
        });
    });
    document.update(cx, |document, cx| {
        document.set(at("/info/title"), "A much longer title", cx)
    });
    cx.run_until_parked();
    let now = shown(&buffer, cx);
    assert!(now.contains("A much longer title"));
    assert_eq!(cursor(&buffer, cx), now.find("Book a visit").unwrap());
    assert!(!document.read_with(cx, |document, _| document.has_pending_source()));
}

#[gpui_kit::test]
fn a_syntax_error_halfway_keeps_what_was_typed(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (buffer, cx) = buffer_for(&app, &document, cx);
    type_after(&buffer, "Get a cat", ": [", cx);
    wait(SOURCE_DELAY, cx);
    assert!(document.read_with(cx, |document, _| document.spec().syntax_error().is_some()));
    assert_eq!(shown(&buffer, cx), text(&document, cx));
}

#[gpui_kit::test]
fn undo_and_redo_follow_the_documents_history(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (buffer, cx) = buffer_for(&app, &document, cx);
    type_after(&buffer, "Get a cat", " now", cx);
    wait(SOURCE_DELAY, cx);
    document.update(cx, |document, cx| document.set(at("/info/title"), "Form", cx));
    cx.run_until_parked();

    document.update(cx, |document, cx| document.undo(cx));
    cx.run_until_parked();
    let after_one = shown(&buffer, cx);
    assert!(after_one.contains("Get a cat now") && !after_one.contains("title: Form"));
    document.update(cx, |document, cx| document.undo(cx));
    cx.run_until_parked();
    assert_eq!(shown(&buffer, cx), SPEC);
    document.update(cx, |document, cx| document.redo(cx));
    cx.run_until_parked();
    let redone = shown(&buffer, cx);
    assert!(redone.contains("Get a cat now"));
    assert_eq!(cursor(&buffer, cx), redone.find(" now").unwrap() + " now".len());
}

#[gpui_kit::test]
fn saving_right_after_a_keystroke_keeps_it(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (buffer, cx) = buffer_for(&app, &document, cx);
    type_after(&buffer, "Get a cat", "!", cx);
    let saving = app
        .state
        .workspace
        .update(cx, |workspace, cx| workspace.save(&document, cx));
    saving.detach();
    let path = app.path("spec.yaml");
    wait_until(cx, |_| std::fs::read_to_string(&path).unwrap().contains("Get a cat!"));
}

#[gpui_kit::test]
fn a_view_opened_right_after_typing_still_shows_it(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let typed = SPEC.replace("Get a cat", "Typed just now");
    document.update(cx, |document, cx| document.type_source(typed.clone(), cx));
    let (buffer, cx) = buffer_for(&app, &document, cx);
    cx.run_until_parked();
    assert_eq!(shown(&buffer, cx), typed);
}

#[gpui_kit::test]
fn formatting_json_is_shown_and_keeps_every_value(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let written = r#"{"openapi":"3.0.3","info":{"title":"a","version":"1"},"paths":{}}"#;
    let document = app.open(&app.write("spec.json", written), cx);
    let (buffer, cx) = buffer_for(&app, &document, cx);
    buffer.update(cx, |buffer, cx| buffer.format(cx));
    cx.run_until_parked();
    let formatted = shown(&buffer, cx);
    assert!(formatted.starts_with("{\n  \"openapi\": \"3.0.3\",\n"));
    assert_eq!(formatted, text(&document, cx));
}

#[gpui_kit::test]
fn a_place_asked_for_before_the_view_opened_is_shown(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    cx.update(|cx| SourceMemory::shared(&app.state, cx));
    document.update(cx, |document, cx| document.reveal(at("/paths/~1visits/post"), cx));
    cx.run_until_parked();
    let (buffer, cx) = buffer_for(&app, &document, cx);
    assert_eq!(cursor(&buffer, cx), SPEC.find("post:").unwrap());
}
