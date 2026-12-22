use std::path::Path;

use super::*;
use crate::SpecKey;

#[test]
fn keeps_and_removes_values_without_printing_them() {
    let store = SessionStore::new();
    let key = SecretKey {
        spec: SpecKey::for_path(Path::new("spec.yaml")),
        scheme: "cafeToken".to_owned(),
        field: "token".to_owned(),
    };

    store.set(&key, "hunter2").unwrap();
    assert_eq!(store.get(&key).unwrap().as_deref(), Some("hunter2"));
    assert!(!format!("{store:?}{key:?}").contains("hunter2"));

    store.remove(&key).unwrap();
    store.remove(&key).unwrap();
    assert_eq!(store.get(&key).unwrap(), None);
    assert!(!store.persists());
}
