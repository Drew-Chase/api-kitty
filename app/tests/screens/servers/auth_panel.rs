use std::time::Duration;

use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, base::Root};

use super::AuthPanel;
use crate::request::{CredentialField, CredentialSlot};
use crate::screens::servers::ForgetDialog;
use crate::screens::servers::scheme_dialog::SchemeDialog;
use crate::screens::servers::scheme_form::SchemeForm;
use crate::support::{SPEC, TestApp, wait};

const SECRET: &str = "s3cr3t-t0ken-typed-by-hand";

fn token() -> CredentialSlot {
    CredentialSlot {
        scheme: "cafeToken".to_owned(),
        server: "http://localhost:1".to_owned(),
        field: CredentialField::Token,
    }
}

fn open_panel<'a>(app: &TestApp, cx: &'a mut TestAppContext) -> (Entity<AuthPanel>, &'a mut VisualTestContext) {
    let state = app.state.clone();
    let mut panel = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| AuthPanel::new(state, window, cx));
        panel = Some(view.clone());
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    (panel.unwrap(), cx)
}

#[gpui_kit::test]
fn a_typed_secret_stays_out_of_the_spec_and_the_data_folder(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let (panel, cx) = open_panel(&app, cx);
    let input = panel.update_in(cx, |panel, window, cx| panel.input(&token(), window, cx));
    input.update_in(cx, |input, window, cx| input.focus(window, cx));
    cx.run_until_parked();
    cx.simulate_input(SECRET);
    wait(Duration::from_millis(500), cx);
    assert_eq!(app.store.values(), [SECRET]);

    document
        .update(cx, |document, cx| {
            document.use_custom_server("http://localhost:9", cx);
            document.save_local_data(cx);
            document.save_as(app.path("spec.yaml"), cx)
        })
        .detach();
    wait(Duration::from_secs(1), cx);
    assert!(!document.read_with(cx, |document, _| document.spec().text().contains(SECRET)));
    assert!(!app.stored_text().contains(SECRET));
    assert!(!std::fs::read_to_string(app.path("spec.yaml")).unwrap().contains(SECRET));

    let dialog = cx.update(|_, cx| cx.new(|cx| ForgetDialog::new(document.clone(), cx)));
    cx.run_until_parked();
    let listed = dialog.update(cx, |dialog, cx| dialog.deletions(cx).join("\n"));
    assert!(listed.contains("cafeToken for Local"));
    assert!(!listed.contains(SECRET));
}

#[gpui_kit::test]
fn a_stored_secret_fills_the_masked_field(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let vault = document.read_with(cx, |document, _| document.vault().clone());
    vault.update(cx, |vault, cx| vault.set(token(), SECRET, cx));
    let (panel, cx) = open_panel(&app, cx);
    let input = panel.update_in(cx, |panel, window, cx| panel.input(&token(), window, cx));
    assert_eq!(input.read_with(cx, |input, _| input.value().to_string()), SECRET);
    assert!(input.read_with(cx, |input, _| input.presentation().is_masked()));
}

#[gpui_kit::test]
fn renaming_a_scheme_moves_its_saved_values(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let vault = document.read_with(cx, |document, _| document.vault().clone());
    vault.update(cx, |vault, cx| vault.set(token(), SECRET, cx));
    wait(Duration::from_millis(500), cx);
    let (_, cx) = open_panel(&app, cx);
    let before = document.read_with(cx, |document, _| {
        SchemeForm::of(&document.outline().security_schemes[0]).unwrap()
    });
    assert_eq!(before.name, "cafeToken");
    let dialog = cx.update(|window, cx| cx.new(|cx| SchemeDialog::new(document.clone(), Some(before), window, cx)));
    let name = dialog.read_with(cx, |dialog, _| dialog.name.clone());
    name.update_in(cx, |name, window, cx| name.set_value("staffToken", window, cx));
    dialog.update(cx, |dialog, cx| dialog.save(cx));
    wait(Duration::from_secs(1), cx);
    let renamed = CredentialSlot {
        scheme: "staffToken".to_owned(),
        ..token()
    };
    vault.read_with(cx, |vault, _| {
        assert_eq!(vault.get(&renamed).unwrap().expose(), SECRET);
        assert!(vault.get(&token()).is_none());
    });
    assert_eq!(app.store.values(), [SECRET]);
    assert!(!document.read_with(cx, |document, _| document.spec().text().contains(SECRET)));
}

#[gpui_kit::test]
fn the_forget_dialog_names_secrets_of_removed_schemes_without_values(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let vault = document.read_with(cx, |document, _| document.vault().clone());
    let gone = CredentialSlot {
        scheme: "goneToken".to_owned(),
        server: "https://old.example".to_owned(),
        field: CredentialField::Token,
    };
    vault.update(cx, |vault, cx| vault.set(gone, SECRET, cx));
    wait(Duration::from_millis(500), cx);

    let app = app.restart(cx);
    let document = app.open_text(SPEC, cx);
    let (_, cx) = open_panel(&app, cx);
    let dialog = cx.update(|_, cx| cx.new(|cx| ForgetDialog::new(document.clone(), cx)));
    cx.run_until_parked();
    let listed = dialog.update(cx, |dialog, cx| dialog.deletions(cx).join("\n"));
    assert!(listed.contains("Saved value: goneToken for https://old.example"));
    assert!(!listed.contains(SECRET));
}
