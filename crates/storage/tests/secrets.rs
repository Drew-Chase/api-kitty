use super::*;

#[test]
fn falls_back_to_the_session_when_the_keychain_fails() {
    let store = keychain_or_session(Err(StorageError::Keychain("locked".to_owned())));
    assert!(!store.persists());
}

#[test]
fn only_the_word_session_turns_the_keychain_off() {
    assert!(wants_session_only(Some(OsStr::new("session"))));
    assert!(!wants_session_only(Some(OsStr::new("keychain"))));
    assert!(!wants_session_only(None));
}
