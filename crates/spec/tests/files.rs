use std::{fs, path::Path};

use serde_json::json;

use crate::{Document, Format, SpecError, whisker_cafe::at};

const SPEC: &str = "openapi: 3.1.0 # version\r\ninfo: {title: A, version: '1'}";

fn spec_in(folder: &Path, name: &str) -> std::path::PathBuf {
    let path = folder.join(name);
    fs::write(&path, SPEC).unwrap();
    path
}

#[test]
fn saving_keeps_bytes_and_leaves_no_temporary_files() {
    let folder = tempfile::tempdir().unwrap();
    let path = spec_in(folder.path(), "spec.yaml");
    let mut document = Document::open(&path).unwrap();
    assert!(!document.is_dirty());
    document.set(&at("/info/title"), json!("B")).unwrap();
    assert!(document.is_dirty());
    document.save().unwrap();
    assert!(!document.is_dirty());
    assert_eq!(fs::read_to_string(&path).unwrap(), SPEC.replace("title: A", "title: B"));
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[test]
fn a_change_by_another_program_is_not_overwritten_by_accident() {
    let folder = tempfile::tempdir().unwrap();
    let path = spec_in(folder.path(), "spec.yaml");
    let mut document = Document::open(&path).unwrap();
    assert!(!document.changed_on_disk().unwrap());
    fs::write(&path, "openapi: 3.0.0\n").unwrap();
    assert!(document.changed_on_disk().unwrap());
    document.set(&at("/info/title"), json!("B")).unwrap();
    assert!(matches!(document.save(), Err(SpecError::ChangedOnDisk(_))));
    assert_eq!(fs::read_to_string(&path).unwrap(), "openapi: 3.0.0\n");
    document.overwrite().unwrap();
    assert!(!document.changed_on_disk().unwrap());
    assert!(fs::read_to_string(&path).unwrap().contains("title: B"));
}

#[test]
fn reloading_can_be_undone() {
    let folder = tempfile::tempdir().unwrap();
    let path = spec_in(folder.path(), "spec.yaml");
    let mut document = Document::open(&path).unwrap();
    fs::write(&path, "openapi: 3.0.0\n").unwrap();
    document.reload().unwrap();
    assert_eq!(document.text(), "openapi: 3.0.0\n");
    assert!(!document.is_dirty());
    assert!(document.undo());
    assert_eq!(document.text(), SPEC);
    assert!(document.is_dirty());
}

#[test]
fn a_deleted_file_is_written_again() {
    let folder = tempfile::tempdir().unwrap();
    let path = spec_in(folder.path(), "spec.yaml");
    let mut document = Document::open(&path).unwrap();
    fs::remove_file(&path).unwrap();
    assert!(document.changed_on_disk().unwrap());
    document.save().unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), SPEC);
}

#[test]
fn saving_needs_a_path_and_a_matching_extension() {
    let folder = tempfile::tempdir().unwrap();
    let mut document = Document::new_spec("Cafe", Format::Yaml);
    assert!(matches!(document.save(), Err(SpecError::NoPath)));
    let wrong = document.save_as(&folder.path().join("spec.json")).unwrap_err();
    assert_eq!(wrong.to_string().matches(".yaml or .yml").count(), 1);
    let path = folder.path().join("spec.yml");
    document.save_as(&path).unwrap();
    assert_eq!(document.path(), Some(path.as_path()));
    assert_eq!(Document::open(&path).unwrap().text(), document.text());
}

#[test]
fn files_that_are_not_text_are_refused() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("spec.yaml");
    fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
    assert!(matches!(Document::open(&path), Err(SpecError::NotUtf8(_))));
    let missing = Document::open(&folder.path().join("missing.yaml"));
    assert!(matches!(missing, Err(SpecError::Read { .. })));
}

#[test]
fn an_unknown_extension_is_recognised_by_its_contents() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("spec");
    fs::write(&path, " {\"openapi\": \"3.0.0\"}").unwrap();
    assert_eq!(Document::open(&path).unwrap().format(), Format::Json);
    fs::write(&path, SPEC).unwrap();
    assert_eq!(Document::open(&path).unwrap().format(), Format::Yaml);
}

#[cfg(unix)]
mod unix {
    use std::{
        fs,
        os::unix::fs::{MetadataExt, PermissionsExt, symlink},
        path::Path,
    };

    use super::*;

    fn set_mode(path: &Path, mode: u32) {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn permissions_and_symlinks_survive() {
        let folder = tempfile::tempdir().unwrap();
        let path = spec_in(folder.path(), "real.yaml");
        set_mode(&path, 0o640);
        let link = folder.path().join("link.yaml");
        symlink(&path, &link).unwrap();
        let mut document = Document::open(&link).unwrap();
        document.set(&at("/info/title"), json!("B")).unwrap();
        document.save().unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(mode(&path), 0o640);
        assert!(fs::read_to_string(&path).unwrap().contains("title: B"));
    }

    #[test]
    fn a_folder_that_refuses_new_files_is_written_in_place() {
        let folder = tempfile::tempdir().unwrap();
        let locked = folder.path().join("locked");
        fs::create_dir(&locked).unwrap();
        let path = spec_in(&locked, "spec.yaml");
        set_mode(&path, 0o640);
        let link = folder.path().join("link.yaml");
        symlink(&path, &link).unwrap();
        let inode = fs::metadata(&path).unwrap().ino();
        set_mode(&locked, 0o555);
        let can_create_anyway = fs::write(locked.join("probe"), "").is_ok();

        let mut document = Document::open(&link).unwrap();
        document.set(&at("/info/title"), json!("Longer title")).unwrap();
        let outcome = document.save();
        set_mode(&locked, 0o755);

        outcome.unwrap();
        assert!(!document.is_dirty());
        assert_eq!(fs::read_to_string(&path).unwrap(), document.text());
        assert_eq!(mode(&path), 0o640);
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert!(can_create_anyway || fs::metadata(&path).unwrap().ino() == inode);
    }

    #[test]
    fn a_read_only_file_is_left_alone() {
        let folder = tempfile::tempdir().unwrap();
        let path = spec_in(folder.path(), "spec.yaml");
        set_mode(&path, 0o444);
        let mut document = Document::open(&path).unwrap();
        document.set(&at("/info/title"), json!("B")).unwrap();
        assert!(matches!(document.save(), Err(SpecError::Write { .. })));
        assert!(document.is_dirty());
        assert_eq!(fs::read_to_string(&path).unwrap(), SPEC);
    }
}
