use std::path::PathBuf;

use serde_json::Value;

use crate::spec_key::stable_hash;
use crate::{Storage, StorageError};

impl Storage {
    pub fn layout(&self, view: &str) -> Option<Value> {
        self.read(&self.layout_file(view))
    }

    pub fn save_layout(&self, view: &str, layout: &Value) -> Result<(), StorageError> {
        self.write(&self.layout_file(view), layout)
    }

    fn layout_file(&self, view: &str) -> PathBuf {
        self.file_in("layouts", &stable_hash(view.as_bytes()))
    }
}

#[cfg(test)]
#[path = "../tests/layout.rs"]
mod tests;
