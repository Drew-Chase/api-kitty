use std::time::Duration;

use keyring::{Entry, Error};

use super::timeout::run_within;
use super::{SecretKey, SecretStore};
use crate::StorageError;

const SERVICE: &str = "API Kitten";
const PROBE_ACCOUNT: &str = "availability-check";
const PROBE_LIMIT: Duration = Duration::from_secs(3);

#[derive(Debug)]
pub struct KeychainStore {
    _private: (),
}

impl KeychainStore {
    pub fn connect() -> Result<Self, StorageError> {
        run_within(PROBE_LIMIT, probe)
            .ok_or_else(|| StorageError::Keychain("it did not answer in time".to_owned()))??;
        Ok(Self { _private: () })
    }
}

impl SecretStore for KeychainStore {
    fn get(&self, key: &SecretKey) -> Result<Option<String>, StorageError> {
        match entry(&key.account())?.get_secret() {
            Ok(bytes) => String::from_utf8(bytes)
                .map(Some)
                .map_err(|_| StorageError::Keychain("the stored value is not text".to_owned())),
            Err(Error::NoEntry) => Ok(None),
            Err(error) => Err(failure(error)),
        }
    }

    fn set(&self, key: &SecretKey, value: &str) -> Result<(), StorageError> {
        entry(&key.account())?.set_secret(value.as_bytes()).map_err(failure)
    }

    fn remove(&self, key: &SecretKey) -> Result<(), StorageError> {
        match entry(&key.account())?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(error) => Err(failure(error)),
        }
    }

    fn persists(&self) -> bool {
        true
    }
}

fn probe() -> Result<(), StorageError> {
    match entry(PROBE_ACCOUNT)?.get_secret() {
        Ok(_) | Err(Error::NoEntry) => Ok(()),
        Err(error) => Err(failure(error)),
    }
}

fn entry(account: &str) -> Result<Entry, StorageError> {
    Entry::new(SERVICE, account).map_err(failure)
}

fn failure(error: Error) -> StorageError {
    let reason = match error {
        Error::PlatformFailure(cause) => cause.to_string(),
        Error::NoStorageAccess(cause) => format!("access was refused ({cause})"),
        Error::NoDefaultStore => "no keychain is available".to_owned(),
        Error::TooLong(_, limit) => format!("the value is longer than the limit of {limit}"),
        _ => "the stored entry could not be used".to_owned(),
    };
    StorageError::Keychain(reason)
}

#[cfg(test)]
#[path = "../../tests/secrets/keychain.rs"]
mod tests;
