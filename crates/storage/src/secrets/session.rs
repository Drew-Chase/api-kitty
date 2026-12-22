use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::{SecretKey, SecretStore};
use crate::StorageError;

#[derive(Default)]
pub struct SessionStore {
    values: Mutex<HashMap<SecretKey, String>>,
}

impl SessionStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn values(&self) -> MutexGuard<'_, HashMap<SecretKey, String>> {
        self.values.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl SecretStore for SessionStore {
    fn get(&self, key: &SecretKey) -> Result<Option<String>, StorageError> {
        Ok(self.values().get(key).cloned())
    }

    fn set(&self, key: &SecretKey, value: &str) -> Result<(), StorageError> {
        self.values().insert(key.clone(), value.to_owned());
        Ok(())
    }

    fn remove(&self, key: &SecretKey) -> Result<(), StorageError> {
        self.values().remove(key);
        Ok(())
    }

    fn persists(&self) -> bool {
        false
    }
}

impl fmt::Debug for SessionStore {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SessionStore([hidden])")
    }
}

#[cfg(test)]
#[path = "../../tests/secrets/session.rs"]
mod tests;
