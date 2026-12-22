use super::*;

#[test]
fn falls_back_to_the_session_when_the_keychain_fails() {
    let store = keychain_or_session(Err(StorageError::Keychain("locked".to_owned())));
    assert!(!store.persists());
}
