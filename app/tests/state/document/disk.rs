use std::path::Path;
use std::time::Duration;

use gpui_kit::{Entity, TestAppContext};
use kitten_spec::Severity;

use super::DiskState;
use crate::state::{ChangeOrigin, DocumentEvent, OpenDocument, SaveOutcome};
use crate::support::{SPEC, TestApp, at, record_events, wait};

const STEP: Duration = Duration::from_millis(250);
const STEPS: usize = 12;

fn let_it_notice(cx: &mut TestAppContext) {
    for _ in 0..STEPS {
        wait(STEP, cx);
    }
}

fn state(document: &Entity<OpenDocument>, cx: &mut TestAppContext) -> DiskState {
    document.read_with(cx, |document, _| document.disk_state())
}

fn warning(document: &Entity<OpenDocument>, cx: &mut TestAppContext) -> Option<DiskState> {
    document.read_with(cx, |document, _| document.disk_warning())
}

fn title(document: &Entity<OpenDocument>, cx: &mut TestAppContext) -> String {
    document.read_with(cx, |document, _| document.outline().title.clone())
}

fn is_dirty(document: &Entity<OpenDocument>, cx: &mut TestAppContext) -> bool {
    document.read_with(cx, |document, _| document.is_dirty())
}

fn titled(title: &str) -> String {
    SPEC.replace("Whiskers", title)
}

fn replace_file(path: &Path, text: &str) {
    let temporary = path.with_extension("tmp");
    std::fs::write(&temporary, text).unwrap();
    std::fs::rename(temporary, path).unwrap();
}

fn edit_title(document: &Entity<OpenDocument>, title: &'static str, cx: &mut TestAppContext) {
    document.update(cx, |document, cx| document.set(at("/info/title"), title, cx));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_change_by_another_program_is_loaded(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let events = record_events::<_, DocumentEvent>(&document, cx);
    let_it_notice(cx);
    assert_eq!(state(&document, cx), DiskState::InSync);
    assert!(
        events
            .borrow()
            .iter()
            .all(|event| *event == DocumentEvent::ProblemsChanged)
    );

    app.write("spec.yaml", &titled("Elsewhere").replace("schemas/Cat", "schemas/Dog"));
    let_it_notice(cx);
    assert_eq!(title(&document, cx), "Elsewhere");
    assert_eq!(state(&document, cx), DiskState::InSync);
    assert_eq!(warning(&document, cx), None);
    assert!(!is_dirty(&document, cx));
    assert!(events.borrow().contains(&DocumentEvent::Changed(ChangeOrigin::Disk)));
    assert!(document.read_with(cx, |document, _| document.problem_count(Severity::Error)) > 0);

    document.update(cx, |document, cx| document.undo(cx));
    cx.run_until_parked();
    assert_eq!(title(&document, cx), "Whiskers");
}

#[gpui_kit::test]
fn a_json_spec_and_a_replaced_file_are_loaded_too(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let text =
        |title: &str| format!(r#"{{"openapi":"3.1.0","info":{{"title":"{title}","version":"1"}},"paths":{{}}}}"#);
    let path = app.write("spec.json", &text("Before"));
    let document = app.open(&path, cx);
    replace_file(&path, &text("Replaced"));
    let_it_notice(cx);
    assert_eq!(title(&document, cx), "Replaced");
    replace_file(&path, &text("Replaced again"));
    let_it_notice(cx);
    assert_eq!(title(&document, cx), "Replaced again");
}

#[gpui_kit::test]
fn unsaved_edits_are_kept_until_the_user_chooses(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    edit_title(&document, "Mine", cx);
    let path = app.write("spec.yaml", &titled("Theirs"));
    let_it_notice(cx);
    assert_eq!(title(&document, cx), "Mine");
    assert_eq!(warning(&document, cx), Some(DiskState::Changed));

    document.update(cx, |document, cx| document.dismiss_disk_warning(cx));
    let_it_notice(cx);
    assert_eq!(warning(&document, cx), None);
    let saving = document.update(cx, |document, cx| document.save(cx));
    let outcome = cx.foreground_executor().block_test(saving);
    assert_eq!(outcome, SaveOutcome::ChangedOnDisk);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), titled("Theirs"));

    app.write("spec.yaml", &titled("Theirs again"));
    let_it_notice(cx);
    assert_eq!(warning(&document, cx), Some(DiskState::Changed));

    document.update(cx, |document, cx| document.reload(cx));
    let_it_notice(cx);
    assert_eq!(title(&document, cx), "Theirs again");
    assert_eq!(warning(&document, cx), None);
    assert!(!is_dirty(&document, cx));
}

#[gpui_kit::test]
fn undoing_the_last_edit_lets_the_file_load(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    edit_title(&document, "Mine", cx);
    app.write("spec.yaml", &titled("Theirs"));
    let_it_notice(cx);
    document.update(cx, |document, cx| document.undo(cx));
    let_it_notice(cx);
    assert_eq!(title(&document, cx), "Theirs");
    assert_eq!(warning(&document, cx), None);
}

#[gpui_kit::test]
fn saving_does_not_reload(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    edit_title(&document, "Mine", cx);
    let saving = document.update(cx, |document, cx| document.save(cx));
    assert_eq!(cx.foreground_executor().block_test(saving), SaveOutcome::Saved);
    let revision = document.read_with(cx, |document, _| document.revision());
    let events = record_events::<_, DocumentEvent>(&document, cx);
    let_it_notice(cx);
    assert_eq!(document.read_with(cx, |document, _| document.revision()), revision);
    let is_change = |event: &DocumentEvent| matches!(event, DocumentEvent::Changed(_));
    assert!(!events.borrow().iter().any(is_change));
}

#[gpui_kit::test]
fn broken_contents_wait_until_they_work(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    for broken in ["", "openapi: 3.0.3\ninfo: { title: Half"] {
        app.write("spec.yaml", broken);
        let_it_notice(cx);
        assert_eq!(title(&document, cx), "Whiskers");
        assert_eq!(warning(&document, cx), Some(DiskState::Unreadable));
    }
    app.write("spec.yaml", &titled("Whole"));
    let_it_notice(cx);
    assert_eq!(title(&document, cx), "Whole");
    assert_eq!(warning(&document, cx), None);
}

#[gpui_kit::test]
fn a_deleted_file_leaves_the_spec_unsaved(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let path = app.path("spec.yaml");
    std::fs::rename(&path, app.path("renamed.yaml")).unwrap();
    let_it_notice(cx);
    assert_eq!(warning(&document, cx), Some(DiskState::Missing));
    assert_eq!(title(&document, cx), "Whiskers");
    assert!(is_dirty(&document, cx));

    let saving = document.update(cx, |document, cx| document.save(cx));
    assert_eq!(cx.foreground_executor().block_test(saving), SaveOutcome::Saved);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), SPEC);
    assert!(!is_dirty(&document, cx));

    std::fs::remove_file(&path).unwrap();
    let_it_notice(cx);
    app.write("spec.yaml", &titled("Back"));
    let_it_notice(cx);
    assert_eq!(title(&document, cx), "Back");
    assert!(!is_dirty(&document, cx));
}

#[gpui_kit::test]
fn a_spec_without_a_file_was_never_saved(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.open_sample(cx));
    cx.run_until_parked();
    let_it_notice(cx);
    let document = app.active(cx);
    assert_eq!(state(&document, cx), DiskState::NeverSaved);
    assert_eq!(warning(&document, cx), None);
}
