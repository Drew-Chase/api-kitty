use super::*;

#[test]
fn the_variable_overrides_the_system_folder() {
    let chosen = choose_data_dir(Some("override".into()), Some("system".into()));
    assert_eq!(chosen.unwrap(), PathBuf::from("override"));
}

#[test]
fn an_empty_variable_is_ignored() {
    let chosen = choose_data_dir(Some(OsString::new()), Some("system".into()));
    assert_eq!(chosen.unwrap(), PathBuf::from("system"));
}

#[test]
fn no_folder_at_all_is_an_error() {
    assert!(matches!(
        choose_data_dir(None, None),
        Err(StorageError::NoDataDirectory)
    ));
}
