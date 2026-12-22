mod index;
mod key;
mod keychain;
mod session;
mod timeout;

use std::{ffi::OsStr, sync::Arc};

pub use key::SecretKey;
pub use keychain::KeychainStore;
pub use session::SessionStore;

use crate::StorageError;

pub trait SecretStore: Send + Sync {
    fn get(&self, key: &SecretKey) -> Result<Option<String>, StorageError>;
    fn set(&self, key: &SecretKey, value: &str) -> Result<(), StorageError>;
    fn remove(&self, key: &SecretKey) -> Result<(), StorageError>;
    fn persists(&self) -> bool;
}

pub const SECRETS_VARIABLE: &str = "API_KITTEN_SECRETS";

pub(crate) fn preferred_store() -> Arc<dyn SecretStore> {
    let choice = std::env::var_os(SECRETS_VARIABLE);
    if wants_session_only(choice.as_deref()) {
        return Arc::new(SessionStore::new());
    }
    keychain_or_session(KeychainStore::connect())
}

fn wants_session_only(choice: Option<&OsStr>) -> bool {
    choice.is_some_and(|choice| choice == "session")
}

fn keychain_or_session(keychain: Result<KeychainStore, StorageError>) -> Arc<dyn SecretStore> {
    match keychain {
        Ok(keychain) => Arc::new(keychain),
        Err(error) => {
            tracing::warn!(%error, "secrets will only be kept until the app closes");
            Arc::new(SessionStore::new())
        }
    }
}

#[cfg(test)]
#[path = "../tests/secrets.rs"]
mod tests;
