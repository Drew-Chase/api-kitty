use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::files::versioned;
use crate::{SecretKey, SpecKey, Storage, StorageError};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct SecretName {
    scheme: String,
    field: String,
}

impl SecretName {
    fn of(key: &SecretKey) -> Self {
        Self {
            scheme: key.scheme.clone(),
            field: key.field.clone(),
        }
    }

    fn key(self, spec: &SpecKey) -> SecretKey {
        SecretKey {
            spec: spec.clone(),
            scheme: self.scheme,
            field: self.field,
        }
    }
}

impl Storage {
    pub fn save_secret(&self, key: &SecretKey, value: &str) -> Result<(), StorageError> {
        if !self.secrets().persists() {
            return self.secrets().set(key, value);
        }
        let _secrets = self.lock_secrets()?;
        self.change_index(&key.spec, |names| {
            names.insert(SecretName::of(key));
        })?;
        self.secrets().set(key, value)
    }

    pub fn remove_secret(&self, key: &SecretKey) -> Result<(), StorageError> {
        if !self.secrets().persists() {
            return self.secrets().remove(key);
        }
        let _secrets = self.lock_secrets()?;
        self.secrets().remove(key)?;
        self.change_index(&key.spec, |names| {
            names.remove(&SecretName::of(key));
        })
    }

    pub fn saved_secrets(&self, spec: &SpecKey) -> Result<Vec<SecretKey>, StorageError> {
        if !self.secrets().persists() {
            return Ok(Vec::new());
        }
        let names = {
            let _lock = self.lock()?;
            self.load_index(spec)?
        };
        Ok(names.into_iter().map(|name| name.key(spec)).collect())
    }

    pub fn forget_secrets(&self, spec: &SpecKey, also: &[SecretKey]) -> Result<(), StorageError> {
        if !self.secrets().persists() {
            return also
                .iter()
                .map(|key| self.secrets().remove(key))
                .fold(Ok(()), Result::and);
        }
        let _secrets = self.lock_secrets()?;
        let listed = self.saved_secrets(spec);
        let mut failure = None;
        let mut names: BTreeSet<_> = also.iter().map(SecretName::of).collect();
        match listed {
            Ok(keys) => names.extend(keys.iter().map(SecretName::of)),
            Err(error) => failure = Some(error),
        }
        let mut removed = Vec::new();
        for name in names {
            match self.secrets().remove(&name.clone().key(spec)) {
                Ok(()) => removed.push(name),
                Err(error) => failure = failure.or(Some(error)),
            }
        }
        let trimmed = self.change_index(spec, |names| {
            for name in &removed {
                names.remove(name);
            }
        });
        failure.map_or(trimmed, Err)
    }

    fn change_index(&self, spec: &SpecKey, change: impl FnOnce(&mut BTreeSet<SecretName>)) -> Result<(), StorageError> {
        let path = self.index_file(spec);
        let _lock = self.lock()?;
        let before = self.load_index(spec)?;
        let mut names = before.clone();
        change(&mut names);
        if names == before {
            return Ok(());
        }
        if !names.is_empty() {
            return versioned::store(&path, &names);
        }
        match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(StorageError::io(path)(error)),
            _ => Ok(()),
        }
    }

    fn load_index(&self, spec: &SpecKey) -> Result<BTreeSet<SecretName>, StorageError> {
        Ok(versioned::load(&self.index_file(spec))?.unwrap_or_default())
    }

    fn index_file(&self, spec: &SpecKey) -> PathBuf {
        self.file_in("secrets", spec.as_str())
    }
}

#[cfg(test)]
#[path = "../../tests/secrets/index.rs"]
mod tests;
