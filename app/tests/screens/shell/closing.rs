use std::fs::read_to_string;

use gpui_kit::TestAppContext;
use kitten_spec::Method;

use super::*;
use crate::screens::source_view::show_line;
use crate::support::get_cat;

const SUMMARY_LINE: usize = 14;

fn open_count(app: &TestApp, cx: &mut TestAppContext) -> usize {
    let workspace = &app.state.workspace;
    workspace.read_with(cx, |workspace, _| workspace.documents().count())
}

#[gpui_kit::test]
fn closing_the_window_asks_about_unsaved_edits(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    edit_title(&document, "Edited", cx);
    assert!(!cx.simulate_close());
    wait_for_overlay(&shell, Some(OverlayKind::UnsavedChanges), cx);
    click("Keep editing", cx);
    assert_eq!(overlay(&shell, cx), None);
    assert!(text(&document, cx).contains("Edited"));
    assert_eq!(open_count(&app, cx), 1);
}

#[gpui_kit::test]
fn an_edit_typed_in_the_form_survives_closing_the_window_at_once(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    cx.update(|_, cx| show_line(&app.state, &document, SUMMARY_LINE, cx));
    show_view(&app, View::Source, cx);
    replace_text("Summary", "Typed at the last moment", cx);
    assert!(!text(&document, cx).contains("last moment"));
    assert!(!cx.simulate_close());
    wait_for_overlay(&shell, Some(OverlayKind::UnsavedChanges), cx);
    assert!(text(&document, cx).contains("Typed at the last moment"));
}

#[gpui_kit::test]
fn a_path_typed_in_the_endpoint_editor_survives_closing_the_window_at_once(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    document.update(cx, |document, cx| document.open_operation(get_cat(), cx));
    let (shell, cx) = open_shell(&app, cx);
    show_view(&app, View::Endpoints, cx);
    replace_text("Path", "/kittens/{catId}", cx);
    assert!(!text(&document, cx).contains("/kittens"));
    assert!(!cx.simulate_close());
    wait_for_overlay(&shell, Some(OverlayKind::UnsavedChanges), cx);
    assert!(text(&document, cx).contains("/kittens/{catId}"));
    document.read_with(cx, |document, _| {
        assert_eq!(document.active_operation().unwrap().path, "/kittens/{catId}");
        assert_eq!(document.active_operation().unwrap().method, Method::Get);
    });
}

#[gpui_kit::test]
fn the_shortcuts_keep_what_was_just_typed(cx: &mut TestAppContext) {
    for keys in [CLOSE, QUIT] {
        let app = TestApp::start(cx);
        let document = app.open_text(SPEC, cx);
        let (shell, cx) = open_shell(&app, cx);
        cx.update(|_, cx| show_line(&app.state, &document, SUMMARY_LINE, cx));
        show_view(&app, View::Source, cx);
        replace_text("Summary", "Typed before the shortcut", cx);
        cx.simulate_keystrokes(keys);
        wait_for_overlay(&shell, Some(OverlayKind::UnsavedChanges), cx);
        assert!(text(&document, cx).contains("Typed before the shortcut"));
    }
}

#[gpui_kit::test]
fn saving_with_the_shortcut_writes_what_was_just_typed(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (_, cx) = open_shell(&app, cx);
    cx.update(|_, cx| show_line(&app.state, &document, SUMMARY_LINE, cx));
    show_view(&app, View::Source, cx);
    replace_text("Summary", "Saved at once", cx);
    cx.simulate_keystrokes(SAVE);
    let path = app.path("spec.yaml");
    wait_until(cx, |_| read_to_string(&path).unwrap().contains("Saved at once"));
}

#[gpui_kit::test]
fn closing_a_spec_can_save_it_or_drop_the_edits(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (shell, cx) = open_shell(&app, cx);
    let (kept, kept_path) = open_named(&app, "kept.yaml", cx);
    let (dropped, dropped_path) = open_named(&app, "dropped.yaml", cx);
    edit_title(&kept, "Kept", cx);
    edit_title(&dropped, "Dropped", cx);

    cx.simulate_keystrokes(CLOSE);
    wait_for_overlay(&shell, Some(OverlayKind::UnsavedChanges), cx);
    click("Discard changes", cx);
    assert_eq!(overlay(&shell, cx), None);
    assert_eq!(open_count(&app, cx), 1);
    assert_eq!(read_to_string(dropped_path).unwrap(), SPEC);

    cx.simulate_keystrokes(CLOSE);
    wait_for_overlay(&shell, Some(OverlayKind::UnsavedChanges), cx);
    click("Save", cx);
    wait_until(cx, |cx| open_count(&app, cx) == 0);
    assert!(read_to_string(kept_path).unwrap().contains("Kept"));
}

#[gpui_kit::test]
fn quitting_with_several_specs_saves_them_all(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (shell, cx) = open_shell(&app, cx);
    let (first, first_path) = open_named(&app, "first.yaml", cx);
    let (second, second_path) = open_named(&app, "second.yaml", cx);
    edit_title(&first, "First", cx);
    edit_title(&second, "Second", cx);
    cx.simulate_keystrokes(QUIT);
    wait_for_overlay(&shell, Some(OverlayKind::UnsavedChanges), cx);
    click("Save all", cx);
    wait_until(cx, |_| {
        read_to_string(&first_path).unwrap().contains("First")
            && read_to_string(&second_path).unwrap().contains("Second")
    });
    assert_eq!(overlay(&shell, cx), None);
}

#[gpui_kit::test]
fn a_file_changed_by_another_program_is_not_overwritten_unasked(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (shell, cx) = open_shell(&app, cx);
    let (document, path) = open_named(&app, "shared.yaml", cx);
    edit_title(&document, "Mine", cx);
    let theirs = SPEC.replace("Whiskers", "Theirs");
    std::fs::write(&path, &theirs).unwrap();
    cx.simulate_keystrokes(SAVE);
    wait_for_overlay(&shell, Some(OverlayKind::SaveConflict), cx);
    assert_eq!(read_to_string(&path).unwrap(), theirs);
    click("Cancel", cx);
    assert!(text(&document, cx).contains("Mine"));

    cx.simulate_keystrokes(SAVE);
    wait_for_overlay(&shell, Some(OverlayKind::SaveConflict), cx);
    click("Keep mine", cx);
    wait_until(cx, |_| read_to_string(&path).unwrap().contains("Mine"));
}
