use std::path::PathBuf;

use serde_json::{Map, Value};

use crate::{SpecKey, Storage, StorageError};

impl Storage {
    pub fn drafts(&self, spec: &SpecKey) -> Value {
        self.read(&self.drafts_file(spec))
            .unwrap_or_else(|| Value::Object(Map::new()))
    }

    pub fn save_drafts(&self, spec: &SpecKey, drafts: &Value) -> Result<(), StorageError> {
        self.write(&self.drafts_file(spec), drafts)
    }

    pub(crate) fn clear_drafts(&self, spec: &SpecKey) -> Result<(), StorageError> {
        self.delete(&self.drafts_file(spec))
    }

    fn drafts_file(&self, spec: &SpecKey) -> PathBuf {
        self.file_in("drafts", spec.as_str())
    }
}

#[cfg(test)]
#[path = "../tests/drafts.rs"]
mod tests;
