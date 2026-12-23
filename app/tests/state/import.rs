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

fn save_all(import: &Entity<Import>, cx: &mut TestAppContext) {
    wait_for(import, ImportStep::Placing, cx);
    import.update(cx, |import, cx| import.save_all(cx));
    wait_for(import, ImportStep::Finished, cx);
}

fn places(import: &Entity<Import>, cx: &mut TestAppContext) -> Vec<PathBuf> {
    wait_for(import, ImportStep::Placing, cx);
    import.read_with(cx, |import, _| {
        let placements = import.placements().iter();
        placements.map(|placement| placement.path.clone()).collect()
    })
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
    save_all(&import, cx);
    let failed: Vec<_> = import.read_with(cx, |import, _| {
        let results = import.results().iter();
        results
            .map(|result| (result.name.clone(), result.outcome.is_err()))
            .collect()
    });
    let expected = [("Barn", true), ("Alley", false), ("Cellar", false)];
    assert_eq!(failed, expected.map(|(name, failed)| (name.to_owned(), failed)));
    assert_eq!(open_titles(&app, cx), ["Alley", "Cellar"]);
    app.active(cx).read_with(cx, |document, _| {
        assert!(!document.is_dirty());
        assert_eq!(document.path(), Some(&*app.path("Cellar").join("cellar.yaml")));
        assert_eq!(document.display_name(), "Cellar");
    });
}

#[gpui_kit::test]
fn cancelling_opens_and_saves_nothing(cx: &mut TestAppContext) {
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
    wait_for(&import, ImportStep::Reading { done: 1, total: 2 }, cx);
    import.update(cx, |import, cx| import.cancel(cx));
    import.read_with(cx, |import, _| {
        assert_eq!(import.step(), ImportStep::Choosing);
        assert_eq!(import.chosen_count(), 2);
        assert!(import.placements().is_empty() && import.results().is_empty());
    });
    assert!(open_titles(&app, cx).is_empty());
    assert!(!app.path("data/collections").exists());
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
    assert_eq!(places(&import, cx), [app.path("data/collections").join("alley.yaml")]);
    save_all(&import, cx);
    assert_eq!(open_titles(&app, cx), ["Alley"]);
    let saved = std::fs::read_to_string(app.path("data/collections/alley.yaml")).unwrap();
    assert!(saved.contains("x-apikitten-name: Alley"), "{saved}");

    *app.picker.answer.borrow_mut() = Some(app.write("notes.json", "{}"));
    import.update(cx, |import, cx| {
        import.start_again(cx);
        import.choose_file(Format::Yaml, cx);
    });
    wait_for(&import, ImportStep::Finished, cx);
    import.read_with(cx, |import, _| assert!(import.results()[0].outcome.is_err()));
}

#[gpui_kit::test]
fn an_account_collection_goes_to_the_shared_folder(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let server = MockServer::start(vec![
        Reply::Json(200, LIST),
        Reply::Json(200, ALLEY),
        Reply::Json(500, "{}"),
    ]);
    let import = start(&app, None, Some(server.url.clone()), cx);
    import.update(cx, |import, cx| {
        import.show(ImportSource::Postman, cx);
        import.look_in_postman("made-up", PostmanRegion::UnitedStates, cx);
    });
    wait_for_search(&import, cx);
    choose_all(&import, cx);
    import.update(cx, |import, cx| import.import_chosen(Format::Json, cx));
    assert_eq!(places(&import, cx), [app.path("data/collections").join("alley.json")]);
}

#[gpui_kit::test]
fn an_insomnia_export_is_saved_beside_its_file(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let import = start(&app, None, None, cx);
    let export = "type: collection.insomnia.rest/5.0\nname: Naps\ncollection:\n  - name: List\n    url: https://naps.example/naps\n    method: GET\n";
    *app.picker.answer.borrow_mut() = Some(app.write("export.yaml", export));
    app.write("naps.yaml", "mine");
    import.update(cx, |import, cx| import.choose_file(Format::Yaml, cx));
    assert_eq!(places(&import, cx), [app.path("naps-2.yaml")]);
    save_all(&import, cx);
    assert_eq!(std::fs::read_to_string(app.path("naps.yaml")).unwrap(), "mine");
    app.active(cx).read_with(cx, |document, _| {
        assert_eq!(
            (document.display_name(), document.file_name()),
            ("Naps".to_owned(), "naps-2.yaml".to_owned())
        );
    });
}

#[gpui_kit::test]
fn places_can_be_changed_one_by_one_or_together(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let config = with_bruno(&app, &["Alley", "Barn"]);
    let import = start(&app, Some(config), None, cx);
    wait_for_search(&import, cx);
    choose_all(&import, cx);
    import.update(cx, |import, cx| import.import_chosen(Format::Yaml, cx));
    let suggested = places(&import, cx);
    assert_eq!(
        suggested,
        [app.path("Alley").join("alley.yaml"), app.path("Barn").join("barn.yaml")]
    );

    let open = app.write("open.yaml", "openapi: 3.1.0\n");
    app.open(&open, cx);
    for refused in [open, app.path("wrong.json"), suggested[1].clone()] {
        *app.picker.answer.borrow_mut() = Some(refused);
        import.update(cx, |import, cx| import.choose_place(0, cx));
        cx.run_until_parked();
        assert_eq!(places(&import, cx), suggested);
    }

    let old = app.write("old.yaml", "old");
    *app.picker.answer.borrow_mut() = Some(old.clone());
    import.update(cx, |import, cx| import.choose_place(0, cx));
    wait_until(cx, |cx| {
        import.read_with(cx, |import, _| import.placements()[0].path == old)
    });
    assert!(import.read_with(cx, |import, _| import.placements()[0].replaces_file));

    let shared = app.path("shared");
    *app.picker.answer.borrow_mut() = Some(shared.clone());
    import.update(cx, |import, cx| import.choose_folder_for_all(cx));
    let together = [shared.join("alley.yaml"), shared.join("barn.yaml")];
    wait_until(cx, |cx| places(&import, cx) == together);
    save_all(&import, cx);
    assert!(together.iter().all(|path| path.is_file()));
    assert_eq!(std::fs::read_to_string(old).unwrap(), "old");
}

#[gpui_kit::test]
fn a_spec_that_cannot_be_saved_stays_open(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let config = with_bruno(&app, &["Alley"]);
    let import = start(&app, Some(config), None, cx);
    wait_for_search(&import, cx);
    choose_all(&import, cx);
    import.update(cx, |import, cx| import.import_chosen(Format::Yaml, cx));
    let path = places(&import, cx).remove(0);
    std::fs::write(&path, "mine").unwrap();
    save_all(&import, cx);
    import.read_with(cx, |import, _| {
        assert!(
            import.results()[0]
                .outcome
                .as_ref()
                .is_ok_and(|opened| opened.saved.is_err())
        );
    });
    assert!(
        app.active(cx)
            .read_with(cx, |document, _| document.is_dirty() && document.path().is_none())
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), "mine");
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
