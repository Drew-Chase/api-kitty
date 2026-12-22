use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use kitten_storage::{SecretKey, SecretStore, StorageError};

#[derive(Clone, Default)]
pub struct MemoryStore {
    values: Arc<Mutex<HashMap<SecretKey, String>>>,
    is_locked: Arc<Mutex<bool>>,
}

impl MemoryStore {
    pub fn values(&self) -> Vec<String> {
        self.values.lock().unwrap().values().cloned().collect()
    }

    pub fn lock(&self) {
        *self.is_locked.lock().unwrap() = true;
    }

    fn check(&self) -> Result<(), StorageError> {
        match *self.is_locked.lock().unwrap() {
            true => Err(StorageError::Keychain("it is locked".to_owned())),
            false => Ok(()),
        }
    }
}

impl SecretStore for MemoryStore {
    fn get(&self, key: &SecretKey) -> Result<Option<String>, StorageError> {
        self.check()?;
        Ok(self.values.lock().unwrap().get(key).cloned())
    }

    fn set(&self, key: &SecretKey, value: &str) -> Result<(), StorageError> {
        self.check()?;
        self.values.lock().unwrap().insert(key.clone(), value.to_owned());
        Ok(())
    }

    fn remove(&self, key: &SecretKey) -> Result<(), StorageError> {
        self.check()?;
        self.values.lock().unwrap().remove(key);
        Ok(())
    }

    fn persists(&self) -> bool {
        true
    }
}
