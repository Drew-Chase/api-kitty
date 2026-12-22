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
fn each_view_keeps_its_own_layout() {
    let (folder, storage) = open();

    storage.save_layout("../request", &json!({"a": 1})).unwrap();

    assert_eq!(storage.layout("../request"), Some(json!({"a": 1})));
    assert_eq!(storage.layout("design"), None);
    assert!(folder.path().join("layouts").is_dir());
}

#[test]
fn a_layout_with_another_version_is_ignored() {
    let (_folder, storage) = open();
    storage.save_layout("request", &json!({})).unwrap();
    fs::write(storage.layout_file("request"), r#"{"version":9,"data":{}}"#).unwrap();

    assert_eq!(storage.layout("request"), None);
}
