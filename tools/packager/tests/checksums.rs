use super::*;

#[test]
fn lists_every_file_by_name_and_leaves_itself_out() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("b.zip"), "abc").unwrap();
    fs::write(folder.path().join("a.deb"), "").unwrap();

    write(folder.path()).unwrap();
    write(folder.path()).unwrap();

    let listing = fs::read_to_string(folder.path().join(FILE_NAME)).unwrap();
    assert_eq!(
        listing,
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  a.deb\n\
         ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  b.zip\n"
    );
}

#[test]
fn an_empty_folder_is_an_error() {
    let folder = tempfile::tempdir().unwrap();
    assert!(write(folder.path()).is_err());
}
