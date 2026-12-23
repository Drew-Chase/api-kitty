use std::time::Duration;

use gpui_kit::{Entity, TestAppContext};
use kitten_spec::ParameterLocation;

use crate::request::{BodySource, CredentialField, CredentialSlot, FieldDraft, RequestDraft};
use crate::state::{DocumentEvent, OpenDocument, RequestSession};
use crate::support::{SPEC, TestApp, at, book_visit, get_cat, record_events, wait, wait_for_answer};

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

fn credential(scheme: &str, server: &str) -> CredentialSlot {
    CredentialSlot {
        scheme: scheme.to_owned(),
        server: server.to_owned(),
        field: CredentialField::Token,
    }
}

#[gpui_kit::test]
fn forgetting_reaches_secrets_the_spec_no_longer_names(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let vault = document.read_with(cx, |document, _| document.vault().clone());
    vault.update(cx, |vault, cx| {
        vault.set(credential("cafeToken", "http://localhost:1"), "one", cx);
        vault.set(credential("gone", "https://old.example"), "two", cx);
    });
    wait(SAVE_DELAY, cx);
    assert!(app.stored_text().contains("https://old.example"));

    let app = app.restart(cx);
    let document = app.open_text(SPEC, cx);
    document.update(cx, |document, cx| document.forget_local_data(cx));
    wait(SAVE_DELAY, cx);
    assert!(app.store.values().is_empty());
    assert!(!app.stored_text().contains("https://old.example"));
}

#[gpui_kit::test]
fn a_pending_save_does_not_bring_a_forgotten_secret_back(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let vault = document.read_with(cx, |document, _| document.vault().clone());
    let slot = credential("cafeToken", "http://localhost:1");
    vault.update(cx, |vault, cx| vault.set(slot.clone(), "typed", cx));
    document.update(cx, |document, cx| document.forget_local_data(cx));
    wait(SAVE_DELAY, cx);
    assert!(app.store.values().is_empty());
    assert!(vault.read_with(cx, |vault, _| vault.get(&slot).is_none()));
}

#[gpui_kit::test]
fn a_keychain_that_refuses_is_reported(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let vault = document.read_with(cx, |document, _| document.vault().clone());
    vault.update(cx, |vault, cx| {
        vault.set(credential("cafeToken", "http://localhost:1"), "one", cx);
    });
    wait(SAVE_DELAY, cx);
    app.store.lock();
    let events = record_events::<_, DocumentEvent>(&document, cx);
    document.update(cx, |document, cx| document.forget_local_data(cx));
    wait(SAVE_DELAY, cx);
    assert!(events.borrow().iter().any(|event| {
        matches!(event, DocumentEvent::Failed(message) if message.contains("Not every saved secret"))
    }));
    assert!(app.stored_text().contains("cafeToken"));
}

fn stored_after_login(user: &str, password: &str, cx: &mut TestAppContext) -> String {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let vault = document.read_with(cx, |document, _| document.vault().clone());
    for (field, value) in [(CredentialField::Username, user), (CredentialField::Password, password)] {
        let slot = CredentialSlot {
            field,
            ..credential("cafeLogin", "http://localhost:1")
        };
        vault.update(cx, |vault, cx| vault.set(slot, value, cx));
    }
    let session = document.update(cx, |document, cx| document.session(&book_visit(), cx));
    cx.run_until_parked();
    session.update(cx, |session, cx| {
        let body = "{\"latest\": true, \"name\": \"test order\", \"note\": \"pw hunter2, Basic dGVzdDpodW50ZXIy\"}";
        session.edit_draft(|draft| draft.body.text = body.to_owned(), cx);
    });
    wait(SAVE_DELAY, cx);
    app.stored_text()
}

#[gpui_kit::test]
fn a_user_name_does_not_cut_words_out_of_a_draft(cx: &mut TestAppContext) {
    let stored = stored_after_login("test", "hunter2", cx);
    assert!(stored.contains("latest") && stored.contains("test order"), "{stored}");
    for secret in ["hunter2", "dGVzdDpodW50ZXIy"] {
        assert!(!stored.contains(secret), "{stored}");
    }
}

#[gpui_kit::test]
fn a_mistyped_server_address_is_stored_without_its_password(cx: &mut TestAppContext) {
    for address in ["https:///admin:hunter2@127.0.0.1:1", "https:/admin:hunter2@127.0.0.1:1"] {
        let app = TestApp::start(cx);
        let document = app.open_text(SPEC, cx);
        document.update(cx, |document, cx| document.use_custom_server(address, cx));
        let session = open_cat(&document, cx);
        document.update(cx, |document, cx| document.send(&get_cat(), cx));
        wait_for_answer(&session, cx);
        session.update(cx, |session, cx| session.edit_draft(type_values, cx));
        document.update(cx, |document, cx| document.save_drafts_soon(cx));
        wait(SAVE_DELAY, cx);
        let stored = app.stored_text();
        assert!(stored.contains("127.0.0.1:1"), "{stored}");
        assert!(!stored.contains("hunter2"), "{stored}");
    }
}
