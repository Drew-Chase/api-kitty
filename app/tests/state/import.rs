use std::path::Path;

use gpui_kit::TestAppContext;

use super::*;
use crate::support::{MockServer, Reply, TestApp, wait_until};

const LIST: &str = r#"{"collections":[{"uid":"1-a","name":"Alley"},{"uid":"1-b","name":"Barn"}]}"#;
const ALLEY: &str = r#"{"collection":{"info":{"name":"Alley","schema":"https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},"item":[{"name":"List cats","request":{"method":"GET","url":"https://alley.example/cats"}}]}}"#;

fn bruno_folder(folder: &Path, name: &str) -> PathBuf {
    let root = folder.join(name);
    std::fs::create_dir_all(&root).unwrap();
    let request = "meta {\n  name: List\n  type: http\n}\n\nget {\n  url: https://cats.example/cats\n}\n";
    std::fs::write(
        root.join("bruno.json"),
        format!("{{\"name\":\"{name}\",\"version\":\"1\"}}"),
    )
    .unwrap();
    std::fs::write(root.join("List.bru"), request).unwrap();
    root
}

fn with_bruno(app: &TestApp, names: &[&str]) -> PathBuf {
    let config = app.path("config");
    let folders: Vec<_> = names.iter().map(|name| bruno_folder(&app.path(""), name)).collect();
    std::fs::create_dir_all(config.join("bruno")).unwrap();
    let preferences = serde_json::json!({ "lastOpenedCollections": folders });
    std::fs::write(config.join("bruno/preferences.json"), preferences.to_string()).unwrap();
    config
}

fn start(app: &TestApp, config: Option<PathBuf>, postman: Option<String>, cx: &mut TestAppContext) -> Entity<Import> {
    app.state.workspace.update(cx, |workspace, _| {
        workspace.set_other_apps(config);
        if let Some(address) = postman {
            workspace.set_postman_address(address);
        }
    });
    cx.update(|cx| app.state.new_import(cx))
}

fn wait_for(import: &Entity<Import>, step: ImportStep, cx: &mut TestAppContext) {
    wait_until(cx, |cx| import.read_with(cx, |import, _| import.step() == step));
}

fn wait_for_search(import: &Entity<Import>, cx: &mut TestAppContext) {
    wait_until(cx, |cx| {
        import.read_with(cx, |import, _| import.search != Search::Running)
    });
}

fn choose_all(import: &Entity<Import>, cx: &mut TestAppContext) {
    import.update(cx, |import, cx| {
        let origins: Vec<_> = import
            .collections()
            .iter()
            .map(|listed| listed.origin.clone())
            .collect();
        import.choose(origins, true, cx);
    });
}

fn open_titles(app: &TestApp, cx: &mut TestAppContext) -> Vec<String> {
    cx.read(|cx| {
        let documents = app.state.workspace.read(cx).documents();
        documents
            .map(|document| document.read(cx).outline().title.clone())
            .collect()
    })
}

#[gpui_kit::test]
fn one_broken_collection_does_not_stop_the_others(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let config = with_bruno(&app, &["Alley", "Barn", "Cellar"]);
    let import = start(&app, Some(config), None, cx);
    wait_for_search(&import, cx);
    choose_all(&import, cx);
    std::fs::remove_dir_all(app.path("Barn")).unwrap();
    import.update(cx, |import, cx| import.import_chosen(Format::Yaml, cx));
    wait_for(&import, ImportStep::Finished, cx);
    let failed: Vec<_> = import.read_with(cx, |import, _| {
        let results = import.results().iter();
        results
            .map(|result| (result.name.clone(), result.outcome.is_err()))
            .collect()
    });
    let expected = [("Alley", false), ("Barn", true), ("Cellar", false)];
    assert_eq!(failed, expected.map(|(name, failed)| (name.to_owned(), failed)));
    assert_eq!(open_titles(&app, cx), ["Alley", "Cellar"]);
    app.active(cx).read_with(cx, |document, _| {
        assert!(document.is_dirty());
        assert_eq!(document.file_name(), "Cellar");
    });
}

#[gpui_kit::test]
fn cancelling_stops_the_rest(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let server = MockServer::start(vec![Reply::Json(200, LIST), Reply::Json(200, ALLEY), Reply::Hang]);
    let import = start(&app, None, Some(server.url.clone()), cx);
    import.update(cx, |import, cx| {
        import.show(ImportSource::Postman, cx);
        import.look_in_postman(" PMAK-made-up ", PostmanRegion::UnitedStates, cx);
    });
    wait_for_search(&import, cx);
    assert!(
        server
            .requests
            .recv()
            .unwrap()
            .to_lowercase()
            .contains("x-api-key: pmak-made-up\r\n")
    );
    choose_all(&import, cx);
    import.update(cx, |import, cx| import.import_chosen(Format::Json, cx));
    wait_for(&import, ImportStep::Importing { done: 1, total: 2 }, cx);
    import.update(cx, |import, cx| import.cancel(cx));
    import.read_with(cx, |import, _| {
        assert_eq!(import.step(), ImportStep::Finished);
        assert_eq!(import.results().len(), 1);
    });
    assert_eq!(open_titles(&app, cx), ["Alley"]);
    assert!(!app.stored_text().contains("made-up"));
}

#[gpui_kit::test]
fn a_rejected_key_is_reported(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let server = MockServer::start(vec![Reply::Json(401, "{}")]);
    let import = start(&app, None, Some(server.url.clone()), cx);
    import.update(cx, |import, cx| {
        import.show(ImportSource::Postman, cx);
        import.look_in_postman("wrong", PostmanRegion::Europe, cx);
    });
    wait_for_search(&import, cx);
    import.read_with(cx, |import, _| {
        assert!(matches!(import.search(), Search::Failed(error) if error.contains("didn't accept")));
    });
}

#[gpui_kit::test]
fn without_other_apps_a_file_can_still_be_chosen(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let import = start(&app, None, None, cx);
    import.read_with(cx, |import, _| assert_eq!(*import.search(), Search::Unavailable));
    import.update(cx, |import, cx| import.choose_file(Format::Yaml, cx));
    cx.run_until_parked();
    import.read_with(cx, |import, _| assert_eq!(import.step(), ImportStep::Choosing));

    let collection: serde_json::Value = serde_json::from_str(ALLEY).unwrap();
    let path = app.write("alley.json", &collection["collection"].to_string());
    *app.picker.answer.borrow_mut() = Some(path);
    import.update(cx, |import, cx| import.choose_file(Format::Yaml, cx));
    wait_for(&import, ImportStep::Finished, cx);
    assert_eq!(open_titles(&app, cx), ["Alley"]);

    *app.picker.answer.borrow_mut() = Some(app.write("notes.json", "{}"));
    import.update(cx, |import, cx| {
        import.start_again(cx);
        import.choose_file(Format::Yaml, cx);
    });
    wait_for(&import, ImportStep::Finished, cx);
    import.read_with(cx, |import, _| assert!(import.results()[0].outcome.is_err()));
}

#[gpui_kit::test]
fn switching_the_source_forgets_what_was_chosen(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let config = with_bruno(&app, &["Alley"]);
    let import = start(&app, Some(config), None, cx);
    wait_for_search(&import, cx);
    choose_all(&import, cx);
    import.update(cx, |import, cx| {
        assert_eq!(import.chosen_count(), 1);
        import.show(ImportSource::Insomnia, cx);
        assert_eq!(import.chosen_count(), 0);
    });
    wait_for_search(&import, cx);
    import.read_with(cx, |import, _| {
        assert!(matches!(import.search(), Search::Found(listing) if !listing.is_installed));
    });
}
