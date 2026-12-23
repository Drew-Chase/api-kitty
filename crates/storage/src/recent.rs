use std::path::{Path, PathBuf};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::spec_key::identity_of;
use crate::{Storage, StorageError};

pub const RECENT_LIMIT: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentFile {
    pub path: PathBuf,
    pub title: String,
    pub opened_at: Timestamp,
    #[serde(default)]
    pub endpoint_count: Option<u32>,
    #[serde(default)]
    pub name: Option<String>,
}

impl RecentFile {
    pub fn is_missing(&self) -> bool {
        !self.path.is_file()
    }
}

impl Storage {
    pub fn recent_files(&self) -> Vec<RecentFile> {
        self.read(&self.recent_path()).unwrap_or_default()
    }

    pub fn remember_file(&self, path: &Path, title: &str) -> Result<(), StorageError> {
        let identity = identity_of(path);
        let path = std::path::absolute(path).map_err(StorageError::io(path))?;
        self.update(&self.recent_path(), |files: &mut Vec<RecentFile>| {
            let endpoint_count = take(files, &identity).and_then(|file| file.endpoint_count);
            let entry = RecentFile {
                path,
                title: title.to_owned(),
                opened_at: Timestamp::now(),
                endpoint_count,
                name: None,
            };
            files.insert(0, entry);
            files.truncate(RECENT_LIMIT);
        })
    }

    pub fn remember_endpoint_count(&self, path: &Path, count: u32) -> Result<(), StorageError> {
        let identity = identity_of(path);
        self.update(&self.recent_path(), |files: &mut Vec<RecentFile>| {
            if let Some(file) = files.iter_mut().find(|file| identity_of(&file.path) == identity) {
                file.endpoint_count = Some(count);
            }
        })
    }

    pub fn remember_name(&self, path: &Path, name: Option<&str>) -> Result<(), StorageError> {
        let identity = identity_of(path);
        self.update(&self.recent_path(), |files: &mut Vec<RecentFile>| {
            if let Some(file) = files.iter_mut().find(|file| identity_of(&file.path) == identity) {
                file.name = name.map(str::to_owned);
            }
        })
    }

    pub fn forget_file(&self, path: &Path) -> Result<(), StorageError> {
        let identity = identity_of(path);
        self.update(&self.recent_path(), |files: &mut Vec<RecentFile>| {
            take(files, &identity);
        })
    }

    fn recent_path(&self) -> PathBuf {
        self.file("recent.json")
    }
}

fn take(files: &mut Vec<RecentFile>, identity: &Path) -> Option<RecentFile> {
    let position = files.iter().position(|file| identity_of(&file.path) == identity)?;
    Some(files.remove(position))
}

#[cfg(test)]
#[path = "../tests/recent.rs"]
mod tests;
