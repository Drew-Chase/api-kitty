mod key;
mod keychain;
mod session;
mod timeout;

use std::sync::Arc;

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

pub(crate) fn preferred_store() -> Arc<dyn SecretStore> {
    keychain_or_session(KeychainStore::connect())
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
