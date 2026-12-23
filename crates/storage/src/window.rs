use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Storage, StorageError};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowPlacement {
    pub state: WindowState,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub display: Option<Uuid>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowState {
    Normal,
    Maximized,
    Fullscreen,
}

impl Storage {
    pub fn window(&self) -> Option<WindowPlacement> {
        self.read(&self.window_file())
    }

    pub fn save_window(&self, window: &WindowPlacement) -> Result<(), StorageError> {
        self.write(&self.window_file(), window)
    }

    fn window_file(&self) -> PathBuf {
        self.file("window.json")
    }
}

#[cfg(test)]
#[path = "../tests/window.rs"]
mod tests;
