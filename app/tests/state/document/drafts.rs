use std::time::Duration;

use gpui_kit::{Entity, TestAppContext};
use kitten_spec::ParameterLocation;

use crate::request::{BodySource, FieldDraft, RequestDraft};
use crate::state::{OpenDocument, RequestSession};
use crate::support::{SPEC, TestApp, at, book_visit, get_cat, wait};

const SAVE_DELAY: Duration = Duration::from_secs(1);

fn open_cat(document: &Entity<OpenDocument>, cx: &mut TestAppContext) -> Entity<RequestSession> {
    let session = document.update(cx, |document, cx| document.session(&get_cat(), cx));
    cx.run_until_parked();
    session
}

fn cat_id(session: &Entity<RequestSession>, cx: &mut TestAppContext) -> String {
    session.read_with(cx, |session, _| {
        let draft = session.draft().unwrap();
        draft.parameter(ParameterLocation::Path, "catId").unwrap().value.clone()
    })
}

fn type_values(draft: &mut RequestDraft) {
    draft.parameter_mut(ParameterLocation::Path, "catId").unwrap().value = "cat_typed".to_owned();
    draft
        .parameter_mut(ParameterLocation::Query, "accessToken")
        .unwrap()
        .value = "typed-secret".to_owned();
    draft
        .headers
        .push(FieldDraft::new("Authorization", "Bearer typed-secret"));
}

#[gpui_kit::test]
fn typed_values_come_back_without_their_secrets(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let session = open_cat(&document, cx);
    session.update(cx, |session, cx| session.edit_draft(type_values, cx));
    wait(SAVE_DELAY, cx);
    assert!(app.stored_text().contains("cat_typed"));
    assert!(!app.stored_text().contains("typed-secret"));

    let app = app.restart(cx);
    let document = app.open_text(SPEC, cx);
    let session = open_cat(&document, cx);
    assert_eq!(cat_id(&session, cx), "cat_typed");
}

#[gpui_kit::test]
fn untouched_drafts_follow_the_spec(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let session = open_cat(&document, cx);
    let example = at("/paths/~1cats~1{catId}/get/parameters/0/example");
    document.update(cx, |document, cx| document.set(example.clone(), "cat_new", cx));
    cx.run_until_parked();
    assert_eq!(cat_id(&session, cx), "cat_new");

    session.update(cx, |session, cx| session.edit_draft(type_values, cx));
    document.update(cx, |document, cx| document.set(example, "cat_newer", cx));
    cx.run_until_parked();
    assert_eq!(cat_id(&session, cx), "cat_typed");

    document.update(cx, |document, cx| document.reset_draft(&get_cat(), cx));
    cx.run_until_parked();
    assert_eq!(cat_id(&session, cx), "cat_newer");
}

#[gpui_kit::test]
fn the_body_can_be_filled_again(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let session = document.update(cx, |document, cx| document.session(&book_visit(), cx));
    cx.run_until_parked();
    session.update(cx, |session, cx| {
        session.edit_draft(|draft| draft.body.text.clear(), cx)
    });
    document.update(cx, |document, cx| {
        document.fill_body(&book_visit(), "application/json", BodySource::Schema, cx);
    });
    cx.run_until_parked();
    let text = session.read_with(cx, |session, _| session.draft().unwrap().body.text.clone());
    assert!(text.contains("Mochi"));
}

#[gpui_kit::test]
fn local_data_can_be_forgotten(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let session = open_cat(&document, cx);
    session.update(cx, |session, cx| session.edit_draft(type_values, cx));
    let slot = document.read_with(cx, |document, _| document.credential_slots().remove(0));
    let vault = document.read_with(cx, |document, _| document.vault().clone());
    vault.update(cx, |vault, cx| vault.set(slot, "abc", cx));
    wait(SAVE_DELAY, cx);
    assert_eq!(app.store.values(), ["abc"]);

    document.update(cx, |document, cx| document.forget_local_data(cx));
    wait(SAVE_DELAY, cx);
    assert!(app.store.values().is_empty());
    assert!(!app.stored_text().contains("cat_typed"));
    assert_eq!(cat_id(&session, cx), "cat_mochi");
}
