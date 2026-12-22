use std::path::Path;
use std::sync::Arc;

use super::*;
use crate::SessionStore;
use crate::files::versioned;

fn open() -> (tempfile::TempDir, Storage, SpecKey) {
    let folder = tempfile::tempdir().unwrap();
    let storage = Storage::open_at(folder.path().to_path_buf(), Arc::new(SessionStore::new())).unwrap();
    (folder, storage, SpecKey::for_path(Path::new("spec.yaml")))
}

fn entry(second: i64) -> HistoryEntry {
    HistoryEntry {
        id: Uuid::new_v4(),
        sent_at: Timestamp::from_second(second).unwrap(),
        method: "GET".to_owned(),
        path: "/cats".to_owned(),
        server: "http://localhost".to_owned(),
        status: Some(200),
        error: None,
        elapsed_ms: 5,
    }
}

#[test]
fn entries_are_newest_first() {
    let (_folder, storage, spec) = open();
    for second in [2, 3, 1] {
        storage.add_history(&spec, entry(second)).unwrap();
    }

    let seconds: Vec<i64> = storage
        .history(&spec)
        .iter()
        .map(|entry| entry.sent_at.as_second())
        .collect();
    assert_eq!(seconds, [3, 2, 1]);
}

#[test]
fn the_oldest_entries_are_dropped_past_the_limit() {
    let (_folder, storage, spec) = open();
    let full: Vec<HistoryEntry> = (1..=HISTORY_LIMIT as i64).rev().map(entry).collect();
    versioned::store(&storage.history_file(&spec), &full).unwrap();

    storage.add_history(&spec, entry(1000)).unwrap();

    let history = storage.history(&spec);
    assert_eq!(history.len(), HISTORY_LIMIT);
    assert_eq!(history[0].sent_at.as_second(), 1000);
    assert_eq!(history[HISTORY_LIMIT - 1].sent_at.as_second(), 2);
}

#[test]
fn clearing_is_per_spec_and_may_be_repeated() {
    let (_folder, storage, spec) = open();
    let other = SpecKey::for_path(Path::new("other.yaml"));
    storage.add_history(&spec, entry(1)).unwrap();
    storage.add_history(&other, entry(1)).unwrap();

    storage.clear_history(&spec).unwrap();
    storage.clear_history(&spec).unwrap();

    assert!(storage.history(&spec).is_empty());
    assert_eq!(storage.history(&other).len(), 1);
}
