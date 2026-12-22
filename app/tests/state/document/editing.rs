use std::time::Duration;

use gpui_kit::{Entity, TestAppContext};
use kitten_spec::{Method, ParameterLocation, SpecError};

use super::{ChangeOrigin, EditError};
use crate::state::{DocumentEvent, OpenDocument, OperationKey};
use crate::support::{SPEC, TestApp, at, get_cat, record_events, wait};

const SOURCE_DELAY: Duration = Duration::from_millis(300);

fn title(document: &Entity<OpenDocument>, cx: &mut TestAppContext) -> String {
    document.read_with(cx, |document, _| document.outline().title.clone())
}

fn origins(events: &[DocumentEvent]) -> Vec<ChangeOrigin> {
    let changes = events.iter().filter_map(|event| match event {
        DocumentEvent::Changed(origin) => Some(origin.clone()),
        _ => None,
    });
    changes.collect()
}

#[gpui_kit::test]
fn edits_apply_in_order_and_keep_comments(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let events = record_events::<_, DocumentEvent>(&document, cx);
    document.update(cx, |document, cx| {
        document.set(at("/info/title"), "One", cx);
        document.set(at("/info/title"), "Two", cx);
        assert_eq!(document.outline().title, "Whiskers");
    });
    cx.run_until_parked();
    assert_eq!(title(&document, cx), "Two");
    document.read_with(cx, |document, _| {
        assert_eq!(document.revision(), 2);
        assert!(document.is_dirty() && document.spec().text().contains("# local"));
    });
    assert_eq!(origins(&events.borrow()), [ChangeOrigin::Form, ChangeOrigin::Form]);
}

#[gpui_kit::test]
async fn a_failed_edit_changes_nothing(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let edited = document.update(cx, |document, cx| {
        document.try_edit(
            |spec| {
                spec.set(&at("/info/title"), "Half".into())?;
                spec.remove(&at("/nowhere"))
            },
            cx,
        )
    });
    assert!(matches!(edited.await, Err(EditError::Spec(SpecError::NotFound(_)))));
    assert_eq!(title(&document, cx), "Whiskers");
    assert!(!document.read_with(cx, |document, _| document.is_dirty()));
}

#[gpui_kit::test]
fn typing_waits_for_a_pause_and_is_one_undo_step(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let events = record_events::<_, DocumentEvent>(&document, cx);
    for typed in ["W", "Wh", "Who"] {
        let text = SPEC.replace("Whiskers", typed);
        document.update(cx, |document, cx| document.type_source(text, cx));
        wait(SOURCE_DELAY / 3, cx);
    }
    assert_eq!(title(&document, cx), "Whiskers");
    assert!(document.read_with(cx, |document, _| document.is_dirty() && document.has_pending_source()));
    wait(SOURCE_DELAY, cx);
    assert_eq!(title(&document, cx), "Who");

    document.update(cx, |document, cx| document.undo(cx));
    cx.run_until_parked();
    assert_eq!(title(&document, cx), "Whiskers");
    assert!(!document.read_with(cx, |document, _| document.is_dirty()));
    document.update(cx, |document, cx| document.redo(cx));
    cx.run_until_parked();
    assert_eq!(title(&document, cx), "Who");
    let expected = [ChangeOrigin::Source, ChangeOrigin::History, ChangeOrigin::History];
    assert_eq!(origins(&events.borrow()), expected);
}

#[gpui_kit::test]
fn typed_text_is_applied_before_a_form_edit(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    document.update(cx, |document, cx| {
        document.type_source(SPEC.replace("Get a cat", "Find a cat"), cx);
        document.set(at("/info/title"), "Form", cx);
    });
    cx.run_until_parked();
    let text = document.read_with(cx, |document, _| document.spec().text().to_owned());
    assert!(text.contains("Find a cat") && text.contains("title: Form"));
}

#[gpui_kit::test]
fn moving_an_operation_keeps_its_request(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    document.update(cx, |document, cx| document.open_operation(get_cat(), cx));
    cx.run_until_parked();
    let session = document.read_with(cx, |document, _| document.active_session().cloned().unwrap());
    session.update(cx, |session, cx| {
        let change = |draft: &mut crate::request::RequestDraft| {
            draft.parameter_mut(ParameterLocation::Path, "catId").unwrap().value = "cat_typed".to_owned();
        };
        session.edit_draft(change, cx);
    });
    let moved = document.update(cx, |document, cx| {
        document.move_operation(&get_cat(), "/felines/{catId}", Method::Get, cx)
    });
    moved.detach();
    cx.run_until_parked();

    let key = OperationKey::new(Method::Get, "/felines/{catId}");
    document.read_with(cx, |document, _| {
        assert_eq!(document.active_operation(), Some(&key));
        assert_eq!(document.open_operations(), std::slice::from_ref(&key));
        assert_eq!(document.active_session(), Some(&session));
    });
    session.read_with(cx, |session, _| {
        let draft = session.draft().unwrap();
        assert_eq!(session.key(), &key);
        assert_eq!(
            draft.parameter(ParameterLocation::Path, "catId").unwrap().value,
            "cat_typed"
        );
    });
}
