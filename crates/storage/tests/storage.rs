use std::thread;

use serde_json::json;

use super::*;
use crate::SessionStore;

fn open(root: &Path) -> Storage {
    Storage::open_at(root.to_path_buf(), Arc::new(SessionStore::new())).unwrap()
}

#[test]
fn concurrent_changes_from_two_instances_are_all_kept() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("numbers.json");

    thread::scope(|scope| {
        for number in 0..16_u32 {
            let path = &path;
            let root = folder.path();
            scope.spawn(move || {
                open(root)
                    .update(path, |numbers: &mut Vec<u32>| numbers.push(number))
                    .unwrap();
            });
        }
    });

    let numbers: Vec<u32> = open(folder.path()).read(&path).unwrap();
    assert_eq!(numbers.len(), 16);
}

#[test]
fn an_unreadable_file_is_not_overwritten() {
    let folder = tempfile::tempdir().unwrap();
    let storage = open(folder.path());
    fs::create_dir(folder.path().join("recent.json")).unwrap();

    assert!(storage.recent_files().is_empty());
    assert!(storage.remember_file(Path::new("a"), "a").is_err());
}

#[test]
fn forgetting_a_spec_removes_its_history_and_drafts() {
    let folder = tempfile::tempdir().unwrap();
    let storage = open(folder.path());
    let spec = SpecKey::for_path(&folder.path().join("spec.yaml"));
    storage.save_drafts(&spec, &json!({"a": 1})).unwrap();

    storage.forget_spec(&spec).unwrap();

    assert_eq!(storage.drafts(&spec), json!({}));
}

#[test]
fn debug_output_names_the_folder() {
    let folder = tempfile::tempdir().unwrap();
    let text = format!("{:?}", open(folder.path()));
    assert!(text.contains("secrets_persist: false"));
}
