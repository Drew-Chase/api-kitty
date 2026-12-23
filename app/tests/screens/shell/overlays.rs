use gpui_kit::{Focusable, TestAppContext, VisualTestContext};

use super::*;
use crate::commands::{NameSpec, NewEndpoint, NewSpec, OpenSettings, ResetLayout, ToggleHistory};
use crate::support::get_cat;

fn shows_history(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
    draw(cx);
    shell.read_with(cx, |shell, cx| {
        let workbench = shell.workbench.read(cx);
        workbench.is_shown(crate::screens::shell::workbench::PanelKind::History)
    })
}

#[gpui_kit::test]
fn the_palette_opens_and_closes_with_its_shortcut(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (shell, cx) = open_shell(&app, cx);
    cx.simulate_keystrokes(PALETTE);
    assert_eq!(overlay(&shell, cx), Some(OverlayKind::Palette));
    cx.simulate_keystrokes(PALETTE);
    assert_eq!(overlay(&shell, cx), None);
    cx.simulate_keystrokes(PALETTE);
    draw(cx);
    cx.simulate_keystrokes("escape");
    assert_eq!(overlay(&shell, cx), None);
}

#[gpui_kit::test]
fn a_command_chosen_in_the_palette_runs(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    cx.dispatch_action(ToggleHistory);
    assert!(!shows_history(&shell, cx));
    cx.simulate_keystrokes(PALETTE);
    draw(cx);
    cx.simulate_input("reset panel");
    draw(cx);
    cx.simulate_keystrokes("enter");
    assert_eq!(overlay(&shell, cx), None);
    assert!(shows_history(&shell, cx));
}

#[gpui_kit::test]
fn shortcuts_still_work_after_the_palette_closes(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    cx.simulate_keystrokes(PALETTE);
    draw(cx);
    cx.simulate_keystrokes("escape");
    draw(cx);
    draw(cx);
    let is_inside = cx.update(|window, cx| shell.focus_handle(cx).contains_focused(window, cx));
    assert!(is_inside);
    cx.simulate_keystrokes(PALETTE);
    assert_eq!(overlay(&shell, cx), Some(OverlayKind::Palette));
}

#[gpui_kit::test]
fn settings_can_reset_the_layout_and_close(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    cx.dispatch_action(ToggleHistory);
    cx.dispatch_action(OpenSettings);
    assert_eq!(overlay(&shell, cx), Some(OverlayKind::Settings));
    cx.dispatch_action(ToggleHistory);
    assert!(!shows_history(&shell, cx));
    cx.dispatch_action(ResetLayout);
    assert!(shows_history(&shell, cx));
    cx.simulate_keystrokes("escape");
    assert_eq!(overlay(&shell, cx), None);
}

#[gpui_kit::test]
fn a_spec_can_be_created_from_the_welcome_screen(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (shell, cx) = open_shell(&app, cx);
    cx.dispatch_action(NewSpec);
    assert_eq!(overlay(&shell, cx), Some(OverlayKind::NewSpec));
    cx.simulate_keystrokes("enter");
    assert_eq!(overlay(&shell, cx), Some(OverlayKind::NewSpec));
    cx.simulate_input("Cat hotel");
    cx.simulate_keystrokes("enter");
    wait_until(cx, |cx| cx.read(|cx| app.state.active_document(cx)).is_some());
    let document = cx.read(|cx| app.state.active_document(cx)).unwrap();
    assert!(text(&document, cx).contains("Cat hotel"));
    assert_eq!(overlay(&shell, cx), None);
}

#[gpui_kit::test]
fn a_new_endpoint_is_checked_added_and_opened(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    cx.dispatch_action(NewEndpoint);
    assert_eq!(overlay(&shell, cx), Some(OverlayKind::NewEndpoint));
    cx.simulate_keystrokes(SELECT_ALL);
    cx.simulate_input(&get_cat().path);
    cx.simulate_keystrokes("enter");
    assert_eq!(overlay(&shell, cx), Some(OverlayKind::NewEndpoint));
    assert_eq!(text(&document, cx), SPEC);

    cx.simulate_keystrokes(SELECT_ALL);
    cx.simulate_input("/toys");
    cx.simulate_keystrokes("enter");
    wait_for_overlay(&shell, None, cx);
    assert_eq!(view(&app, cx), View::Endpoints);
    document.read_with(cx, |document, _| {
        assert_eq!(document.active_operation().unwrap().to_string(), "GET /toys");
    });
}

#[gpui_kit::test]
fn a_question_is_not_replaced_by_other_dialogs(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    edit_title(&document, "Edited", cx);
    cx.simulate_keystrokes(CLOSE);
    wait_for_overlay(&shell, Some(OverlayKind::UnsavedChanges), cx);
    cx.dispatch_action(OpenSettings);
    cx.simulate_keystrokes(PALETTE);
    cx.simulate_keystrokes(SAVE);
    assert_eq!(overlay(&shell, cx), Some(OverlayKind::UnsavedChanges));
    cx.simulate_keystrokes("escape");
    assert_eq!(overlay(&shell, cx), None);
}

#[gpui_kit::test]
fn the_version_in_the_status_bar_opens_the_releases(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (shell, cx) = open_shell(&app, cx);
    let label = format!("v{}", env!("CARGO_PKG_VERSION"));
    click(&label, cx);
    draw(cx);
    assert_eq!(overlay(&shell, cx), Some(OverlayKind::Releases));
}

#[gpui_kit::test]
fn a_display_name_replaces_the_file_name(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (shell, cx) = open_shell(&app, cx);
    let shown = |cx: &mut TestAppContext| document.read_with(cx, |document, _| document.display_name());
    assert_eq!(shown(cx), "spec.yaml");
    cx.dispatch_action(NameSpec);
    assert_eq!(overlay(&shell, cx), Some(OverlayKind::NameSpec));
    replace_text("Display name", "Cat API", cx);
    click("Set name", cx);
    assert_eq!(overlay(&shell, cx), None);
    wait_until(cx, |cx| shown(cx) == "Cat API");
    assert!(text(&document, cx).ends_with("x-apikitten-name: Cat API\n"));

    cx.dispatch_action(NameSpec);
    replace_text("Display name", " ", cx);
    cx.simulate_keystrokes("enter");
    wait_until(cx, |cx| shown(cx) == "spec.yaml");
    assert_eq!(text(&document, cx), SPEC);
}
