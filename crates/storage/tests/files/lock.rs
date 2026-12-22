use std::fs::OpenOptions;

use super::*;

#[test]
fn holds_the_folder_until_dropped() {
    let folder = tempfile::tempdir().unwrap();
    let lock = DirLock::acquire(folder.path()).unwrap();
    let other = OpenOptions::new()
        .write(true)
        .open(folder.path().join(".lock"))
        .unwrap();

    assert!(other.try_lock().is_err());
    drop(lock);
    assert!(other.try_lock().is_ok());
}
