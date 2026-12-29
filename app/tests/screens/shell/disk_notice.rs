use std::fs::{read_to_string, write};
use std::time::Duration;

use gpui_kit::test::TestQueryExt;
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use crate::screens::shell::tests::{click, draw, edit_title, open_named, open_shell, show_view, text};
use crate::state::{DiskState, OpenDocument, View};
use crate::support::{SPEC, TestApp, wait_until};

const STEP: Duration = Duration::from_millis(250);

fn wait_for_warning(document: &Entity<OpenDocument>, wanted: Option<DiskState>, cx: &mut VisualTestContext) {
    wait_until(cx, |cx| {
        cx.executor().advance_clock(STEP);
        document.read_with(cx, |document, _| document.disk_warning() == wanted)
    });
    draw(cx);
}

fn wait_for_text(document: &Entity<OpenDocument>, wanted: &str, cx: &mut VisualTestContext) {
    wait_until(cx, |cx| {
        cx.executor().advance_clock(STEP);
        document.read_with(cx, |document, _| document.spec().text() == wanted)
    });
    draw(cx);
}

fn shows(label: &str, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, _| !window.find_all_by_label(label).is_empty())
}

#[gpui_kit::test]
fn the_user_chooses_between_their_edits_and_the_file(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (_, cx) = open_shell(&app, cx);
    let (document, path) = open_named(&app, "shared.yaml", cx);
    edit_title(&document, "Mine", cx);
    let theirs = SPEC.replace("Whiskers", "Theirs");
    write(&path, &theirs).unwrap();
    wait_for_warning(&document, Some(DiskState::Changed), cx);
    click("Keep my edits", cx);
    assert!(!shows("Load file", cx));
    assert!(text(&document, cx).contains("Mine"));
    assert_eq!(read_to_string(&path).unwrap(), theirs);

    let newer = SPEC.replace("Whiskers", "Theirs, later");
    write(&path, &newer).unwrap();
    wait_for_warning(&document, Some(DiskState::Changed), cx);
    click("Load file", cx);
    wait_for_text(&document, &newer, cx);
    assert!(!shows("Load file", cx));
}

#[gpui_kit::test]
fn an_outside_change_reaches_the_source_editor_without_asking(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (_, cx) = open_shell(&app, cx);
    let (document, path) = open_named(&app, "shared.yaml", cx);
    show_view(&app, View::Source, cx);
    let theirs = SPEC.replace("Whiskers", "Theirs");
    write(&path, &theirs).unwrap();
    wait_for_text(&document, &theirs, cx);
    assert!(!shows("Load file", cx));
    click("Spec source", cx);
    cx.simulate_input("#");
    wait_until(cx, |cx| {
        cx.executor().advance_clock(STEP);
        document.read_with(cx, |document, _| {
            document.spec().text().contains('#') && document.spec().is_dirty()
        })
    });
    let typed = text(&document, cx);
    assert!(typed.contains("Theirs"));
}

#[gpui_kit::test]
fn a_missing_file_can_be_written_again(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (_, cx) = open_shell(&app, cx);
    let (document, path) = open_named(&app, "gone.yaml", cx);
    std::fs::remove_file(&path).unwrap();
    wait_for_warning(&document, Some(DiskState::Missing), cx);
    click("Save again", cx);
    wait_for_warning(&document, None, cx);
    assert_eq!(read_to_string(&path).unwrap(), SPEC);
}
