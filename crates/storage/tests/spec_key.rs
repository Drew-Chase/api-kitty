use std::fs;

use super::*;

#[test]
fn the_hash_never_changes() {
    assert_eq!(stable_hash(b"abc"), "ba7816bf8f01cfea414140de5dae2223");
}

#[test]
fn the_key_does_not_reveal_the_path() {
    let key = SpecKey::for_path(Path::new("secret-project.yaml"));
    assert_eq!(key.to_string().len(), 32);
    assert!(!key.as_str().contains("secret"));
}

#[test]
fn different_spellings_of_one_file_share_a_key() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join("sub")).unwrap();
    let file = folder.path().join("spec.yaml");
    fs::write(&file, "").unwrap();

    let roundabout = folder.path().join("sub").join("..").join("spec.yaml");

    assert_eq!(SpecKey::for_path(&file), SpecKey::for_path(&roundabout));
}
