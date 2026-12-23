use std::fs;
use std::sync::Arc;

use super::*;
use crate::SessionStore;

fn open() -> (tempfile::TempDir, Storage) {
    let folder = tempfile::tempdir().unwrap();
    let storage = Storage::open_at(folder.path().to_path_buf(), Arc::new(SessionStore::new())).unwrap();
    (folder, storage)
}

#[test]
fn a_saved_window_comes_back() {
    let (folder, storage) = open();
    assert_eq!(storage.window(), None);
    let window = WindowPlacement {
        state: WindowState::Maximized,
        x: -1200.5,
        y: 40.,
        width: 800.,
        height: 720.,
        display: Some(Uuid::from_u128(7)),
    };

    storage.save_window(&window).unwrap();

    assert_eq!(storage.window(), Some(window));
    assert!(folder.path().join("window.json").is_file());
}

#[test]
fn a_damaged_file_is_ignored() {
    let (folder, storage) = open();
    fs::write(
        folder.path().join("window.json"),
        r#"{"version":1,"data":{"state":"huge"}}"#,
    )
    .unwrap();

    assert_eq!(storage.window(), None);
}
