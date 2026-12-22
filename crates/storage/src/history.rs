use std::path::PathBuf;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{SpecKey, Storage, StorageError};

pub const HISTORY_LIMIT: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: Uuid,
    pub sent_at: Timestamp,
    pub method: String,
    pub path: String,
    pub server: String,
    pub status: Option<u16>,
    pub error: Option<String>,
    pub elapsed_ms: u64,
}

impl Storage {
    pub fn history(&self, spec: &SpecKey) -> Vec<HistoryEntry> {
        self.read(&self.history_file(spec)).unwrap_or_default()
    }

    pub fn add_history(&self, spec: &SpecKey, entry: HistoryEntry) -> Result<(), StorageError> {
        self.update(&self.history_file(spec), |entries: &mut Vec<HistoryEntry>| {
            let position = entries.partition_point(|other| other.sent_at > entry.sent_at);
            entries.insert(position, entry);
            entries.truncate(HISTORY_LIMIT);
        })
    }

    pub fn clear_history(&self, spec: &SpecKey) -> Result<(), StorageError> {
        self.delete(&self.history_file(spec))
    }

    fn history_file(&self, spec: &SpecKey) -> PathBuf {
        self.file_in("history", spec.as_str())
    }
}

#[cfg(test)]
#[path = "../tests/history.rs"]
mod tests;
