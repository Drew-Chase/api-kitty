use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::files::versioned;
use crate::{Storage, StorageError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeChoice,
    pub interface_font: InterfaceFont,
    pub code_font_size: u16,
    pub reduce_motion: bool,
    pub show_mascot: bool,
    pub system_window_frame: bool,
    pub request_timeout_seconds: u64,
    pub follow_redirects: bool,
    pub verify_tls: bool,
    pub check_for_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::default(),
            interface_font: InterfaceFont::default(),
            code_font_size: 13,
            reduce_motion: false,
            show_mascot: true,
            system_window_frame: false,
            request_timeout_seconds: 30,
            follow_redirects: true,
            verify_tls: true,
            check_for_updates: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterfaceFont {
    #[default]
    Pixel,
    ClearMono,
    System,
}

impl Storage {
    pub fn settings(&self) -> Settings {
        self.read(&self.settings_file()).unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), StorageError> {
        let path = self.settings_file();
        let _lock = self.lock()?;
        versioned::load::<Settings>(&path)?;
        let mut stored: Map<String, Value> = versioned::load(&path)?.unwrap_or_default();
        let known = serde_json::to_value(settings).map_err(|source| StorageError::Encode {
            path: path.clone(),
            source,
        })?;
        if let Value::Object(known) = known {
            stored.extend(known);
        }
        versioned::store(&path, &stored)
    }

    fn settings_file(&self) -> PathBuf {
        self.file("settings.json")
    }
}

#[cfg(test)]
#[path = "../tests/settings.rs"]
mod tests;
