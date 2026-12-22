use gpui_kit::{Entity, Task, TestAppContext};

use super::SaveOutcome;
use crate::state::{DiskState, DocumentEvent, OpenDocument};
use crate::support::{SPEC, TestApp, at, record_events};

fn finish(saving: Task<SaveOutcome>, cx: &mut TestAppContext) -> SaveOutcome {
    cx.foreground_executor().block_test(saving)
}

fn edited(app: &TestApp, cx: &mut TestAppContext) -> Entity<OpenDocument> {
    let document = app.open_text(SPEC, cx);
    document.update(cx, |document, cx| document.set(at("/info/title"), "Mine", cx));
    document
}

#[gpui_kit::test]
fn saving_includes_edits_made_just_before(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = edited(&app, cx);
    let saving = document.update(cx, |document, cx| document.save(cx));
    assert_eq!(finish(saving, cx), SaveOutcome::Saved);
    let expected = SPEC.replace("Whiskers", "Mine");
    assert_eq!(std::fs::read_to_string(app.path("spec.yaml")).unwrap(), expected);
    assert!(!document.read_with(cx, |document, _| document.is_dirty()));
}

#[gpui_kit::test]
fn a_file_changed_elsewhere_is_not_replaced_without_asking(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = edited(&app, cx);
    let events = record_events::<_, DocumentEvent>(&document, cx);
    app.write("spec.yaml", "openapi: 3.0.3\n");
    let saving = document.update(cx, |document, cx| document.save(cx));
    assert_eq!(finish(saving, cx), SaveOutcome::ChangedOnDisk);
    assert!(events.borrow().contains(&DocumentEvent::SaveConflict));
    assert_eq!(
        document.read_with(cx, |document, _| document.disk_state()),
        DiskState::Changed
    );
    assert_eq!(
        std::fs::read_to_string(app.path("spec.yaml")).unwrap(),
        "openapi: 3.0.3\n"
    );

    let overwriting = document.update(cx, |document, cx| document.overwrite(cx));
    assert_eq!(finish(overwriting, cx), SaveOutcome::Saved);
    assert!(std::fs::read_to_string(app.path("spec.yaml")).unwrap().contains("Mine"));
}

#[gpui_kit::test]
fn saving_elsewhere_takes_local_data_along(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = edited(&app, cx);
    document.update(cx, |document, cx| document.use_custom_server("http://localhost:77", cx));
    let copy = app.path("copy.yaml");
    let saving = document.update(cx, |document, cx| document.save_as(copy.clone(), cx));
    assert_eq!(finish(saving, cx), SaveOutcome::Saved);
    cx.run_until_parked();
    let app = app.restart(cx);
    let reopened = app.open(&copy, cx);
    let address = reopened.read_with(cx, |document, _| document.active_server().unwrap().address);
    assert_eq!(address, "http://localhost:77");
}

#[gpui_kit::test]
fn a_failed_save_keeps_the_changes(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = edited(&app, cx);
    let events = record_events::<_, DocumentEvent>(&document, cx);
    let wrong = app.path("spec.json");
    let saving = document.update(cx, |document, cx| document.save_as(wrong, cx));
    assert_eq!(finish(saving, cx), SaveOutcome::Failed);
    assert!(
        events
            .borrow()
            .iter()
            .any(|event| matches!(event, DocumentEvent::Failed(_)))
    );
    assert!(document.read_with(cx, |document, _| document.is_dirty()));
}
