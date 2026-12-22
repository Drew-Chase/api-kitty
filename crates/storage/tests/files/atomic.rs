use super::*;

#[test]
fn replaces_a_file_and_leaves_no_temporary_behind() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("nested").join("file.json");

    write(&path, b"first").unwrap();
    write(&path, b"second").unwrap();

    assert_eq!(fs::read(&path).unwrap(), b"second");
    assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn files_and_folders_are_private() {
    use std::os::unix::fs::PermissionsExt;

    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("nested").join("file.json");
    write(&path, b"data").unwrap();

    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&path), 0o600);
    assert_eq!(mode(path.parent().unwrap()), 0o700);
}
