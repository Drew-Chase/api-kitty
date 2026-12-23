use std::fs;
use std::sync::Arc;

use super::*;
use crate::SessionStore;

fn open() -> (tempfile::TempDir, Storage) {
    let folder = tempfile::tempdir().unwrap();
    let storage = Storage::open_at(folder.path().join("data"), Arc::new(SessionStore::new())).unwrap();
    (folder, storage)
}

#[test]
fn newest_is_first_and_one_file_appears_once() {
    let (folder, storage) = open();
    let first = folder.path().join("first.yaml");
    let second = folder.path().join("second.yaml");
    fs::write(&first, "").unwrap();
    fs::create_dir(folder.path().join("sub")).unwrap();

    storage.remember_file(&first, "First").unwrap();
    storage.remember_endpoint_count(&first, 11).unwrap();
    storage.remember_file(&second, "Second").unwrap();
    let roundabout = folder.path().join("sub").join("..").join("first.yaml");
    storage.remember_file(&roundabout, "Renamed").unwrap();

    let files = storage.recent_files();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].title, "Renamed");
    assert_eq!(files[0].endpoint_count, Some(11));
}

#[test]
fn missing_files_are_kept_and_detectable() {
    let (folder, storage) = open();

    storage.remember_file(&folder.path().join("gone.yaml"), "Gone").unwrap();

    assert!(storage.recent_files()[0].is_missing());
}

#[test]
fn the_list_is_capped() {
    let (folder, storage) = open();
    for number in 0..RECENT_LIMIT + 3 {
        let path = folder.path().join(number.to_string());
        storage.remember_file(&path, &number.to_string()).unwrap();
    }

    let files = storage.recent_files();
    assert_eq!(files.len(), RECENT_LIMIT);
    assert_eq!(files[0].title, "22");
}

#[test]
fn a_file_can_be_forgotten() {
    let (folder, storage) = open();
    let path = folder.path().join("spec.yaml");
    storage.remember_file(&path, "Spec").unwrap();

    storage.forget_file(&path).unwrap();

    assert!(storage.recent_files().is_empty());
}

#[test]
fn a_name_is_kept_until_the_file_has_none() {
    let folder = tempfile::tempdir().unwrap();
    let storage = Storage::open_at(
        folder.path().join("data"),
        std::sync::Arc::new(crate::SessionStore::new()),
    )
    .unwrap();
    let path = folder.path().join("spec.yaml");
    storage.remember_file(&path, "Spec").unwrap();
    storage.remember_name(&path, Some("Cats")).unwrap();
    assert_eq!(storage.recent_files()[0].name.as_deref(), Some("Cats"));
    storage.remember_name(&path, None).unwrap();
    assert_eq!(storage.recent_files()[0].name, None);
}
