use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::atomic;
use crate::StorageError;

const FORMAT_VERSION: u64 = 1;

#[derive(Serialize)]
struct Outgoing<'a, T> {
    version: u64,
    data: &'a T,
}

#[derive(Deserialize)]
struct Incoming {
    version: u64,
    data: Value,
}

pub(crate) fn load<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, StorageError> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(StorageError::io(path)(error)),
    };
    let decoded = decode(&bytes);
    if decoded.is_none() {
        move_aside(path).map_err(StorageError::io(path))?;
    }
    Ok(decoded)
}

pub(crate) fn store<T: Serialize>(path: &Path, data: &T) -> Result<(), StorageError> {
    let file = Outgoing {
        version: FORMAT_VERSION,
        data,
    };
    let bytes = serde_json::to_vec_pretty(&file).map_err(|source| StorageError::Encode {
        path: path.to_path_buf(),
        source,
    })?;
    atomic::write(path, &bytes).map_err(StorageError::io(path))
}

fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    let file: Incoming = serde_json::from_slice(bytes).ok()?;
    if file.version != FORMAT_VERSION {
        return None;
    }
    serde_json::from_value(file.data).ok()
}

fn move_aside(path: &Path) -> io::Result<()> {
    let target = unused_bad_path(path);
    tracing::warn!(from = %path.display(), to = %target.display(), "unreadable data file moved aside");
    fs::rename(path, target)
}

fn unused_bad_path(path: &Path) -> PathBuf {
    let mut candidate = with_suffix(path, ".bad");
    let mut number = 1_u32;
    while candidate.exists() {
        candidate = with_suffix(path, &format!(".{number}.bad"));
        number += 1;
    }
    candidate
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

#[cfg(test)]
#[path = "../../tests/files/versioned.rs"]
mod tests;
