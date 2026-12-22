use std::time::Duration;

use gpui_kit::{Entity, TestAppContext};

use super::{Vault, VaultEvent};
use crate::request::{CredentialField, CredentialSlot};
use crate::support::{SPEC, TestApp, record_events, wait};

const SAVE_DELAY: Duration = Duration::from_millis(500);

fn token() -> CredentialSlot {
    CredentialSlot {
        scheme: "cafeToken".to_owned(),
        server: "http://localhost:1".to_owned(),
        field: CredentialField::Token,
    }
}

fn open(app: &TestApp, cx: &mut TestAppContext) -> Entity<Vault> {
    let document = app.open_text(SPEC, cx);
    document.read_with(cx, |document, _| document.vault().clone())
}

fn shown(vault: &Entity<Vault>, cx: &mut TestAppContext) -> Option<String> {
    vault.read_with(cx, |vault, _| {
        vault.get(&token()).map(|secret| secret.expose().to_owned())
    })
}

#[gpui_kit::test]
fn typing_is_saved_once_and_read_back(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let vault = open(&app, cx);
    vault.update(cx, |vault, cx| {
        vault.set(token(), "a", cx);
        vault.set(token(), "abc", cx);
    });
    cx.run_until_parked();
    assert!(app.store.values().is_empty());
    assert_eq!(shown(&vault, cx).as_deref(), Some("abc"));
    wait(SAVE_DELAY, cx);
    assert_eq!(app.store.values(), ["abc"]);

    let app = app.restart(cx);
    let vault = open(&app, cx);
    assert_eq!(shown(&vault, cx), None);
    vault.update(cx, |vault, cx| vault.load(vec![token()], cx));
    cx.run_until_parked();
    assert_eq!(shown(&vault, cx).as_deref(), Some("abc"));
}

#[gpui_kit::test]
fn clearing_removes_the_stored_secret(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let vault = open(&app, cx);
    vault.update(cx, |vault, cx| vault.set(token(), "abc", cx));
    wait(SAVE_DELAY, cx);
    vault.update(cx, |vault, cx| vault.clear(vec![token()], cx));
    cx.run_until_parked();
    assert!(app.store.values().is_empty());
    assert_eq!(shown(&vault, cx), None);
}

#[gpui_kit::test]
fn a_locked_keychain_is_reported(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let vault = open(&app, cx);
    let events = record_events::<_, VaultEvent>(&vault, cx);
    app.store.lock();
    vault.update(cx, |vault, cx| vault.load(vec![token()], cx));
    cx.run_until_parked();
    assert!(matches!(&events.borrow()[..], [VaultEvent::Failed(message)] if message.contains("locked")));
}

#[gpui_kit::test]
fn an_unsaved_spec_keeps_secrets_in_memory_until_it_has_a_file(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    app.state
        .workspace
        .update(cx, |workspace, cx| workspace.open_sample(cx));
    cx.run_until_parked();
    let document = app.active(cx);
    let vault = document.read_with(cx, |document, _| document.vault().clone());
    vault.update(cx, |vault, cx| vault.set(token(), "abc", cx));
    wait(SAVE_DELAY, cx);
    assert!(app.store.values().is_empty());
    assert!(!vault.read_with(cx, |vault, _| vault.keeps_secrets()));

    let path = app.path("saved.yaml");
    document.update(cx, |document, cx| document.save_as(path, cx)).detach();
    cx.run_until_parked();
    assert_eq!(app.store.values(), ["abc"]);
    assert!(vault.read_with(cx, |vault, _| vault.keeps_secrets()));
}
