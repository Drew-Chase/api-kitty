use std::path::Path;
use std::sync::Arc;

use serde_json::json;

use super::*;
use crate::SessionStore;

#[test]
fn drafts_start_empty_and_come_back() {
    let folder = tempfile::tempdir().unwrap();
    let storage = Storage::open_at(folder.path().to_path_buf(), Arc::new(SessionStore::new())).unwrap();
    let spec = SpecKey::for_path(Path::new("spec.yaml"));
    assert_eq!(storage.drafts(&spec), json!({}));

    storage.save_drafts(&spec, &json!({"body": "x"})).unwrap();

    assert_eq!(storage.drafts(&spec), json!({"body": "x"}));
}
