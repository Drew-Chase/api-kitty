use super::*;

fn stored_text(text: &str) -> (tempfile::TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("file.json");
    fs::write(&path, text).unwrap();
    (folder, path)
}

#[test]
fn round_trips_with_a_version_number() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("file.json");

    store(&path, &vec![1, 2]).unwrap();

    let written: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(written["version"], 1);
    assert_eq!(load::<Vec<u8>>(&path).unwrap(), Some(vec![1, 2]));
}

#[test]
fn a_missing_file_is_empty() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(load::<Value>(&folder.path().join("none")).unwrap(), None);
}

#[test]
fn corrupt_newer_and_mistyped_files_are_moved_aside() {
    for text in ["{half", r#"{"version":2,"data":1}"#, r#"{"version":1,"data":"text"}"#] {
        let (_folder, path) = stored_text(text);

        assert_eq!(load::<u8>(&path).unwrap(), None);
        assert!(!path.exists());
        assert_eq!(fs::read_to_string(with_suffix(&path, ".bad")).unwrap(), text);
    }
}

#[test]
fn an_earlier_bad_file_is_not_overwritten() {
    let (_folder, path) = stored_text("first");
    load::<u8>(&path).unwrap();
    fs::write(&path, "second").unwrap();
    load::<u8>(&path).unwrap();

    assert_eq!(fs::read_to_string(with_suffix(&path, ".bad")).unwrap(), "first");
    assert_eq!(fs::read_to_string(with_suffix(&path, ".1.bad")).unwrap(), "second");
}
