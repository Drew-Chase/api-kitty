use std::path::PathBuf;

use gpui_kit::TestAppContext;

use super::*;
use crate::commands::ImportCollections;

const REQUEST: &str = "meta {\n  name: Sign in\n  type: http\n}\n\npost {\n  url: https://cats.example/in\n}\n";
const SIGN_IN: &str = "\nheaders {\n  X-Token: PLANTED-token\n}\n";

fn install_bruno(app: &TestApp) -> PathBuf {
    let config = app.path("config");
    let mut folders = Vec::new();
    for name in ["Alley", "Barn"] {
        let folder = app.path(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("bruno.json"), format!("{{\"name\":\"{name}\"}}")).unwrap();
        let mut request = REQUEST.to_owned();
        if name == "Alley" {
            request.push_str(SIGN_IN);
        }
        std::fs::write(folder.join("In.bru"), request).unwrap();
        folders.push(folder);
    }
    std::fs::create_dir_all(config.join("bruno")).unwrap();
    let preferences = serde_json::json!({ "lastOpenedCollections": folders });
    std::fs::write(config.join("bruno/preferences.json"), preferences.to_string()).unwrap();
    config
}

fn shows(label: &str, cx: &mut VisualTestContext) -> bool {
    draw(cx);
    cx.update(|window, _| !window.find_all_by_label(label).is_empty())
}

fn wait_to_see(label: &str, cx: &mut VisualTestContext) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !shows(label, cx) {
        assert!(std::time::Instant::now() < deadline, "{label} never appeared");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[gpui_kit::test]
fn collections_are_imported_and_saved_where_they_were_put(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let config = install_bruno(&app);
    app.state
        .workspace
        .update(cx, |workspace, _| workspace.set_other_apps(Some(config)));
    let (shell, cx) = open_shell(&app, cx);
    click("Import", cx);
    assert_eq!(overlay(&shell, cx), Some(OverlayKind::Import));
    wait_to_see("Alley", cx);
    click("Barn", cx);
    click("Select all", cx);
    click("Continue with 2", cx);
    wait_to_see("Import 2", cx);
    click("Import 2", cx);
    wait_to_see("Done", cx);
    click("Secrets left out", cx);
    click("Done", cx);
    assert_eq!(overlay(&shell, cx), None);

    let documents: Vec<_> = app
        .state
        .workspace
        .read_with(cx, |workspace, _| workspace.documents().cloned().collect());
    assert_eq!(documents.len(), 2);
    for document in &documents {
        assert!(!text(document, cx).contains("PLANTED"));
        assert!(!document.read_with(cx, |document, _| document.is_dirty()));
    }
    for (folder, file) in [("Alley", "alley.yaml"), ("Barn", "barn.yaml")] {
        let saved = std::fs::read_to_string(app.path(folder).join(file)).unwrap();
        assert!(saved.contains("x-apikitten-name") && !saved.contains("PLANTED"));
    }
}

#[gpui_kit::test]
fn postman_needs_a_key_and_escape_closes_the_dialog(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let (shell, cx) = open_shell(&app, cx);
    cx.dispatch_action(ImportCollections);
    click("Postman", cx);
    click("Find collections", cx);
    assert!(shows("Postman API key", cx));
    cx.simulate_keystrokes("escape");
    assert_eq!(overlay(&shell, cx), None);
}
