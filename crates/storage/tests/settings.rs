use std::fs;
use std::sync::Arc;

use serde_json::json;

use super::*;
use crate::SessionStore;

fn open() -> (tempfile::TempDir, Storage) {
    let folder = tempfile::tempdir().unwrap();
    let storage = Storage::open_at(folder.path().to_path_buf(), Arc::new(SessionStore::new())).unwrap();
    (folder, storage)
}

#[test]
fn defaults_are_safe() {
    let (_folder, storage) = open();
    let settings = storage.settings();
    assert!(settings.verify_tls);
    assert_eq!(settings, Settings::default());
}

#[test]
fn saved_settings_come_back() {
    let (_folder, storage) = open();
    let settings = Settings {
        theme: ThemeChoice::Light,
        interface_font: InterfaceFont::ClearMono,
        code_font_size: 16,
        ..Settings::default()
    };

    storage.save_settings(&settings).unwrap();

    assert_eq!(storage.settings(), settings);
}

#[test]
fn unknown_fields_survive_a_save() {
    let (folder, storage) = open();
    let path = folder.path().join("settings.json");
    let written = json!({"version": 1, "data": {"future": [1], "show_mascot": false}});
    fs::write(&path, written.to_string()).unwrap();

    let settings = storage.settings();
    assert!(!settings.show_mascot);
    storage.save_settings(&settings).unwrap();

    let stored: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(stored["data"]["future"], json!([1]));
}

#[test]
fn saving_over_a_corrupt_file_keeps_a_copy() {
    let (folder, storage) = open();
    fs::write(folder.path().join("settings.json"), "nonsense").unwrap();

    storage.save_settings(&Settings::default()).unwrap();

    let bad = folder.path().join("settings.json.bad");
    assert_eq!(fs::read_to_string(bad).unwrap(), "nonsense");
    assert_eq!(storage.settings(), Settings::default());
}
